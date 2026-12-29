//! Themed button groups for single and multi selection.

use std::{marker::PhantomData, sync::Arc};

use super::button::ButtonSize;
use super::toggle_button::{ToggleButtonTheme, toggle_button};
use eloui_theme::current_theme;
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{core::ArcStr, layout::Length, widgets::Flex as FlexWidget},
    view::{AnyFlexChild, CrossAxisAlignment, Flex, FlexExt, FlexSpacer, flex_col, flex_row},
};

/// Layout direction of a button group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonGroupOrientation {
    /// Lay the buttons out in a horizontal row.
    #[default]
    Horizontal,
    /// Lay the buttons out in a vertical column.
    Vertical,
}

type GroupFlex<State, Action> = Flex<Vec<AnyFlexChild<State, Action>>, State, Action>;
type GroupViewState<State, Action> =
    <GroupFlex<State, Action> as View<State, Action, ViewCtx>>::ViewState;
type ToggleFn<State, Action, V> = dyn Fn(&mut State, usize, &V, bool) -> Action + Send + Sync;

fn is_single_selected<V: PartialEq>(selected: &V, value: &V) -> bool {
    selected == value
}

fn is_multi_selected<V: PartialEq>(selected: &[V], value: &V) -> bool {
    selected.contains(value)
}

fn default_gap(ctx: &mut ViewCtx) -> Length {
    current_theme(ctx)
        .map(|theme| Length::px(theme.spacing().xs))
        .unwrap_or(Length::px(4.0))
}

/// Parameters shared by single- and multi-selection button groups.
struct GroupSpec<'a, State: 'static, Action: 'static, V: 'static> {
    options: &'a [(V, ArcStr)],
    is_selected: &'a dyn Fn(usize, &V) -> bool,
    on_toggle: Option<&'a Arc<ToggleFn<State, Action, V>>>,
    disabled: bool,
    orientation: ButtonGroupOrientation,
    size: ButtonSize,
    gap: Length,
    theme: Option<&'a ToggleButtonTheme>,
}

impl<State: 'static, Action: 'static, V: Clone + Send + Sync + 'static>
    GroupSpec<'_, State, Action, V>
{
    /// Builds the flex of themed toggle buttons for this group.
    fn flex(&self) -> GroupFlex<State, Action> {
        let mut children = Vec::with_capacity(self.options.len().saturating_mul(2));
        for (index, (value, label)) in self.options.iter().enumerate() {
            if index > 0 {
                children.push(AnyFlexChild::Spacer(FlexSpacer::Fixed(self.gap)));
            }
            let mut view =
                toggle_button::<State, Action>(label.clone(), (self.is_selected)(index, value))
                    .size(self.size)
                    .disabled(self.disabled);
            if let Some(theme) = self.theme {
                view = view.theme(theme.clone());
            }
            if let Some(on_toggle) = self.on_toggle {
                let on_toggle = on_toggle.clone();
                let value = value.clone();
                view = view.on_change(move |state, target| on_toggle(state, index, &value, target));
            }
            children.push(view.into_any_flex());
        }

        let flex = match self.orientation {
            ButtonGroupOrientation::Horizontal => flex_row(children),
            ButtonGroupOrientation::Vertical => flex_col(children),
        };
        flex.cross_axis_alignment(CrossAxisAlignment::Center)
    }
}

/// Creates a horizontal group of themed toggle buttons with single selection.
///
/// The option whose value equals `selected` is selected. Activating another
/// option invokes [`ButtonGroupView::on_change`] with its value; the parent is
/// expected to update its state and pass the new selection back in.
pub fn button_group<State: 'static, Action: 'static, V, S>(
    selected: V,
    options: impl IntoIterator<Item = (V, S)>,
) -> ButtonGroupView<State, Action, V>
where
    V: Clone + PartialEq + 'static,
    S: Into<ArcStr>,
{
    ButtonGroupView {
        selected,
        options: options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect(),
        on_change: None,
        disabled: false,
        orientation: ButtonGroupOrientation::default(),
        size: ButtonSize::default(),
        gap: None,
        theme: None,
        phantom: PhantomData,
    }
}

type SingleChange<State, Action, V> = Arc<dyn Fn(&mut State, V) -> Action + Send + Sync>;

