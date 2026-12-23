//! Themed action menu demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example menu
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, menu, menu_item, menu_separator, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    last_action: Option<&'static str>,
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

    let actions = menu(
        "Actions",
        [
            menu_item("New document"),
            menu_item("Open…"),
            menu_item("Save"),
            menu_separator(),
            menu_item("Delete").disabled(true),
            menu_separator(),
            menu_item("Close"),
        ],
    )
    .on_action(|state: &mut AppState, index| {
        state.last_action = Some(match index {
            0 => "New document",
            1 => "Open…",
            2 => "Save",
            3 => "Close",
            _ => "Unknown",
        });
    });

    let disabled_actions =
        menu("Disabled menu", [menu_item("This menu cannot be opened")]).disabled(true);

    let controls = flex_row((actions, disabled_actions))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm));

    let status = match state.last_action {
        Some(action) => format!("Last action: {action}"),
        None => String::from("No action selected yet. Open the menu and pick an entry."),
    };

    let content = flex_col((
        text("eloui Menu")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text(
            "A generic action menu with disabled entries, separators, keyboard navigation, typeahead and outside/Escape dismissal.",
        )
        .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        controls,
        text(status).variant(TextVariant::BodyMedium),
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
            last_action: None,
        },
        app_logic,
        WindowOptions::new("eloui menu example")
            .with_initial_inner_size(LogicalSize::new(820.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
