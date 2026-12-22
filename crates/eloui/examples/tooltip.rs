//! Themed tooltip demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example tooltip
//! ```

use std::time::Duration;

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{OverlayPlacement, TooltipTheme, button, scroll_area, text, tooltip};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::masonry::properties::Padding;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const LONG_TOOLTIP: &str = "Tooltips wrap long text inside the theme's maximum width. \
    Move the pointer away to hide the bubble, or press the anchor to dismiss it until \
    the pointer leaves and enters again.";

struct AppState {
    theme: ThemeStore,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn app_logic(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme.current();
    let spacing = *theme.spacing();
    let radius = *theme.radius();
    let is_dark = theme.is_dark();
    let toggle_label = if is_dark {
        "Switch to light theme"
    } else {
        "Switch to dark theme"
    };

    let custom_theme = TooltipTheme {
        background: theme.color(ColorRole::TertiaryContainer),
        foreground: theme.color(ColorRole::OnTertiaryContainer),
        border_color: theme.color(ColorRole::Tertiary),
        label_style: theme.text_style(TextVariant::LabelMedium),
        padding: Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md)),
        corner_radius: Length::px(radius.lg),
        border_width: Length::px(1.0),
        gap: Length::px(spacing.sm),
        max_width: Some(Length::px(spacing.xxxl * 7.0)),
        delay: Duration::from_millis(120),
    };

    let placement_row = flex_row((
        tooltip(button("Top").secondary(), "Placed above the anchor.")
            .placement(OverlayPlacement::top()),
        tooltip(button("Bottom").secondary(), "Placed below the anchor.")
            .placement(OverlayPlacement::bottom()),
        tooltip(
            button("Left").secondary(),
            "Placed to the left of the anchor.",
        )
        .placement(OverlayPlacement::left()),
        tooltip(
            button("Right").secondary(),
            "Placed to the right of the anchor.",
        )
        .placement(OverlayPlacement::right()),
    ))
    .gap(Length::px(spacing.md));

    let content = flex_col((
        text("eloui Tooltip")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text(
            "Hover an anchor for a short delay to reveal a themed floating bubble. \
             Press the anchor to dismiss it until the pointer re-enters.",
        )
        .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Placement").variant(TextVariant::TitleMedium),
        placement_row,
        text("Any view").variant(TextVariant::TitleMedium),
        tooltip(
            text("Hover this text")
                .variant(TextVariant::BodyLarge)
                .color_role(ColorRole::Primary),
            "Tooltips wrap any view, including plain text.",
        )
        .placement(OverlayPlacement::bottom()),
        text("Long content").variant(TextVariant::TitleMedium),
        tooltip(button("Hover for details").secondary(), LONG_TOOLTIP)
            .placement(OverlayPlacement::bottom()),
        text("Custom theme").variant(TextVariant::TitleMedium),
        tooltip(
            button("Custom themed tooltip").primary(),
            "This instance overrides the ambient TooltipTheme with a shorter delay, \
             a tertiary container color and a visible border.",
        )
        .placement(OverlayPlacement::bottom())
        .theme(custom_theme),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(spacing.md))
    .padding(Length::px(spacing.xxxl))
    .background_color(theme.color(ColorRole::Surface));

    let page = scroll_area(content)
        .constrain_horizontal(true)
        .background_color(theme.color(ColorRole::Surface));

    xilem::core::provides(|state: &mut AppState| state.theme.clone(), page)
}

fn main() -> Result<(), EventLoopError> {
    let theme = ThemeStore::new(ThemeData::light());
    let base_color = theme.current().color(ColorRole::Surface);

    let app = Xilem::new_simple(
        AppState { theme },
        app_logic,
        WindowOptions::new("eloui tooltip example")
            .with_initial_inner_size(LogicalSize::new(760.0, 680.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
