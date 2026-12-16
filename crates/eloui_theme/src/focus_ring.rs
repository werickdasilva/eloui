//! Keyboard focus ring token.

use xilem::Color;

use crate::ColorScheme;

/// The visual style of the keyboard focus ring.
///
/// Interactive widgets draw this ring around themselves when they are the
/// focus target and the window is focused. It is a global token on
/// [`ThemeData`](crate::ThemeData).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusRing {
    /// The ring color.
    pub color: Color,
    /// The stroke width, in logical pixels.
    pub width: f64,
    /// The gap between the widget edge and the ring, in logical pixels.
    pub offset: f64,
}

impl FocusRing {
    /// Derives a focus ring from a color scheme.
    ///
    /// Uses the scheme's `primary` color so focus indicators follow the
    /// accent color of the active theme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        Self {
            color: scheme.primary,
            width: 2.0,
            offset: 2.0,
        }
    }
}

impl Default for FocusRing {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}
