//! Themed tabs.

use std::{marker::PhantomData, sync::Arc};

use crate::{
    theme::{
        Color, ColorRole, ColorScheme, ComponentTheme, FocusRing, Radius, Spacing, TextStyle,
        TextTheme, TextVariant, ThemeData, focus_ring, resolve_component,
    },
    widgets::{TabSelectionChanged, Tabs as ThemedTabs, TabsStyle},
};
use xilem::{
    AnyWidgetView, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        core::{ArcStr, NewWidget, Widget},
        layout::Length,
        widgets::{Label as MasonryLabel, Passthrough},
    },
};

pub use crate::widgets::TabColors;

/// The theme of [`TabsView`]s.
///
/// A `TabsTheme` can be provided to a subtree with Xilem's `provides`, or set
/// on one tabs view with [`TabsView::theme`]. When no theme is provided, it is
/// derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct TabsTheme {
    /// The background painted behind the whole tabs widget.
    pub background: Color,
    /// The divider color below the tab headers.
    pub divider: Color,
    /// The thickness of the divider below the tab headers.
    pub divider_width: Length,
    /// The color of the active tab indicator.
    pub indicator: Color,
    /// The thickness of the active tab indicator.
    pub indicator_height: Length,
    /// The colors used by tab headers.
    pub tab_colors: TabColors,
    /// The typography of tab labels.
    pub label_style: TextStyle,
    /// The height of the tab header strip.
    pub tab_height: Length,
    /// The horizontal padding inside each tab header.
    pub tab_padding_x: Length,
    /// The corner radius of tab header backgrounds.
    pub tab_corner_radius: Length,
    /// The vertical gap between the tab strip and the panel content.
    pub panel_gap: Length,
}

impl TabsTheme {
    /// Derives tabs colors, typography and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let label_style = TextTheme::from_color_scheme(scheme).style(TextVariant::TitleSmall);
        let spacing = Spacing::default();
        let radius = Radius::default();

        Self {
            background: scheme.surface,
            divider: scheme.outline_variant,
            divider_width: Length::px(1.0),
            indicator: scheme.primary,
            indicator_height: Length::px(2.0),
            tab_colors: TabColors::new(
                Color::TRANSPARENT,
                scheme.surface_container_high,
                scheme.surface_container,
                scheme.on_surface_variant,
                scheme.primary,
                scheme.outline,
            ),
            label_style,
            tab_height: Length::px(label_style.line_height as f64 + 2.0 * spacing.md),
            tab_padding_x: Length::px(spacing.lg),
            tab_corner_radius: Length::px(radius.md),
            panel_gap: Length::px(spacing.md),
        }
    }

    /// Derives tabs colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let radius = data.radius();
        let label_style = data.text_style(TextVariant::TitleSmall);

        Self {
            background: data.color(ColorRole::Surface),
            divider: data.color(ColorRole::OutlineVariant),
            divider_width: Length::px(1.0),
            indicator: data.color(ColorRole::Primary),
            indicator_height: Length::px(2.0),
            tab_colors: TabColors::new(
                Color::TRANSPARENT,
                data.color(ColorRole::SurfaceContainerHigh),
                data.color(ColorRole::SurfaceContainer),
                data.color(ColorRole::OnSurfaceVariant),
                data.color(ColorRole::Primary),
                data.color(ColorRole::Outline),
            ),
            label_style,
            tab_height: Length::px(label_style.line_height as f64 + 2.0 * spacing.md),
            tab_padding_x: Length::px(spacing.lg),
            tab_corner_radius: Length::px(radius.md),
            panel_gap: Length::px(spacing.md),
        }
    }

    fn to_style(&self) -> TabsStyle {
        TabsStyle {
            background: self.background,
            divider: self.divider,
            divider_width: self.divider_width,
            indicator: self.indicator,
            indicator_height: self.indicator_height,
            tab_colors: self.tab_colors,
            label_style: self.label_style,
            tab_height: self.tab_height,
            tab_padding_x: self.tab_padding_x,
            tab_corner_radius: self.tab_corner_radius,
            panel_gap: self.panel_gap,
        }
    }
}

