//! The resolved theme snapshot used by widgets.

use std::any::TypeId;
use std::collections::HashMap;
use std::fmt::Debug;

use crate::{
    Brightness, ColorRole, ColorScheme, ComponentTheme, FocusRing, Radius, Spacing, TextStyle,
    TextTheme, TextVariant, ThemeExtension,
    focus_ring::from_color_scheme as focus_ring_from_color_scheme,
};

/// The app-wide theme snapshot.
///
/// `ThemeData` is immutable. To change the theme at runtime, replace it
/// inside a [`ThemeStore`](crate::ThemeStore); widgets read the current
/// snapshot during `build`/`rebuild`.
///
/// Fields are private so derived values stay consistent. Use the `with_*`
/// builders instead of assigning a color scheme directly: changing the color
/// scheme also re-derives the text theme and the focus ring.
#[derive(Clone, Debug)]
pub struct ThemeData {
    color_scheme: ColorScheme,
    text_theme: TextTheme,
    spacing: Spacing,
    radius: Radius,
    focus_ring: FocusRing,
    extensions: HashMap<TypeId, Box<dyn ThemeExtension>>,
}

impl ThemeData {
    fn base(color_scheme: ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(&color_scheme);
        let focus_ring = focus_ring_from_color_scheme(&color_scheme);
        Self {
            color_scheme,
            text_theme,
            spacing: Spacing::default(),
            radius: Radius::default(),
            focus_ring,
            extensions: HashMap::new(),
        }
    }

    /// Creates a theme from a color scheme, deriving the text theme and
    /// focus ring from it.
    pub fn from_color_scheme(color_scheme: ColorScheme) -> Self {
        Self::base(color_scheme)
    }

    /// Creates the default light theme.
    pub fn light() -> Self {
        Self::from_color_scheme(ColorScheme::light())
    }

    /// Creates the default dark theme.
    pub fn dark() -> Self {
        Self::from_color_scheme(ColorScheme::dark())
    }

    /// Returns the color scheme.
    pub fn color_scheme(&self) -> &ColorScheme {
        &self.color_scheme
    }

    /// Returns the color assigned to a semantic role in the active scheme.
    pub fn color(&self, role: ColorRole) -> xilem::Color {
        self.color_scheme.color(role)
    }

    /// Returns the typography scale.
    pub fn text_theme(&self) -> &TextTheme {
        &self.text_theme
    }

    /// Returns a specific text style from the type scale.
    pub fn text_style(&self, variant: TextVariant) -> TextStyle {
        self.text_theme.style(variant)
    }

    /// Returns the spacing scale.
    pub fn spacing(&self) -> &Spacing {
        &self.spacing
    }

    /// Returns the radius scale.
    pub fn radius(&self) -> &Radius {
        &self.radius
    }

    /// Returns the focus ring token.
    pub fn focus_ring(&self) -> &FocusRing {
        &self.focus_ring
    }

    /// Returns the brightness of the color scheme.
    pub fn brightness(&self) -> Brightness {
        self.color_scheme.brightness
    }

    /// Returns `true` when the color scheme is dark.
    pub fn is_dark(&self) -> bool {
        self.color_scheme.is_dark()
    }

    /// Replaces the color scheme and re-derives dependent tokens.
    ///
    /// Explicit extensions are kept; components that derive their theme on
    /// resolution automatically observe the new scheme.
    pub fn with_color_scheme(mut self, color_scheme: ColorScheme) -> Self {
        self.text_theme = TextTheme::from_color_scheme(&color_scheme);
        self.focus_ring = focus_ring_from_color_scheme(&color_scheme);
        self.color_scheme = color_scheme;
        self
    }

    /// Replaces one semantic color role and re-derives dependent tokens.
    ///
    /// This is a convenience wrapper around
    /// [`ColorScheme::with_color`] and [`with_color_scheme`](Self::with_color_scheme).
    /// Paired roles such as `on_*` and `*_container` are not changed
    /// automatically; set them individually when needed.
    pub fn with_color(mut self, role: ColorRole, color: xilem::Color) -> Self {
        self.color_scheme = self.color_scheme.with_color(role, color);
        self.text_theme = TextTheme::from_color_scheme(&self.color_scheme);
        self.focus_ring = focus_ring_from_color_scheme(&self.color_scheme);
        self
    }

    /// Replaces the typography scale.
    pub fn with_text_theme(mut self, text_theme: TextTheme) -> Self {
        self.text_theme = text_theme;
        self
    }

    /// Returns a copy of this theme with one typography role replaced.
    ///
    /// All other tokens are kept unchanged:
    ///
    /// ```
    /// use eloui_theme::{TextVariant, ThemeData};
    ///
    /// let base = ThemeData::dark();
    /// let body = base.text_style(TextVariant::BodyMedium).with_font_size(18.0);
    /// let custom = base.clone().with_text_style(TextVariant::BodyMedium, body);
    /// assert_eq!(custom.text_style(TextVariant::BodyMedium), body);
    /// assert_eq!(
    ///     custom.text_style(TextVariant::HeadlineLarge),
    ///     base.text_style(TextVariant::HeadlineLarge),
    /// );
    /// ```
    pub fn with_text_style(mut self, variant: TextVariant, style: TextStyle) -> Self {
        self.text_theme = self.text_theme.with_style(variant, style);
        self
    }

