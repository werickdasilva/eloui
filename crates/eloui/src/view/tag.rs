//! Themed tag view.

use std::{any::Any, marker::PhantomData, sync::Arc};

use super::color::darken;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, Radius, Spacing, TextStyle, TextTheme,
        TextVariant, ThemeData, focus_ring, resolve_component,
    },
    widgets::{ButtonStateColors, StatefulButtonColors, Tag as LowLevelTag, TagAction},
};
use xilem::{
    AnyWidgetView, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        core::{ArcStr, Widget, WidgetMut},
        layout::Length,
        parley::LineHeight,
        widgets::{Label as MasonryLabel, Passthrough},
    },
    style::{Padding, Style},
    view::label,
};

/// The theme of [`TagView`]s.
///
/// A `TagTheme` can be provided to a subtree with Xilem's `provides`, or set
/// on one tag with [`TagView::theme`]. When no theme is provided, it is
/// derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct TagTheme {
    /// Colors while the tag is not selected, per interaction state.
    pub colors: StatefulButtonColors,
    /// Colors while the tag is selected, per interaction state.
    pub selected_colors: StatefulButtonColors,
    /// Tag typography. The state foreground color overrides its color.
    pub label_style: TextStyle,
    /// Padding between the tag border and its label/close area.
    pub padding: Padding,
    /// Corner radius of the tag.
    pub corner_radius: Length,
    /// Border width of the tag.
    pub border_width: Length,
    /// Gap between an optional leading icon and the label.
    pub icon_gap: Length,
    /// Width reserved for the trailing close affordance when closable.
    pub close_zone: Length,
}

impl TagTheme {
    /// Derives tag colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let radius = Radius::default();
        let disabled = ButtonStateColors::new(
            scheme.surface_variant,
            scheme.outline_variant,
            scheme.on_surface_variant,
        );

        Self {
            colors: StatefulButtonColors::new(
                ButtonStateColors::new(
                    scheme.secondary_container,
                    scheme.outline_variant,
                    scheme.on_secondary_container,
                ),
                ButtonStateColors::new(
                    darken(scheme.secondary_container, 0.04),
                    scheme.outline,
                    scheme.on_secondary_container,
                ),
                ButtonStateColors::new(
                    darken(scheme.secondary_container, 0.08),
                    scheme.secondary,
                    scheme.on_secondary_container,
                ),
                disabled,
            ),
            selected_colors: StatefulButtonColors::new(
                ButtonStateColors::new(
                    scheme.primary_container,
                    scheme.primary,
                    scheme.on_primary_container,
                ),
                ButtonStateColors::new(
                    darken(scheme.primary_container, 0.04),
                    scheme.primary,
                    scheme.on_primary_container,
                ),
                ButtonStateColors::new(
                    darken(scheme.primary_container, 0.08),
                    scheme.primary,
                    scheme.on_primary_container,
                ),
                disabled,
            ),
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::LabelMedium),
            padding: Padding::from_vh(Length::px(spacing.xs), Length::px(spacing.sm)),
            corner_radius: Length::px(radius.md),
            border_width: Length::px(1.0),
            icon_gap: Length::px(spacing.xs),
            close_zone: Length::px(spacing.lg),
        }
    }

    /// Derives tag colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut tag = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        tag.label_style = data.text_style(TextVariant::LabelMedium);
        tag.padding = Padding::from_vh(Length::px(spacing.xs), Length::px(spacing.sm));
        tag.corner_radius = Length::px(radius.md);
        tag.icon_gap = Length::px(spacing.xs);
        tag.close_zone = Length::px(spacing.lg);
        tag
    }
}

impl Default for TagTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for TagTheme {}

impl ComponentTheme for TagTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        TagTheme::from_theme_data(data)
    }
}

type TagCallback<State, Action> = Arc<dyn Fn(&mut State) -> Action + Send + Sync>;

