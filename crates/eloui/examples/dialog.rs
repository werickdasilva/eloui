//! Themed modal dialog demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example dialog
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    ButtonSize, ButtonVariant, DialogTheme, button, dialog, dialog_with, scroll_area, text,
};
use xilem::dpi::LogicalSize;
use xilem::masonry::core::Widget;
use xilem::masonry::layout::Length;
use xilem::masonry::widgets::Flex;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    basic_open: bool,
    custom_open: bool,
    status: &'static str,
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
    let radius = *theme.radius();
    let is_dark = theme.is_dark();
    let toggle_label = if is_dark {
        "Switch to light theme"
    } else {
        "Switch to dark theme"
    };

    let custom_theme = DialogTheme {
        background: theme.color(ColorRole::TertiaryContainer),
        title_color: theme.color(ColorRole::OnTertiaryContainer),
        body_color: theme.color(ColorRole::OnTertiaryContainer),
        border_color: theme.color(ColorRole::Tertiary),
        title_style: theme.text_style(TextVariant::TitleMedium),
        body_style: theme.text_style(TextVariant::BodyMedium),
        padding: xilem::masonry::properties::Padding::all(Length::px(spacing.lg)),
        corner_radius: Length::px(radius.xl),
        border_width: Length::px(1.0),
        content_gap: Length::px(spacing.sm),
        max_width: Some(Length::px(spacing.xxxl * 9.0)),
        max_height: Some(Length::px(spacing.xxxl * 5.0)),
        scrim_color: theme.color(ColorRole::Scrim).with_alpha(0.5),
    };

    let page = flex_col((
        text("eloui Dialog")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text(
            "A modal dialog wraps the page it modals over. While open, the scrim dims \
             the content and blocks pointer interaction; Escape, a click on the scrim \
             outside the panel, or the Close button dismisses it.",
        )
        .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Simple dialog").variant(TextVariant::TitleMedium),
        button("Open dialog")
            .primary()
            .on_press(|state: &mut AppState| {
                state.basic_open = true;
            }),
        text("Custom panel").variant(TextVariant::TitleMedium),
        button("Open custom dialog")
            .secondary()
            .on_press(|state: &mut AppState| {
                state.custom_open = true;
            }),
        text(state.status).variant(TextVariant::BodyMedium),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(spacing.md))
    .padding(Length::px(spacing.xxxl))
    .background_color(theme.color(ColorRole::Surface));

    // Controlled simple dialog: the application owns `basic_open` and receives
    // every open-state change through `on_open_change`.
    let with_basic = dialog(
        page,
        "Modal dialog",
        "The first key event after opening moves focus into the panel. Press Escape or \
         click outside the panel to close it.",
    )
    .open(state.basic_open)
    .on_open_change(|state: &mut AppState, open: bool| {
        state.basic_open = open;
        state.status = if open {
            "Simple dialog: opened"
        } else {
            "Simple dialog: closed"
        };
    });

    // Custom panel built from arbitrary themed widgets with routed callbacks.
    let with_custom = dialog_with(with_basic, move |panel| {
        let cancel = panel.dismiss_button_with(
            "Cancel",
            ButtonVariant::Ghost,
            ButtonSize::Small,
            |state: &mut AppState| {
                state.status = "Custom dialog: cancelled";
            },
        );
        let confirm = panel.dismiss_button_with(
            "Confirm",
            ButtonVariant::Primary,
            ButtonSize::Small,
            |state: &mut AppState| {
                state.status = "Custom dialog: confirmed";
            },
        );
        let actions = Flex::row()
            .with_fixed(cancel)
            .with_fixed_spacer(Length::px(spacing.xs))
            .with_fixed(confirm)
            .prepare();

        Flex::column()
            .with_fixed(panel.title("Custom dialog"))
            .with_fixed_spacer(Length::px(spacing.xs))
            .with_fixed(panel.body(
                "This panel is composed from low-level widgets. Its buttons route \
                 callbacks to the application state and dismiss the dialog on press.",
            ))
            .with_fixed_spacer(Length::px(spacing.sm))
            .with_fixed(actions)
            .prepare()
            .erased()
    })
    .open(state.custom_open)
    .theme(custom_theme)
    .on_open_change(|state: &mut AppState, open: bool| {
        state.custom_open = open;
    });

    let page = scroll_area(with_custom)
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
            basic_open: false,
            custom_open: false,
            status: "No dialog opened yet",
        },
        app_logic,
        WindowOptions::new("eloui dialog example")
            .with_initial_inner_size(LogicalSize::new(760.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