    /// Replaces the spacing scale.
    pub fn with_spacing(mut self, spacing: Spacing) -> Self {
        self.spacing = spacing;
        self
    }

    /// Replaces the radius scale.
    pub fn with_radius(mut self, radius: Radius) -> Self {
        self.radius = radius;
        self
    }

    /// Replaces the focus ring token.
    pub fn with_focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Registers a component theme override.
    ///
    /// The extension replaces any extension of the same type.
    pub fn with_extension<T>(mut self, extension: T) -> Self
    where
        T: ThemeExtension,
    {
        self.extensions
            .insert(TypeId::of::<T>(), Box::new(extension));
        self
    }

    /// Returns the registered extension of type `T`, if any.
    pub fn extension<T: 'static>(&self) -> Option<&T> {
        self.extensions
            .get(&TypeId::of::<T>())
            .and_then(|extension| extension.as_any().downcast_ref::<T>())
    }

    /// Resolves a component theme from this snapshot.
    ///
    /// This applies the same precedence as
    /// [`resolve_component`](crate::resolve_component), except that there is
    /// no explicit per-instance or environment override:
    ///
    /// 1. the registered extension, if present;
    /// 2. [`ComponentTheme::from_theme_data`].
    pub fn component<T: ComponentTheme>(&self) -> T {
        self.extension::<T>()
            .cloned()
            .unwrap_or_else(|| T::from_theme_data(self))
    }
}

impl PartialEq for ThemeData {
    fn eq(&self, other: &Self) -> bool {
        self.color_scheme == other.color_scheme
            && self.text_theme == other.text_theme
            && self.spacing == other.spacing
            && self.radius == other.radius
            && self.focus_ring == other.focus_ring
            && self.extensions.len() == other.extensions.len()
            && self.extensions.iter().all(|(key, extension)| {
                other
                    .extensions
                    .get(key)
                    .is_some_and(|other| extension.dyn_eq(&**other))
            })
    }
}

impl Default for ThemeData {
    fn default() -> Self {
        Self::light()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xilem::core::Resource;

    #[derive(Clone, Debug, PartialEq)]
    struct TestTheme {
        accent: xilem::Color,
    }

    impl Default for TestTheme {
        fn default() -> Self {
            Self {
                accent: ColorScheme::default().primary,
            }
        }
    }

    impl ComponentTheme for TestTheme {
        fn from_theme_data(theme: &ThemeData) -> Self {
            Self {
                accent: theme.color_scheme().primary,
            }
        }
    }

    impl Resource for TestTheme {}

    #[test]
    fn default_theme_is_light() {
        let theme = ThemeData::default();
        assert_eq!(theme.brightness(), Brightness::Light);
        assert!(!theme.is_dark());
    }

    #[test]
    fn with_color_scheme_rederives_text_and_focus() {
        let dark = ColorScheme::dark();
        let theme = ThemeData::light().with_color_scheme(dark.clone());

        assert_eq!(theme.color_scheme(), &dark);
        assert_eq!(theme.text_theme(), &TextTheme::from_color_scheme(&dark));
        assert_eq!(theme.focus_ring(), &focus_ring_from_color_scheme(&dark));
    }

    #[test]
    fn with_color_replaces_only_one_role_and_rederives_dependents() {
        let base = ThemeData::light();
        let custom = base
            .clone()
            .with_color(ColorRole::Secondary, crate::palette::PURPLE_600);

        assert_eq!(
            custom.color(ColorRole::Secondary),
            crate::palette::PURPLE_600
        );
        assert_eq!(
            custom.color(ColorRole::Primary),
            base.color(ColorRole::Primary)
        );
        assert_eq!(
            custom.text_style(TextVariant::BodyMedium).color,
            custom.color(ColorRole::OnSurface)
        );
    }

    #[test]
    fn extensions_are_stored_and_compared() {
        let first = TestTheme {
            accent: xilem::Color::from_rgb8(1, 2, 3),
        };
        let second = TestTheme {
            accent: xilem::Color::from_rgb8(4, 5, 6),
        };

        let a = ThemeData::light().with_extension(first.clone());
        let b = ThemeData::light().with_extension(first.clone());
        let c = ThemeData::light().with_extension(second.clone());

        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.extension::<TestTheme>(), Some(&first));
        assert_eq!(a.component::<TestTheme>(), first);
    }

    #[test]
    fn with_text_style_replaces_only_one_role() {
        let base = ThemeData::dark();
        let body = base
            .text_style(TextVariant::BodyMedium)
            .with_font_size(20.0)
            .with_font_weight(xilem::FontWeight::BOLD);
        let custom = base.clone().with_text_style(TextVariant::BodyMedium, body);

        assert_eq!(custom.text_style(TextVariant::BodyMedium), body);
        assert_eq!(
            custom.text_style(TextVariant::HeadlineLarge),
            base.text_style(TextVariant::HeadlineLarge)
        );
        assert_eq!(custom.color_scheme(), base.color_scheme());
        assert_eq!(custom.spacing(), base.spacing());
    }

    #[test]
    fn component_falls_back_to_derived_theme() {
        let theme = ThemeData::dark();
        let component = theme.component::<TestTheme>();
        assert_eq!(component.accent, ColorScheme::dark().primary);
    }
}
