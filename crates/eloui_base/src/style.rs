//! Style primitives shared by the low-level widgets.
//!
//! These types are intentionally independent from the higher-level theme
//! crate. A theme can build its semantic tokens on top of them and pass them
//! down to widgets unchanged.

use masonry::{parley::FontWeight, peniko::Color};

/// The visual style of the keyboard focus ring.
///
/// Interactive widgets draw this ring around themselves when they are the
/// focus target and the window is focused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusRing {
    /// The ring color.
    pub color: Color,
    /// The stroke width, in logical pixels.
    pub width: f64,
    /// The gap between the widget edge and the ring, in logical pixels.
    pub offset: f64,
}

impl Default for FocusRing {
    fn default() -> Self {
        Self {
            color: defaults::PRIMARY,
            width: 2.0,
            offset: 2.0,
        }
    }
}

/// A single text style token.
///
/// Widgets use these fields directly when rendering labels and text input
/// content. Themes typically derive named roles from this primitive.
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
    /// Creates a text style from its individual fields.
    pub const fn new(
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

/// Default light palette values and text styles used by widget defaults.
///
/// The theme crate exposes richer semantic tokens, but widgets must still work
/// standalone without a theme, so they carry a small neutral fallback palette
/// matching the default eloui theme.
pub(crate) mod defaults {
    use super::{Color, FontWeight, TextStyle};

    pub(crate) const PRIMARY: Color = Color::from_rgb8(37, 99, 235);
    pub(crate) const PRIMARY_CONTAINER: Color = Color::from_rgb8(219, 234, 254);
    pub(crate) const ON_PRIMARY_CONTAINER: Color = Color::from_rgb8(30, 58, 138);
    pub(crate) const SURFACE: Color = Color::from_rgb8(255, 255, 255);
    pub(crate) const ON_SURFACE: Color = Color::from_rgb8(23, 23, 23);
    pub(crate) const ON_SURFACE_VARIANT: Color = Color::from_rgb8(82, 82, 82);
    pub(crate) const SURFACE_CONTAINER: Color = Color::from_rgb8(245, 245, 245);
    pub(crate) const SURFACE_CONTAINER_HIGH: Color = Color::from_rgb8(229, 229, 229);
    pub(crate) const OUTLINE: Color = Color::from_rgb8(212, 212, 212);
    pub(crate) const OUTLINE_VARIANT: Color = Color::from_rgb8(229, 229, 229);

    pub(crate) const TITLE_SMALL: TextStyle =
        TextStyle::new(14.0, FontWeight::MEDIUM, 20.0, 0.1, ON_SURFACE);
    pub(crate) const BODY_MEDIUM: TextStyle =
        TextStyle::new(14.0, FontWeight::NORMAL, 20.0, 0.25, ON_SURFACE);

    #[cfg(test)]
    pub(crate) const TITLE_MEDIUM: TextStyle =
        TextStyle::new(16.0, FontWeight::MEDIUM, 24.0, 0.15, ON_SURFACE);
    #[cfg(test)]
    pub(crate) const LABEL_MEDIUM: TextStyle =
        TextStyle::new(12.0, FontWeight::MEDIUM, 16.0, 0.5, ON_SURFACE_VARIANT);
}
