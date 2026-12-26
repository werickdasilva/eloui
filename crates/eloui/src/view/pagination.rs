//! Themed pagination composition: previous/next and first/last buttons with a page status label.

use std::{marker::PhantomData, sync::Arc};

use super::button::{ButtonSize, ButtonView, button};
use super::text::{TextView, text};
use eloui_theme::{
    ColorScheme, ComponentTheme, Spacing, TextStyle, TextTheme, TextVariant, ThemeData,
    resolve_component,
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        core::ArcStr,
        layout::Length,
        properties::{Gap, types::CrossAxisAlignment},
        widgets::Flex as MasonryFlex,
    },
    style::Style,
    view::{Flex, Prop, flex_row},
};

/// The theme of [`PaginationView`]s.
///
/// A `PaginationTheme` can be provided to a subtree with Xilem's `provides`,
/// or set on one pagination with [`PaginationView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct PaginationTheme {
    /// Typography of the page status label.
    pub label_style: TextStyle,
    /// Size of the navigation buttons.
    pub button_size: ButtonSize,
    /// Gap between navigation controls.
    pub gap: Length,
    /// Label of the first-page button.
    pub first_label: ArcStr,
    /// Label of the previous-page button.
    pub previous_label: ArcStr,
    /// Label of the next-page button.
    pub next_label: ArcStr,
    /// Label of the last-page button.
    pub last_label: ArcStr,
}

impl PaginationTheme {
    /// Derives pagination typography and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        Self {
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium),
            button_size: ButtonSize::Small,
            gap: Length::px(spacing.xs),
            first_label: ArcStr::from("First"),
            previous_label: ArcStr::from("Previous"),
            next_label: ArcStr::from("Next"),
            last_label: ArcStr::from("Last"),
        }
    }

    /// Derives pagination typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        Self {
            label_style: data.text_style(TextVariant::BodyMedium),
            button_size: ButtonSize::Small,
            gap: Length::px(spacing.xs),
            first_label: ArcStr::from("First"),
            previous_label: ArcStr::from("Previous"),
            next_label: ArcStr::from("Next"),
            last_label: ArcStr::from("Last"),
        }
    }
}

impl Default for PaginationTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for PaginationTheme {}

impl ComponentTheme for PaginationTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        PaginationTheme::from_theme_data(data)
    }
}

type PageButton<State, Action> = ButtonView<State, Action>;
type PageRow<State, Action> = Prop<
    Gap,
    Flex<
        (
            Option<PageButton<State, Action>>,
            Option<PageButton<State, Action>>,
            TextView,
            Option<PageButton<State, Action>>,
            Option<PageButton<State, Action>>,
        ),
        State,
        Action,
    >,
    State,
    Action,
>;

/// The navigation step requested by a pagination button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageStep {
    First,
    Previous,
    Next,
    Last,
}

/// Creates a themed page navigation control.
///
/// `page` is the zero-based controlled current page and `page_count` is the
/// total number of pages. The status label displays the one-based page number
/// (`"Page 1 of 5"`), or `"No pages"` when `page_count` is zero. When `page` is
/// out of range it is clamped to the last page.
///
/// Activating a navigation button invokes [`PaginationView::on_change`] with
/// the target zero-based page; the parent is expected to update its state and
/// pass the new page back in. Buttons that would leave the page range are
/// disabled.
pub fn pagination<State: 'static, Action: 'static>(
    page: usize,
    page_count: usize,
) -> PaginationView<State, Action> {
    PaginationView {
        page,
        page_count,
        on_change: None,
        disabled: false,
        show_edges: true,
        theme: None,
        phantom: PhantomData,
    }
}

type PageChange<State, Action> = Arc<dyn Fn(&mut State, usize) -> Action + Send + Sync>;