/// Creates a themed, interactive tag with a short text label.
///
/// Use [`TagView::selected`] for a controlled selected state,
/// [`TagView::icon`] for an optional leading icon, [`TagView::closable`] with
/// [`TagView::on_close`] for a trailing close affordance,
/// [`TagView::on_click`] for body activation and [`TagView::theme`] to override
/// the ambient theme.
pub fn tag<State: 'static, Action: 'static>(text: impl Into<ArcStr>) -> TagView<State, Action> {
    TagView {
        text: text.into(),
        icon: None,
        selected: false,
        closable: false,
        on_click: None,
        on_close: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`tag`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct TagView<State: 'static, Action: 'static> {
    text: ArcStr,
    icon: Option<Arc<AnyWidgetView<State, Action>>>,
    selected: bool,
    closable: bool,
    on_click: Option<TagCallback<State, Action>>,
    on_close: Option<TagCallback<State, Action>>,
    disabled: bool,
    theme: Option<TagTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> TagView<State, Action> {
    /// Sets whether the tag is selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets an optional leading icon view shown before the label.
    ///
    /// The icon keeps its own color and size. For a consistent look, style it
    /// to match the tag's foreground color for the current state.
    pub fn icon(mut self, icon: impl WidgetView<State, Action>) -> Self {
        self.icon = Some(Arc::from(icon.boxed()));
        self
    }

    /// Shows a trailing close affordance that emits close actions.
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// Sets the callback invoked when the tag body is activated.
    pub fn on_click(
        mut self,
        on_click: impl Fn(&mut State) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_click = Some(Arc::new(on_click));
        self
    }

    /// Sets the callback invoked when the close affordance is activated.
    pub fn on_close(
        mut self,
        on_close: impl Fn(&mut State) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_close = Some(Arc::new(on_close));
        self
    }

    /// Sets whether the tag is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    pub fn theme(mut self, theme: TagTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> TagTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn initial_content_color(&self, theme: &TagTheme) -> Color {
        let colors = if self.selected {
            theme.selected_colors
        } else {
            theme.colors
        };
        if self.disabled {
            colors.disabled.foreground
        } else {
            colors.normal.foreground
        }
    }

    fn styled_label(
        &self,
        theme: &TagTheme,
        color: Color,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let style = theme.label_style;
        label(self.text.clone())
            .text_size(style.font_size)
            .weight(style.font_weight)
            .line_height(LineHeight::Absolute(style.line_height))
            .letter_spacing(style.letter_spacing)
            .color(color)
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0x7a63_c0de);
const ICON_VIEW_ID: ViewId = ViewId::new(0x7a63_c0df);

/// The resolved state retained by a [`TagView`] between rebuilds.
pub struct TagViewState {
    theme: TagTheme,
    focus_ring: FocusRing,
    icon_state: Option<Box<dyn Any>>,
}

fn rebuild_icon_inner<V, State: 'static, Action: 'static>(
    current: &V,
    prev: &V,
    state_any: &mut Box<dyn Any>,
    ctx: &mut ViewCtx,
    mut child: WidgetMut<'_, dyn Widget>,
    app_state: &mut State,
) where
    V: View<State, Action, ViewCtx, Element = Pod<Passthrough>> + ?Sized,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        current.rebuild(
            prev,
            inner_state,
            ctx,
            child.downcast::<Passthrough>(),
            app_state,
        );
    } else {
        let (_, mut fresh_state) = current.build(ctx, app_state);
        current.rebuild(
            prev,
            &mut fresh_state,
            ctx,
            child.downcast::<Passthrough>(),
            app_state,
        );
        *state_any = Box::new(fresh_state);
    }
}

fn teardown_icon_inner<V, State: 'static, Action: 'static>(
    view: &V,
    state_any: &mut Box<dyn Any>,
    ctx: &mut ViewCtx,
    mut child: WidgetMut<'_, dyn Widget>,
) where
    V: View<State, Action, ViewCtx, Element = Pod<Passthrough>> + ?Sized,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        view.teardown(inner_state, ctx, child.downcast::<Passthrough>());
    }
}

