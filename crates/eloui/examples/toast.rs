//! Themed transient toast demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example toast
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    ButtonSize, ToastTheme, ToastVariant, button, scroll_area, text, toast,
};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

#[derive(Clone, Copy)]
struct ToastSpec {
    variant: ToastVariant,
    title: &'static str,
    message: &'static str,
    action: bool,
    persistent: bool,
}

struct AppState {
    theme: ThemeStore,
    toast: Option<ToastSpec>,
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

    let show_toast = |variant: ToastVariant, title: &'static str, message: &'static str| {
        move |state: &mut AppState| {
            state.toast = Some(ToastSpec {
                variant,
                title,
                message,
                action: false,
                persistent: false,
            });
        }
    };

    let content = flex_col((
        text("eloui Toast")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Transient notifications that float over the page without blocking it.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(|state: &mut AppState| {
            let is_dark = state.theme.current().is_dark();
            state.theme.set(if is_dark {
                ThemeData::light()
            } else {
                ThemeData::dark()
            });
        }),
        text("Variants").variant(TextVariant::TitleMedium),
        flex_col((
            button("Default toast")
                .secondary()
                .on_press(show_toast(
                    ToastVariant::Default,
                    "File saved",
                    "Your changes were written to disk.",
                )),
            button("Info toast")
                .secondary()
                .on_press(show_toast(
                    ToastVariant::Info,
                    "New version available",
                    "Version 2.1 is ready to install.",
                )),
            button("Success toast")
                .secondary()
                .on_press(show_toast(
                    ToastVariant::Success,
                    "Upload complete",
                    "All 12 files were uploaded successfully.",
                )),
            button("Warning toast")
                .secondary()
                .on_press(show_toast(
                    ToastVariant::Warning,
                    "Storage almost full",
                    "You are using 92% of your available space.",
                )),
            button("Danger toast")
                .secondary()
                .on_press(show_toast(
                    ToastVariant::Danger,
                    "Sync failed",
                    "Could not reach the server. Check your connection.",
                )),
        ))
        .gap(Length::px(spacing.xs)),
        text("Behavior")
            .variant(TextVariant::TitleMedium),
        text(
            "Toasts auto-dismiss after a few seconds, show a dismiss button, \
             and can carry a trailing action. The page below stays interactive \
             while a toast is visible.",
        )
        .variant(TextVariant::BodyMedium),
        button("Toast with action")
            .primary()
            .size(ButtonSize::Medium)
            .on_press(|state: &mut AppState| {
                state.toast = Some(ToastSpec {
                    variant: ToastVariant::Info,
                    title: "3 new messages",
                    message: "Tap to open your inbox.",
                    action: true,
                    persistent: false,
                });
            }),
        text("Persistent toast")
            .variant(TextVariant::TitleMedium),
        text("A per-instance theme can disable auto-dismiss and move the panel.")
            .variant(TextVariant::BodyMedium),
        button("Persistent toast (top start)")
            .secondary()
            .on_press(|state: &mut AppState| {
                state.toast = Some(ToastSpec {
                    variant: ToastVariant::Success,
                    title: "Backup complete",
                    message: "This toast stays until you dismiss it.",
                    action: false,
                    persistent: true,
                });
            }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(spacing.md))
    .padding(Length::px(spacing.xl))
    .background_color(theme.color(ColorRole::Surface));

    let page = scroll_area(content)
        .constrain_horizontal(true)
        .background_color(theme.color(ColorRole::Surface));

    // The toast wraps the whole page: its layer is pointer-transparent outside
    // the panel, so the content stays usable while the notification shows.
    let (title, message, variant, custom_theme, with_action) = match state.toast {
        Some(spec) => {
            let custom_theme = if spec.persistent {
                let mut custom = ToastTheme::from_theme_data(&theme);
                custom.duration = None;
                custom.position = eloui::view::ToastPosition::TopStart;
                Some(custom)
            } else {
                None
            };
            (
                spec.title,
                spec.message,
                spec.variant,
                custom_theme,
                spec.action,
            )
        }
        None => ("", "", ToastVariant::Default, None, false),
    };

    let mut toast_view = toast(page, title)
        .message(message)
        .variant(variant)
        .open(state.toast.is_some())
        .on_dismiss(|state: &mut AppState| {
            state.toast = None;
        });
    if let Some(custom_theme) = custom_theme {
        toast_view = toast_view.theme(custom_theme);
    }
    if with_action {
        toast_view = toast_view.action("Open", |_state: &mut AppState| {});
    }

    xilem::core::provides(|state: &mut AppState| state.theme.clone(), toast_view)
}

fn main() -> Result<(), EventLoopError> {
    let theme = ThemeStore::new(ThemeData::light());
    let base_color = theme.current().color(ColorRole::Surface);

    let app = Xilem::new_simple(
        AppState {
            theme,
            toast: None,
        },
        app_logic,
        WindowOptions::new("eloui toast example")
            .with_initial_inner_size(LogicalSize::new(720.0, 860.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