/// The [`View`] created by [`pagination`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct PaginationView<State: 'static, Action: 'static> {
    page: usize,
    page_count: usize,
    on_change: Option<PageChange<State, Action>>,
    disabled: bool,
    show_edges: bool,
    theme: Option<PaginationTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> PaginationView<State, Action> {
    /// Sets the callback invoked with the target zero-based page.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, usize) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether every navigation button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether the first and last buttons are shown.
    ///
    /// Defaults to `true`; set to `false` for a compact Previous/Next control.
    pub fn show_edges(mut self, show_edges: bool) -> Self {
        self.show_edges = show_edges;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `PaginationTheme` provided in the
    /// environment and over the pagination theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: PaginationTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> PaginationTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    /// The current page clamped to the available page range.
    fn normalized_page(&self) -> Option<usize> {
        (self.page_count > 0).then(|| self.page.min(self.page_count - 1))
    }

    /// The text shown between the navigation buttons.
    fn status_text(&self) -> ArcStr {
        match self.normalized_page() {
            Some(page) => ArcStr::from(format!("Page {} of {}", page + 1, self.page_count)),
            None => ArcStr::from("No pages"),
        }
    }

    /// Whether the given navigation step can be taken from the current state.
    fn can_step(&self, step: PageStep) -> bool {
        if self.disabled {
            return false;
        }
        let Some(page) = self.normalized_page() else {
            return false;
        };
        match step {
            PageStep::First | PageStep::Previous => page > 0,
            PageStep::Next | PageStep::Last => page + 1 < self.page_count,
        }
    }

    /// The target page for an enabled navigation step.
    fn target_page(&self, step: PageStep) -> Option<usize> {
        if !self.can_step(step) {
            return None;
        }
        let page = self.normalized_page()?;
        Some(match step {
            PageStep::First => 0,
            PageStep::Previous => page - 1,
            PageStep::Next => page + 1,
            PageStep::Last => self.page_count - 1,
        })
    }

    fn button(
        &self,
        label: ArcStr,
        step: PageStep,
        theme: &PaginationTheme,
    ) -> PageButton<State, Action> {
        let enabled = self.can_step(step);
        let mut view = button::<State, Action>(label)
            .outline()
            .size(theme.button_size)
            .disabled(!enabled)
            .accessibility_label(label_or_fallback(step));
        if let Some(on_change) = &self.on_change
            && let Some(target) = self.target_page(step)
        {
            let on_change = on_change.clone();
            view = view.on_press(move |state| on_change(state, target));
        }
        view
    }

    fn layout(&self, theme: &PaginationTheme) -> PageRow<State, Action> {
        let first = self
            .show_edges
            .then(|| self.button(theme.first_label.clone(), PageStep::First, theme));
        let previous = Some(self.button(theme.previous_label.clone(), PageStep::Previous, theme));
        let status = text(self.status_text()).theme(theme.label_style);
        let next = Some(self.button(theme.next_label.clone(), PageStep::Next, theme));
        let last = self
            .show_edges
            .then(|| self.button(theme.last_label.clone(), PageStep::Last, theme));

        flex_row((first, previous, status, next, last))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(theme.gap)
    }
}

/// A stable accessible name for each navigation step, independent of the
/// visible label text.
fn label_or_fallback(step: PageStep) -> ArcStr {
    ArcStr::from(match step {
        PageStep::First => "First page",
        PageStep::Previous => "Previous page",
        PageStep::Next => "Next page",
        PageStep::Last => "Last page",
    })
}

type PageRowState<State, Action> =
    <PageRow<State, Action> as View<State, Action, ViewCtx>>::ViewState;

/// The resolved state retained by a [`PaginationView`] between rebuilds.
pub struct PaginationViewState<State: 'static, Action: 'static> {
    inner: PageRowState<State, Action>,
    theme: PaginationTheme,
}

impl<State: 'static, Action: 'static> ViewMarker for PaginationView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for PaginationView<State, Action>
{
    type Element = Pod<MasonryFlex>;
    type ViewState = PaginationViewState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let (element, inner) = self.layout(&theme).build(ctx, app_state);
        (
            element,
            PaginationViewState {
                inner,
                theme: theme.clone(),
            },
        )
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        self.layout(&theme).rebuild(
            &prev.layout(&view_state.theme),
            &mut view_state.inner,
            ctx,
            element,
            app_state,
        );
        view_state.theme = theme;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.layout(&view_state.theme)
            .teardown(&mut view_state.inner, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.layout(&view_state.theme)
            .message(&mut view_state.inner, message, element, app_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> PaginationView<(), ()> {
        pagination(0, 5)
    }

    #[test]
    fn default_theme_uses_scheme_and_default_metrics() {
        let scheme = ColorScheme::default();
        let text_theme = TextTheme::from_color_scheme(&scheme);
        let theme = PaginationTheme::default();

        assert_eq!(theme.label_style, text_theme.style(TextVariant::BodyMedium));
        assert_eq!(theme.button_size, ButtonSize::Small);
        assert_eq!(theme.gap, Length::px(Spacing::default().xs));
        assert_eq!(theme.first_label.as_ref(), "First");
        assert_eq!(theme.previous_label.as_ref(), "Previous");
        assert_eq!(theme.next_label.as_ref(), "Next");
        assert_eq!(theme.last_label.as_ref(), "Last");
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_metrics() {
        let data = ThemeData::dark().with_spacing(Spacing {
            xs: 7.0,
            ..Spacing::default()
        });
        let theme = PaginationTheme::from_theme_data(&data);
        assert_eq!(theme.label_style, data.text_style(TextVariant::BodyMedium));
        assert_eq!(theme.gap, Length::px(7.0));
        assert_eq!(data.component::<PaginationTheme>(), theme);
    }

    #[test]
    fn status_text_uses_one_based_page_number() {
        assert_eq!(view().status_text().as_ref(), "Page 1 of 5");
        assert_eq!(
            pagination::<(), ()>(2, 5).status_text().as_ref(),
            "Page 3 of 5"
        );
        assert_eq!(
            pagination::<(), ()>(9, 5).status_text().as_ref(),
            "Page 5 of 5"
        );
        assert_eq!(
            pagination::<(), ()>(0, 0).status_text().as_ref(),
            "No pages"
        );
    }

    #[test]
    fn out_of_range_page_is_clamped() {
        assert_eq!(pagination::<(), ()>(3, 5).normalized_page(), Some(3));
        assert_eq!(pagination::<(), ()>(99, 5).normalized_page(), Some(4));
        assert_eq!(pagination::<(), ()>(0, 0).normalized_page(), None);
    }

    #[test]
    fn boundary_buttons_are_disabled() {
        let first = view();
        assert!(!first.can_step(PageStep::First));
        assert!(!first.can_step(PageStep::Previous));
        assert!(first.can_step(PageStep::Next));
        assert!(first.can_step(PageStep::Last));

        let middle = pagination::<(), ()>(2, 5);
        assert!(middle.can_step(PageStep::First));
        assert!(middle.can_step(PageStep::Previous));
        assert!(middle.can_step(PageStep::Next));
        assert!(middle.can_step(PageStep::Last));

        let last = pagination::<(), ()>(4, 5);
        assert!(last.can_step(PageStep::First));
        assert!(last.can_step(PageStep::Previous));
        assert!(!last.can_step(PageStep::Next));
        assert!(!last.can_step(PageStep::Last));

        let empty = pagination::<(), ()>(0, 0);
        assert!(!empty.can_step(PageStep::First));
        assert!(!empty.can_step(PageStep::Previous));
        assert!(!empty.can_step(PageStep::Next));
        assert!(!empty.can_step(PageStep::Last));

        let disabled = view().disabled(true);
        assert!(!disabled.can_step(PageStep::Next));
    }

    #[test]
    fn target_pages_follow_navigation_steps() {
        let middle = pagination::<(), ()>(2, 5);
        assert_eq!(middle.target_page(PageStep::First), Some(0));
        assert_eq!(middle.target_page(PageStep::Previous), Some(1));
        assert_eq!(middle.target_page(PageStep::Next), Some(3));
        assert_eq!(middle.target_page(PageStep::Last), Some(4));

        let first = view();
        assert_eq!(first.target_page(PageStep::Previous), None);
        assert_eq!(first.target_page(PageStep::Next), Some(1));
    }

    #[test]
    fn show_edges_controls_edge_button_presence() {
        assert!(view().show_edges);
        assert!(!view().show_edges(false).show_edges);
    }
}
