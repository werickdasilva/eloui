//! Theme and `TextView` demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example theme
//! ```

use eloui::theme::{
    ColorRole, ColorScheme, FontWeight, TextVariant, ThemeData, ThemeStore, palette,
};
use eloui::view::{ButtonSize, button, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row, sized_box};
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

fn noop(_state: &mut AppState) {}

fn button_section() -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Buttons")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        text("Themed buttons with variants, sizes, states and focus ring.")
            .variant(TextVariant::BodyMedium),
        flex_row((
            button("Primary").on_press(noop).primary(),
            button("Secondary").on_press(noop).secondary(),
            button("Tertiary").on_press(noop).tertiary(),
        ))
        .gap(Length::px(8.0)),
        flex_row((
            button("Danger").on_press(noop).danger(),
            button("Outline").on_press(noop).outline(),
            button("Ghost").on_press(noop).ghost(),
        ))
        .gap(Length::px(8.0)),
        flex_row((
            button("Small").on_press(noop).size(ButtonSize::Small),
            button("Medium").on_press(noop).size(ButtonSize::Medium),
            button("Large").on_press(noop).size(ButtonSize::Large),
            button("Disabled").on_press(noop).disabled(true),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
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

fn color_swatch(
    label: &'static str,
    scheme: &ColorScheme,
    background: ColorRole,
    foreground: ColorRole,
) -> impl WidgetView<AppState> + use<> {
    sized_box(
        text(label)
            .variant(TextVariant::LabelLarge)
            .color_role(foreground),
    )
    .background_color(scheme.color(background))
    .padding(Length::px(12.0))
}

fn color_system_section(scheme: &ColorScheme) -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Color system")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        text("Semantic roles from ColorScheme, like CSS or daisyUI theme colors.")
            .variant(TextVariant::BodyMedium),
        flex_col((
            flex_row((
                color_swatch("Primary", scheme, ColorRole::Primary, ColorRole::OnPrimary),
                color_swatch(
                    "Secondary",
                    scheme,
                    ColorRole::Secondary,
                    ColorRole::OnSecondary,
                ),
                color_swatch(
                    "Tertiary",
                    scheme,
                    ColorRole::Tertiary,
                    ColorRole::OnTertiary,
                ),
            ))
            .gap(Length::px(8.0)),
            flex_row((
                color_swatch("Success", scheme, ColorRole::Success, ColorRole::OnSuccess),
                color_swatch("Warning", scheme, ColorRole::Warning, ColorRole::OnWarning),
                color_swatch("Error", scheme, ColorRole::Error, ColorRole::OnError),
            ))
            .gap(Length::px(8.0)),
            flex_row((
                color_swatch(
                    "Primary container",
                    scheme,
                    ColorRole::PrimaryContainer,
                    ColorRole::OnPrimaryContainer,
                ),
                color_swatch(
                    "Secondary container",
                    scheme,
                    ColorRole::SecondaryContainer,
                    ColorRole::OnSecondaryContainer,
                ),
                color_swatch(
                    "Error container",
                    scheme,
                    ColorRole::ErrorContainer,
                    ColorRole::OnErrorContainer,
                ),
            ))
            .gap(Length::px(8.0)),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
}

fn header(is_dark: bool, toggle_label: &'static str) -> impl WidgetView<AppState> + use<> {
    let theme_name = if is_dark { "dark" } else { "light" };
    flex_col((
        text("eloui_theme")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("TextView resolves its style from the ThemeData provided by ThemeStore.")
            .variant(TextVariant::BodyLarge),
        text(format!("Active theme: {theme_name}")).variant(TextVariant::LabelMedium),
        button(toggle_label).on_press(toggle_theme).primary(),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(8.0))
}

fn app_logic(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme.current();
    let scheme = theme.color_scheme();
    let spacing = *theme.spacing();
    let is_dark = theme.is_dark();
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
        .with_color(theme.color(ColorRole::Tertiary));
    let default_letter_spacing = theme.text_style(TextVariant::BodyLarge);
    let wide_letter_spacing = default_letter_spacing.with_letter_spacing(6.0);

    let content = flex_col((
        header(is_dark, toggle_label),
        color_system_section(scheme),
        button_section(),
        text("Type scale")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        type_scale(Length::px(spacing.xs)),
        text("Color override")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Secondary),
        text("This text overrides the theme color with the error role.")
            .variant(TextVariant::BodyMedium)
            .color_role(ColorRole::Error),
        text("Wrapping")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        text(LONG_TEXT).variant(TextVariant::BodyMedium),
        text("Per-instance theme override")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        text("A TextTheme passed to .theme(...) replaces the type scale for this text.")
            .theme(custom_text_theme),
        text("A TextStyle passed to .theme(...) bypasses the type-scale variant completely.")
            .theme(custom_text_style),
        text("Letter spacing only")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        text("ABCDEFGHIJKLMNOPQRSTUVWXYZ").theme(default_letter_spacing),
        text("ABCDEFGHIJKLMNOPQRSTUVWXYZ").theme(wide_letter_spacing),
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
        AppState { theme },
        app_logic,
        WindowOptions::new("eloui theme example")
            .with_initial_inner_size(LogicalSize::new(720.0, 900.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
