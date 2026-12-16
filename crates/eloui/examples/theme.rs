//! Theme and `TextView` demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example theme
//! ```

use eloui::theme::{FontWeight, TextVariant, ThemeData, ThemeStore, palette};
use eloui::view::text;
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, button, flex_col, portal};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const LONG_TEXT: &str = "This is a long piece of text that keeps going and going \
    so it has to wrap onto multiple lines inside the available width.";

struct AppState {
    theme: ThemeStore,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn type_scale(gap: Length) -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Display large").variant(TextVariant::DisplayLarge),
        text("Display medium").variant(TextVariant::DisplayMedium),
        text("Display small").variant(TextVariant::DisplaySmall),
        text("Headline large").variant(TextVariant::HeadlineLarge),
        text("Headline medium").variant(TextVariant::HeadlineMedium),
        text("Headline small").variant(TextVariant::HeadlineSmall),
        text("Title large").variant(TextVariant::TitleLarge),
        text("Title medium").variant(TextVariant::TitleMedium),
        text("Title small").variant(TextVariant::TitleSmall),
        text("Body large").variant(TextVariant::BodyLarge),
        text("Body medium (default)").variant(TextVariant::BodyMedium),
        text("Body small").variant(TextVariant::BodySmall),
        text("Label large").variant(TextVariant::LabelLarge),
        text("Label medium").variant(TextVariant::LabelMedium),
        text("Label small").variant(TextVariant::LabelSmall),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(gap)
}

fn app_logic(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme.current();
    let scheme = theme.color_scheme();
    let spacing = *theme.spacing();
    let is_dark = theme.is_dark();
    let theme_name = if is_dark { "dark" } else { "light" };
    let toggle_label = if is_dark {
        "Switch to light theme"
    } else {
        "Switch to dark theme"
    };

    let custom_text_theme = theme.text_theme().clone().with_style(
        TextVariant::BodyMedium,
        theme
            .text_style(TextVariant::BodyMedium)
            .with_font_size(20.0)
            .with_font_weight(FontWeight::BOLD)
            .with_line_height(28.0)
            .with_letter_spacing(0.5)
            .with_color(palette::PURPLE_600),
    );
    let custom_text_style = theme
        .text_style(TextVariant::BodyMedium)
        .with_font_size(18.0)
        .with_font_weight(FontWeight::NORMAL)
        .with_line_height(26.0)
        .with_letter_spacing(0.25)
        .with_color(palette::BLUE_600);
    let default_letter_spacing = theme.text_style(TextVariant::BodyLarge);
    let wide_letter_spacing = default_letter_spacing.with_letter_spacing(6.0);

    let content = flex_col((
        text("eloui_theme")
            .variant(TextVariant::DisplaySmall)
            .color(scheme.primary),
        text("TextView resolves its style from the ThemeData provided by ThemeStore.")
            .variant(TextVariant::BodyLarge),
        text(format!("Active theme: {theme_name}")).variant(TextVariant::LabelMedium),
        button(
            text(toggle_label)
                .variant(TextVariant::LabelLarge)
                .color(scheme.on_primary),
            toggle_theme,
        )
        .background_color(scheme.primary),
        text("Type scale")
            .variant(TextVariant::TitleMedium)
            .color(scheme.primary),
        type_scale(Length::px(spacing.xs)),
        text("Color override")
            .variant(TextVariant::TitleMedium)
            .color(scheme.primary),
        text("This text overrides the theme color with the error role.")
            .variant(TextVariant::BodyMedium)
            .color(scheme.error),
        text("Wrapping")
            .variant(TextVariant::TitleMedium)
            .color(scheme.primary),
        text(LONG_TEXT).variant(TextVariant::BodyMedium),
        text("Per-instance theme override")
            .variant(TextVariant::TitleMedium)
            .color(scheme.primary),
        text("A TextTheme passed to .theme(...) replaces the type scale for this text.")
            .theme(custom_text_theme),
        text("A TextStyle passed to .theme(...) bypasses the type-scale variant completely.")
            .theme(custom_text_style),
        text("Letter spacing only")
            .variant(TextVariant::TitleMedium)
            .color(scheme.primary),
        text("ABCDEFGHIJKLMNOPQRSTUVWXYZ").theme(default_letter_spacing),
        text("ABCDEFGHIJKLMNOPQRSTUVWXYZ").theme(wide_letter_spacing),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(spacing.md))
    .padding(Length::px(spacing.xl))
    .background_color(scheme.surface);

    xilem::core::provides(
        |state: &mut AppState| state.theme.clone(),
        portal(content).constrain_horizontal(true).must_fill(true),
    )
}

fn main() -> Result<(), EventLoopError> {
    let theme = ThemeStore::new(ThemeData::light());
    let base_color = theme.current().color_scheme().surface;

    let app = Xilem::new_simple(
        AppState { theme },
        app_logic,
        WindowOptions::new("eloui theme example")
            .with_initial_inner_size(LogicalSize::new(720.0, 900.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
