//! Themed disclosure (collapsible section) demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example disclosure
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, disclosure, scroll_area, text, text_input};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    show_advanced: bool,
    show_profile: bool,
    name: String,
    email: String,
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

    let content = flex_col((
        text("eloui Disclosure")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Collapsible sections for settings and FAQs. The parent controls the expanded state.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).secondary(),
        disclosure("Profile", state.show_profile, {
            flex_col((
                text("Basic information shown when expanded.").variant(TextVariant::BodyMedium),
                text_input(state.name.clone()).on_change(|state: &mut AppState, value| {
                    state.name = value;
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(spacing.sm))
        })
        .on_change(|state: &mut AppState, expanded| {
            state.show_profile = expanded;
        }),
        disclosure("Advanced settings", state.show_advanced, {
            flex_col((
                text("These controls are hidden when the section is collapsed.")
                    .variant(TextVariant::BodyMedium),
                text_input(state.email.clone()).on_change(|state: &mut AppState, value| {
                    state.email = value;
                }),
                text(format!("Email: {}", state.email)).variant(TextVariant::BodySmall),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(spacing.sm))
        })
        .on_change(|state: &mut AppState, expanded| {
            state.show_advanced = expanded;
        }),
        disclosure("Disabled section", false, text("You should not see this.")).disabled(true),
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
            show_advanced: false,
            show_profile: true,
            name: "Ada Lovelace".to_string(),
            email: "ada@example.com".to_string(),
        },
        app_logic,
        WindowOptions::new("eloui disclosure example")
            .with_initial_inner_size(LogicalSize::new(640.0, 640.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
