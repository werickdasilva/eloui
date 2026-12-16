//! Themed button demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example button
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{ButtonSize, button, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row, portal};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    count: u32,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn increment(state: &mut AppState) {
    state.count += 1;
}

fn variant_section() -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Variants")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        flex_row((
            button("Primary").on_press(increment).primary(),
            button("Secondary").on_press(increment).secondary(),
            button("Tertiary").on_press(increment).tertiary(),
        ))
        .gap(Length::px(8.0)),
        flex_row((
            button("Danger").on_press(increment).danger(),
            button("Outline").on_press(increment).outline(),
            button("Ghost").on_press(increment).ghost(),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
}

fn size_section() -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Sizes")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        flex_row((
            button("Small").on_press(increment).size(ButtonSize::Small),
            button("Medium")
                .on_press(increment)
                .size(ButtonSize::Medium),
            button("Large").on_press(increment).size(ButtonSize::Large),
            button("Disabled").on_press(increment).disabled(true),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
}

fn callback_section() -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Callbacks")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        flex_row((
            button("+1").on_press(increment),
            button("+10").on_press(|state: &mut AppState| {
                state.count += 10;
            }),
            button("Reset").on_press(|state: &mut AppState| {
                state.count = 0;
            }),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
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
    let count = state.count;

    let content = flex_col((
        text("eloui Button")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed buttons resolve colors, metrics and the focus ring from ThemeData.")
            .variant(TextVariant::BodyLarge),
        text(format!("Button presses: {count}")).variant(TextVariant::LabelLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        variant_section(),
        size_section(),
        callback_section(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(spacing.md))
    .padding(Length::px(spacing.xl))
    .background_color(theme.color(ColorRole::Surface));

    xilem::core::provides(
        |state: &mut AppState| state.theme.clone(),
        portal(content).constrain_horizontal(true).must_fill(true),
    )
}

fn main() -> Result<(), EventLoopError> {
    let theme = ThemeStore::new(ThemeData::light());
    let base_color = theme.current().color(ColorRole::Surface);

    let app = Xilem::new_simple(
        AppState { theme, count: 0 },
        app_logic,
        WindowOptions::new("eloui button example")
            .with_initial_inner_size(LogicalSize::new(720.0, 700.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
