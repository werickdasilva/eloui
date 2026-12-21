//! Themed radio view.

use std::{marker::PhantomData, sync::Arc};

use super::color::darken;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, TextStyle, TextTheme, TextVariant,
        ThemeData, current_theme, focus_ring, resolve_component,
    },
    widgets::{ButtonStateColors, Radio, RadioToggled, StatefulButtonColors},
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        core::ArcStr,
        layout::Length,
        parley::LineHeight,
        widgets::Flex as FlexWidget,
        widgets::Label as MasonryLabel,
    },
    style::Style,
    view::{AnyFlexChild, CrossAxisAlignment, Flex, FlexExt, FlexSpacer, flex_col, label},
};

/// The theme of [`RadioView`]s.
///
/// A `RadioTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one radio with [`RadioView::theme`]. When no theme is provided, it
/// is derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct RadioTheme {
    /// Colors of the circle while unchecked, per interaction state.
    /// `foreground` is unused while unchecked.
    pub unchecked: StatefulButtonColors,
    /// Colors of the circle while checked, per interaction state.
    /// `foreground` is the dot color.
    pub checked: StatefulButtonColors,
    /// Typography of the label. Its color is used while enabled.
    pub label_style: TextStyle,
    /// Label color while disabled.
    pub label_disabled_color: Color,
    /// Diameter of the radio circle.
    pub size: Length,
    /// Ring width of the circle.
    pub border_width: Length,
    /// Diameter of the inner dot.
    pub dot_size: Length,
    /// Gap between the circle and the label.
    pub gap: Length,
}

impl RadioTheme {
    /// Derives radio colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let disabled = ButtonStateColors::new(
            scheme.surface_container_high,
            scheme.outline_variant,
            scheme.on_surface_variant,
        );
        let hovered_primary = darken(scheme.primary, 0.15);
        let active_primary = darken(scheme.primary, 0.30);

        Self {
            unchecked: StatefulButtonColors::new(
                ButtonStateColors::new(
                    Color::TRANSPARENT,
                    scheme.on_surface_variant,
                    scheme.primary,
                ),
                ButtonStateColors::new(
                    scheme.surface_container_high,
                    scheme.on_surface,
                    scheme.primary,
                ),
                ButtonStateColors::new(
                    scheme.surface_container_high,
                    scheme.primary,
                    scheme.primary,
                ),
                disabled,
            ),
            checked: StatefulButtonColors::new(
                ButtonStateColors::new(Color::TRANSPARENT, scheme.primary, scheme.primary),
                ButtonStateColors::new(
                    scheme.surface_container_high,
                    hovered_primary,
                    hovered_primary,
                ),
                ButtonStateColors::new(
                    scheme.surface_container_high,
                    active_primary,
                    active_primary,
                ),
                disabled,
            ),
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium),
            label_disabled_color: scheme.on_surface_variant,
            size: Length::px(20.0),
            border_width: Length::px(2.0),
            dot_size: Length::px(10.0),
            gap: Length::px(8.0),
        }
    }

    /// Derives radio colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut radio = Self::from_color_scheme(data.color_scheme());
        radio.label_style = data.text_style(TextVariant::BodyMedium);
        radio.gap = Length::px(data.spacing().sm);
        radio
    }
}

impl Default for RadioTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for RadioTheme {}

impl ComponentTheme for RadioTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        RadioTheme::from_theme_data(data)
    }
}

type RadioCallback<State, Action> = Arc<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

