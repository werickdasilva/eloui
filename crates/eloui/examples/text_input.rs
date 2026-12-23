//! Themed text input demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example text_input
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, icon, scroll_area, text, text_input};
use eloui_icons::Icon;
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    name: String,
    email: String,
    search: String,
    handle: String,
    password: String,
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
    let password_error = !state.password.is_empty() && state.password.len() < 8;
    let icon_color = theme.color(ColorRole::OnSurfaceVariant);
    let submitted = state.submitted.clone();

    let content = flex_col((
        text("eloui TextInput")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed single-line text input with icons, clear affordance and callbacks.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Search").variant(TextVariant::LabelMedium),
        text_input(state.search.clone())
            .placeholder("Search components...")
            .prefix_icon(
                icon(Icon::Search)
                    .size(Length::px(18.0))
                    .color(icon_color),
            )
            .clearable()
            .on_change(|state: &mut AppState, value| {
                state.search = value;
            }),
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
            .clearable()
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
        text("Handle").variant(TextVariant::LabelMedium),
        text_input(state.handle.clone())
            .placeholder("your-handle")
            .suffix_icon(
                icon(Icon::Check)
                    .size(Length::px(18.0))
                    .color(icon_color),
            )
            .clearable()
            .on_change(|state: &mut AppState, value| {
                state.handle = value;
            }),
        // Nested so the outer tuple stays within the 16-element limit.
        flex_col((
            text("Password").variant(TextVariant::LabelMedium),
            text_input(state.password.clone())
                .placeholder("At least 8 characters")
                .password(true)
                .clearable()
                .error(password_error)
                .helper_text("The text is masked while typing.")
                .error_text("Password must be at least 8 characters.")
                .on_change(|state: &mut AppState, value| {
                    state.password = value;
                }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
        flex_col((
            text("Disabled").variant(TextVariant::LabelMedium),
            text_input("Unavailable value").disabled(true),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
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
            name: String::new(),
            email: String::new(),
            search: String::new(),
            handle: String::new(),
            password: String::new(),
            submitted: None,
        },
        app_logic,
        WindowOptions::new("eloui text input example")
            .with_initial_inner_size(LogicalSize::new(640.0, 820.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
