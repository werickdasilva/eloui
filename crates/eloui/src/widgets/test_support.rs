//! Shared helpers for widget interaction tests.
//!
//! These tests drive widgets through [`TestHarness`], simulating pointer and
//! keyboard events the same way Masonry's own widget tests do.

use xilem::{
    Color,
    masonry::{
        core::{NewWidget, Widget},
        theme::default_property_set,
        testing::TestHarness,
        widgets::Label,
    },
};

use crate::widgets::{
    ButtonStateColors, StatefulButtonColors, SliderStateColors, StatefulSliderColors,
};

/// A neutral [`ButtonStateColors`] for tests that don't assert on appearance.
pub(crate) fn button_state_colors() -> ButtonStateColors {
    ButtonStateColors::new(Color::WHITE, Color::BLACK, Color::BLACK)
}

/// A [`StatefulButtonColors`] reusing the same colors for every state.
pub(crate) fn stateful_button_colors() -> StatefulButtonColors {
    let colors = button_state_colors();
    StatefulButtonColors::new(colors, colors, colors, colors)
}

/// A [`StatefulSliderColors`] reusing the same colors for every state.
pub(crate) fn slider_colors() -> StatefulSliderColors {
    let colors = SliderStateColors::new(Color::BLACK, Color::WHITE, Color::BLACK, Color::BLACK);
    StatefulSliderColors::new(colors, colors, colors, colors)
}

/// A plain text label child for widgets that require one.
pub(crate) fn label(text: &str) -> NewWidget<dyn Widget> {
    Label::new(text).prepare().erased()
}

/// Creates a [`TestHarness`] with `widget` as the root.
pub(crate) fn harness<W: Widget>(widget: W) -> TestHarness<W> {
    TestHarness::create(default_property_set(), NewWidget::new(widget))
}
