//! Themed segmented one-time-code / PIN input demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example pin_input
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, pin_input, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    code: String,
    pin: String,
    status: String,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn verify(state: &mut AppState) {
    state.status = if state.code == "123456" {
        "Code verified".to_string()
    } else {
        "Enter 123456 to verify the code.".to_string()
    };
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
    let code = state.code.clone();
    let pin = state.pin.clone();
    let status = state.status.clone();

    let content = flex_col((
        text("eloui PinInput")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Segmented one-time-code input with keyboard navigation and paste support.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme),
        text("Verification code (6 digits)").variant(TextVariant::LabelMedium),
        pin_input(code, 6).on_change(|state: &mut AppState, value| {
            state.code = value;
        }),
        text("Type digits, paste a code, or use Backspace / Delete / arrow keys.")
            .variant(TextVariant::BodySmall)
            .color_role(ColorRole::OnSurfaceVariant),
        button("Verify code").on_press(verify).primary(),
        text(status).variant(TextVariant::BodyMedium),
        flex_col((
            text("Masked PIN (4 digits)").variant(TextVariant::LabelMedium),
            pin_input(pin, 4).masked(true).mask_char('*').on_change(
                |state: &mut AppState, value| {
                    state.pin = value;
                },
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
        flex_col((
            text("Disabled").variant(TextVariant::LabelMedium),
            pin_input("1234", 4).disabled(true),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(spacing.sm)),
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
            code: String::new(),
            pin: String::new(),
            status: "Enter 123456 to verify the code.".to_string(),
        },
        app_logic,
        WindowOptions::new("eloui pin input example")
            .with_initial_inner_size(LogicalSize::new(640.0, 640.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