impl Default for TabsTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for TabsTheme {}

impl ComponentTheme for TabsTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        TabsTheme::from_theme_data(data)
    }
}

/// A single tab: a label paired with the content shown when it is selected.
pub struct Tab<State: 'static, Action: 'static> {
    label: ArcStr,
    content: Arc<AnyWidgetView<State, Action>>,
}

impl<State: 'static, Action: 'static> Tab<State, Action> {
    /// Creates a tab with a text label and a content view.
    pub fn new(label: impl Into<ArcStr>, content: impl WidgetView<State, Action>) -> Self {
        Self {
            label: label.into(),
            content: Arc::from(content.boxed()),
        }
    }

    /// Returns the tab label.
    pub fn label(&self) -> &ArcStr {
        &self.label
    }

    /// Returns the type-erased tab content view.
    pub fn content(&self) -> &Arc<AnyWidgetView<State, Action>> {
        &self.content
    }
}

/// Creates a [`Tab`] from a label and a content view.
pub fn tab<State: 'static, Action: 'static>(
    label: impl Into<ArcStr>,
    content: impl WidgetView<State, Action>,
) -> Tab<State, Action> {
    Tab::new(label, content)
}

type TabsCallback<State, Action> = Arc<dyn Fn(&mut State, usize) -> Action + Send + Sync>;
type ContentState<State, Action> =
    <Arc<AnyWidgetView<State, Action>> as View<State, Action, ViewCtx>>::ViewState;

const CONTENT_VIEW_ID: ViewId = ViewId::new(0x54414253);

