//! Themed spinner demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example spinner
//! ```

use std::time::Duration;

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{SpinnerColors, SpinnerTheme, button, scroll_area, spinner, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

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
    let is_dark = theme.is_dark();
    let toggle_label = if is_dark {
        "Switch to light theme"
    } else {
        "Switch to dark theme"
    };

    let custom_theme = SpinnerTheme {
        colors: SpinnerColors::new(
            theme.color(ColorRole::TertiaryContainer),
            theme.color(ColorRole::Tertiary),
        ),
        ..SpinnerTheme::from_theme_data(&theme)
    };

    let content = flex_col((
        text("eloui Spinner")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Animated indeterminate spinners with theme-aware colors and metrics.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Sizes").variant(TextVariant::TitleMedium),
        flex_row((
            spinner()
                .diameter(Length::px(spacing.xl))
                .stroke_width(Length::px(spacing.xs * 0.75)),
            spinner(),
            spinner()
                .diameter(Length::px(spacing.xxxl))
                .stroke_width(Length::px(spacing.xs * 1.5)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.xl)),
        text("Small, medium and large.").variant(TextVariant::BodySmall),
        text("Custom duration").variant(TextVariant::TitleMedium),
        flex_row((
            spinner().duration(Duration::from_millis(1600)),
            spinner()
                .duration(Duration::from_millis(800))
                .diameter(Length::px(spacing.xxxl))
                .stroke_width(Length::px(spacing.xs * 1.5)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.xl)),
        text("Disabled colors").variant(TextVariant::TitleMedium),
        flex_row((
            spinner().disabled(true),
            spinner()
                .disabled(true)
                .diameter(Length::px(spacing.xxxl))
                .stroke_width(Length::px(spacing.xs * 1.5)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.xl)),
        text("Custom theme").variant(TextVariant::TitleMedium),
        flex_row((
            spinner().theme(custom_theme.clone()),
            spinner()
                .theme(custom_theme)
                .diameter(Length::px(spacing.xxxl))
                .stroke_width(Length::px(spacing.xs * 1.5)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.xl)),
        text("Spinners are display-only and animate continuously while mounted.")
            .variant(TextVariant::BodyMedium),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(spacing.md))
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
        WindowOptions::new("eloui spinner example")
            .with_initial_inner_size(LogicalSize::new(760.0, 620.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
