//! Themed combobox and multi-select demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example combobox
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, combobox, multi_select, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, sized_box};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    country: &'static str,
    skills: Vec<&'static str>,
    roles: Vec<&'static str>,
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

    let countries = vec![
        ("ar", "Argentina"),
        ("br", "Brazil"),
        ("ca", "Canada"),
        ("de", "Germany"),
        ("fr", "France"),
        ("jp", "Japan"),
        ("mx", "Mexico"),
        ("pt", "Portugal"),
        ("es", "Spain"),
        ("us", "United States"),
    ];

    let skills = vec![
        ("rust", "Rust"),
        ("ts", "TypeScript"),
        ("py", "Python"),
        ("go", "Go"),
        ("sql", "SQL"),
        ("wgsl", "WGSL"),
        ("nix", "Nix"),
    ];

    let roles = vec![
        ("admin", "Admin"),
        ("editor", "Editor"),
        ("viewer", "Viewer"),
    ];

    let skills_summary = if state.skills.is_empty() {
        "none".to_string()
    } else {
        state.skills.join(", ")
    };

    let content = flex_col((
        text("eloui Combobox & Multi-select")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Extends Selector with live substring search and multiple choice.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Country (searchable single-select)").variant(TextVariant::LabelLarge),
        sized_box(
            combobox(state.country, countries)
                .placeholder("Select a country")
                .search_placeholder("Search countries...")
                .empty_text("No country found")
                .on_change(|state: &mut AppState, country| {
                    state.country = country;
                }),
        )
        .width(Length::px(300.0)),
        text("Skills (searchable multi-select, clearable)").variant(TextVariant::LabelLarge),
        sized_box(
            multi_select(state.skills.clone(), skills)
                .placeholder("Pick one or more skills")
                .search_placeholder("Filter skills...")
                .clearable(true)
                .on_change(|state: &mut AppState, selected| {
                    state.skills = selected;
                }),
        )
        .width(Length::px(300.0)),
        text("Roles (multi-select without search)").variant(TextVariant::LabelLarge),
        sized_box(
            multi_select(state.roles.clone(), roles.clone())
                .searchable(false)
                .placeholder("Assign roles")
                .on_change(|state: &mut AppState, selected| {
                    state.roles = selected;
                }),
        )
        .width(Length::px(300.0)),
        text("Disabled multi-select").variant(TextVariant::LabelLarge),
        sized_box(multi_select(vec!["viewer"], roles).disabled(true)).width(Length::px(300.0)),
        text(format!(
            "country: {} | skills: {} | roles: {}",
            state.country,
            skills_summary,
            if state.roles.is_empty() {
                "none".to_string()
            } else {
                state.roles.join(", ")
            }
        ))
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
        AppState {
            theme,
            country: "br",
            skills: vec!["rust", "wgsl"],
            roles: vec!["editor"],
        },
        app_logic,
        WindowOptions::new("eloui combobox example")
            .with_initial_inner_size(LogicalSize::new(720.0, 720.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
