//! Themed form field demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example form_field
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    FormFieldTheme, button, form_field, scroll_area, selector, text, text_area, text_input,
};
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
    bio: String,
    role: &'static str,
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
    let name_error = state.name.is_empty();
    let custom_fields = FormFieldTheme {
        label_gap: Length::px(spacing.sm),
        message_gap: Length::px(spacing.sm),
        ..FormFieldTheme::from_theme_data(&theme)
    };

    let content = flex_col((
        text("eloui FormField")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Generic label, control, helper and error composition around any view.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        form_field(
            "Full name",
            text_input(state.name.clone())
                .placeholder("Ada Lovelace")
                .on_change(|state: &mut AppState, value| {
                    state.name = value;
                }),
        )
        .required(true)
        .helper_text("As it should appear on your profile.")
        .error_text("Full name is required.")
        .error(name_error),
        form_field(
            "Email",
            text_input(state.email.clone())
                .placeholder("you@example.com")
                .error(email_error)
                .on_change(|state: &mut AppState, value| {
                    state.email = value;
                }),
        )
        .required(true)
        .helper_text("We never share your email address.")
        .error_text("Enter a valid email address.")
        .error(email_error),
        form_field(
            "Role",
            selector(
                state.role,
                [
                    ("", "Select a role"),
                    ("designer", "Designer"),
                    ("engineer", "Engineer"),
                    ("manager", "Manager"),
                ],
            )
            .on_change(|state: &mut AppState, role| {
                state.role = role;
            }),
        )
        .helper_text("Determines your default workspace permissions.")
        .theme(custom_fields),
        form_field(
            "Bio",
            text_area(state.bio.clone())
                .placeholder("Tell us a little about yourself...")
                .on_change(|state: &mut AppState, value| {
                    state.bio = value;
                }),
        )
        .helper_text("Markdown is supported."),
        form_field("", text_input("read-only@eloui.dev").read_only(true))
            .helper_text("An empty label omits the label row."),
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
            name: String::new(),
            email: String::new(),
            bio: String::new(),
            role: "",
        },
        app_logic,
        WindowOptions::new("eloui form field example")
            .with_initial_inner_size(LogicalSize::new(640.0, 820.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
