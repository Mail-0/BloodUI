use crate::{
    ffi::NodeStyle, px, Action, App, ClickEvent, Context, Entity, FocusHandle, KeyDownEvent,
    Length, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Rgba, Window,
};
use std::{any::Any, fmt, ops::Deref, rc::Rc, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SharedString(Arc<str>);

impl Deref for SharedString {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for SharedString {
    fn as_ref(&self) -> &str {
        self
    }
}

impl fmt::Display for SharedString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, formatter)
    }
}

impl From<&str> for SharedString {
    fn from(value: &str) -> Self {
        Self(Arc::from(value))
    }
}

impl From<String> for SharedString {
    fn from(value: String) -> Self {
        Self(Arc::from(value))
    }
}

impl SharedString {
    pub fn new(value: impl Into<Arc<str>>) -> Self {
        Self(value.into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ElementId {
    Name(SharedString),
    Integer(usize),
    NamedInteger(SharedString, usize),
}

impl From<&str> for ElementId {
    fn from(value: &str) -> Self {
        Self::Name(value.into())
    }
}
impl From<SharedString> for ElementId {
    fn from(value: SharedString) -> Self {
        Self::Name(value)
    }
}
impl From<String> for ElementId {
    fn from(value: String) -> Self {
        Self::Name(value.into())
    }
}
impl From<usize> for ElementId {
    fn from(value: usize) -> Self {
        Self::Integer(value)
    }
}
impl<T: Into<SharedString>> From<(T, usize)> for ElementId {
    fn from((name, index): (T, usize)) -> Self {
        Self::NamedInteger(name.into(), index)
    }
}

pub trait Element: 'static + Sized {
    fn into_any(self) -> AnyElement;
}

pub trait IntoElement: Sized {
    type Element: Element;
    fn into_element(self) -> Self::Element;
    fn into_any_element(self) -> AnyElement {
        self.into_element().into_any()
    }
}

pub trait Render: 'static + Sized {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}

pub trait RenderOnce: 'static {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement;
}

pub trait ParentElement: Sized {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>);

    fn child(mut self, child: impl IntoElement) -> Self {
        self.extend([child.into_any_element()]);
        self
    }

    fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.extend(children.into_iter().map(IntoElement::into_any_element));
        self
    }
}

pub trait FluentBuilder: Sized {
    fn when(self, condition: bool, apply: impl FnOnce(Self) -> Self) -> Self {
        if condition {
            apply(self)
        } else {
            self
        }
    }

    fn when_some<T>(self, value: Option<T>, apply: impl FnOnce(Self, T) -> Self) -> Self {
        if let Some(value) = value {
            apply(self, value)
        } else {
            self
        }
    }
}

impl<T: IntoElement> FluentBuilder for T {}

type BuildElement = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;

pub struct AnyElement(ElementKind);

enum ElementKind {
    Node(Box<Div>),
    Build(BuildElement),
}

impl AnyElement {
    pub(crate) fn resolve(self, window: &mut Window, cx: &mut App) -> Div {
        let mut element = self;
        loop {
            match element.0 {
                ElementKind::Node(node) => return *node,
                ElementKind::Build(build) => element = build(window, cx),
            }
        }
    }
}

impl Element for AnyElement {
    fn into_any(self) -> AnyElement {
        self
    }
}
impl IntoElement for AnyElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

type RenderView = dyn Fn(&mut Window, &mut App) -> AnyElement;

#[derive(Clone)]
pub struct AnyView(pub(crate) Rc<RenderView>);

impl<V: Render> From<Entity<V>> for AnyView {
    fn from(entity: Entity<V>) -> Self {
        Self(Rc::new(move |window, cx| {
            entity.update(cx, |view, cx| view.render(window, cx).into_any_element())
        }))
    }
}

impl Element for AnyView {
    fn into_any(self) -> AnyElement {
        AnyElement(ElementKind::Build(Box::new(move |window, cx| {
            (self.0)(window, cx)
        })))
    }
}

impl IntoElement for AnyView {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl<V: Render> IntoElement for Entity<V> {
    type Element = AnyView;
    fn into_element(self) -> AnyView {
        self.into()
    }
}

pub struct Component<T>(T);

impl<T> Component<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }
}

