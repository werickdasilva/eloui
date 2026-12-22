//! Themed slider demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example slider
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, scroll_area, slider, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    volume: f64,
    brightness: f64,
    temperature: f64,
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
        text("eloui Slider")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed slider with continuous, stepped, labeled and disabled variants.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        slider(state.volume)
            .label("Volume")
            .on_change(|state: &mut AppState, value| {
                state.volume = value;
            }),
        slider(state.brightness)
            .label("Brightness")
            .range(0.0, 100.0)
            .step(5.0)
            .on_change(|state: &mut AppState, value| {
                state.brightness = value;
            }),
        slider(state.temperature)
            .label("Temperature")
            .range(16.0, 30.0)
            .step(0.5)
            .on_change(|state: &mut AppState, value| {
                state.temperature = value;
            }),
        slider(0.5).label("Disabled").disabled(true),
        text(format!(
            "volume: {:.0}%, brightness: {:.0}/100, temperature: {:.1}°C",
            state.volume * 100.0,
            state.brightness,
            state.temperature
        ))
        .variant(TextVariant::BodyMedium),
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
            volume: 0.6,
            brightness: 50.0,
            temperature: 21.0,
        },
        app_logic,
        WindowOptions::new("eloui slider example")
            .with_initial_inner_size(LogicalSize::new(720.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
