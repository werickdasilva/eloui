//! Themed popover demo.
//!
//! Run with:
//!
//! ```text
//! cargo run -p eloui --example popover
//! ```

use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{
    ButtonSize, ButtonVariant, OverlayPlacement, PopoverTheme, button, popover, popover_with,
    scroll_area, text,
};
use xilem::dpi::LogicalSize;
use xilem::masonry::core::Widget;
use xilem::masonry::layout::Length;
use xilem::masonry::properties::Padding;
use xilem::masonry::widgets::Flex;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row};
use xilem::winit::error::EventLoopError;
use xilem::{EventLoop, WidgetView, WindowOptions, Xilem};

const LONG_POPOVER: &str = "Popovers wrap long text inside the theme's maximum width. \
    Click the anchor again, click outside the panel, or press Escape to dismiss it.";

struct AppState {
    theme: ThemeStore,
    status: &'static str,
    menu_open: bool,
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

    let custom_theme = PopoverTheme {
        background: theme.color(ColorRole::TertiaryContainer),
        title_color: theme.color(ColorRole::OnTertiaryContainer),
        body_color: theme.color(ColorRole::OnTertiaryContainer),
        border_color: theme.color(ColorRole::Tertiary),
        title_style: theme.text_style(TextVariant::TitleMedium),
        body_style: theme.text_style(TextVariant::BodyMedium),
        padding: Padding::all(Length::px(spacing.lg)),
        corner_radius: Length::px(radius.xl),
        border_width: Length::px(1.0),
        content_gap: Length::px(spacing.sm),
        gap: Length::px(spacing.sm),
        max_width: Some(Length::px(spacing.xxxl * 7.0)),
        max_height: Some(Length::px(spacing.xxxl * 5.0)),
    };

    let placement_row = flex_row((
        popover(button("Bottom").secondary(), "Placed below the anchor.")
            .title("Bottom")
            .placement(OverlayPlacement::bottom()),
        popover(button("Top").secondary(), "Placed above the anchor.")
            .title("Top")
            .placement(OverlayPlacement::top().with_flip(true)),
        popover(
            button("Left").secondary(),
            "Placed to the left of the anchor.",
        )
        .title("Left")
        .placement(OverlayPlacement::left()),
        popover(
            button("Right").secondary(),
            "Placed to the right of the anchor.",
        )
        .title("Right")
        .placement(OverlayPlacement::right()),
    ))
    .gap(Length::px(spacing.md));

    let content = flex_col((
        text("eloui Popover")
            .variant(TextVariant::DisplaySmall)
            .color_role(ColorRole::Primary),
        text(
            "Click anchor content to toggle a themed floating panel. Open panels close on \
             an outside click, Escape, window focus loss, or clicking the anchor again.",
        )
        .variant(TextVariant::BodyLarge),
        button(toggle_label).on_press(toggle_theme).primary(),
        text("Placement").variant(TextVariant::TitleMedium),
        placement_row,
        text("Any anchor").variant(TextVariant::TitleMedium),
        popover(
            text("Click this text")
                .variant(TextVariant::BodyLarge)
                .color_role(ColorRole::Primary),
            "Popovers wrap any anchor view, including plain text.",
        )
        .title("Plain text anchor")
        .placement(OverlayPlacement::bottom()),
        text("Long content").variant(TextVariant::TitleMedium),
        popover(button("Open details").secondary(), LONG_POPOVER)
            .title("Wrapping panel")
            .placement(OverlayPlacement::bottom()),
        text("Custom theme").variant(TextVariant::TitleMedium),
        popover(
            button("Custom themed popover").primary(),
            "This instance overrides the ambient PopoverTheme with tertiary container \
             colors, a visible border and larger padding.",
        )
        .title("Custom theme")
        .placement(OverlayPlacement::bottom())
        .theme(custom_theme),
        text("Custom panel widgets").variant(TextVariant::TitleMedium),
        popover_with(button("Open custom panel").secondary(), move |panel| {
            let dismiss = panel.dismiss_button_with(
                "Dismiss",
                ButtonVariant::Ghost,
                ButtonSize::Small,
                |state: &mut AppState| {
                    state.status = "Custom panel: dismissed";
                },
            );
            let confirm = panel.dismiss_button_with(
                "Confirm",
                ButtonVariant::Primary,
                ButtonSize::Small,
                |state: &mut AppState| {
                    state.status = "Custom panel: confirmed";
                },
            );
            let actions = Flex::row()
                .with_fixed(dismiss)
                .with_fixed_spacer(Length::px(spacing.xs))
                .with_fixed(confirm)
                .prepare();

            Flex::column()
                .with_fixed(panel.title("Custom panel"))
                .with_fixed_spacer(Length::px(spacing.xs))
                .with_fixed(panel.body(
                    "This panel is composed from arbitrary low-level widgets. \
                     Its buttons route callbacks back to the application state.",
                ))
                .with_fixed_spacer(Length::px(spacing.sm))
                .with_fixed(actions)
                .prepare()
                .erased()
        })
        .placement(OverlayPlacement::bottom()),
        text("Sticky panel").variant(TextVariant::TitleMedium),
        popover(
            button("Requires explicit dismiss").secondary(),
            "Outside clicks do not close this panel. Click the anchor again or \
             press Escape to dismiss it.",
        )
        .title("Sticky")
        .placement(OverlayPlacement::bottom())
        .close_on_outside_click(false),
        flex_col((
            text("Controlled open state").variant(TextVariant::TitleMedium),
            popover(
                button("Toggle controlled popover").secondary(),
                "This popover's open state lives in the app state. Anchor clicks, \
                 outside presses, Escape and focus loss all report back through \
                 on_toggle, and the panel is forced to match `open` on every \
                 rebuild.",
            )
            .title("Controlled")
            .placement(OverlayPlacement::bottom())
            .open(state.menu_open)
            .on_toggle(|state: &mut AppState, open: bool| {
                state.menu_open = open;
            }),
            text(state.status).variant(TextVariant::BodyMedium),
        ))
        .gap(Length::px(spacing.md)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(spacing.md))
    .padding(Length::px(spacing.xxxl))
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
            status: "Custom panel: no action yet",
            menu_open: false,
        },
        app_logic,
        WindowOptions::new("eloui popover example")
            .with_initial_inner_size(LogicalSize::new(760.0, 560.0)),
    )
    .with_default_base_color(base_color);

    app.run_in(EventLoop::with_user_event())?;
    Ok(())
}
