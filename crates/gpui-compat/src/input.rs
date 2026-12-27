use crate::{Pixels, Point};
use std::any::Any;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub platform: bool,
    pub function: bool,
}

impl Modifiers {
    pub(crate) fn bits(self) -> u32 {
        u32::from(self.control)
            | u32::from(self.alt) << 1
            | u32::from(self.shift) << 2
            | u32::from(self.platform) << 3
            | u32::from(self.function) << 4
    }

    pub(crate) fn from_bits(bits: u32) -> Self {
        Self {
            control: bits & 1 != 0,
            alt: bits & 2 != 0,
            shift: bits & 4 != 0,
            platform: bits & 8 != 0,
            function: bits & 16 != 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keystroke {
    pub modifiers: Modifiers,
    pub key: String,
    pub key_char: Option<String>,
}

impl Keystroke {
    pub fn parse(input: &str) -> anyhow::Result<Self> {
        let mut parts = input.rsplitn(2, '-');
        let key = parts.next().unwrap_or_default();
        anyhow::ensure!(
            !key.is_empty() && !key.contains(char::is_whitespace),
            "invalid key: {input}"
        );
        let mut mods = Modifiers::default();
        if let Some(prefix) = parts.next() {
            for part in prefix.split('-') {
                let flag = match part {
                    "ctrl" | "control" => &mut mods.control,
                    "alt" | "option" => &mut mods.alt,
                    "shift" => &mut mods.shift,
                    "cmd" | "super" | "win" | "platform" => &mut mods.platform,
                    "fn" => &mut mods.function,
                    _ => anyhow::bail!("unknown modifier: {part}"),
                };
                anyhow::ensure!(!*flag, "duplicate modifier: {part}");
                *flag = true;
            }
        }
        Ok(Self {
            modifiers: mods,
            key: key.to_lowercase(),
            key_char: None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct KeyDownEvent {
    pub keystroke: Keystroke,
    pub is_held: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub(crate) fn from_detail(detail: u32) -> Self {
        match detail {
            2 => Self::Right,
            3 => Self::Middle,
            _ => Self::Left,
        }
    }
    pub(crate) fn detail(self) -> u32 {
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Middle => 3,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MouseDownEvent {
    pub position: Point<Pixels>,
    pub modifiers: Modifiers,
    pub button: MouseButton,
    pub click_count: usize,
    pub first_mouse: bool,
}

#[derive(Clone, Debug)]
pub struct MouseUpEvent {
    pub position: Point<Pixels>,
    pub modifiers: Modifiers,
    pub button: MouseButton,
    pub click_count: usize,
}

#[derive(Clone, Debug)]
pub struct MouseMoveEvent {
    pub position: Point<Pixels>,
    pub modifiers: Modifiers,
    pub pressed_button: Option<MouseButton>,
}

#[derive(Clone, Debug)]
pub struct MouseClickEvent {
    pub down: MouseDownEvent,
    pub up: MouseUpEvent,
}

#[derive(Clone, Debug)]
pub enum ClickEvent {
    Mouse(MouseClickEvent),
}

impl ClickEvent {
    pub fn position(&self) -> Point<Pixels> {
        let Self::Mouse(event) = self;
        event.up.position
    }
    pub fn modifiers(&self) -> Modifiers {
        let Self::Mouse(event) = self;
        event.up.modifiers
    }
    pub fn click_count(&self) -> usize {
        let Self::Mouse(event) = self;
        event.up.click_count
    }
}

pub trait Action: Any + Send {
    fn boxed_clone(&self) -> Box<dyn Action>;
    fn partial_eq(&self, other: &dyn Action) -> bool;
    fn name(&self) -> &'static str;
    fn name_for_type() -> &'static str
    where
        Self: Sized;
}

#[macro_export]
macro_rules! actions {
    ($namespace:ident, [$($action:ident),* $(,)?]) => { $crate::actions!(@declare concat!(stringify!($namespace), "::"), [$($action),*]); };
    ([$($action:ident),* $(,)?]) => { $crate::actions!(@declare "", [$($action),*]); };
    (@declare $prefix:expr, [$($action:ident),*]) => {
        $(
            #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
            pub struct $action;
            impl $crate::Action for $action {
                fn boxed_clone(&self) -> Box<dyn $crate::Action> { Box::new(*self) }
                fn partial_eq(&self, other: &dyn $crate::Action) -> bool {
                    (other as &dyn ::std::any::Any).is::<Self>()
                }
                fn name(&self) -> &'static str { Self::name_for_type() }
                fn name_for_type() -> &'static str { concat!($prefix, stringify!($action)) }
            }
        )*
    };
}

pub struct KeyBinding {
    pub(crate) sequence: Vec<Keystroke>,
    pub(crate) action: Box<dyn Action>,
    pub(crate) context: Option<String>,
}

impl KeyBinding {
    pub fn new(keystrokes: &str, action: impl Action, context: Option<&str>) -> Self {
        let sequence = keystrokes
            .split_whitespace()
            .map(Keystroke::parse)
            .collect::<anyhow::Result<Vec<_>>>()
            .expect("invalid key binding");
        assert!(!sequence.is_empty(), "empty key binding");
        Self {
            sequence,
            action: Box::new(action),
            context: context.map(str::to_owned),
        }
    }
}
