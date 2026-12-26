//! Themed breadcrumbs demo: link trail, custom separators and disabled crumbs.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example breadcrumbs
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{BreadcrumbsTheme, breadcrumb, breadcrumbs, button, scroll_area, text};
use xilem::dpi::LogicalSize;
use xilem::masonry::layout::Length;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const SECTIONS: [&str; 4] = ["Design", "Components", "Navigation", "Breadcrumbs"];

struct AppState {
    theme: ThemeStore,
    depth: usize,
    use_chevron: bool,
    last_clicked: Option<&'static str>,
}

impl AppState {
    fn trail(&self) -> Vec<&'static str> {
        let mut trail = vec!["Home"];
        trail.extend_from_slice(&SECTIONS[..self.depth]);
        trail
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
    let separator_label = if state.use_chevron {
        "Use slash separator"
    } else {
        "Use chevron separator"
    };
    let path = state.trail();
    let main_trail = path.iter().enumerate().map(|(index, label)| {
        let label = *label;
        let crumb = breadcrumb::<AppState, ()>(label);
        if index + 1 == path.len() {
            crumb
        } else {
            crumb
                .on_click(move |state: &mut AppState| {
                    state.last_clicked = Some(label);
                    state.depth = index;
                })
                .accessibility_label(format!("Go to {label}"))
        }
    });
    let custom_theme = BreadcrumbsTheme {
        separator: String::from("›").into(),
        gap: Length::px(spacing.sm),
        ..BreadcrumbsTheme::from_theme_data(&theme)
    };
    let status = match state.last_clicked {
        Some(destination) => format!("Navigated to: {destination}"),
        None => "Click a crumb to navigate back, or focus it and press Enter.".to_string(),
    };

    let content = flex_col((
        text("eloui Breadcrumbs")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text("Navigation trail composed from themed links, separators and current-page text.")
            .variant(TextVariant::BodyLarge),
        flex_col((
            button(toggle_label).on_press(toggle_theme).primary(),
            button(separator_label)
                .on_press(|state: &mut AppState| {
                    state.use_chevron = !state.use_chevron;
                })
                .secondary(),
            button("Go deeper")
                .on_press(|state: &mut AppState| {
                    state.depth = (state.depth + 1).min(SECTIONS.len());
                })
                .secondary(),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(spacing.sm)),
        text("Default theme").variant(TextVariant::TitleSmall),
        breadcrumbs(main_trail).separator(if state.use_chevron { "›" } else { "/" }),
        text("Custom theme and disabled crumb").variant(TextVariant::TitleSmall),
        breadcrumbs([
            breadcrumb("Home").on_click(|state: &mut AppState| {
                state.last_clicked = Some("Home");
                state.depth = 0;
            }),
            breadcrumb("Restricted"),
            breadcrumb("Current"),
        ])
        .theme(custom_theme),
        text(status).variant(TextVariant::BodyMedium),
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
            depth: 3,
            use_chevron: false,
            last_clicked: None,
        },
        app_logic,
        WindowOptions::new("eloui breadcrumbs example")
            .with_initial_inner_size(LogicalSize::new(640.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
