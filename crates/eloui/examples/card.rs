//! Themed card demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example card
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{CardVariant, button, card, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    clicks: u32,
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

    let elevated = card(
        flex_col((
            text("Elevated").variant(TextVariant::TitleMedium),
            text("The default card uses the surface container role and a soft drop shadow.")
                .variant(TextVariant::BodyMedium),
            button("Increment counter")
                .on_press(|state: &mut AppState| {
                    state.clicks += 1;
                })
                .primary(),
            text(format!("Clicks: {}", state.clicks)).variant(TextVariant::BodyMedium),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(spacing.sm)),
    );

    let filled = card(
        flex_col((
            text("Filled").variant(TextVariant::TitleMedium),
            text("A tonal card without elevation or border.").variant(TextVariant::BodyMedium),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(spacing.sm)),
    )
    .variant(CardVariant::Filled);

    let outlined = card(
        flex_col((
            text("Outlined").variant(TextVariant::TitleMedium),
            text("A flat card defined by its outline border.").variant(TextVariant::BodyMedium),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(spacing.sm)),
    )
    .variant(CardVariant::Outlined)
    .padding(Length::px(spacing.xl));

    let cards = flex_row((elevated, filled, outlined))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(spacing.lg));

    let content = flex_col((
        text("eloui Card")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("A reusable surface primitive with background, border, corner radius and elevation.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        cards,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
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
        AppState { theme, clicks: 0 },
        app_logic,
        WindowOptions::new("eloui card example")
            .with_initial_inner_size(LogicalSize::new(900.0, 620.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