fn message_icon_inner<V, State: 'static, Action: 'static>(
    view: &V,
    state_any: &mut Box<dyn Any>,
    message: &mut MessageCtx,
    mut child: WidgetMut<'_, dyn Widget>,
    app_state: &mut State,
) -> MessageResult<Action>
where
    V: View<State, Action, ViewCtx, Element = Pod<Passthrough>> + ?Sized,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        view.message(
            inner_state,
            message,
            child.downcast::<Passthrough>(),
            app_state,
        )
    } else {
        MessageResult::Nop
    }
}

impl<State: 'static, Action: 'static> ViewMarker for TagView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for TagView<State, Action> {
    type Element = Pod<LowLevelTag>;
    type ViewState = TagViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let color = self.initial_content_color(&theme);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme, color).build(ctx, app_state)
        });

        let mut widget = LowLevelTag::new(
            label_element.new_widget.erased(),
            theme.colors,
            theme.selected_colors,
        )
        .selected(self.selected)
        .corner_radius(theme.corner_radius)
        .border_width(theme.border_width)
        .icon_gap(theme.icon_gap)
        .close_zone(if self.closable {
            theme.close_zone
        } else {
            Length::ZERO
        })
        .focus_ring(focus_ring)
        .disabled(self.disabled);

        let icon_state: Option<Box<dyn Any>> = match &self.icon {
            Some(icon) => {
                let (icon_element, icon_state) =
                    ctx.with_id(ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                widget = widget.icon(icon_element.new_widget.erased());
                Some(Box::new(icon_state))
            }
            None => None,
        };

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod.new_widget.properties.insert(theme.padding);
            pod
        });

        (
            element,
            TagViewState {
                theme,
                focus_ring,
                icon_state,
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
        let theme_changed = theme != previous_theme;

        if theme_changed {
            LowLevelTag::set_colors(&mut element, theme.colors, theme.selected_colors);
            LowLevelTag::set_metrics(&mut element, theme.corner_radius, theme.border_width);
            LowLevelTag::set_icon_gap(&mut element, theme.icon_gap);
            if theme.padding != previous_theme.padding {
                element.insert_prop(theme.padding);
            }
        }
        if focus_ring != view_state.focus_ring {
            LowLevelTag::set_focus_ring(&mut element, focus_ring);
        }
        if self.selected != prev.selected {
            LowLevelTag::set_selected(&mut element, self.selected);
        }
        if self.disabled != prev.disabled {
            LowLevelTag::set_disabled(&mut element, self.disabled);
        }
        if theme_changed || self.closable != prev.closable {
            LowLevelTag::set_close_zone(
                &mut element,
                if self.closable {
                    theme.close_zone
                } else {
                    Length::ZERO
                },
            );
        }

        let color = self.initial_content_color(&theme);
        let label_view = self.styled_label(&theme, color);
        let prev_label_view =
            prev.styled_label(&previous_theme, prev.initial_content_color(&previous_theme));
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                LowLevelTag::content_mut(&mut element).downcast(),
                app_state,
            );
        });

        match (&self.icon, &prev.icon) {
            (Some(icon), Some(prev_icon)) => {
                let mut icon_state = view_state
                    .icon_state
                    .take()
                    .expect("tag icon state missing");
                let child = LowLevelTag::icon_mut(&mut element).expect("tag icon child missing");
                ctx.with_id(ICON_VIEW_ID, |ctx| {
                    rebuild_icon_inner(
                        &**icon,
                        &**prev_icon,
                        &mut icon_state,
                        ctx,
                        child,
                        app_state,
                    );
                });
                view_state.icon_state = Some(icon_state);
            }
            (Some(icon), None) => {
                let (icon_element, icon_state) =
                    ctx.with_id(ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                LowLevelTag::set_icon(&mut element, icon_element.new_widget.erased());
                view_state.icon_state = Some(Box::new(icon_state));
            }
            (None, Some(prev_icon)) => {
                if let Some(mut icon_state) = view_state.icon_state.take() {
                    let child =
                        LowLevelTag::icon_mut(&mut element).expect("tag icon child missing");
                    ctx.with_id(ICON_VIEW_ID, |ctx| {
                        teardown_icon_inner(&**prev_icon, &mut icon_state, ctx, child);
                    });
                }
                LowLevelTag::remove_icon(&mut element);
            }
            (None, None) => {}
        }

        view_state.theme = theme;
        view_state.focus_ring = focus_ring;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let color = self.initial_content_color(&view_state.theme);
        let label_view = self.styled_label(&view_state.theme, color);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.teardown(
                &mut label_state,
                ctx,
                LowLevelTag::content_mut(&mut element).downcast(),
            );
        });
        if let Some(icon) = &self.icon
            && let Some(mut icon_state) = view_state.icon_state.take()
        {
            let child = LowLevelTag::icon_mut(&mut element).expect("tag icon child missing");
            ctx.with_id(ICON_VIEW_ID, |ctx| {
                teardown_icon_inner(&**icon, &mut icon_state, ctx, child);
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
            Some(LABEL_VIEW_ID) => {
                let color = self.initial_content_color(&view_state.theme);
                let label_view = self.styled_label(&view_state.theme, color);
                let mut label_state = ();
                label_view.message(
                    &mut label_state,
                    message,
                    LowLevelTag::content_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(ICON_VIEW_ID) => {
                let Some(icon) = &self.icon else {
                    return MessageResult::Nop;
                };
                let Some(icon_state) = view_state.icon_state.as_mut() else {
                    return MessageResult::Nop;
                };
                let child = LowLevelTag::icon_mut(&mut element).expect("tag icon child missing");
                message_icon_inner(&**icon, icon_state, message, child, app_state)
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<TagAction>().as_deref() {
                Some(TagAction::Click) => match &self.on_click {
                    Some(on_click) => MessageResult::Action((on_click)(app_state)),
                    None => MessageResult::Nop,
                },
                Some(TagAction::Close) => match &self.on_close {
                    Some(on_close) => MessageResult::Action((on_close)(app_state)),
                    None => MessageResult::Nop,
                },
                None => MessageResult::Nop,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = TagTheme::default();
        assert_eq!(theme.colors.normal.background, scheme.secondary_container);
        assert_eq!(theme.colors.normal.border, scheme.outline_variant);
        assert_eq!(
            theme.colors.normal.foreground,
            scheme.on_secondary_container
        );
        assert_eq!(
            theme.selected_colors.normal.background,
            scheme.primary_container
        );
        assert_eq!(theme.selected_colors.normal.border, scheme.primary);
        assert_eq!(
            theme.selected_colors.normal.foreground,
            scheme.on_primary_container
        );
        assert_eq!(theme.colors.disabled.background, scheme.surface_variant);
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = TagTheme::from_theme_data(&data);
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
        assert_eq!(
            theme.selected_colors.normal.background,
            data.color(ColorRole::PrimaryContainer)
        );
        assert_eq!(
            theme.colors.normal.background,
            data.color(ColorRole::SecondaryContainer)
        );
        assert_eq!(
            theme.padding,
            Padding::from_vh(Length::px(data.spacing().xs), Length::px(data.spacing().sm))
        );
        assert_eq!(theme.corner_radius, Length::px(data.radius().md));
        assert_eq!(theme.icon_gap, Length::px(data.spacing().xs));
        assert_eq!(theme.close_zone, Length::px(data.spacing().lg));
    }

    #[test]
    fn tag_defaults_to_no_icon() {
        let view: TagView<(), ()> = tag("Rust");
        assert!(view.icon.is_none());
        assert_eq!(
            TagTheme::default().icon_gap,
            Length::px(Spacing::default().xs)
        );
    }

    #[test]
    fn tag_icon_builder_preserves_value() {
        let view: TagView<(), ()> = tag("Rust").icon(label("icon"));
        assert!(view.icon.is_some());
    }

    #[test]
    fn selected_colors_differ_from_unselected_colors() {
        let theme = TagTheme::default();
        assert_ne!(theme.colors, theme.selected_colors);
        assert_ne!(
            theme.colors.normal.background,
            theme.colors.hovered.background
        );
        assert_ne!(
            theme.colors.hovered.background,
            theme.colors.active.background
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<TagTheme>();
        assert_eq!(
            theme.selected_colors.normal.background,
            data.color(ColorRole::PrimaryContainer)
        );
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
    }
}
