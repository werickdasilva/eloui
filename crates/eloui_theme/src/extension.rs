//! Extension points for component themes.

use std::any::Any;
use std::fmt::Debug;

use xilem::core::Resource;

use crate::ThemeData;

/// A value stored as an override inside a [`ThemeData`].
///
/// This is the equivalent of Flutter's `ThemeExtension<T>`: any type that is
/// `Clone + PartialEq + Debug + Send + Sync + 'static` automatically
/// implements it, so component themes only need to derive those traits.
///
/// Extensions are stored by type, so registering two values of the same type
/// replaces the previous one.
pub trait ThemeExtension: Any + Debug + Send + Sync {
    /// Returns this value as `&dyn Any`, for downcasting on lookup.
    fn as_any(&self) -> &dyn Any;

    /// Compares this extension with another extension.
    fn dyn_eq(&self, other: &dyn ThemeExtension) -> bool;

    /// Clones this extension into a new boxed trait object.
    fn clone_box(&self) -> Box<dyn ThemeExtension>;
}

impl<T> ThemeExtension for T
where
    T: Any + Debug + PartialEq + Clone + Send + Sync + 'static,
{
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn dyn_eq(&self, other: &dyn ThemeExtension) -> bool {
        other
            .as_any()
            .downcast_ref::<T>()
            .is_some_and(|other| self == other)
    }

    fn clone_box(&self) -> Box<dyn ThemeExtension> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn ThemeExtension> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// A theme owned by a single component or extension crate.
///
/// Implement this trait next to the widget (or in the crate that provides the
/// widget) to make it themable without adding anything to this crate.
///
/// # Subtree overrides
///
/// [`ComponentTheme`] requires [`Resource`] so the shared resolver can check
/// for a component theme provided directly in the environment:
///
/// ```
/// use eloui_theme::{ComponentTheme, ThemeData};
/// use xilem::core::Resource;
///
/// #[derive(Clone, Debug, PartialEq)]
/// struct CardTheme {
///     background: xilem::Color,
/// }
///
/// impl Default for CardTheme {
///     fn default() -> Self {
///         Self {
///             background: eloui_theme::ColorScheme::default().surface_container,
///         }
///     }
/// }
///
/// impl ComponentTheme for CardTheme {
///     fn from_theme_data(theme: &ThemeData) -> Self {
///         Self {
///             background: theme.color_scheme().surface_container,
///         }
///     }
/// }
///
/// impl Resource for CardTheme {}
/// ```
///
/// # Resolution
///
/// Use [`resolve_component`](crate::resolve_component) in `build` and
/// `rebuild`; it applies the documented precedence and falls back to
/// [`Default`].
pub trait ComponentTheme:
    Clone + PartialEq + Debug + Send + Sync + Resource + Default + 'static
{
    /// Derives this component theme from the resolved global theme.
    fn from_theme_data(theme: &ThemeData) -> Self;
}
