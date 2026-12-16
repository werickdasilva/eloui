//! Themed text input demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example text_input
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, text, text_input};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, portal};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    name: String,
    email: String,
    submitted: Option<String>,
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
    let email_error = !state.email.is_empty() && !state.email.contains('@');
    let submitted = state.submitted.clone();

    let content = flex_col((
        text("eloui TextInput")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed single-line text input with interaction states and callbacks.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Name").variant(TextVariant::LabelMedium),
        text_input(state.name.clone())
            .placeholder("Your name")
            .on_change(|state: &mut AppState, value| {
                state.name = value;
            })
            .on_enter(|state: &mut AppState, value| {
                state.submitted = Some(format!("name: {value}"));
            }),
        text("Email").variant(TextVariant::LabelMedium),
        text_input(state.email.clone())
            .placeholder("you@example.com")
            .error(email_error)
            .on_change(|state: &mut AppState, value| {
                state.email = value;
            }),
        if email_error {
            text("Enter a valid email address.")
                .variant(TextVariant::BodySmall)
                .color_role(ColorRole::Error)
        } else {
            text("").variant(TextVariant::BodySmall)
        },
        text("Disabled").variant(TextVariant::LabelMedium),
        text_input("Unavailable value").disabled(true),
        text(format!("name: {:?}", state.name)).variant(TextVariant::BodyMedium),
        match submitted {
            Some(submitted) => {
                text(format!("Submitted: {submitted}")).variant(TextVariant::BodyMedium)
            }
            None => {
                text("Press Enter in the name field to submit.").variant(TextVariant::BodyMedium)
            }
        },
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(spacing.sm))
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
        AppState {
            theme,
            name: String::new(),
            email: String::new(),
            submitted: None,
        },
        app_logic,
        WindowOptions::new("eloui text input example")
            .with_initial_inner_size(LogicalSize::new(640.0, 680.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
