use crate::{ffi::Rect, App};
use std::ops::{Add, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Pixels(pub f32);

pub const fn px(value: f32) -> Pixels {
    Pixels(value)
}

impl From<Pixels> for f32 {
    fn from(value: Pixels) -> Self {
        value.0
    }
}

impl Add for Pixels {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl Sub for Pixels {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point<T> {
    pub x: T,
    pub y: T,
}

pub const fn point<T>(x: T, y: T) -> Point<T> {
    Point { x, y }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size<T> {
    pub width: T,
    pub height: T,
}

pub const fn size<T>(width: T, height: T) -> Size<T> {
    Size { width, height }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds<T> {
    pub origin: Point<T>,
    pub size: Size<T>,
}

impl<T> Bounds<T> {
    pub const fn new(origin: Point<T>, size: Size<T>) -> Self {
        Self { origin, size }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayId(pub u32);

impl Bounds<Pixels> {
    pub fn centered(_: Option<DisplayId>, size: Size<Pixels>, cx: &App) -> Self {
        let viewport = cx.primary_viewport();
        Self::new(
            point(
                px((viewport.width.0 - size.width.0) / 2.0),
                px((viewport.height.0 - size.height.0) / 2.0),
            ),
            size,
        )
    }
}

impl From<Rect> for Bounds<Pixels> {
    fn from(rect: Rect) -> Self {
        Self::new(
            point(px(rect.x), px(rect.y)),
            size(px(rect.width), px(rect.height)),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub fn rgb(value: u32) -> Rgba {
    rgba((value << 8) | 0xff)
}

pub fn rgba(value: u32) -> Rgba {
    let [r, g, b, a] = value
        .to_be_bytes()
        .map(|channel| f32::from(channel) / 255.0);
    Rgba { r, g, b, a }
}

impl Rgba {
    pub(crate) fn packed(self) -> u32 {
        u32::from_be_bytes(
            [self.r, self.g, self.b, self.a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsla {
    pub h: f32,
    pub s: f32,
    pub l: f32,
    pub a: f32,
}

pub fn hsla(h: f32, s: f32, l: f32, a: f32) -> Hsla {
    Hsla { h, s, l, a }
}
pub fn white() -> Hsla {
    hsla(0.0, 0.0, 1.0, 1.0)
}
pub fn black() -> Hsla {
    hsla(0.0, 0.0, 0.0, 1.0)
}
pub fn transparent_black() -> Hsla {
    hsla(0.0, 0.0, 0.0, 0.0)
}

impl From<Hsla> for Rgba {
    fn from(c: Hsla) -> Self {
        let h = c.h.rem_euclid(1.0) * 6.0;
        let chroma = (1.0 - (2.0 * c.l - 1.0).abs()) * c.s;
        let x = chroma * (1.0 - (h % 2.0 - 1.0).abs());
        let (r, g, b) = match h as u32 {
            0 => (chroma, x, 0.0),
            1 => (x, chroma, 0.0),
            2 => (0.0, chroma, x),
            3 => (0.0, x, chroma),
            4 => (x, 0.0, chroma),
            _ => (chroma, 0.0, x),
        };
        let m = c.l - chroma / 2.0;
        Self {
            r: r + m,
            g: g + m,
            b: b + m,
            a: c.a,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rems(pub f32);
pub const fn rems(value: f32) -> Rems {
    Rems(value)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Auto,
    Pixels(Pixels),
    Fraction(f32),
}

pub const fn relative(value: f32) -> Length {
    Length::Fraction(value)
}

impl Length {
    pub(crate) fn abi(self) -> (u32, f32) {
        match self {
            Self::Auto => (0, 0.0),
            Self::Pixels(p) => (1, p.0),
            Self::Fraction(p) => (2, p),
        }
    }
}

impl From<Pixels> for Length {
    fn from(value: Pixels) -> Self {
        Self::Pixels(value)
    }
}

pub type AbsoluteLength = Pixels;
