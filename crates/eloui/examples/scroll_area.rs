//! Themed scroll area demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example scroll_area
//! ```

use std::time::Duration;

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{ScrollTheme, button, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row, sized_box};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const LONG_TEXT: &str = "A single-child scrolling viewport can clip content, \
    handle wheel and keyboard scrolling, and show themed draggable scrollbars.";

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

    let vertical_rows: Vec<_> = (1..=24)
        .map(|row| {
            text(format!(
                "Row {row:02} — scroll vertically with the wheel, keyboard, or thumb"
            ))
            .variant(TextVariant::BodyMedium)
            .padding(Length::px(spacing.xs))
        })
        .collect();
    let vertical_content = flex_col(vertical_rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Length::px(spacing.sm))
        .gap(Length::px(spacing.xs))
        .background_color(theme.color(ColorRole::SurfaceContainerLow));
    let vertical_area = sized_box(scroll_area(vertical_content).constrain_horizontal(true))
        .fixed_width(Length::px(spacing.xxxl * 11.0))
        .fixed_height(Length::px(spacing.xxxl * 3.5));

    let horizontal_cards: Vec<_> = (1..=12)
        .map(|card| {
            sized_box(
                flex_col((
                    text(format!("Card {card:02}"))
                        .variant(TextVariant::TitleSmall)
                        .color_role(ColorRole::Primary),
                    text("Drag the horizontal scrollbar or use Shift+wheel.")
                        .variant(TextVariant::BodySmall),
                ))
                .gap(Length::px(spacing.xs))
                .padding(Length::px(spacing.md))
                .background_color(theme.color(ColorRole::SurfaceContainerHigh)),
            )
            .fixed_width(Length::px(spacing.xxxl * 4.0))
        })
        .collect();
    let horizontal_content = flex_row(horizontal_cards)
        .gap(Length::px(spacing.sm))
        .padding(Length::px(spacing.sm))
        .background_color(theme.color(ColorRole::SurfaceContainerLow));
    let horizontal_area = sized_box(scroll_area(horizontal_content).constrain_vertical(true))
        .fixed_width(Length::px(spacing.xxxl * 11.0))
        .fixed_height(Length::px(spacing.xxxl * 2.5));

    let auto_hide_theme = ScrollTheme {
        thumb_color: theme.color(ColorRole::Primary),
        track_color: Some(theme.color(ColorRole::SurfaceContainerHighest)),
        width: Length::px(spacing.sm),
        corner_radius: Length::px(radius.sm),
        min_thumb_size: Length::px(spacing.xxl),
        edge_padding: Length::px(spacing.xs),
        auto_hide: true,
        auto_hide_delay: Duration::from_millis(1000),
    };
    let auto_hide_rows: Vec<_> = (1..=16)
        .map(|row| {
            text(format!("Auto-hide row {row:02}: {LONG_TEXT}")).variant(TextVariant::BodySmall)
        })
        .collect();
    let auto_hide_content = flex_col(auto_hide_rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.xs))
        .padding(Length::px(spacing.md))
        .background_color(theme.color(ColorRole::SurfaceContainerLow));
    let auto_hide_area = scroll_area(auto_hide_content)
        .constrain_horizontal(true)
        .max_width(Length::px(spacing.xxxl * 11.0))
        .max_height(Length::px(spacing.xxxl * 3.0))
        .theme(auto_hide_theme);

    let content = flex_col((
        text("eloui ScrollArea")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("A clipped, single-child viewport with themed draggable scrollbars.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Vertical scrolling").variant(TextVariant::TitleMedium),
        vertical_area,
        text("Horizontal scrolling").variant(TextVariant::TitleMedium),
        text("Constraining the vertical axis leaves only the horizontal scrollbar.")
            .variant(TextVariant::BodyMedium),
        horizontal_area,
        text("Max bounds and auto-hide").variant(TextVariant::TitleMedium),
        text("This area shrink-wraps content up to max_width/max_height. Its custom theme shows a primary thumb and track, then fades after one second without activity.")
            .variant(TextVariant::BodyMedium),
        auto_hide_area,
        text("Nested scrollables should mark handled wheel events to avoid scrolling their parents.")
            .variant(TextVariant::BodySmall),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(spacing.sm))
    .padding(Length::px(spacing.xl))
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
        WindowOptions::new("eloui scroll area example")
            .with_initial_inner_size(LogicalSize::new(760.0, 860.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
