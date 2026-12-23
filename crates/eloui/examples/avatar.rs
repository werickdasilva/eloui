//! Themed avatar demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example avatar
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    AvatarColors, AvatarSize, AvatarStatus, AvatarTheme, avatar, avatar_group, button, scroll_area,
    text,
};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::peniko::{ImageAlphaType, ImageData, ImageFormat};
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, ImageBrush, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    use_image: bool,
    image: ImageBrush,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn toggle_image(state: &mut AppState) {
    state.use_image = !state.use_image;
}

fn profile_image() -> ImageBrush {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let u = x as f32 / (SIZE - 1) as f32;
            let v = y as f32 / (SIZE - 1) as f32;
            let r = (96.0 + 130.0 * u) as u8;
            let g = (72.0 + 110.0 * v) as u8;
            let b = (210.0 - 50.0 * v) as u8;
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }

    ImageData {
        data: data.into(),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: SIZE,
        height: SIZE,
    }
    .into()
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

    let image_avatar = if state.use_image {
        avatar("AL")
            .size(AvatarSize::Large)
            .image(state.image.clone())
            .alt_text("Abstract gradient profile")
            .status(Some(AvatarStatus::Online))
    } else {
        avatar("AL")
            .size(AvatarSize::Large)
            .status(Some(AvatarStatus::Online))
    };
    let image_toggle = if state.use_image {
        "Show initials fallback"
    } else {
        "Show image"
    };

    let custom_theme = AvatarTheme {
        colors: AvatarColors::new(
            theme.color(ColorRole::TertiaryContainer),
            theme.color(ColorRole::OnTertiaryContainer),
            theme.color(ColorRole::Tertiary),
        ),
        ..AvatarTheme::from_theme_data(&theme)
    };

    let content = flex_col((
        text("eloui Avatar")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Circular initials or image avatars with theme-aware sizing and colors.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Sizes").variant(TextVariant::TitleMedium),
        flex_row((
            avatar("S").size(AvatarSize::Small),
            avatar("M").size(AvatarSize::Medium),
            avatar("L").size(AvatarSize::Large),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("Small, medium and large.").variant(TextVariant::BodySmall),
        text("Image and fallback").variant(TextVariant::TitleMedium),
        flex_row((
            image_avatar,
            button(image_toggle).on_press(toggle_image).outline(),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.md)),
        text("Custom theme").variant(TextVariant::TitleMedium),
        flex_row((
            avatar("UI")
                .size(AvatarSize::Small)
                .theme(custom_theme.clone()),
            avatar("EL").theme(custom_theme.clone()),
            avatar("OX").size(AvatarSize::Large).theme(custom_theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("Status indicators").variant(TextVariant::TitleMedium),
        flex_row((
            avatar("ON")
                .size(AvatarSize::Small)
                .status(Some(AvatarStatus::Online)),
            avatar("AW").status(Some(AvatarStatus::Away)),
            avatar("BS")
                .size(AvatarSize::Large)
                .status(Some(AvatarStatus::Busy)),
            avatar("OF").status(Some(AvatarStatus::Offline)),
            avatar("NO"),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("Avatar group").variant(TextVariant::TitleMedium),
        avatar_group((
            avatar("AL")
                .size(AvatarSize::Small)
                .status(Some(AvatarStatus::Online)),
            avatar("BR")
                .size(AvatarSize::Small)
                .status(Some(AvatarStatus::Away)),
            avatar("CT")
                .size(AvatarSize::Small)
                .status(Some(AvatarStatus::Busy)),
            avatar("DK")
                .size(AvatarSize::Small)
                .status(Some(AvatarStatus::Offline)),
        ))
        .overlap(Length::px(spacing.xs)),
        text("Stacked avatars with overlap; later avatars paint on top.")
            .variant(TextVariant::BodySmall),
        text("Avatars are display-only; actions belong in compositions.")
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
            use_image: true,
            image: profile_image(),
        },
        app_logic,
        WindowOptions::new("eloui avatar example")
            .with_initial_inner_size(LogicalSize::new(760.0, 600.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
