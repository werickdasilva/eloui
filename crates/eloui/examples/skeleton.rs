//! Themed skeleton placeholder demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example skeleton
//! ```

use eloui::theme::{ColorRole, Spacing, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, scroll_area, skeleton, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    animated: bool,
}

fn skeleton_list_row(animated: bool, spacing: Spacing) -> impl WidgetView<AppState> + use<> {
    let avatar = skeleton()
        .width(Length::px(48.0))
        .height(Length::px(48.0))
        .corner_radius(Length::px(999.0))
        .animated(animated);
    let text_lines = flex_col((
        skeleton()
            .width(Length::px(180.0))
            .height(Length::px(16.0))
            .animated(animated),
        skeleton()
            .width(Length::px(260.0))
            .height(Length::px(12.0))
            .animated(animated),
        skeleton()
            .width(Length::px(220.0))
            .height(Length::px(12.0))
            .animated(animated),
    ))
    .gap(Length::px(spacing.xs));
    flex_row((avatar, text_lines))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(spacing.md))
}

fn skeleton_card(animated: bool, spacing: Spacing) -> impl WidgetView<AppState> + use<> {
    flex_col((
        skeleton()
            .height(Length::px(140.0))
            .animated(animated),
        skeleton()
            .width(Length::px(200.0))
            .height(Length::px(16.0))
            .animated(animated),
        skeleton()
            .width(Length::px(280.0))
            .height(Length::px(12.0))
            .animated(animated),
    ))
    .gap(Length::px(spacing.sm))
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
    let animated = state.animated;

    let content = flex_col((
        text("eloui Skeleton")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Shimmering placeholders shown while content loads.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(|state: &mut AppState| {
            let is_dark = state.theme.current().is_dark();
            state.theme.set(if is_dark {
                ThemeData::light()
            } else {
                ThemeData::dark()
            });
        }),
        button(if animated {
            "Disable animation"
        } else {
            "Enable animation"
        })
        .secondary()
        .on_press(|state: &mut AppState| state.animated = !state.animated),
        text("List rows").variant(TextVariant::TitleMedium),
        skeleton_list_row(animated, spacing),
        skeleton_list_row(animated, spacing),
        skeleton_list_row(animated, spacing),
        text("Card").variant(TextVariant::TitleMedium),
        skeleton_card(animated, spacing),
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
            animated: true,
        },
        app_logic,
        WindowOptions::new("eloui skeleton example")
            .with_initial_inner_size(LogicalSize::new(720.0, 860.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
