//! Themed tabs demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example tabs
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, scroll_area, tab, tabs, text, text_input};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    selected: usize,
    clicks: u32,
    name: String,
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

    let overview = flex_col((
        text("Overview").variant(TextVariant::TitleMedium),
        text(
            "Tabs keep related content in one place. Click a tab or use the Left/Right, Home and End keys while the tab strip is focused.",
        )
        .variant(TextVariant::BodyMedium),
        button("Increment counter")
            .on_press(|state: &mut AppState| {
                state.clicks += 1;
            })
            .primary(),
        text(format!("Clicks: {}", state.clicks)).variant(TextVariant::BodyMedium),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(spacing.sm));

    let settings = flex_col((
        text("Settings").variant(TextVariant::TitleMedium),
        text("Content inside the active panel keeps its own focus and input handling.")
            .variant(TextVariant::BodyMedium),
        text_input(state.name.clone())
            .placeholder("Your name")
            .on_change(|state: &mut AppState, value| {
                state.name = value;
            }),
        text(format!("Hello, {}!", state.name)).variant(TextVariant::BodyMedium),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(spacing.sm));

    let activity = flex_col((
        text("Activity").variant(TextVariant::TitleMedium),
        text("Switching tabs tears down the previous tab content and builds the newly selected tab's content.")
            .variant(TextVariant::BodyMedium),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(spacing.sm));

    let tab_view = tabs(
        state.selected,
        [
            tab("Overview", overview),
            tab("Settings", settings),
            tab("Activity", activity),
        ],
    )
    .on_change(|state: &mut AppState, index| {
        state.selected = index;
    });

    let content = flex_col((
        text("eloui Tabs")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed, controlled navigation tabs with keyboard and accessibility support.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        tab_view,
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
        AppState {
            theme,
            selected: 0,
            clicks: 0,
            name: String::from("Ada"),
        },
        app_logic,
        WindowOptions::new("eloui tabs example")
            .with_initial_inner_size(LogicalSize::new(760.0, 620.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