/// Creates a themed radio button with the given controlled checked state.
///
/// Set the label with [`RadioView::label`] and handle selection with
/// [`RadioView::on_change`]. Activating the widget requests the checked state
/// `true`; use a group callback to select that option in your app state.
pub fn radio<State: 'static, Action: 'static>(checked: bool) -> RadioView<State, Action> {
    RadioView {
        label: ArcStr::default(),
        checked,
        on_change: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`radio`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct RadioView<State: 'static, Action: 'static> {
    label: ArcStr,
    checked: bool,
    on_change: Option<RadioCallback<State, Action>>,
    disabled: bool,
    theme: Option<RadioTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> RadioView<State, Action> {
    /// Sets the label shown next to the radio button.
    pub fn label(mut self, label: impl Into<ArcStr>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets the callback invoked with the requested checked state when the
    /// radio button is activated.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether the radio button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `RadioTheme` provided in the
    /// environment and over the radio theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: RadioTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> RadioTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn styled_label(
        &self,
        theme: &RadioTheme,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let color = if self.disabled {
            theme.label_disabled_color
        } else {
            theme.label_style.color
        };
        label(self.label.clone())
            .text_size(theme.label_style.font_size)
            .weight(theme.label_style.font_weight)
            .line_height(LineHeight::Absolute(theme.label_style.line_height))
            .letter_spacing(theme.label_style.letter_spacing)
            .color(color)
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0x7c2e_5b91);

/// The resolved state retained by a [`RadioView`] between rebuilds.
pub struct RadioViewState {
    theme: RadioTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for RadioView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for RadioView<State, Action> {
    type Element = Pod<Radio>;
    type ViewState = RadioViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme).build(ctx, app_state)
        });

        let widget = Radio::new(
            label_element.new_widget.erased(),
            theme.unchecked,
            theme.checked,
        )
        .checked(self.checked)
        .label_colors(theme.label_style.color, theme.label_disabled_color)
        .size(theme.size)
        .border_width(theme.border_width)
        .dot_size(theme.dot_size)
        .gap(theme.gap)
        .has_label(!self.label.is_empty())
        .focus_ring(focus_ring)
        .disabled(self.disabled);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, RadioViewState { theme, focus_ring })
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
        let theme_changed = theme != previous_theme;

        if theme_changed {
            Radio::set_state_colors(&mut element, theme.unchecked, theme.checked);
            Radio::set_label_colors(
                &mut element,
                theme.label_style.color,
                theme.label_disabled_color,
            );
            Radio::set_metrics(
                &mut element,
                theme.size,
                theme.border_width,
                theme.dot_size,
                theme.gap,
            );
        }
        if !self.label.is_empty() != !prev.label.is_empty() {
            Radio::set_has_label(&mut element, !self.label.is_empty());
        }
        if focus_ring != view_state.focus_ring {
            Radio::set_focus_ring(&mut element, focus_ring);
        }
        if self.checked != prev.checked {
            Radio::set_checked(&mut element, self.checked);
        }
        if self.disabled != prev.disabled {
            Radio::set_disabled(&mut element, self.disabled);
        }

        let label_view = self.styled_label(&theme);
        let prev_label_view = prev.styled_label(&previous_theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                Radio::label_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
        view_state.focus_ring = focus_ring;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let label_view = self.styled_label(&view_state.theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.teardown(
                &mut label_state,
                ctx,
                Radio::label_mut(&mut element).downcast(),
            );
        });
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
            Some(LABEL_VIEW_ID) => {
                let label_view = self.styled_label(&view_state.theme);
                let mut label_state = ();
                label_view.message(
                    &mut label_state,
                    message,
                    Radio::label_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<RadioToggled>() {
                Some(toggled) => match &self.on_change {
                    Some(on_change) => MessageResult::Action(on_change(app_state, toggled.0)),
                    None => MessageResult::Nop,
                },
                None => MessageResult::Nop,
            },
        }
    }
}

type RadioGroupCallback<State, Action, V> =
    Arc<dyn Fn(&mut State, V) -> Action + Send + Sync>;

/// The flex view produced by [`RadioGroupView`].
type GroupFlex<State, Action> = Flex<Vec<AnyFlexChild<State, Action>>, State, Action>;

/// Creates a vertical group of themed radio buttons bound to `selected`.
///
/// Each `(value, label)` pair becomes one [`RadioView`]; the option whose
/// value equals `selected` is checked. Activating an option invokes
/// [`RadioGroupView::on_change`] with its value, so a single callback can
/// store the selection — typically a field or enum variant — in the app
/// state.
///
/// This is equivalent to stacking one [`radio`] per option with a shared
/// `checked == value` comparison and per-option callbacks, without the
/// boilerplate.
pub fn radio_group<State: 'static, Action: 'static, V, S>(
    selected: V,
    options: impl IntoIterator<Item = (V, S)>,
) -> RadioGroupView<State, Action, V>
where
    V: Clone + PartialEq + 'static,
    S: Into<ArcStr>,
{
    RadioGroupView {
        selected,
        options: options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect(),
        on_change: None,
        disabled: false,
        gap: None,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`radio_group`].
///
/// Renders as a vertical [`flex_col`] of [`RadioView`]s. Because its element
/// is a regular widget pod, it can be nested inside other layouts like any
/// other view.
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct RadioGroupView<State: 'static, Action: 'static, V: 'static> {
    selected: V,
    options: Vec<(V, ArcStr)>,
    on_change: Option<RadioGroupCallback<State, Action, V>>,
    disabled: bool,
    gap: Option<Length>,
    theme: Option<RadioTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static>
    RadioGroupView<State, Action, V>
{
    /// Sets the callback invoked with an option's value when it is
    /// activated.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, V) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether every option in the group is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the gap between options.
    ///
    /// When unset, the gap comes from the active theme's `spacing.sm`,
    /// falling back to 8px.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Sets a per-instance theme override applied to every option.
    ///
    /// This takes precedence over a `RadioTheme` provided in the
    /// environment and over the radio theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: RadioTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// The resolved vertical spacing between options.
    fn resolve_gap(&self, ctx: &mut ViewCtx) -> Length {
        self.gap
            .or_else(|| current_theme(ctx).map(|theme| Length::px(theme.spacing().sm)))
            .unwrap_or(Length::px(8.0))
    }
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static>
    RadioGroupView<State, Action, V>
{
    /// Builds the inner flex of radio views for the current options.
    ///
    /// Spacers are interleaved between the options rather than using
    /// [`Flex::gap`], which wraps the view in a property type and would hide
    /// the concrete element type needed by [`View`].
    fn content_view(&self, gap: Length) -> GroupFlex<State, Action> {
        let mut children = Vec::with_capacity(self.options.len() * 2);
        for (index, (value, label)) in self.options.iter().enumerate() {
            if index > 0 {
                children.push(AnyFlexChild::Spacer(FlexSpacer::Fixed(gap)));
            }
            let mut view = radio::<State, Action>(*value == self.selected)
                .label(label.clone())
                .disabled(self.disabled);
            if let Some(theme) = &self.theme {
                view = view.theme(theme.clone());
            }
            if let Some(on_change) = &self.on_change {
                let on_change = on_change.clone();
                let value = value.clone();
                view = view.on_change(move |state, _checked| on_change(state, value.clone()));
            }
            children.push(view.into_any_flex());
        }

        flex_col(children).cross_axis_alignment(CrossAxisAlignment::Start)
    }
}

/// The resolved state retained by a [`RadioGroupView`] between rebuilds.
pub struct RadioGroupViewState<State: 'static, Action: 'static> {
    gap: Length,
    inner: <GroupFlex<State, Action> as View<State, Action, ViewCtx>>::ViewState,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static> ViewMarker
    for RadioGroupView<State, Action, V>
{
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + Send + Sync + 'static>
    View<State, Action, ViewCtx> for RadioGroupView<State, Action, V>
{
    type Element = Pod<FlexWidget>;
    type ViewState = RadioGroupViewState<State, Action>;

    fn build(
        &self,
        ctx: &mut ViewCtx,
        app_state: &mut State,
    ) -> (Self::Element, Self::ViewState) {
        let gap = self.resolve_gap(ctx);
        let (element, inner) = self.content_view(gap).build(ctx, app_state);
        (element, RadioGroupViewState { gap, inner })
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
        self.content_view(view_state.gap)
            .message(&mut view_state.inner, message_ctx, element, app_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = RadioTheme::default();
        assert_eq!(theme.unchecked.normal.background, Color::TRANSPARENT);
        assert_eq!(theme.unchecked.normal.border, scheme.on_surface_variant);
        assert_eq!(theme.checked.normal.background, Color::TRANSPARENT);
        assert_eq!(theme.checked.normal.border, scheme.primary);
        assert_eq!(theme.checked.normal.foreground, scheme.primary);
        assert_eq!(
            theme.label_style,
            TextTheme::from_color_scheme(&scheme).style(TextVariant::BodyMedium)
        );
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = RadioTheme::from_theme_data(&data);
        assert_eq!(theme.checked.normal.border, data.color(ColorRole::Primary));
        assert_eq!(
            theme.checked.normal.foreground,
            data.color(ColorRole::Primary)
        );
        assert_eq!(theme.label_style, data.text_style(TextVariant::BodyMedium));
        assert_eq!(theme.gap, Length::px(data.spacing().sm));
    }

    #[test]
    fn interaction_and_disabled_states_differ() {
        let theme = RadioTheme::default();
        assert_ne!(
            theme.unchecked.normal.border,
            theme.unchecked.hovered.border
        );
        assert_ne!(
            theme.unchecked.hovered.border,
            theme.unchecked.active.border
        );
        assert_ne!(theme.checked.normal.border, theme.checked.hovered.border);
        assert_ne!(theme.checked.hovered.border, theme.checked.active.border);
        assert_ne!(theme.checked.disabled.border, theme.checked.normal.border);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let radio = data.component::<RadioTheme>();
        assert_eq!(radio.checked.normal.border, data.color(ColorRole::Primary));
        assert_eq!(radio.label_style, data.text_style(TextVariant::BodyMedium));
    }

    #[test]
    fn radio_group_builder_preserves_values() {
        let view: RadioGroupView<(), (), i32> = radio_group(
            2,
            [(1, "One"), (2, "Two"), (3, "Three")],
        )
        .disabled(true)
        .gap(Length::px(12.0));

        assert_eq!(view.selected, 2);
        assert_eq!(view.options.len(), 3);
        assert_eq!(&*view.options[1].1, "Two");
        assert!(view.disabled);
        assert_eq!(view.gap, Some(Length::px(12.0)));
        assert!(view.on_change.is_none());
        assert!(view.theme.is_none());
    }
}
