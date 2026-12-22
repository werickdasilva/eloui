//! Themed progress demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example progress
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    ProgressColors, ProgressTheme, button, progress, progress_circular, scroll_area, text,
};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    download: f64,
    upload: f64,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn add_progress(state: &mut AppState) {
    state.download = (state.download + 0.1).min(1.0);
    state.upload = (state.upload + 0.1).min(1.0);
}

fn reset_progress(state: &mut AppState) {
    state.download = 0.0;
    state.upload = 0.0;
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

    let custom_theme = ProgressTheme {
        colors: ProgressColors::new(
            theme.color(ColorRole::TertiaryContainer),
            theme.color(ColorRole::Tertiary),
        ),
        ..ProgressTheme::from_theme_data(&theme)
    };

    let content = flex_col((
        text("eloui Progress")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Determinate linear and circular indicators driven by state.")
            .variant(TextVariant::BodyLarge),
        flex_row((
            button(toggle_label).on_press(toggle_theme).primary(),
            button("+10%").on_press(add_progress).primary(),
            button("Reset").on_press(reset_progress).outline(),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text(format!("Download: {:.0}%", state.download * 100.0)).variant(TextVariant::TitleMedium),
        progress(state.download).show_percentage(true),
        text(format!("Upload: {:.0}%", state.upload * 100.0)).variant(TextVariant::TitleMedium),
        progress(state.upload)
            .track_height(Length::px(spacing.xs))
            .show_percentage(true),
        text("Circular rings").variant(TextVariant::TitleMedium),
        flex_row((
            progress_circular(state.download).show_percentage(true),
            progress_circular(state.upload)
                .diameter(Length::px(spacing.xxxl + spacing.sm))
                .stroke_width(Length::px(spacing.xs * 1.5))
                .show_percentage(true),
            progress_circular(0.25)
                .diameter(Length::px(spacing.xxl))
                .stroke_width(Length::px(spacing.xs)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.lg)),
        text("Disabled colors").variant(TextVariant::TitleMedium),
        progress(state.download).disabled(true),
        flex_row((
            progress_circular(state.upload)
                .disabled(true)
                .diameter(Length::px(spacing.xxl))
                .stroke_width(Length::px(spacing.xs)),
            progress_circular(0.75).disabled(true),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.md)),
        text("Custom theme").variant(TextVariant::TitleMedium),
        progress(state.download).theme(custom_theme.clone()),
        flex_row((
            progress_circular(state.download).theme(custom_theme.clone()),
            progress_circular(state.upload).theme(custom_theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.lg)),
        flex_col((
            text("Indeterminate").variant(TextVariant::TitleMedium),
            flex_row((
                progress(0.0).indeterminate(true),
                progress_circular(0.0).indeterminate(true),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(spacing.lg)),
            text("Progress indicators are display-only and report no actions.")
                .variant(TextVariant::BodyMedium),
        )),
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
            download: 0.65,
            upload: 0.3,
        },
        app_logic,
        WindowOptions::new("eloui progress example")
            .with_initial_inner_size(LogicalSize::new(760.0, 760.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
