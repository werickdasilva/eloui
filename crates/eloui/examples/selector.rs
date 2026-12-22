//! Themed selector demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example selector
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, scroll_area, selector, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, sized_box};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Plan {
    Free,
    Pro,
    Team,
}

impl Plan {
    fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Pro => "Pro",
            Self::Team => "Team",
        }
    }
}

struct AppState {
    theme: ThemeStore,
    country: &'static str,
    plan: Option<Plan>,
    framework: &'static str,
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
    let plan_label = state.plan.map(Plan::label).unwrap_or("none");

    let content = flex_col((
        text("eloui Selector")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Themed single-select dropdown with placeholder, disabled and theme variants.")
            .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Country").variant(TextVariant::LabelLarge),
        sized_box(
            selector(
                state.country,
                vec![
                    ("br", "Brazil"),
                    ("us", "United States"),
                    ("pt", "Portugal"),
                    ("jp", "Japan"),
                ],
            )
            .on_change(|state: &mut AppState, country| {
                state.country = country;
            }),
        )
        .width(Length::px(280.0)),
        text("Plan").variant(TextVariant::LabelLarge),
        sized_box(
            selector(
                state.plan,
                vec![
                    (Some(Plan::Free), Plan::Free.label()),
                    (Some(Plan::Pro), Plan::Pro.label()),
                    (Some(Plan::Team), Plan::Team.label()),
                ],
            )
            .placeholder("Choose a plan")
            .on_change(|state: &mut AppState, plan| {
                state.plan = plan;
            }),
        )
        .width(Length::px(280.0)),
        text("Framework").variant(TextVariant::LabelLarge),
        sized_box(
            selector(
                state.framework,
                vec![("xilem", "Xilem"), ("masonry", "Masonry"), ("egui", "egui")],
            )
            .disabled(true),
        )
        .width(Length::px(280.0)),
        text(format!(
            "country: {}, plan: {}, framework: {}",
            state.country, plan_label, state.framework
        ))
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
            country: "br",
            plan: None,
            framework: "xilem",
        },
        app_logic,
        WindowOptions::new("eloui selector example")
            .with_initial_inner_size(LogicalSize::new(720.0, 660.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
