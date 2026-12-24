//! Keyboard focus ring token.

use crate::ColorScheme;

pub use eloui_base::FocusRing;

/// Derives a focus ring from a color scheme.
///
/// Uses the scheme's `primary` color so focus indicators follow the accent
/// color of the active theme.
pub(crate) fn from_color_scheme(scheme: &ColorScheme) -> FocusRing {
    FocusRing {
        color: scheme.primary,
        width: 2.0,
        offset: 2.0,
    }
}
