//! Themed switch demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example switch
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, scroll_area, switch, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    notifications: bool,
    auto_update: bool,
    analytics: bool,
    compact: bool,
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
        text("eloui Switch")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed switch with checked/unchecked, hover, active, focus and disabled states.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        switch(state.notifications)
            .label("Enable notifications")
            .on_change(|state: &mut AppState, checked| {
                state.notifications = checked;
            }),
        switch(state.auto_update)
            .label("Automatic updates")
            .on_change(|state: &mut AppState, checked| {
                state.auto_update = checked;
            }),
        switch(state.analytics)
            .label("Share anonymous analytics")
            .disabled(true),
        switch(state.compact).on_change(|state: &mut AppState, checked| {
            state.compact = checked;
        }),
        text(format!(
            "notifications: {}, auto_update: {}, analytics: {}, compact: {}",
            state.notifications, state.auto_update, state.analytics, state.compact
        ))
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
            notifications: false,
            auto_update: true,
            analytics: false,
            compact: false,
        },
        app_logic,
        WindowOptions::new("eloui switch example")
            .with_initial_inner_size(LogicalSize::new(680.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
