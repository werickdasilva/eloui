//! Themed toggle button and single/multi selection button group demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example toggle_button
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, button_group, scroll_area, text, toggle_button, toggle_button_group};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Bold,
    Italic,
    Underline,
}

struct AppState {
    theme: ThemeStore,
    bold: bool,
    align: Align,
    formats: Vec<Format>,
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
        text("eloui ToggleButton / ButtonGroup")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Toggle buttons carry a controlled selected state; button groups compose them for single or multi selection.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Standalone toggle button").variant(TextVariant::TitleSmall),
        toggle_button("Bold", state.bold).on_change(|state: &mut AppState, selected| {
            state.bold = selected;
        }),
        toggle_button("Unavailable", false).disabled(true),
        text("Single selection (button_group)").variant(TextVariant::TitleSmall),
        button_group(
            state.align,
            [
                (Align::Left, "Left"),
                (Align::Center, "Center"),
                (Align::Right, "Right"),
            ],
        )
        .on_change(|state: &mut AppState, align| state.align = align),
        text("Multi selection (toggle_button_group)").variant(TextVariant::TitleSmall),
        toggle_button_group(
            state.formats.iter().copied(),
            [
                (Format::Bold, "Bold"),
                (Format::Italic, "Italic"),
                (Format::Underline, "Underline"),
            ],
        )
        .on_change(|state: &mut AppState, format, selected| {
            if selected && !state.formats.contains(&format) {
                state.formats.push(format);
            } else if !selected {
                state.formats.retain(|item| *item != format);
            }
        }),
        text(format!(
            "Bold: {} | Align: {:?} | Formats: {:?}",
            state.bold, state.align, state.formats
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
            bold: true,
            align: Align::Center,
            formats: vec![Format::Bold],
        },
        app_logic,
        WindowOptions::new("eloui toggle button example")
            .with_initial_inner_size(LogicalSize::new(640.0, 640.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
