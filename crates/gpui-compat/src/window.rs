use crate::{
    ffi::{Event, HostWindow},
    point, px, Action, AnyElement, AnyView, App, Bounds, ClickEvent, Context, DisplayId, ElementId,
    Entity, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseClickEvent, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ShapedGlyph, SharedString, Size,
    TextMetrics, WeakEntity,
};
use anyhow::{anyhow, ensure, Result};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowBounds {
    Windowed(Bounds<Pixels>),
    Maximized(Bounds<Pixels>),
    Fullscreen(Bounds<Pixels>),
}

impl WindowBounds {
    pub fn centered(display: Option<DisplayId>, size: Size<Pixels>, cx: &App) -> Self {
        Self::Windowed(Bounds::centered(display, size, cx))
    }
    pub fn get_bounds(&self) -> Bounds<Pixels> {
        match *self {
            Self::Windowed(b) | Self::Maximized(b) | Self::Fullscreen(b) => b,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TitlebarOptions {
    pub title: Option<SharedString>,
    pub appears_transparent: bool,
    pub traffic_light_position: Option<Point<Pixels>>,
}

#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub window_bounds: Option<WindowBounds>,
    pub titlebar: Option<TitlebarOptions>,
    pub focus: bool,
    pub show: bool,
    pub is_movable: bool,
    pub is_resizable: bool,
    pub is_minimizable: bool,
    pub display_id: Option<DisplayId>,
    pub app_id: Option<String>,
    pub window_min_size: Option<Size<Pixels>>,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            window_bounds: None,
            titlebar: Some(TitlebarOptions::default()),
            focus: true,
            show: true,
            is_movable: true,
            is_resizable: true,
            is_minimizable: true,
            display_id: None,
            app_id: None,
            window_min_size: None,
        }
    }
}

#[derive(Clone)]
pub struct FocusHandle {
    id: u64,
    owner: Weak<RefCell<App>>,
}

impl PartialEq for FocusHandle {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.owner.ptr_eq(&other.owner)
    }
}
impl Eq for FocusHandle {}

impl FocusHandle {
    pub(crate) fn new(id: u64, owner: Weak<RefCell<App>>) -> Self {
        Self { id, owner }
    }
    pub fn focus(&self, window: &mut Window) {
        window.focus(self);
    }
    pub fn is_focused(&self, window: &Window) -> bool {
        window.focus.as_ref() == Some(self)
    }
}

pub trait Focusable {
    fn focus_handle(&self, cx: &App) -> FocusHandle;
}

pub struct WindowHandle<V> {
    id: u64,
    root: WeakEntity<V>,
    owner: Weak<RefCell<App>>,
}

impl<V> Clone for WindowHandle<V> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            root: self.root.clone(),
            owner: self.owner.clone(),
        }
    }
}

impl<V: Render> WindowHandle<V> {
    pub(crate) fn new(id: u64, root: WeakEntity<V>, owner: Weak<RefCell<App>>) -> Self {
        Self { id, root, owner }
    }
    pub fn window_id(&self) -> u64 {
        self.id
    }
    pub fn entity(&self, cx: &App) -> Result<Entity<V>> {
        ensure!(cx.owns(&self.owner), "window belongs to another app");
        ensure!(cx.window(self.id).is_some(), "window is closed");
        self.root
            .upgrade()
            .ok_or_else(|| anyhow!("window root was released"))
    }
    pub fn update<R>(
        &self,
        cx: &mut App,
        update: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
    ) -> Result<R> {
        let root = self.entity(cx)?;
        cx.with_window(self.id, |window, _, cx| {
            Ok(root.update(cx, |view, cx| update(view, window, cx)))
        })
    }
    pub fn read<'a>(&self, cx: &'a App) -> Result<&'a V> {
        Ok(self.entity(cx)?.read(cx))
    }
    pub fn update_window<R>(
        &self,
        cx: &mut App,
        update: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> Result<R> {
        let _ = self.entity(cx)?;
        cx.with_window(self.id, |window, _, cx| Ok(update(window, cx)))
    }
}