impl<T: RenderOnce> Element for Component<T> {
    fn into_any(self) -> AnyElement {
        AnyElement(ElementKind::Build(Box::new(move |window, cx| {
            self.0.render(window, cx).into_any_element()
        })))
    }
}

#[derive(Clone, Copy, Default)]
pub struct Empty;

impl Element for Empty {
    fn into_any(self) -> AnyElement {
        div().into_any()
    }
}

impl IntoElement for Empty {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Self
    }
}

type Callback<E> = Box<dyn Fn(&E, &mut Window, &mut App)>;
type ActionCallback = Box<dyn Fn(&dyn Action, &mut Window, &mut App) -> bool>;

#[derive(Default)]
pub(crate) struct Listeners {
    pub click: Vec<Callback<ClickEvent>>,
    pub down: Vec<(MouseButton, Callback<MouseDownEvent>)>,
    pub up: Vec<(MouseButton, Callback<MouseUpEvent>)>,
    pub motion: Vec<Callback<MouseMoveEvent>>,
    pub key: Vec<Callback<KeyDownEvent>>,
    pub action: Vec<ActionCallback>,
    pub focus: Option<FocusHandle>,
    pub key_context: Option<String>,
}

impl Listeners {
    pub(crate) fn needs_hitbox(&self) -> bool {
        !(self.click.is_empty()
            && self.down.is_empty()
            && self.up.is_empty()
            && self.motion.is_empty()
            && self.focus.is_none())
    }
}

#[derive(Default)]
pub struct Div {
    pub(crate) style: NodeStyle,
    pub(crate) text: SharedString,
    pub(crate) children: Vec<AnyElement>,
    pub(crate) id: Option<ElementId>,
    pub(crate) listeners: Listeners,
}

pub fn div() -> Div {
    Div::default()
}

impl Element for Div {
    fn into_any(self) -> AnyElement {
        AnyElement(ElementKind::Node(Box::new(self)))
    }
}

