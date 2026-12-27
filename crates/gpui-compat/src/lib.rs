extern crate self as gpui;

mod app;
mod element;
mod executor;
mod ffi;
mod geometry;
mod input;
mod window;

pub use app::*;
pub use element::*;
pub use executor::*;
pub use ffi::{ShapedGlyph, TextMetrics};
pub use geometry::*;
pub use gpui_compat_macros::IntoElement;
pub use input::*;
pub use window::*;

pub mod prelude {
    pub use crate::{
        AppContext, FluentBuilder, InteractiveElement, IntoElement, ParentElement, Render,
        RenderOnce, StatefulInteractiveElement, Styled,
    };
}
