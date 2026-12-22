//! Themed tag demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example tag
//! ```

use std::sync::Arc;

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, icon, scroll_area, tag, text};
use eloui_icon::{IconSource, usvg};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const FILTERS: [&str; 3] = ["Rust", "Bevy", "Xilem"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum DemoIcon {
    Check,
    Star,
}

impl IconSource for DemoIcon {
    type CacheKey = Self;

    fn cache_key(&self) -> Self {
        *self
    }

    fn build_tree(&self, color: [u8; 4]) -> Arc<usvg::Tree> {
        let [r, g, b, a] = color;
        let path = match self {
            Self::Check => "M9.55 17.55 4 12l1.4-1.4 4.15 4.15L18.6 5.7 20 7.1z",
            Self::Star => {
                "M12 17.27 18.18 21l-1.64-7.03L22 9.24l-7.19-.61L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21z"
            }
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
    clicks: u32,
    filters: [bool; 3],
    tags: Vec<String>,
}

fn toggle_theme(state: &mut AppState) {
    let is_dark = state.theme.current().is_dark();
    state.theme.set(if is_dark {
        ThemeData::light()
    } else {
        ThemeData::dark()
    });
}

fn count_click(state: &mut AppState) {
    state.clicks += 1;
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
    let icon_color = theme.color(ColorRole::OnSecondaryContainer);
    let selected_icon_color = theme.color(ColorRole::OnPrimaryContainer);
    let disabled_icon_color = theme.color(ColorRole::OnSurfaceVariant);

    let filter_tags = state
        .filters
        .iter()
        .enumerate()
        .map(|(index, selected)| {
            tag(FILTERS[index])
                .selected(*selected)
                .on_click(move |state: &mut AppState| {
                    state.filters[index] = !state.filters[index];
                })
        })
        .collect::<Vec<_>>();

    let removable_tags = state
        .tags
        .iter()
        .cloned()
        .map(|name| {
            let removed = name.clone();
            tag(name).closable().on_close(move |state: &mut AppState| {
                state.tags.retain(|tag| tag != &removed);
            })
        })
        .collect::<Vec<_>>();

    let content = flex_col((
        text("eloui Tag")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Interactive tags with selection, click and close actions.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Clickable").variant(TextVariant::TitleMedium),
        flex_row((
            tag("Rust").on_click(count_click),
            tag("Bevy").on_click(count_click),
            tag("Xilem").on_click(count_click),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text(format!("Clicks: {}", state.clicks)).variant(TextVariant::BodyMedium),
        text("Selectable").variant(TextVariant::TitleMedium),
        flex_row(filter_tags)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(spacing.sm)),
        text("Removable").variant(TextVariant::TitleMedium),
        flex_row(removable_tags)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(spacing.sm)),
        text("Disabled").variant(TextVariant::TitleMedium),
        flex_row((
            tag("Disabled").disabled(true),
            tag("Disabled closable").closable().disabled(true),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("With icons").variant(TextVariant::TitleMedium),
        flex_row((
            tag("Rust").icon(
                icon(DemoIcon::Check)
                    .size(Length::px(14.0))
                    .color(icon_color),
            ),
            tag("Selected").selected(true).icon(
                icon(DemoIcon::Star)
                    .size(Length::px(14.0))
                    .color(selected_icon_color),
            ),
            tag("Closable").closable().on_close(count_click).icon(
                icon(DemoIcon::Check)
                    .size(Length::px(14.0))
                    .color(icon_color),
            ),
            tag("Disabled").disabled(true).icon(
                icon(DemoIcon::Check)
                    .size(Length::px(14.0))
                    .color(disabled_icon_color),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(spacing.sm)),
        text("Tags are controlled: the parent owns selection and the tag list.")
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
            clicks: 0,
            filters: [true, false, false],
            tags: vec!["rust".to_string(), "ui".to_string(), "wasm".to_string()],
        },
        app_logic,
        WindowOptions::new("eloui tag example")
            .with_initial_inner_size(LogicalSize::new(760.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
