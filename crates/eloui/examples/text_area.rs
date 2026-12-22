//! Themed multiline text area demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example text_area
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, scroll_area, text, text_area};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    bio: String,
    message: String,
    submitted: Option<String>,
    cancelled: Option<String>,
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
    let bio_error = state.bio.chars().count() > 0 && state.bio.chars().count() < 10;
    let submitted = state.submitted.clone();
    let cancelled = state.cancelled.clone();

    let content = flex_col((
        text("eloui TextArea")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed multiline text area with wrapping, helper text and callbacks.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        flex_col((
            text("Bio").variant(TextVariant::LabelMedium),
            text_area(state.bio.clone())
                .placeholder("Tell us about yourself...")
                .rows(4)
                .max_length(160)
                .error(bio_error)
                .helper_text("Up to 160 characters. Enter inserts a newline.")
                .error_text("Use at least 10 characters.")
                .on_change(|state: &mut AppState, value| {
                    state.bio = value;
                }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
        // Nested so the outer tuple stays within the 16-element limit.
        flex_col((
            text("Composer (submit on Enter)").variant(TextVariant::LabelMedium),
            text_area(state.message.clone())
                .placeholder("Type a message; Shift+Enter adds a newline")
                .rows(3)
                .submit_on_enter(true)
                .helper_text("Press Enter to submit, Shift+Enter for a newline, Esc to cancel.")
                .on_change(|state: &mut AppState, value| {
                    state.message = value;
                })
                .on_submit(|state: &mut AppState, value| {
                    state.submitted = Some(value.clone());
                    state.message.clear();
                })
                .on_cancel(|state: &mut AppState, value| {
                    state.cancelled = Some(value);
                    state.message.clear();
                }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
        flex_col((
            text("Read only").variant(TextVariant::LabelMedium),
            text_area("This content can be selected and copied, but not edited.")
                .read_only(true)
                .rows(2),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
        flex_col((
            text("Disabled").variant(TextVariant::LabelMedium),
            text_area("Unavailable notes").disabled(true).rows(2),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
        text(format!("bio: {:?}", state.bio)).variant(TextVariant::BodyMedium),
        match submitted {
            Some(submitted) => {
                text(format!("Submitted: {submitted}")).variant(TextVariant::BodyMedium)
            }
            None => text("No message submitted yet.").variant(TextVariant::BodyMedium),
        },
        match cancelled {
            Some(cancelled) => {
                text(format!("Cancelled: {cancelled}")).variant(TextVariant::BodyMedium)
            }
            None => text("No message cancelled yet.").variant(TextVariant::BodyMedium),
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
            bio: String::new(),
            message: String::new(),
            submitted: None,
            cancelled: None,
        },
        app_logic,
        WindowOptions::new("eloui text area example")
            .with_initial_inner_size(LogicalSize::new(680.0, 860.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
