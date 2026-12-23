//! Themed empty-state demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example empty_state
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{ButtonSize, button, card, empty_state, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    query: String,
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

    let has_query = !state.query.is_empty();
    let description = if has_query {
        format!("No results for \"{}\".", state.query)
    } else {
        "Nothing here yet.".to_string()
    };

    let empty = empty_state("No items found")
        .description(description)
        .icon(
            text("◌")
                .variant(TextVariant::DisplayMedium)
                .color_role(ColorRole::OnSurfaceVariant),
        )
        .action(
            button("Clear search")
                .secondary()
                .size(ButtonSize::Small)
                .on_press(|state: &mut AppState| state.query.clear()),
        );

    let simple = empty_state("Your inbox is empty")
        .description("Messages you receive will show up here.");

    let contained = card(
        empty_state("No projects yet")
            .description("Create your first project to get started.")
            .action(
                button("New project")
                    .primary()
                    .size(ButtonSize::Small)
                    .on_press(|_state: &mut AppState| {}),
            ),
    );

    let content = flex_col((
        text("eloui EmptyState")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Centered placeholders for empty lists, searches and onboarding states.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(|state: &mut AppState| {
            let is_dark = state.theme.current().is_dark();
            state.theme.set(if is_dark {
                ThemeData::light()
            } else {
                ThemeData::dark()
            });
        }),
        text("Interactive").variant(TextVariant::TitleMedium),
        text("This instance reacts to state: type a query below, then clear it with the action.")
            .variant(TextVariant::BodyMedium),
        eloui::view::text_input(state.query.clone())
            .placeholder("Search items")
            .on_change(|state: &mut AppState, value: String| {
                state.query = value;
            }),
        empty,
        text("Simple").variant(TextVariant::TitleMedium),
        simple,
        text("Contained in a card").variant(TextVariant::TitleMedium),
        contained,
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
            query: String::new(),
        },
        app_logic,
        WindowOptions::new("eloui empty state example")
            .with_initial_inner_size(LogicalSize::new(720.0, 860.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
