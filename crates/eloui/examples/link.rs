//! Themed link demo: text navigation, rich content and breadcrumb composition.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example link
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{LinkTheme, button, link, link_with, scroll_area, text};
use eloui::view::{icon, text_input};
use eloui_icons::Icon;
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    last_clicked: Option<&'static str>,
    query: String,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn select(destination: &'static str) -> impl Fn(&mut AppState) + Send + Sync + 'static {
    move |state: &mut AppState| {
        state.last_clicked = Some(destination);
    }
}

fn app_logic(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme.current();
    let spacing = *theme.spacing();
    let is_dark = theme.is_dark();
    let primary = theme.color(ColorRole::Primary);
    let on_surface_variant = theme.color(ColorRole::OnSurfaceVariant);
    let toggle_label = if is_dark {
        "Switch to light theme"
    } else {
        "Switch to dark theme"
    };
    let muted_links = LinkTheme {
        colors: eloui::view::LinkColors::new(
            on_surface_variant,
            primary,
            primary,
            on_surface_variant.with_alpha(0.38),
        ),
        underline_width: Length::px(1.0),
    };
    let status = match state.last_clicked {
        Some(destination) => format!("Navigated to: {destination}"),
        None => "Click a link, or focus it and press Enter.".to_string(),
    };

    let content = flex_col((
        text("eloui Link")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Focusable text navigation with hover/focus underline and AccessKit Role::Link.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).secondary(),
        flex_row((
            link("Documentation").on_click(select("Documentation")),
            text(" / ").color(on_surface_variant),
            link("Guides").on_click(select("Guides")),
            text(" / ").color(on_surface_variant),
            link("API reference").on_click(select("API reference")),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center),
        link_with(flex_row((
            text("External reference"),
            icon(Icon::ExternalLink)
                .size(Length::px(16.0))
                .color(primary),
        )))
        .on_click(select("External reference"))
        .accessibility_label("Open external reference"),
        link("Disabled link")
            .disabled(true)
            .on_click(select("Disabled link")),
        link("No underline, custom theme")
            .theme(muted_links)
            .on_click(select("Custom theme")),
        flex_row((
            text("Quick search:"),
            text_input(state.query.clone()).on_change(|state: &mut AppState, value| {
                state.query = value;
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center),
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
            last_clicked: None,
            query: String::new(),
        },
        app_logic,
        WindowOptions::new("eloui link example")
            .with_initial_inner_size(LogicalSize::new(640.0, 640.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
