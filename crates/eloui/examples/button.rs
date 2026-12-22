//! Themed button demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example button
//! ```

use std::sync::Arc;

use eloui::theme::{Color, ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    ButtonIconPosition, ButtonSize, button, icon, icon_button, scroll_area, text,
};
use eloui_icon::{IconSource, usvg};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum DemoIcon {
    Plus,
    ArrowRight,
    Check,
    Search,
    Trash,
}

impl IconSource for DemoIcon {
    type CacheKey = Self;

    fn cache_key(&self) -> Self {
        *self
    }

    fn build_tree(&self, color: [u8; 4]) -> Arc<usvg::Tree> {
        let [r, g, b, a] = color;
        let path = match self {
            Self::Plus => "M11 5h2v6h6v2h-6v6h-2v-6H5v-2h6z",
            Self::ArrowRight => "M12.3 5.3 19 12l-6.7 6.7-1.4-1.4 4.3-4.3H5v-2h10.2l-4.3-4.3z",
            Self::Check => "M9.55 17.55 4 12l1.4-1.4 4.15 4.15L18.6 5.7 20 7.1z",
            Self::Search => "M15.5 14h-.79l-.28-.27C15.41 12.59 16 11.11 16 9.5 16 5.91 13.09 3 9.5 3S3 5.91 3 9.5 5.91 16 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z",
            Self::Trash => "M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z",
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="rgb({r},{g},{b})" fill-opacity="{}" d="{path}"/></svg>"#,
            f32::from(a) / 255.0
        );
        Arc::new(usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid demo SVG"))
    }
}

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
                icon(DemoIcon::Plus)
                    .size(Length::px(18.0))
                    .color(on_primary),
            ),
            button("Next")
                .on_press(increment)
                .icon_position(ButtonIconPosition::Right)
                .icon(
                    icon(DemoIcon::ArrowRight)
                        .size(Length::px(18.0))
                        .color(on_primary),
                ),
            button("Done").on_press(increment).outline().icon(
                icon(DemoIcon::Check)
                    .size(Length::px(18.0))
                    .color(on_surface),
            ),
        ))
        .gap(Length::px(8.0)),
        text("Icon buttons show only an icon and need an accessibility label.")
            .variant(TextVariant::BodyMedium),
        flex_row((
            icon_button(icon(DemoIcon::Search).size(Length::px(18.0)).color(on_primary))
                .accessibility_label("Search")
                .on_press(increment),
            icon_button(icon(DemoIcon::Plus).size(Length::px(18.0)).color(on_surface))
                .outline()
                .accessibility_label("Add")
                .on_press(increment),
            icon_button(icon(DemoIcon::Trash).size(Length::px(18.0)).color(on_surface))
                .ghost()
                .accessibility_label("Delete")
                .on_press(increment),
            icon_button(icon(DemoIcon::Check).size(Length::px(18.0)).color(on_surface))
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
