//! Masonry widgets for `eloui`.
//!
//! This crate contains the low-level [`Widget`](masonry::core::Widget)
//! implementations and the style primitives they consume. It is usable
//! standalone, without the higher-level `eloui` view layer or the
//! `eloui_theme` theme system.

/// Style primitives consumed by the widgets.
pub mod style;

/// Low-level widget implementations.
pub mod widgets;

pub use style::{FocusRing, TextStyle};