impl IntoElement for Div {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl ParentElement for Div {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}

impl IntoElement for SharedString {
    type Element = Div;
    fn into_element(self) -> Div {
        Div {
            text: self,
            ..div()
        }
    }
}

impl IntoElement for String {
    type Element = Div;
    fn into_element(self) -> Div {
        SharedString::from(self).into_element()
    }
}

impl IntoElement for &str {
    type Element = Div;
    fn into_element(self) -> Div {
        SharedString::from(self).into_element()
    }
}

pub trait Styled: Sized {
    fn style(&mut self) -> &mut NodeStyle;
    fn flex(self) -> Self {
        self
    }
    fn flex_row(mut self) -> Self {
        self.style().flags &= !1;
        self
    }
    fn flex_col(mut self) -> Self {
        self.style().flags |= 1;
        self
    }
    fn items_center(mut self) -> Self {
        self.style().flags |= 2;
        self
    }
    fn justify_center(mut self) -> Self {
        self.style().flags = (self.style().flags & !8) | 4;
        self
    }
    fn justify_between(mut self) -> Self {
        self.style().flags = (self.style().flags & !4) | 8;
        self
    }
    fn overflow_hidden(mut self) -> Self {
        self.style().flags |= 16;
        self
    }
    fn hidden(mut self) -> Self {
        self.style().flags |= 256;
        self
    }
    fn bg(mut self, color: impl Into<Rgba>) -> Self {
        self.style().flags |= 32;
        self.style().background = color.into().packed();
        self
    }
    fn text_color(mut self, color: impl Into<Rgba>) -> Self {
        self.style().flags |= 64;
        self.style().text_color = color.into().packed();
        self
    }
    fn border_color(mut self, color: impl Into<Rgba>) -> Self {
        self.style().flags |= 128;
        self.style().border_color = color.into().packed();
        self
    }
    fn text_size(mut self, size: Pixels) -> Self {
        self.style().text_size = size.0;
        self
    }
    fn text_sm(self) -> Self {
        self.text_size(px(14.0))
    }
    fn text_lg(self) -> Self {
        self.text_size(px(18.0))
    }
    fn text_xl(self) -> Self {
        self.text_size(px(20.0))
    }
    fn gap(mut self, gap: Pixels) -> Self {
        self.style().gap = gap.0;
        self
    }
    fn gap_2(self) -> Self {
        self.gap(px(8.0))
    }
    fn gap_4(self) -> Self {
        self.gap(px(16.0))
    }
    fn p(self, padding: Pixels) -> Self {
        self.px(padding).py(padding)
    }
    fn p_2(self) -> Self {
        self.p(px(8.0))
    }
    fn p_4(self) -> Self {
        self.p(px(16.0))
    }
    fn px(mut self, padding: Pixels) -> Self {
        self.style().padding_x = padding.0;
        self
    }
    fn px_4(self) -> Self {
        self.px(px(16.0))
    }
    fn py(mut self, padding: Pixels) -> Self {
        self.style().padding_y = padding.0;
        self
    }
    fn py_2(self) -> Self {
        self.py(px(8.0))
    }
    fn m(mut self, margin: Pixels) -> Self {
        self.style().margin = margin.0;
        self
    }
    fn w(mut self, width: impl Into<Length>) -> Self {
        let (kind, value) = width.into().abi();
        self.style().width = value;
        self.style().width_kind = kind;
        self
    }
    fn h(mut self, height: impl Into<Length>) -> Self {
        let (kind, value) = height.into().abi();
        self.style().height = value;
        self.style().height_kind = kind;
        self
    }
    fn size(self, size: impl Into<Length>) -> Self {
        let size = size.into();
        self.w(size).h(size)
    }
    fn w_full(self) -> Self {
        self.w(Length::Fraction(1.0))
    }
    fn h_full(self) -> Self {
        self.h(Length::Fraction(1.0))
    }
    fn size_full(self) -> Self {
        self.w_full().h_full()
    }
    fn border_1(mut self) -> Self {
        self.style().border = 1.0;
        self
    }
    fn rounded(mut self, radius: Pixels) -> Self {
        self.style().radius = radius.0;
        self
    }
    fn rounded_md(self) -> Self {
        self.rounded(px(6.0))
    }
    fn flex_1(mut self) -> Self {
        self.style().grow = 1.0;
        self.style().shrink = 1.0;
        self.style().flags |= 512;
        self
    }
    fn flex_grow(mut self) -> Self {
        self.style().grow = 1.0;
        self
    }
    fn flex_shrink_0(mut self) -> Self {
        self.style().shrink = 0.0;
        self
    }
}

impl Styled for Div {
    fn style(&mut self) -> &mut NodeStyle {
        &mut self.style
    }
}

pub type Stateful<T> = T;

pub trait InteractiveElement: Sized {
    fn interactivity(&mut self) -> &mut Div;
    fn id(mut self, id: impl Into<ElementId>) -> Stateful<Self> {
        self.interactivity().id = Some(id.into());
        self
    }
    fn on_mouse_down(
        mut self,
        button: MouseButton,
        listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .listeners
            .down
            .push((button, Box::new(listener)));
        self
    }
    fn on_mouse_up(
        mut self,
        button: MouseButton,
        listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .listeners
            .up
            .push((button, Box::new(listener)));
        self
    }
    fn on_mouse_move(
        mut self,
        listener: impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .listeners
            .motion
            .push(Box::new(listener));
        self
    }
    fn on_key_down(
        mut self,
        listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().listeners.key.push(Box::new(listener));
        self
    }
    fn on_action<A: Action>(
        mut self,
        listener: impl Fn(&A, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity()
            .listeners
            .action
            .push(Box::new(move |action, window, cx| {
                if let Some(action) = (action as &dyn Any).downcast_ref::<A>() {
                    listener(action, window, cx);
                    true
                } else {
                    false
                }
            }));
        self
    }
    fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.interactivity().listeners.focus = Some(focus.clone());
        self
    }
    fn key_context(mut self, context: impl Into<String>) -> Self {
        self.interactivity().listeners.key_context = Some(context.into());
        self
    }
}

pub trait StatefulInteractiveElement: InteractiveElement {
    fn on_click(mut self, listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.interactivity()
            .listeners
            .click
            .push(Box::new(listener));
        self
    }
}

impl InteractiveElement for Div {
    fn interactivity(&mut self) -> &mut Div {
        self
    }
}

impl StatefulInteractiveElement for Div {}
