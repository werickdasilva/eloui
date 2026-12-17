//! Shared color helpers for component themes.

use crate::theme::Color;

/// Darkens a color by mixing each RGB channel toward black.
pub(super) fn darken(color: Color, amount: f32) -> Color {
    let [r, g, b, a] = color.components;
    let channel = |value: f32| ((value * (1.0 - amount) * 255.0).round().clamp(0.0, 255.0)) as u8;
    Color::from_rgba8(
        channel(r),
        channel(g),
        channel(b),
        (a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Lightens a color by mixing each RGB channel toward white.
pub(super) fn lighten(color: Color, amount: f32) -> Color {
    let [r, g, b, a] = color.components;
    let channel = |value: f32| {
        ((value + (1.0 - value) * amount) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color::from_rgba8(
        channel(r),
        channel(g),
        channel(b),
        (a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}