use crate::element::Listeners;

#[derive(Clone, Debug, Eq, PartialEq)]
enum Segment {
    Name(ElementId),
    Index(usize),
}

struct Target {
    path: Vec<Segment>,
    parent: Option<usize>,
    listeners: Listeners,
    node: u64,
}

pub struct Window {
    pub(crate) host: HostWindow,
    targets: Rc<Vec<Target>>,
    focus: Option<FocusHandle>,
    pressed: Option<(Vec<Segment>, MouseDownEvent)>,
    keys: Vec<Keystroke>,
    dirty: bool,
    closed: bool,
    propagate: bool,
    mouse: Point<Pixels>,
}

impl Window {
    pub fn shape_text(&self, text: &str, font_size: Pixels) -> Vec<ShapedGlyph> {
        self.host.shape_text(text, font_size.0)
    }

    pub(crate) fn new(host: HostWindow) -> Self {
        Self {
            host,
            targets: Rc::new(Vec::new()),
            focus: None,
            pressed: None,
            keys: Vec::new(),
            dirty: true,
            closed: false,
            propagate: true,
            mouse: Point::default(),
        }
    }

    pub fn id(&self) -> u64 {
        self.host.id
    }
    pub fn viewport_size(&self) -> Size<Pixels> {
        self.bounds().size
    }
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.host.viewport().into()
    }
    pub fn mouse_position(&self) -> Point<Pixels> {
        self.mouse
    }
    pub fn refresh(&mut self) {
        self.dirty = true;
    }
    pub fn remove_window(&mut self) {
        self.closed = true;
    }
    pub(crate) fn closed(&self) -> bool {
        self.closed
    }
    pub(crate) fn needs_frame(&self) -> bool {
        self.dirty
    }

    pub fn resize(&mut self, size: Size<Pixels>) -> bool {
        if !self.host.resize(size.width.0, size.height.0) {
            return false;
        }
        self.refresh();
        true
    }
    pub fn set_window_title(&mut self, title: &str) {
        self.host.set_title(title);
    }
    pub fn set_scale_factor(&mut self, scale: f32) -> bool {
        if !self.host.set_scale(scale) {
            return false;
        }
        self.refresh();
        true
    }
    pub fn focus(&mut self, handle: &FocusHandle) {
        if self.focus.as_ref() != Some(handle) {
            self.focus = Some(handle.clone());
            self.keys.clear();
            self.refresh();
        }
    }
    pub fn focused(&self, cx: &App) -> Option<FocusHandle> {
        self.focus.clone().filter(|focus| cx.owns(&focus.owner))
    }

    pub fn element_bounds(&self, id: impl Into<ElementId>) -> Option<Bounds<Pixels>> {
        let id = Segment::Name(id.into());
        let target = self
            .targets
            .iter()
            .find(|target| target.path.last() == Some(&id))?;
        self.host.node_bounds(target.node).map(Into::into)
    }

    pub fn scene_counts(&self) -> (u64, u64) {
        self.host.scene_counts()
    }
    pub fn measure_text(
        &self,
        text: &str,
        font_size: Pixels,
        wrap_width: Option<Pixels>,
    ) -> Option<TextMetrics> {
        self.host
            .measure_text(text, font_size.0, wrap_width.unwrap_or_default().0)
    }
    pub fn hit_test(&self, position: Point<Pixels>) -> Option<ElementId> {
        let target = self.target_at(position)?;
        match self.targets[target].path.last()? {
            Segment::Name(id) => Some(id.clone()),
            Segment::Index(_) => None,
        }
    }

    pub fn queue_mouse_down(
        &self,
        position: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
    ) -> bool {
        self.queue_mouse(1, position, button.detail(), modifiers)
    }
    pub fn queue_mouse_up(
        &self,
        position: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
    ) -> bool {
        self.queue_mouse(2, position, button.detail(), modifiers)
    }
    pub fn queue_mouse_move(
        &self,
        position: Point<Pixels>,
        pressed: Option<MouseButton>,
        modifiers: Modifiers,
    ) -> bool {
        self.queue_mouse(
            3,
            position,
            pressed.map_or(0, MouseButton::detail),
            modifiers,
        )
    }
    fn queue_mouse(
        &self,
        kind: u32,
        position: Point<Pixels>,
        detail: u32,
        modifiers: Modifiers,
    ) -> bool {
        self.host.push_mouse(Event {
            kind,
            detail,
            modifiers: modifiers.bits(),
            x: position.x.0,
            y: position.y.0,
            key_len: 0,
            text_len: 0,
        })
    }
    pub fn queue_keystroke(&self, key: Keystroke) -> bool {
        self.host.push_key(
            4,
            key.modifiers.bits(),
            0,
            &key.key,
            key.key_char.as_deref().unwrap_or(""),
        )
    }

    pub(crate) fn draw(&mut self, view: &AnyView, cx: &mut App) -> Result<()> {
        self.dirty = false;
        let root = (view.0)(self, cx);
        ensure!(self.host.begin(), "BloodUI did not begin frame");
        let mut targets: Vec<Target> = Vec::new();
        let mut queue: Vec<(AnyElement, Option<usize>, usize)> = vec![(root, None, 0)];
        while let Some((element, parent, index)) = queue.pop() {
            let node = element.resolve(self, cx);
            let mut path = parent.map_or_else(Vec::new, |parent| targets[parent].path.clone());
            let named = node.id.is_some();
            path.push(node.id.map_or(Segment::Index(index), Segment::Name));
            let parent_node = parent.map_or(0, |parent| targets[parent].node);
            let hitbox = if named || node.listeners.needs_hitbox() {
                targets.len() as u64 + 1
            } else {
                0
            };
            let id = self
                .host
                .submit(parent_node, &node.style, &node.text, hitbox);
            ensure!(id != 0, "BloodUI rejected node style or tree");
            let index = targets.len();
            targets.push(Target {
                path,
                parent,
                listeners: node.listeners,
                node: id,
            });
            queue.extend(
                node.children
                    .into_iter()
                    .enumerate()
                    .rev()
                    .map(|(index, element)| (element, Some(targets.len() - 1), index)),
            );
            debug_assert_eq!(index + 1, targets.len());
        }
        ensure!(self.host.end(), "BloodUI did not finish frame");
        self.targets = Rc::new(targets);
        if !self.host.present() {
            self.refresh();
        }
        Ok(())
    }

    fn target_at(&self, position: Point<Pixels>) -> Option<usize> {
        let id = self.host.hit_test(position.x.0, position.y.0);
        if id == 0 || id > self.targets.len() as u64 {
            None
        } else {
            Some(id as usize - 1)
        }
    }

    fn route(targets: &[Target], mut target: Option<usize>) -> Vec<usize> {
        let mut route = Vec::new();
        while let Some(i) = target {
            route.push(i);
            target = targets[i].parent;
        }
        route
    }

    pub(crate) fn pump(&mut self, cx: &mut App, wait: u64) -> Result<()> {
        let mut wait = wait;
        while let Some((event, key, key_char)) = self.host.poll(wait) {
            wait = 0;
            self.dispatch(event, key, key_char, cx);
            if self.closed {
                break;
            }
        }
        Ok(())
    }

    fn dispatch(&mut self, event: Event, key: String, key_char: Option<String>, cx: &mut App) {
        let targets = self.targets.clone();
        let modifiers = Modifiers::from_bits(event.modifiers);
        let position = point(px(event.x), px(event.y));
        self.propagate = true;
        match event.kind {
            1..=3 => {
                self.mouse = position;
                let id = self.host.hit_test(position.x.0, position.y.0);
                let target = (id > 0 && id <= targets.len() as u64).then(|| id as usize - 1);
                let route = Self::route(&targets, target);
                let button = MouseButton::from_detail(event.detail);
                match event.kind {
                    1 => {
                        let down = MouseDownEvent {
                            position,
                            modifiers,
                            button,
                            click_count: 1,
                            first_mouse: false,
                        };
                        self.pressed = target.map(|i| (targets[i].path.clone(), down.clone()));
                        if let Some(focus) = route
                            .iter()
                            .find_map(|&i| targets[i].listeners.focus.as_ref())
                        {
                            self.focus(focus);
                        }
                        for &i in &route {
                            for (expected, callback) in &targets[i].listeners.down {
                                if *expected == button {
                                    callback(&down, self, cx);
                                }
                            }
                            if !self.propagate {
                                break;
                            }
                        }
                    }
                    2 => {
                        let event = MouseUpEvent {
                            position,
                            modifiers,
                            button,
                            click_count: 1,
                        };
                        for &i in &route {
                            for (expected, callback) in &targets[i].listeners.up {
                                if *expected == button {
                                    callback(&event, self, cx);
                                }
                            }
                            if !self.propagate {
                                break;
                            }
                        }
                        if let (Some(i), Some((path, down))) = (target, self.pressed.take()) {
                            if self.propagate && down.button == button && path == targets[i].path {
                                let click = ClickEvent::Mouse(MouseClickEvent { down, up: event });
                                for &i in &route {
                                    for callback in &targets[i].listeners.click {
                                        callback(&click, self, cx);
                                    }
                                    if !self.propagate {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    _ => {
                        let movement = MouseMoveEvent {
                            position,
                            modifiers,
                            pressed_button: (event.detail != 0).then_some(button),
                        };
                        for &i in &route {
                            for callback in &targets[i].listeners.motion {
                                callback(&movement, self, cx);
                            }
                            if !self.propagate {
                                break;
                            }
                        }
                    }
                }
            }
            4 => {
                let keystroke = Keystroke {
                    key,
                    modifiers,
                    key_char,
                };
                let target = self
                    .focus
                    .as_ref()
                    .and_then(|focus| {
                        targets
                            .iter()
                            .position(|t| t.listeners.focus.as_ref() == Some(focus))
                    })
                    .or_else(|| (!targets.is_empty()).then_some(0));
                let route = Self::route(&targets, target);
                let action = self.match_binding(cx, &targets, &route, keystroke.clone());
                if let Some(action) = action {
                    for &i in &route {
                        let mut handled = false;
                        for callback in &targets[i].listeners.action {
                            handled |= callback(action.as_ref(), self, cx);
                        }
                        if handled {
                            return;
                        }
                        if !self.propagate {
                            break;
                        }
                    }
                }
                if self.propagate && self.keys.is_empty() {
                    let event = KeyDownEvent {
                        keystroke,
                        is_held: event.detail != 0,
                    };
                    for &i in &route {
                        for callback in &targets[i].listeners.key {
                            callback(&event, self, cx);
                        }
                        if !self.propagate {
                            break;
                        }
                    }
                }
            }
            6 => self.refresh(),
            7 => self.remove_window(),
            _ => {}
        }
    }

    fn match_binding(
        &mut self,
        cx: &App,
        targets: &[Target],
        route: &[usize],
        stroke: Keystroke,
    ) -> Option<Box<dyn Action>> {
        let stroke = Keystroke {
            key_char: None,
            ..stroke
        };
        let valid = |binding: &&crate::KeyBinding| {
            binding.context.as_ref().is_none_or(|context| {
                route
                    .iter()
                    .any(|&i| targets[i].listeners.key_context.as_ref() == Some(context))
            })
        };
        self.keys.push(stroke.clone());
        for attempt in 0..2 {
            let mut found_prefix = false;
            for binding in cx.bindings.iter().rev().filter(valid) {
                if binding.sequence == self.keys {
                    self.keys.clear();
                    return Some(binding.action.boxed_clone());
                }
                found_prefix |= binding.sequence.starts_with(&self.keys);
            }
            if found_prefix {
                return None;
            }
            let retry = attempt == 0 && self.keys.len() > 1;
            self.keys.clear();
            if !retry {
                break;
            }
            self.keys.push(stroke.clone());
        }
        None
    }
}