/// Creates a themed tabs view.
///
/// `selected` is the controlled selected tab index. When it is out of range for
/// a non-empty tab list it is clamped to the last tab; an empty tab list has no
/// selection. Selecting a tab through pointer, keyboard or accessibility emits
/// the new index through [`TabsView::on_change`]; the parent is expected to
/// update its state and pass the new selection back in.
pub fn tabs<State: 'static, Action: 'static>(
    selected: usize,
    tabs: impl IntoIterator<Item = Tab<State, Action>>,
) -> TabsView<State, Action> {
    TabsView {
        selected,
        tabs: tabs.into_iter().collect(),
        on_change: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`tabs`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct TabsView<State: 'static, Action: 'static> {
    selected: usize,
    tabs: Vec<Tab<State, Action>>,
    on_change: Option<TabsCallback<State, Action>>,
    disabled: bool,
    theme: Option<TabsTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> TabsView<State, Action> {
    /// Sets the callback invoked with the newly selected tab index.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, usize) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Alias for [`on_change`](Self::on_change).
    pub fn on_select(
        self,
        on_select: impl Fn(&mut State, usize) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change(on_select)
    }

    /// Sets whether the tabs are disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `TabsTheme` provided in the environment
    /// and over the tabs theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: TabsTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> TabsTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn normalized_selected(&self) -> Option<usize> {
        if self.tabs.is_empty() {
            None
        } else {
            Some(self.selected.min(self.tabs.len() - 1))
        }
    }
}

/// The resolved state retained by a [`TabsView`] between rebuilds.
pub struct TabsViewState<State: 'static, Action: 'static> {
    theme: TabsTheme,
    focus_ring: FocusRing,
    active_index: Option<usize>,
    active_view: Option<Arc<AnyWidgetView<State, Action>>>,
    content_state: Option<ContentState<State, Action>>,
}

impl<State: 'static, Action: 'static> ViewMarker for TabsView<State, Action> {}

fn empty_content() -> NewWidget<dyn Widget> {
    NewWidget::new(MasonryLabel::new("")).erased()
}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for TabsView<State, Action> {
    type Element = Pod<ThemedTabs>;
    type ViewState = TabsViewState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let active_index = self.normalized_selected();

        let labels: Vec<ArcStr> = self.tabs.iter().map(|tab| tab.label.clone()).collect();
        let (content_widget, content_state, active_view) = match active_index {
            Some(index) => {
                let view = self.tabs[index].content.clone();
                let (content, state) =
                    ctx.with_id(CONTENT_VIEW_ID, |ctx| view.build(ctx, app_state));
                (content.new_widget.erased(), Some(state), Some(view))
            }
            None => (empty_content(), None, None),
        };

        let widget = ThemedTabs::new(labels, active_index, content_widget, theme.to_style())
            .focus_ring(focus_ring)
            .disabled(self.disabled);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (
            element,
            TabsViewState {
                theme,
                focus_ring,
                active_index,
                active_view,
                content_state,
            },
        )
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let previous_theme = view_state.theme.clone();

        if theme != previous_theme && theme.to_style() != previous_theme.to_style() {
            ThemedTabs::set_style(&mut element, theme.to_style());
        }
        if focus_ring != view_state.focus_ring {
            ThemedTabs::set_focus_ring(&mut element, focus_ring);
        }
        if self.disabled != prev.disabled {
            ThemedTabs::set_disabled(&mut element, self.disabled);
        }

        let selected = self.normalized_selected();
        let labels_changed = self.tabs.len() != prev.tabs.len()
            || self
                .tabs
                .iter()
                .zip(&prev.tabs)
                .any(|(current, previous)| current.label != previous.label);
        if labels_changed {
            let labels: Vec<ArcStr> = self.tabs.iter().map(|tab| tab.label.clone()).collect();
            ThemedTabs::set_tabs(&mut element, labels, selected);
        } else if element.widget.selected() != selected {
            ThemedTabs::set_selected(&mut element, selected);
        }

        let same_active = match (view_state.active_index, selected) {
            (None, None) => true,
            (Some(previous_index), Some(index)) if previous_index == index => self
                .tabs
                .get(index)
                .zip(prev.tabs.get(previous_index))
                .is_some_and(|(current, previous)| current.label == previous.label),
            _ => false,
        };

        if same_active {
            if let (Some(index), Some(state)) = (selected, view_state.content_state.as_mut()) {
                let current_view = &self.tabs[index].content;
                let previous_view = view_state
                    .active_view
                    .as_ref()
                    .expect("active view missing for active tab");
                ThemedTabs::with_content_mut(&mut element, |mut content| {
                    let content = content.downcast::<Passthrough>();
                    ctx.with_id(CONTENT_VIEW_ID, |ctx| {
                        current_view.rebuild(previous_view, state, ctx, content, app_state);
                    });
                });
                view_state.active_view = Some(self.tabs[index].content.clone());
            }
        } else {
            if let (Some(mut old_state), Some(old_view)) = (
                view_state.content_state.take(),
                view_state.active_view.take(),
            ) {
                ThemedTabs::with_content_mut(&mut element, |mut content| {
                    let content = content.downcast::<Passthrough>();
                    ctx.with_id(CONTENT_VIEW_ID, |ctx| {
                        old_view.teardown(&mut old_state, ctx, content);
                    });
                });
            }

            match selected {
                Some(index) => {
                    let view = self.tabs[index].content.clone();
                    let (content, state) =
                        ctx.with_id(CONTENT_VIEW_ID, |ctx| view.build(ctx, app_state));
                    ThemedTabs::set_content(&mut element, content.new_widget.erased());
                    view_state.content_state = Some(state);
                    view_state.active_view = Some(view);
                }
                None => {
                    ThemedTabs::set_content(&mut element, empty_content());
                    view_state.content_state = None;
                    view_state.active_view = None;
                }
            }
        }

        view_state.theme = theme;
        view_state.focus_ring = focus_ring;
        view_state.active_index = selected;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        if let (Some(mut state), Some(view)) = (
            view_state.content_state.take(),
            view_state.active_view.take(),
        ) {
            ThemedTabs::with_content_mut(&mut element, |mut content| {
                let content = content.downcast::<Passthrough>();
                ctx.with_id(CONTENT_VIEW_ID, |ctx| {
                    view.teardown(&mut state, ctx, content);
                });
            });
        }
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_first() {
            Some(CONTENT_VIEW_ID) => {
                if let (Some(view), Some(state)) = (
                    view_state.active_view.as_ref(),
                    view_state.content_state.as_mut(),
                ) {
                    ThemedTabs::with_content_mut(&mut element, |mut content| {
                        let content = content.downcast::<Passthrough>();
                        view.message(state, message, content, app_state)
                    })
                } else {
                    MessageResult::Nop
                }
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<TabSelectionChanged>() {
                Some(changed) if changed.index < self.tabs.len() => match &self.on_change {
                    Some(on_change) => MessageResult::Action(on_change(app_state, changed.index)),
                    None => MessageResult::Nop,
                },
                _ => MessageResult::Nop,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::text;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = TabsTheme::default();
        assert_eq!(theme.background, scheme.surface);
        assert_eq!(theme.divider, scheme.outline_variant);
        assert_eq!(theme.indicator, scheme.primary);
        assert_eq!(theme.tab_colors.background, Color::TRANSPARENT);
        assert_eq!(theme.tab_colors.hovered, scheme.surface_container_high);
        assert_eq!(theme.tab_colors.selected, scheme.surface_container);
        assert_eq!(theme.tab_colors.text, scheme.on_surface_variant);
        assert_eq!(theme.tab_colors.selected_text, scheme.primary);
        assert_eq!(theme.tab_colors.disabled_text, scheme.outline);
        assert_eq!(
            theme.tab_height,
            Length::px(theme.label_style.line_height as f64 + 2.0 * Spacing::default().md)
        );
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = TabsTheme::from_theme_data(&data);
        let text_style = data.text_style(TextVariant::TitleSmall);
        assert_eq!(theme.background, data.color(ColorRole::Surface));
        assert_eq!(theme.divider, data.color(ColorRole::OutlineVariant));
        assert_eq!(theme.indicator, data.color(ColorRole::Primary));
        assert_eq!(
            theme.tab_colors.selected_text,
            data.color(ColorRole::Primary)
        );
        assert_eq!(theme.label_style, text_style);
        assert_eq!(theme.tab_padding_x, Length::px(data.spacing().lg));
        assert_eq!(theme.tab_corner_radius, Length::px(data.radius().md));
        assert_eq!(theme.panel_gap, Length::px(data.spacing().md));
        assert_eq!(
            theme.tab_height,
            Length::px(text_style.line_height as f64 + 2.0 * data.spacing().md)
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<TabsTheme>();
        assert_eq!(theme.background, data.color(ColorRole::Surface));
        assert_eq!(
            theme.tab_colors.selected_text,
            data.color(ColorRole::Primary)
        );
    }

    #[test]
    fn builders_preserve_selection_tabs_and_configuration() {
        let view: TabsView<(), usize> = tabs(
            1,
            vec![tab("One", text("first")), tab("Two", text("second"))],
        )
        .disabled(true)
        .on_change(|state: &mut (), index| {
            *state = ();
            index
        });
        assert_eq!(view.selected, 1);
        assert_eq!(view.tabs.len(), 2);
        assert_eq!(view.tabs[0].label(), &ArcStr::from("One"));
        assert_eq!(view.tabs[1].label(), &ArcStr::from("Two"));
        assert!(view.disabled);
        assert!(view.on_change.is_some());
        assert_eq!(view.normalized_selected(), Some(1));
    }

    #[test]
    fn out_of_bounds_selection_clamps_to_last_tab() {
        let view: TabsView<(), ()> = tabs(
            5,
            vec![tab("One", text("first")), tab("Two", text("second"))],
        );
        assert_eq!(view.normalized_selected(), Some(1));
    }

    #[test]
    fn empty_tabs_normalize_to_no_selection() {
        let view: TabsView<(), ()> = tabs(0, Vec::new());
        assert_eq!(view.normalized_selected(), None);
    }
}
