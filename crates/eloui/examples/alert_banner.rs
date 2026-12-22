//! Themed alert banner demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example alert_banner
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    AlertBannerColors, AlertBannerTheme, AlertBannerVariant, ButtonSize, alert_banner, button,
    scroll_area, text,
};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::masonry::properties::Padding;
use xilem::style::Style;
use xilem::view::{AnyFlexChild, CrossAxisAlignment, FlexExt, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const LONG_MESSAGE: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. \
    Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim \
    veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo \
    consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum \
    dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, \
    sunt in culpa qui officia deserunt mollit anim id est laborum.";

struct AppState {
    theme: ThemeStore,
    show_notice: bool,
    notice_updated: bool,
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

    let mut custom_theme = AlertBannerTheme::from_theme_data(&theme);
    custom_theme.default = AlertBannerColors::new(
        theme.color(ColorRole::TertiaryContainer),
        theme.color(ColorRole::Tertiary),
        theme.color(ColorRole::OnTertiaryContainer),
        theme.color(ColorRole::OnTertiaryContainer),
    );
    custom_theme.corner_radius = Length::px(radius.xl);
    custom_theme.padding = Padding::from_vh(Length::px(spacing.lg), Length::px(spacing.xl));
    custom_theme.title_style = theme.text_style(TextVariant::TitleMedium);

    let mut notice_children: Vec<AnyFlexChild<AppState>> = Vec::new();
    if state.show_notice {
        notice_children.push(
            alert_banner("Update available")
                .message("Version 2.0 is ready to install.")
                .variant(AlertBannerVariant::Info)
                .icon(
                    text("i")
                        .variant(TextVariant::LabelLarge)
                        .color_role(ColorRole::Primary),
                )
                .action(
                    button("Update")
                        .size(ButtonSize::Small)
                        .primary()
                        .on_press(|state: &mut AppState| {
                            state.notice_updated = true;
                            state.show_notice = false;
                        }),
                )
                .on_dismiss(|state: &mut AppState| state.show_notice = false)
                .into_any_flex(),
        );
    }
    if state.notice_updated {
        notice_children.push(
            text("Update installed.")
                .variant(TextVariant::BodyMedium)
                .into_any_flex(),
        );
    }
    let notice_section = flex_col(notice_children);

    let content = flex_col((
        text("eloui AlertBanner")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Static themed banners with semantic variants, optional icons and scrollable long messages.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Variants").variant(TextVariant::TitleMedium),
        alert_banner("Default")
            .message("A neutral alert banner for general information.")
            .icon(
                text("i")
                    .variant(TextVariant::LabelLarge)
                    .color_role(ColorRole::OnSurfaceVariant),
            ),
        alert_banner("Heads up!")
            .message("You can compose the leading icon view with eloui icons.")
            .variant(AlertBannerVariant::Info)
            .icon(
                text("i")
                    .variant(TextVariant::LabelLarge)
                    .color_role(ColorRole::Primary),
            ),
        alert_banner("Something went well")
            .message("Your changes have been saved successfully.")
            .variant(AlertBannerVariant::Success)
            .icon(
                text("✓")
                    .variant(TextVariant::LabelLarge)
                    .color_role(ColorRole::Success),
            ),
        alert_banner("Warning")
            .message("This action cannot be undone. Proceed with caution.")
            .variant(AlertBannerVariant::Warning)
            .icon(
                text("!")
                    .variant(TextVariant::LabelLarge)
                    .color_role(ColorRole::Warning),
            ),
        alert_banner("Error")
            .message("A critical error occurred while processing your request.")
            .variant(AlertBannerVariant::Danger)
            .icon(
                text("×")
                    .variant(TextVariant::LabelLarge)
                    .color_role(ColorRole::Error),
            ),
        text("Long message").variant(TextVariant::TitleMedium),
        text("Messages taller than the theme's message_max_height scroll inside the banner.")
            .variant(TextVariant::BodyMedium),
        alert_banner("Long message")
            .message(LONG_MESSAGE)
            .variant(AlertBannerVariant::Info)
            .icon(
                text("i")
                    .variant(TextVariant::LabelLarge)
                    .color_role(ColorRole::Primary),
            ),
        text("Maximum width").variant(TextVariant::TitleMedium),
        alert_banner("Width-bounded banner")
            .message("This banner caps its outer width and stays left-aligned in extra space.")
            .variant(AlertBannerVariant::Warning)
            .max_width(Length::px(spacing.xxxl * 10.0))
            .icon(
                text("!")
                    .variant(TextVariant::LabelLarge)
                    .color_role(ColorRole::Warning),
            ),
        flex_col((
            text("Dismissible").variant(TextVariant::TitleMedium),
            notice_section,
            text("Per-instance theme").variant(TextVariant::TitleMedium),
            alert_banner("Custom themed banner")
                .message("This instance overrides the ambient banner theme.")
                .theme(custom_theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch),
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
            show_notice: true,
            notice_updated: false,
        },
        app_logic,
        WindowOptions::new("eloui alert banner example")
            .with_initial_inner_size(LogicalSize::new(760.0, 860.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
