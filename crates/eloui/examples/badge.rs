//! Themed badge demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example badge
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{BadgeVariant, badge, badge_dot, button, icon, scroll_area, text};
use eloui_icons::Icon;
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    notifications: u32,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn add_notification(state: &mut AppState) {
    state.notifications += 1;
}

fn clear_notifications(state: &mut AppState) {
    state.notifications = 0;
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
    let notification_label = if state.notifications == 1 {
        "1 notification".to_string()
    } else {
        format!("{} notifications", state.notifications)
    };

    let content = flex_col((
        text("eloui Badge")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed pill and dot badges with semantic variants, optional icons and theme-aware typography.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Variants").variant(TextVariant::TitleMedium),
        flex_row((
            badge("Primary"),
            badge("Secondary").variant(BadgeVariant::Secondary),
            badge("Success").variant(BadgeVariant::Success),
            badge("Warning").variant(BadgeVariant::Warning),
            badge("Danger").variant(BadgeVariant::Danger),
            badge("Outline").variant(BadgeVariant::Outline),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("With icons").variant(TextVariant::TitleMedium),
        flex_row((
            badge("Primary").icon(
                icon(Icon::Check)
                    .size(Length::px(12.0))
                    .color(theme.color(ColorRole::OnPrimary)),
            ),
            badge("Success")
                .variant(BadgeVariant::Success)
                .icon(
                    icon(Icon::Check)
                        .size(Length::px(12.0))
                        .color(theme.color(ColorRole::OnSuccess)),
                ),
            badge("Outline")
                .variant(BadgeVariant::Outline)
                .icon(
                    icon(Icon::Star)
                        .size(Length::px(12.0))
                        .color(theme.color(ColorRole::OnSurface)),
                ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("Dot mode").variant(TextVariant::TitleMedium),
        flex_row((
            badge_dot(),
            badge_dot().variant(BadgeVariant::Secondary),
            badge_dot().variant(BadgeVariant::Success),
            badge_dot().variant(BadgeVariant::Warning),
            badge_dot().variant(BadgeVariant::Danger),
            badge_dot().variant(BadgeVariant::Outline),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("Dynamic content").variant(TextVariant::TitleMedium),
        flex_row((
            badge(notification_label).variant(BadgeVariant::Danger),
            button("Add notification").on_press(add_notification),
            button("Clear").on_press(clear_notifications).outline(),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("Badges are non-interactive; use them for status, counts and short labels.")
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
            notifications: 3,
        },
        app_logic,
        WindowOptions::new("eloui badge example")
            .with_initial_inner_size(LogicalSize::new(760.0, 680.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