/// The [`View`] created by [`button_group`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ButtonGroupView<State: 'static, Action: 'static, V: 'static> {
    selected: V,
    options: Vec<(V, ArcStr)>,
    on_change: Option<SingleChange<State, Action, V>>,
    disabled: bool,
    orientation: ButtonGroupOrientation,
    size: ButtonSize,
    gap: Option<Length>,
    theme: Option<ToggleButtonTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static>
    ButtonGroupView<State, Action, V>
{
    /// Sets the callback invoked with the activated option's value.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, V) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether every button in the group is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the layout direction of the group.
    pub fn orientation(mut self, orientation: ButtonGroupOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Lays the buttons out in a horizontal row.
    pub fn horizontal(self) -> Self {
        self.orientation(ButtonGroupOrientation::Horizontal)
    }

    /// Lays the buttons out in a vertical column.
    pub fn vertical(self) -> Self {
        self.orientation(ButtonGroupOrientation::Vertical)
    }

    /// Sets the size of every button in the group.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Uses the small size preset for every button.
    pub fn small(self) -> Self {
        self.size(ButtonSize::Small)
    }

    /// Uses the medium size preset for every button.
    pub fn medium(self) -> Self {
        self.size(ButtonSize::Medium)
    }

    /// Uses the large size preset for every button.
    pub fn large(self) -> Self {
        self.size(ButtonSize::Large)
    }

    /// Sets the gap between buttons.
    ///
    /// When unset, the gap comes from the active theme's `spacing.xs`,
    /// falling back to 4px.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Sets a per-instance theme override applied to every button.
    pub fn theme(mut self, theme: ToggleButtonTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_gap(&self, ctx: &mut ViewCtx) -> Length {
        self.gap.unwrap_or_else(|| default_gap(ctx))
    }

    fn toggle_callback(&self) -> Option<Arc<ToggleFn<State, Action, V>>> {
        self.on_change.as_ref().map(|on_change| {
            let on_change = on_change.clone();
            Arc::new(
                move |state: &mut State, _index: usize, value: &V, _target: bool| {
                    on_change(state, value.clone())
                },
            ) as Arc<ToggleFn<State, Action, V>>
        })
    }

    fn content_view(&self, gap: Length) -> GroupFlex<State, Action> {
        GroupSpec {
            options: &self.options,
            is_selected: &|_, value| is_single_selected(&self.selected, value),
            on_toggle: self.toggle_callback().as_ref(),
            disabled: self.disabled,
            orientation: self.orientation,
            size: self.size,
            gap,
            theme: self.theme.as_ref(),
        }
        .flex()
    }
}

/// The resolved state retained by a [`ButtonGroupView`] between rebuilds.
pub struct ButtonGroupViewState<State: 'static, Action: 'static> {
    gap: Length,
    inner: GroupViewState<State, Action>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static> ViewMarker
    for ButtonGroupView<State, Action, V>
{
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static>
    View<State, Action, ViewCtx> for ButtonGroupView<State, Action, V>
{
    type Element = Pod<FlexWidget>;
    type ViewState = ButtonGroupViewState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let gap = self.resolve_gap(ctx);
        let (element, inner) = self.content_view(gap).build(ctx, app_state);
        (element, ButtonGroupViewState { gap, inner })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let gap = self.resolve_gap(ctx);
        let inner = self.content_view(gap);
        let prev_inner = prev.content_view(view_state.gap);
        inner.rebuild(&prev_inner, &mut view_state.inner, ctx, element, app_state);
        view_state.gap = gap;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.content_view(view_state.gap)
            .teardown(&mut view_state.inner, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message_ctx: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.content_view(view_state.gap).message(
            &mut view_state.inner,
            message_ctx,
            element,
            app_state,
        )
    }
}

/// Creates a horizontal group of themed toggle buttons with multi selection.
///
/// Options whose values appear in `selected` are selected. Activating an
/// option invokes [`ToggleButtonGroupView::on_change`] with its value and the
/// target selected state; the parent is expected to update its collection and
/// pass it back in.
pub fn toggle_button_group<State: 'static, Action: 'static, V, S>(
    selected: impl IntoIterator<Item = V>,
    options: impl IntoIterator<Item = (V, S)>,
) -> ToggleButtonGroupView<State, Action, V>
where
    V: Clone + PartialEq + 'static,
    S: Into<ArcStr>,
{
    ToggleButtonGroupView {
        selected: selected.into_iter().collect(),
        options: options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect(),
        on_change: None,
        disabled: false,
        orientation: ButtonGroupOrientation::default(),
        size: ButtonSize::default(),
        gap: None,
        theme: None,
        phantom: PhantomData,
    }
}

type MultiChange<State, Action, V> = Arc<dyn Fn(&mut State, V, bool) -> Action + Send + Sync>;

/// The [`View`] created by [`toggle_button_group`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ToggleButtonGroupView<State: 'static, Action: 'static, V: 'static> {
    selected: Vec<V>,
    options: Vec<(V, ArcStr)>,
    on_change: Option<MultiChange<State, Action, V>>,
    disabled: bool,
    orientation: ButtonGroupOrientation,
    size: ButtonSize,
    gap: Option<Length>,
    theme: Option<ToggleButtonTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static>
    ToggleButtonGroupView<State, Action, V>
{
    /// Sets the callback invoked with the activated option's value and its
    /// target selected state.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, V, bool) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether every button in the group is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the layout direction of the group.
    pub fn orientation(mut self, orientation: ButtonGroupOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Lays the buttons out in a horizontal row.
    pub fn horizontal(self) -> Self {
        self.orientation(ButtonGroupOrientation::Horizontal)
    }

    /// Lays the buttons out in a vertical column.
    pub fn vertical(self) -> Self {
        self.orientation(ButtonGroupOrientation::Vertical)
    }

    /// Sets the size of every button in the group.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Uses the small size preset for every button.
    pub fn small(self) -> Self {
        self.size(ButtonSize::Small)
    }

    /// Uses the medium size preset for every button.
    pub fn medium(self) -> Self {
        self.size(ButtonSize::Medium)
    }

    /// Uses the large size preset for every button.
    pub fn large(self) -> Self {
        self.size(ButtonSize::Large)
    }

    /// Sets the gap between buttons.
    ///
    /// When unset, the gap comes from the active theme's `spacing.xs`,
    /// falling back to 4px.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Sets a per-instance theme override applied to every button.
    pub fn theme(mut self, theme: ToggleButtonTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_gap(&self, ctx: &mut ViewCtx) -> Length {
        self.gap.unwrap_or_else(|| default_gap(ctx))
    }

    fn toggle_callback(&self) -> Option<Arc<ToggleFn<State, Action, V>>> {
        self.on_change.as_ref().map(|on_change| {
            let on_change = on_change.clone();
            Arc::new(
                move |state: &mut State, _index: usize, value: &V, target: bool| {
                    on_change(state, value.clone(), target)
                },
            ) as Arc<ToggleFn<State, Action, V>>
        })
    }

    fn content_view(&self, gap: Length) -> GroupFlex<State, Action> {
        GroupSpec {
            options: &self.options,
            is_selected: &|_, value| is_multi_selected(&self.selected, value),
            on_toggle: self.toggle_callback().as_ref(),
            disabled: self.disabled,
            orientation: self.orientation,
            size: self.size,
            gap,
            theme: self.theme.as_ref(),
        }
        .flex()
    }
}

/// The resolved state retained by a [`ToggleButtonGroupView`] between rebuilds.
pub struct ToggleButtonGroupViewState<State: 'static, Action: 'static> {
    gap: Length,
    inner: GroupViewState<State, Action>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static> ViewMarker
    for ToggleButtonGroupView<State, Action, V>
{
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static>
    View<State, Action, ViewCtx> for ToggleButtonGroupView<State, Action, V>
{
    type Element = Pod<FlexWidget>;
    type ViewState = ToggleButtonGroupViewState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let gap = self.resolve_gap(ctx);
        let (element, inner) = self.content_view(gap).build(ctx, app_state);
        (element, ToggleButtonGroupViewState { gap, inner })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let gap = self.resolve_gap(ctx);
        let inner = self.content_view(gap);
        let prev_inner = prev.content_view(view_state.gap);
        inner.rebuild(&prev_inner, &mut view_state.inner, ctx, element, app_state);
        view_state.gap = gap;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.content_view(view_state.gap)
            .teardown(&mut view_state.inner, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message_ctx: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.content_view(view_state.gap).message(
            &mut view_state.inner,
            message_ctx,
            element,
            app_state,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_selection_matches_selected_value() {
        assert!(!is_single_selected(&"b", &"a"));
        assert!(is_single_selected(&"b", &"b"));
    }

    #[test]
    fn multi_selection_matches_selected_values() {
        let selected = ["a", "c"];
        assert!(is_multi_selected(&selected, &"a"));
        assert!(!is_multi_selected(&selected, &"b"));
        assert!(is_multi_selected(&selected, &"c"));
    }

    #[test]
    fn orientations_and_gaps_are_configurable() {
        let single = button_group::<(), (), u8, &'static str>(1, [(0, "Zero"), (1, "One")])
            .vertical()
            .gap(Length::px(2.0));
        assert_eq!(single.orientation, ButtonGroupOrientation::Vertical);
        assert_eq!(single.gap, Some(Length::px(2.0)));

        let multi = toggle_button_group::<(), (), u8, &'static str>([0], [(0, "Zero"), (1, "One")])
            .small()
            .horizontal();
        assert_eq!(multi.orientation, ButtonGroupOrientation::Horizontal);
        assert_eq!(multi.size, ButtonSize::Small);
    }
}
