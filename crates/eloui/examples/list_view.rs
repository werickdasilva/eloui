//! Themed list view demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example list_view
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, list_view, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, sized_box};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const ITEM_COUNT: usize = 36;

struct AppState {
    theme: ThemeStore,
    selected: Option<usize>,
    disabled_selected: Option<usize>,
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

    let items: Vec<String> = (1..=ITEM_COUNT)
        .map(|index| format!("List item {index:02}"))
        .collect();
    let selected_label = state
        .selected
        .map(|index| format!("List item {:02}", index + 1))
        .unwrap_or_else(|| "none".to_owned());
    let disabled_label = state
        .disabled_selected
        .map(|index| format!("Disabled row {}", index + 1))
        .unwrap_or_else(|| "none".to_owned());

    let list_area = scroll_area(list_view(state.selected, items).on_select(
        |state: &mut AppState, index| {
            state.selected = Some(index);
        },
    ))
    .constrain_horizontal(true)
    .content_must_fill(true)
    .reserve_scrollbar_gutter(true)
    .max_height(Length::px(spacing.xxxl * 4.0));
    let list_box = sized_box(list_area).fixed_width(Length::px(spacing.xxxl * 10.0));

    let disabled_list = list_view(
        state.disabled_selected,
        [
            "Disabled row 1",
            "Disabled row 2",
            "Disabled row 3",
            "Disabled row 4",
        ],
    )
    .on_select(|state: &mut AppState, index| {
        state.disabled_selected = Some(index);
    })
    .disabled(true);

    let content = flex_col((
        text("eloui ListView")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text(
            "Controlled single-select list with hover styling, keyboard navigation, accessibility and external scrolling. Rows are rendered eagerly; virtualization is not implemented yet.",
        )
        .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text(format!("Selected item: {selected_label}")).variant(TextVariant::BodyMedium),
        list_box,
        text("Disabled list").variant(TextVariant::TitleMedium),
        sized_box(disabled_list).fixed_width(Length::px(spacing.xxxl * 10.0)),
        text(format!("Disabled selection: {disabled_label}"))
            .variant(TextVariant::BodySmall),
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
        AppState {
            theme,
            selected: Some(2),
            disabled_selected: Some(1),
        },
        app_logic,
        WindowOptions::new("eloui list_view example")
            .with_initial_inner_size(LogicalSize::new(760.0, 640.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
