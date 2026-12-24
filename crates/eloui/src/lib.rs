pub mod view;

/// Masonry widgets re-exported from `eloui_base`.
///
/// Widgets and applications can use `eloui::widgets::{Button, TextInput, ...}`
/// directly, or depend on `eloui_base` for the widget layer alone.
pub use eloui_base::widgets;

/// Theme system re-exported from `eloui_theme`.
///
/// Widgets and applications can use `eloui::theme::{ThemeData, ThemeStore}`.
pub use eloui_theme as theme;
