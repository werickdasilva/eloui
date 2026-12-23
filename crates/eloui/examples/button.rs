//! Themed button demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example button
//! ```

use eloui::theme::{Color, ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    ButtonIconPosition, ButtonSize, button, icon, icon_button, scroll_area, text,
};
use eloui_icons::Icon;
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

struct AppState {
    theme: ThemeStore,
    count: u32,
    loading: bool,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn increment(state: &mut AppState) {
    state.count += 1;
}

fn toggle_loading(state: &mut AppState) {
    state.loading = !state.loading;
}

fn variant_section() -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Variants")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        flex_row((
            button("Primary").on_press(increment).primary(),
            button("Secondary").on_press(increment).secondary(),
            button("Tertiary").on_press(increment).tertiary(),
        ))
        .gap(Length::px(8.0)),
        flex_row((
            button("Danger").on_press(increment).danger(),
            button("Outline").on_press(increment).outline(),
            button("Ghost").on_press(increment).ghost(),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
}

fn size_section() -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Sizes")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        flex_row((
            button("Small").on_press(increment).size(ButtonSize::Small),
            button("Medium")
                .on_press(increment)
                .size(ButtonSize::Medium),
            button("Large").on_press(increment).size(ButtonSize::Large),
            button("Disabled").on_press(increment).disabled(true),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
}

fn loading_section(loading: bool) -> impl WidgetView<AppState> + use<> {
    let toggle_label = if loading {
        "Stop loading"
    } else {
        "Simulate loading"
    };
    flex_col((
        text("Loading")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        text("A loading button ignores activation and shows a spinner.")
            .variant(TextVariant::BodyMedium),
        flex_row((
            button("Save").loading(loading).on_press(increment),
            button("Small")
                .size(ButtonSize::Small)
                .loading(loading)
                .on_press(increment),
            button("Large")
                .size(ButtonSize::Large)
                .loading(loading)
                .on_press(increment),
            button(toggle_label).on_press(toggle_loading).outline(),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
}

fn callback_section() -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Callbacks")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        flex_row((
            button("+1").on_press(increment),
            button("+10").on_press(|state: &mut AppState| {
                state.count += 10;
            }),
            button("Reset").on_press(|state: &mut AppState| {
                state.count = 0;
            }),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
}

fn icon_section(on_primary: Color, on_surface: Color) -> impl WidgetView<AppState> + use<> {
    flex_col((
        text("Icons")
            .variant(TextVariant::TitleMedium)
            .color_role(ColorRole::Primary),
        flex_row((
            button("Add").on_press(increment).icon(
                icon(Icon::Plus)
                    .size(Length::px(18.0))
                    .color(on_primary),
            ),
            button("Next")
                .on_press(increment)
                .icon_position(ButtonIconPosition::Right)
                .icon(
                    icon(Icon::ArrowRight)
                        .size(Length::px(18.0))
                        .color(on_primary),
                ),
            button("Done").on_press(increment).outline().icon(
                icon(Icon::Check)
                    .size(Length::px(18.0))
                    .color(on_surface),
            ),
        ))
        .gap(Length::px(8.0)),
        text("Icon buttons show only an icon and need an accessibility label.")
            .variant(TextVariant::BodyMedium),
        flex_row((
            icon_button(icon(Icon::Search).size(Length::px(18.0)).color(on_primary))
                .accessibility_label("Search")
                .on_press(increment),
            icon_button(icon(Icon::Plus).size(Length::px(18.0)).color(on_surface))
                .outline()
                .accessibility_label("Add")
                .on_press(increment),
            icon_button(icon(Icon::Trash).size(Length::px(18.0)).color(on_surface))
                .ghost()
                .accessibility_label("Delete")
                .on_press(increment),
            icon_button(icon(Icon::Check).size(Length::px(18.0)).color(on_surface))
                .accessibility_label("Done")
                .disabled(true),
        ))
        .gap(Length::px(8.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(8.0))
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
    let count = state.count;
    let loading = state.loading;
    let on_primary = theme.color(ColorRole::OnPrimary);
    let on_surface = theme.color(ColorRole::OnSurface);

    let content = flex_col((
        text("eloui Button")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed buttons resolve colors, metrics and the focus ring from ThemeData.")
            .variant(TextVariant::BodyLarge),
        text(format!("Button presses: {count}")).variant(TextVariant::LabelLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        variant_section(),
        size_section(),
        loading_section(loading),
        callback_section(),
        icon_section(on_primary, on_surface),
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
            count: 0,
            loading: false,
        },
        app_logic,
        WindowOptions::new("eloui button example")
            .with_initial_inner_size(LogicalSize::new(720.0, 700.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
