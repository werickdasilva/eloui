//! Masonry widgets for `eloui`.
//!
//! This crate contains the low-level [`Widget`](masonry::core::Widget)
//! implementations that power the `eloui` view layer. They can be used
//! directly in Xilem applications when the higher-level view API is not
//! needed.
//!
//! Theme types are re-exported as [`theme`] for convenience; they are defined
//! in the `eloui_theme` crate.

/// Themed widget implementations.
pub mod widgets;

/// Theme system re-exported from `eloui_theme`.
pub use eloui_theme as theme;
