//! Themed pagination demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example pagination
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, pagination, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const PAGE_SIZE: usize = 5;
const ITEM_COUNT: usize = 23;

struct AppState {
    theme: ThemeStore,
    page: usize,
    compact: bool,
}

impl AppState {
    fn page_count(&self) -> usize {
        ITEM_COUNT.div_ceil(PAGE_SIZE)
    }

    fn page_items(&self) -> Vec<String> {
        let start = self.page * PAGE_SIZE;
        (start..(start + PAGE_SIZE).min(ITEM_COUNT))
            .map(|index| format!("Item {}", index + 1))
            .collect()
    }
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
    let compact_label = if state.compact {
        "Show first/last buttons"
    } else {
        "Use compact controls"
    };
    let page_count = state.page_count();
    let items: Vec<_> = state
        .page_items()
        .into_iter()
        .map(|item| text(item).variant(TextVariant::BodyMedium))
        .collect();
    let first = state.page * PAGE_SIZE + 1;
    let last = (state.page * PAGE_SIZE + PAGE_SIZE).min(ITEM_COUNT);

    let content = flex_col((
        text("eloui Pagination")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Controlled page navigation composed from themed buttons and a status label.")
            .variant(TextVariant::BodyLarge),
        flex_col((
            button(toggle_label).on_press(toggle_theme).primary(),
            button(compact_label)
                .on_press(|state: &mut AppState| {
                    state.compact = !state.compact;
                })
                .secondary(),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(spacing.sm)),
        text(format!("Showing items {first}–{last} of {ITEM_COUNT}"))
            .variant(TextVariant::TitleSmall),
        flex_col(items)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(spacing.xs)),
        pagination(state.page, page_count)
            .show_edges(!state.compact)
            .on_change(|state: &mut AppState, page| state.page = page),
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
            page: 0,
            compact: false,
        },
        app_logic,
        WindowOptions::new("eloui pagination example")
            .with_initial_inner_size(LogicalSize::new(560.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
