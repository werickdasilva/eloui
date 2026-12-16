//! Typography tokens.

use xilem::{Color, FontWeight};

use crate::ColorScheme;

/// A single text style token.
///
/// The color is part of the token so widgets can use a text style directly
/// without knowing which color role it came from. A theme change rebuilds the
/// [`TextTheme`] through [`TextTheme::from_color_scheme`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size, in logical pixels.
    pub font_size: f32,
    /// Font weight.
    pub font_weight: FontWeight,
    /// Line height, in logical pixels.
    pub line_height: f32,
    /// Extra spacing between letters, in logical pixels.
    pub letter_spacing: f32,
    /// Text color.
    pub color: Color,
}

impl TextStyle {
    const fn new(
        font_size: f32,
        font_weight: FontWeight,
        line_height: f32,
        letter_spacing: f32,
        color: Color,
    ) -> Self {
        Self {
            font_size,
            font_weight,
            line_height,
            letter_spacing,
            color,
        }
    }

    /// Returns a copy of this style with a different font size.
    pub fn with_font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    /// Returns a copy of this style with a different font weight.
    pub fn with_font_weight(mut self, font_weight: FontWeight) -> Self {
        self.font_weight = font_weight;
        self
    }

    /// Returns a copy of this style with a different line height.
    pub fn with_line_height(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }

    /// Returns a copy of this style with a different letter spacing.
    pub fn with_letter_spacing(mut self, letter_spacing: f32) -> Self {
        self.letter_spacing = letter_spacing;
        self
    }

    /// Returns a copy of this style with a different color.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// A role in the [`TextTheme`] type scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextVariant {
    /// Largest display style, for hero content.
    DisplayLarge,
    /// Medium display style.
    DisplayMedium,
    /// Smallest display style.
    DisplaySmall,
    /// Largest headline style, for page titles.
    HeadlineLarge,
    /// Medium headline style.
    HeadlineMedium,
    /// Smallest headline style.
    HeadlineSmall,
    /// Largest title style, for section titles.
    TitleLarge,
    /// Medium title style.
    TitleMedium,
    /// Smallest title style.
    TitleSmall,
    /// Largest body style, for main content.
    BodyLarge,
    /// Medium body style.
    #[default]
    BodyMedium,
    /// Smallest body style.
    BodySmall,
    /// Largest label style, for emphasized UI labels.
    LabelLarge,
    /// Medium label style, for UI labels.
    LabelMedium,
    /// Smallest label style, for captions.
    LabelSmall,
}

/// The typography scale of the app.
#[derive(Clone, Debug, PartialEq)]
pub struct TextTheme {
    /// Largest display style.
    pub display_large: TextStyle,
    /// Medium display style.
    pub display_medium: TextStyle,
    /// Smallest display style.
    pub display_small: TextStyle,
    /// Largest headline style.
    pub headline_large: TextStyle,
    /// Medium headline style.
    pub headline_medium: TextStyle,
    /// Smallest headline style.
    pub headline_small: TextStyle,
    /// Largest title style.
    pub title_large: TextStyle,
    /// Medium title style.
    pub title_medium: TextStyle,
    /// Smallest title style.
    pub title_small: TextStyle,
    /// Largest body style.
    pub body_large: TextStyle,
    /// Medium body style.
    pub body_medium: TextStyle,
    /// Smallest body style.
    pub body_small: TextStyle,
    /// Largest label style.
    pub label_large: TextStyle,
    /// Medium label style.
    pub label_medium: TextStyle,
    /// Smallest label style.
    pub label_small: TextStyle,
}

impl TextTheme {
    /// Returns the style of the given [`TextVariant`].
    pub fn style(&self, variant: TextVariant) -> TextStyle {
        match variant {
            TextVariant::DisplayLarge => self.display_large,
            TextVariant::DisplayMedium => self.display_medium,
            TextVariant::DisplaySmall => self.display_small,
            TextVariant::HeadlineLarge => self.headline_large,
            TextVariant::HeadlineMedium => self.headline_medium,
            TextVariant::HeadlineSmall => self.headline_small,
            TextVariant::TitleLarge => self.title_large,
            TextVariant::TitleMedium => self.title_medium,
            TextVariant::TitleSmall => self.title_small,
            TextVariant::BodyLarge => self.body_large,
            TextVariant::BodyMedium => self.body_medium,
            TextVariant::BodySmall => self.body_small,
            TextVariant::LabelLarge => self.label_large,
            TextVariant::LabelMedium => self.label_medium,
            TextVariant::LabelSmall => self.label_small,
        }
    }

