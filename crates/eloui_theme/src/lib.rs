//! Theme foundation for `eloui`.
//!
//! This crate contains the pieces that every `eloui` widget and every
//! third-party extension should share:
//!
//! - [`ColorScheme`]: semantic color roles, independent from any single
//!   design language. Individual roles can be read and replaced through
//!   [`ColorRole`].
//! - [`TextTheme`]: typography tokens with a role-based type scale.
//! - [`Spacing`] and [`Radius`]: global metric scales.
//! - [`FocusRing`]: the visual style of keyboard focus.
//! - [`ThemeData`]: an immutable, resolved theme snapshot.
//! - [`ThemeStore`]: the reactive [`Resource`](xilem::core::Resource) that
//!   makes the current theme available to the whole view tree.
//! - [`ComponentTheme`] and [`ThemeExtension`]: the extension points used by
//!   widgets and external crates to define their own themes.
//!
//! # Providing a theme
//!
//! The recommended setup is to keep a [`ThemeStore`] in the app state and
//! provide a clone of it to the view tree:
//!
//! ```ignore
//! use eloui_theme::{ThemeData, ThemeStore};
//! use xilem::core::provides;
//!
//! struct AppState {
//!     theme: ThemeStore,
//! }
//!
//! let state = AppState {
//!     theme: ThemeStore::new(ThemeData::dark()),
//! };
//!
//! provides(
//!     |state: &mut AppState| state.theme.clone(),
//!     app_logic,
//! );
//! ```
//!
//! Unlike providing a `ThemeData` value directly, the store is stable: its
//! contents can be replaced with [`ThemeStore::set`] and the next rebuild
//! will observe the new theme. This works around the fact that Xilem 0.5's
//! `provides` does not re-run its initializer on rebuild.
//!
//! # Reading a theme from a widget
//!
//! Widgets should resolve their component theme in `build` and `rebuild`
//! with [`resolve_component`], and store the resolved value in their
//! `ViewState` so it can be used from `message` (which does not receive a
//! `ViewCtx`):
//!
//! ```ignore
//! let theme = resolve_component(ctx, self.theme.as_deref());
//! ```
//!
//! The resolution order is:
//!
//! 1. an explicit per-instance theme;
//! 2. a component theme provided directly in the environment;
//! 3. an extension registered on the current [`ThemeData`];
//! 4. the component theme derived from [`ThemeData`];
//! 5. [`Default`].
//!
//! # Creating a component theme
//!
//! Component themes live next to their widgets (or in their own extension
//! crate), not in this crate. A component theme only needs to implement
//! [`ComponentTheme`] and, to support subtree overrides, the marker
//! [`Resource`](xilem::core::Resource):
//!
//! ```ignore
//! use eloui_theme::{ComponentTheme, ThemeData};
//! use xilem::core::Resource;
//!
//! #[derive(Clone, Debug, PartialEq)]
//! pub struct CardTheme {
//!     pub background: xilem::Color,
//! }
//!
//! impl Default for CardTheme {
//!     fn default() -> Self {
//!         Self {
//!             background: eloui_theme::ColorScheme::default().surface_container,
//!         }
//!     }
//! }
//!
//! impl ComponentTheme for CardTheme {
//!     fn from_theme_data(theme: &ThemeData) -> Self {
//!         Self {
//!             background: theme.color_scheme().surface_container,
//!         }
//!     }
//! }
//!
//! impl Resource for CardTheme {}
//! ```

pub mod color_scheme;
pub mod extension;
pub mod focus_ring;
pub mod metrics;
pub mod palette;
pub mod resolve;
pub mod store;
pub mod text_theme;
pub mod theme_data;

pub use color_scheme::{Brightness, ColorRole, ColorScheme};
pub use extension::{ComponentTheme, ThemeExtension};
pub use focus_ring::FocusRing;
pub use metrics::{Radius, Spacing};
pub use resolve::{current_theme, env_resource, focus_ring, resolve_component};
pub use store::ThemeStore;
pub use text_theme::{TextStyle, TextTheme, TextVariant};
pub use theme_data::ThemeData;

pub use xilem::{Color, FontWeight};