    /// Returns a copy of this typography scale with one role replaced.
    ///
    /// All other styles are kept unchanged, making this the typography
    /// equivalent of a `copyWith` call:
    ///
    /// ```
    /// use eloui_theme::{TextTheme, TextVariant};
    ///
    /// let base = TextTheme::default();
    /// let custom = base.clone().with_style(
    ///     TextVariant::BodyMedium,
    ///     base.body_medium.with_font_size(18.0),
    /// );
    /// assert_eq!(custom.body_medium.font_size, 18.0);
    /// assert_eq!(custom.headline_large, base.headline_large);
    /// ```
    pub fn with_style(mut self, variant: TextVariant, style: TextStyle) -> Self {
        let slot = match variant {
            TextVariant::DisplayLarge => &mut self.display_large,
            TextVariant::DisplayMedium => &mut self.display_medium,
            TextVariant::DisplaySmall => &mut self.display_small,
            TextVariant::HeadlineLarge => &mut self.headline_large,
            TextVariant::HeadlineMedium => &mut self.headline_medium,
            TextVariant::HeadlineSmall => &mut self.headline_small,
            TextVariant::TitleLarge => &mut self.title_large,
            TextVariant::TitleMedium => &mut self.title_medium,
            TextVariant::TitleSmall => &mut self.title_small,
            TextVariant::BodyLarge => &mut self.body_large,
            TextVariant::BodyMedium => &mut self.body_medium,
            TextVariant::BodySmall => &mut self.body_small,
            TextVariant::LabelLarge => &mut self.label_large,
            TextVariant::LabelMedium => &mut self.label_medium,
            TextVariant::LabelSmall => &mut self.label_small,
        };
        *slot = style;
        self
    }

    /// Derives a text theme from a color scheme.
    ///
    /// Sizes and line heights follow a Material-3-inspired scale, but the
    /// colors come from the scheme's semantic roles. This is a starting
    /// point: a design system can replace any style individually.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let on_surface = scheme.on_surface;
        let on_surface_variant = scheme.on_surface_variant;
        let normal = FontWeight::NORMAL;
        let medium = FontWeight::MEDIUM;

        Self {
            display_large: TextStyle::new(57.0, normal, 64.0, -0.25, on_surface),
            display_medium: TextStyle::new(45.0, normal, 52.0, 0.0, on_surface),
            display_small: TextStyle::new(36.0, normal, 44.0, 0.0, on_surface),
            headline_large: TextStyle::new(32.0, normal, 40.0, 0.0, on_surface),
            headline_medium: TextStyle::new(28.0, normal, 36.0, 0.0, on_surface),
            headline_small: TextStyle::new(24.0, normal, 32.0, 0.0, on_surface),
            title_large: TextStyle::new(22.0, normal, 28.0, 0.0, on_surface),
            title_medium: TextStyle::new(16.0, medium, 24.0, 0.15, on_surface),
            title_small: TextStyle::new(14.0, medium, 20.0, 0.1, on_surface),
            body_large: TextStyle::new(16.0, normal, 24.0, 0.5, on_surface),
            body_medium: TextStyle::new(14.0, normal, 20.0, 0.25, on_surface),
            body_small: TextStyle::new(12.0, normal, 16.0, 0.4, on_surface_variant),
            label_large: TextStyle::new(14.0, medium, 20.0, 0.1, on_surface_variant),
            label_medium: TextStyle::new(12.0, medium, 16.0, 0.5, on_surface_variant),
            label_small: TextStyle::new(11.0, medium, 16.0, 0.5, on_surface_variant),
        }
    }
}

impl Default for TextTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_text_theme_uses_light_text() {
        let theme = TextTheme::from_color_scheme(&ColorScheme::dark());
        assert_eq!(theme.body_medium.color, ColorScheme::dark().on_surface);
        assert_eq!(
            theme.label_small.color,
            ColorScheme::dark().on_surface_variant
        );
    }

    #[test]
    fn variant_lookup_matches_fields() {
        let theme = TextTheme::default();
        assert_eq!(theme.style(TextVariant::BodyMedium), theme.body_medium);
        assert_eq!(theme.style(TextVariant::DisplayLarge), theme.display_large);
    }

    #[test]
    fn style_with_methods_replace_only_the_selected_field() {
        let base = TextStyle::new(14.0, FontWeight::NORMAL, 20.0, 0.25, Color::WHITE);
        let color = Color::from_rgb8(10, 20, 30);
        let updated = base
            .with_font_size(18.0)
            .with_font_weight(FontWeight::BOLD)
            .with_line_height(26.0)
            .with_letter_spacing(0.5)
            .with_color(color);

        assert_eq!(updated.font_size, 18.0);
        assert_eq!(updated.font_weight, FontWeight::BOLD);
        assert_eq!(updated.line_height, 26.0);
        assert_eq!(updated.letter_spacing, 0.5);
        assert_eq!(updated.color, color);
        assert_eq!(base.font_size, 14.0);
        assert_eq!(base.font_weight, FontWeight::NORMAL);
        assert_eq!(base.color, Color::WHITE);
    }

    #[test]
    fn with_style_replaces_only_one_variant() {
        let base = TextTheme::default();
        let replacement = base.style(TextVariant::TitleLarge).with_font_size(30.0);

        let updated = base
            .clone()
            .with_style(TextVariant::TitleLarge, replacement);

        assert_eq!(updated.title_large, replacement);
        assert_eq!(updated.body_medium, base.body_medium);
        assert_eq!(updated.label_small, base.label_small);
    }
}
