//! Themed badge view.

use std::{any::Any, marker::PhantomData, sync::Arc};

pub use crate::widgets::BadgeColors;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
        ThemeData, resolve_component,
    },
    widgets::Badge as LowLevelBadge,
};
use xilem::{
    AnyWidgetView, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        core::{ArcStr, Widget, WidgetMut},
        layout::Length,
        parley::LineHeight,
        properties::Padding,
        widgets::{Label as MasonryLabel, Passthrough},
    },
    style::Style,
    view::label,
};

/// The semantic variant of a [`BadgeView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    /// Filled badge using the theme's `primary` role.
    #[default]
    Primary,
    /// Filled badge using the theme's `secondary` role.
    Secondary,
    /// Filled badge using the theme's `success` role.
    Success,
    /// Filled badge using the theme's `warning` role.
    Warning,
    /// Filled badge using the theme's `error` role.
    Danger,
    /// Transparent badge with an outline border.
    Outline,
}

impl BadgeVariant {
    fn colors(self, theme: &BadgeTheme) -> BadgeColors {
        match self {
            Self::Primary => theme.primary,
            Self::Secondary => theme.secondary,
            Self::Success => theme.success,
            Self::Warning => theme.warning,
            Self::Danger => theme.danger,
            Self::Outline => theme.outline,
        }
    }
}

/// The theme of [`BadgeView`]s.
///
/// A `BadgeTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one badge with [`BadgeView::theme`]. When no theme is provided, it
/// is derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct BadgeTheme {
    /// Colors of [`BadgeVariant::Primary`] badges.
    pub primary: BadgeColors,
    /// Colors of [`BadgeVariant::Secondary`] badges.
    pub secondary: BadgeColors,
    /// Colors of [`BadgeVariant::Success`] badges.
    pub success: BadgeColors,
    /// Colors of [`BadgeVariant::Warning`] badges.
    pub warning: BadgeColors,
    /// Colors of [`BadgeVariant::Danger`] badges.
    pub danger: BadgeColors,
    /// Colors of [`BadgeVariant::Outline`] badges.
    pub outline: BadgeColors,
    /// Badge typography. The variant foreground color overrides its color.
    pub label_style: TextStyle,
    /// Inner padding of the pill.
    pub padding: Padding,
    /// Corner radius of the pill.
    pub corner_radius: Length,
    /// Border width of the pill.
    pub border_width: Length,
    /// Gap between an optional leading icon and the label.
    pub icon_gap: Length,
    /// Diameter of a badge in dot mode.
    pub dot_size: Length,
}

impl BadgeTheme {
    /// Derives badge colors and metrics from a color scheme.
    ///
    /// Filled variants use their semantic role and matching `on_*` content
    /// color. The outline variant uses a transparent background and the
    /// `outline` role for its border.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let radius = Radius::default();
        Self {
            primary: BadgeColors::new(scheme.primary, scheme.on_primary, scheme.primary),
            secondary: BadgeColors::new(scheme.secondary, scheme.on_secondary, scheme.secondary),
            success: BadgeColors::new(scheme.success, scheme.on_success, scheme.success),
            warning: BadgeColors::new(scheme.warning, scheme.on_warning, scheme.warning),
            danger: BadgeColors::new(scheme.error, scheme.on_error, scheme.error),
            outline: BadgeColors::new(Color::TRANSPARENT, scheme.on_surface, scheme.outline),
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::LabelMedium),
            padding: Padding::from_vh(Length::px(spacing.xs / 2.0), Length::px(spacing.sm)),
            corner_radius: Length::px(radius.full),
            border_width: Length::px(1.0),
            icon_gap: Length::px(spacing.xs),
            dot_size: Length::px(spacing.sm),
        }
    }

    /// Derives badge colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut badge = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        badge.label_style = data.text_style(TextVariant::LabelMedium);
        badge.padding = Padding::from_vh(Length::px(spacing.xs / 2.0), Length::px(spacing.sm));
        badge.corner_radius = Length::px(radius.full);
        badge.icon_gap = Length::px(spacing.xs);
        badge.dot_size = Length::px(spacing.sm);
        badge
    }
}

impl Default for BadgeTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for BadgeTheme {}

impl ComponentTheme for BadgeTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        BadgeTheme::from_theme_data(data)
    }
}

/// Creates a themed pill badge with a short text label.
///
/// The default variant is [`BadgeVariant::Primary`]. Use
/// [`BadgeView::variant`] to select a semantic color,
/// [`BadgeView::icon`] for an optional leading icon,
/// [`BadgeView::dot`] for a circular indicator without text, and
/// [`BadgeView::theme`] to override the ambient theme.
pub fn badge<State: 'static, Action: 'static>(text: impl Into<ArcStr>) -> BadgeView<State, Action> {
    BadgeView {
        text: text.into(),
        dot_mode: false,
        icon: None,
        variant: BadgeVariant::default(),
        theme: None,
        phantom: PhantomData,
    }
}

/// Creates a themed dot badge showing only a circular indicator.
///
/// Use [`BadgeView::variant`] to select a semantic color and
/// [`BadgeView::theme`] to override the ambient theme. The dot diameter comes
/// from [`BadgeTheme::dot_size`].
pub fn badge_dot<State: 'static, Action: 'static>() -> BadgeView<State, Action> {
    BadgeView {
        text: ArcStr::default(),
        dot_mode: true,
        icon: None,
        variant: BadgeVariant::default(),
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`badge`] or [`badge_dot`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct BadgeView<State: 'static, Action: 'static> {
    text: ArcStr,
    dot_mode: bool,
    icon: Option<Arc<AnyWidgetView<State, Action>>>,
    variant: BadgeVariant,
    theme: Option<BadgeTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> BadgeView<State, Action> {
    /// Sets the semantic color variant.
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets an optional leading icon view shown before the label.
    ///
    /// The icon keeps its own color and size. For a consistent look, style it
    /// to match the badge's variant foreground color. Ignored in dot mode.
    pub fn icon(mut self, icon: impl WidgetView<State, Action>) -> Self {
        self.icon = Some(Arc::from(icon.boxed()));
        self
    }

    /// Switches the badge into dot mode, rendering only a circular indicator.
    ///
    /// Any label text and icon are ignored in dot mode. Use [`badge_dot`] as a
    /// convenience constructor.
    pub fn dot(mut self) -> Self {
        self.dot_mode = true;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `BadgeTheme` provided in the environment
    /// and over the badge theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: BadgeTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> BadgeTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn effective_padding(&self, theme: &BadgeTheme) -> Padding {
        if self.dot_mode {
            Padding::ZERO
        } else {
            theme.padding
        }
    }

    fn visible_icon(&self) -> Option<&Arc<AnyWidgetView<State, Action>>> {
        if self.dot_mode {
            None
        } else {
            self.icon.as_ref()
        }
    }

    fn styled_label(
        &self,
        theme: &BadgeTheme,
        colors: BadgeColors,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let style = theme.label_style;
        label(self.text.clone())
            .text_size(style.font_size)
            .weight(style.font_weight)
            .line_height(LineHeight::Absolute(style.line_height))
            .letter_spacing(style.letter_spacing)
            .color(colors.foreground)
    }
}

/// Use distinctive numbers here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0xbad6_e001);
const ICON_VIEW_ID: ViewId = ViewId::new(0xbad6_e002);

/// The resolved state retained by a [`BadgeView`] between rebuilds.
pub struct BadgeViewState {
    theme: BadgeTheme,
    variant: BadgeVariant,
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

impl<State: 'static, Action: 'static> ViewMarker for BadgeView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for BadgeView<State, Action> {
    type Element = Pod<LowLevelBadge>;
    type ViewState = BadgeViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let colors = self.variant.colors(&theme);

        let mut widget = if self.dot_mode {
            LowLevelBadge::dot(
                colors,
                theme.corner_radius,
                theme.border_width,
                theme.dot_size,
            )
        } else {
            let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
                self.styled_label(&theme, colors).build(ctx, app_state)
            });
            LowLevelBadge::new(
                label_element.new_widget.erased(),
                colors,
                theme.corner_radius,
                theme.border_width,
            )
        }
        .icon_gap(theme.icon_gap);

        let icon_state: Option<Box<dyn Any>> = match self.visible_icon() {
            Some(icon) => {
                let (icon_element, icon_state) =
                    ctx.with_id(ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                widget = widget.icon(icon_element.new_widget.erased());
                Some(Box::new(icon_state))
            }
            None => None,
        };

        let mut pod = ctx.create_pod(widget);
        pod.new_widget
            .properties
            .insert(self.effective_padding(&theme));
        (
            pod,
            BadgeViewState {
                theme,
                variant: self.variant,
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
        let previous_theme = view_state.theme.clone();
        let theme_changed = theme != previous_theme;
        let variant_changed = self.variant != view_state.variant;
        let mode_changed = self.dot_mode != prev.dot_mode;
        let colors = self.variant.colors(&theme);

        if theme_changed || variant_changed {
            LowLevelBadge::set_colors(&mut element, colors);
        }
        if theme_changed {
            LowLevelBadge::set_corner_radius(&mut element, theme.corner_radius);
            LowLevelBadge::set_border_width(&mut element, theme.border_width);
            LowLevelBadge::set_icon_gap(&mut element, theme.icon_gap);
        }
        // Leaving dot mode must clear `dot_size` before children are added
        // back, since child setters are ignored while the badge is a dot.
        if mode_changed && !self.dot_mode {
            LowLevelBadge::set_dot_size(&mut element, None);
        }
        if mode_changed || theme.padding != previous_theme.padding {
            element.insert_prop(self.effective_padding(&theme));
        }

        match (!self.dot_mode, !prev.dot_mode) {
            (true, true) => {
                let label_view = self.styled_label(&theme, colors);
                let prev_colors = prev.variant.colors(&previous_theme);
                let prev_label_view = prev.styled_label(&previous_theme, prev_colors);
                let mut label_state = ();
                ctx.with_id(LABEL_VIEW_ID, |ctx| {
                    label_view.rebuild(
                        &prev_label_view,
                        &mut label_state,
                        ctx,
                        LowLevelBadge::child_mut(&mut element)
                            .expect("badge label child missing")
                            .downcast(),
                        app_state,
                    );
                });
            }
            (true, false) => {
                let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
                    self.styled_label(&theme, colors).build(ctx, app_state)
                });
                LowLevelBadge::set_child(&mut element, label_element.new_widget.erased());
            }
            (false, true) => {
                let prev_colors = prev.variant.colors(&previous_theme);
                let prev_label_view = prev.styled_label(&previous_theme, prev_colors);
                let mut label_state = ();
                ctx.with_id(LABEL_VIEW_ID, |ctx| {
                    prev_label_view.teardown(
                        &mut label_state,
                        ctx,
                        LowLevelBadge::child_mut(&mut element)
                            .expect("badge label child missing")
                            .downcast(),
                    );
                });
                LowLevelBadge::remove_child(&mut element);
            }
            (false, false) => {}
        }

        match (self.visible_icon(), prev.visible_icon()) {
            (Some(icon), Some(prev_icon)) => {
                let mut icon_state = view_state
                    .icon_state
                    .take()
                    .expect("badge icon state missing");
                let child =
                    LowLevelBadge::icon_mut(&mut element).expect("badge icon child missing");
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
                LowLevelBadge::set_icon(&mut element, icon_element.new_widget.erased());
                view_state.icon_state = Some(Box::new(icon_state));
            }
            (None, Some(prev_icon)) => {
                if let Some(mut icon_state) = view_state.icon_state.take() {
                    let child =
                        LowLevelBadge::icon_mut(&mut element).expect("badge icon child missing");
                    ctx.with_id(ICON_VIEW_ID, |ctx| {
                        teardown_icon_inner(&**prev_icon, &mut icon_state, ctx, child);
                    });
                }
                LowLevelBadge::remove_icon(&mut element);
            }
            (None, None) => {}
        }

        // Entering dot mode (or resizing the dot) runs after the label and
        // icon transitions above, which already removed any children.
        if self.dot_mode && (mode_changed || theme_changed) {
            LowLevelBadge::set_dot_size(&mut element, Some(theme.dot_size));
        }

        view_state.theme = theme;
        view_state.variant = self.variant;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        if !self.dot_mode {
            let colors = view_state.variant.colors(&view_state.theme);
            let label_view = self.styled_label(&view_state.theme, colors);
            let mut label_state = ();
            ctx.with_id(LABEL_VIEW_ID, |ctx| {
                label_view.teardown(
                    &mut label_state,
                    ctx,
                    LowLevelBadge::child_mut(&mut element)
                        .expect("badge label child missing")
                        .downcast(),
                );
            });
        }
        if let Some(icon) = self.visible_icon()
            && let Some(mut icon_state) = view_state.icon_state.take()
        {
            let child = LowLevelBadge::icon_mut(&mut element).expect("badge icon child missing");
            ctx.with_id(ICON_VIEW_ID, |ctx| {
                teardown_icon_inner(&**icon, &mut icon_state, ctx, child);
            });
        }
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
                if self.dot_mode {
                    return MessageResult::Nop;
                }
                let colors = view_state.variant.colors(&view_state.theme);
                let label_view = self.styled_label(&view_state.theme, colors);
                let mut label_state = ();
                label_view.message(
                    &mut label_state,
                    message,
                    LowLevelBadge::child_mut(&mut element)
                        .expect("badge label child missing")
                        .downcast(),
                    app_state,
                )
            }
            Some(ICON_VIEW_ID) => {
                let Some(icon) = self.visible_icon() else {
                    return MessageResult::Nop;
                };
                let Some(icon_state) = view_state.icon_state.as_mut() else {
                    return MessageResult::Nop;
                };
                let child =
                    LowLevelBadge::icon_mut(&mut element).expect("badge icon child missing");
                message_icon_inner(&**icon, icon_state, message, child, app_state)
            }
            Some(_) => MessageResult::Nop,
            None => MessageResult::Nop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ColorRole;
    use xilem::view::label;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = BadgeTheme::default();
        assert_eq!(
            theme.primary,
            BadgeColors::new(scheme.primary, scheme.on_primary, scheme.primary)
        );
        assert_eq!(
            theme.secondary,
            BadgeColors::new(scheme.secondary, scheme.on_secondary, scheme.secondary)
        );
        assert_eq!(
            theme.success,
            BadgeColors::new(scheme.success, scheme.on_success, scheme.success)
        );
        assert_eq!(
            theme.warning,
            BadgeColors::new(scheme.warning, scheme.on_warning, scheme.warning)
        );
        assert_eq!(
            theme.danger,
            BadgeColors::new(scheme.error, scheme.on_error, scheme.error)
        );
        assert_eq!(
            theme.outline,
            BadgeColors::new(Color::TRANSPARENT, scheme.on_surface, scheme.outline)
        );
        assert_eq!(
            theme.label_style,
            TextTheme::from_color_scheme(&scheme).style(TextVariant::LabelMedium)
        );
        assert_eq!(theme.icon_gap, Length::px(Spacing::default().xs));
        assert_eq!(theme.dot_size, Length::px(Spacing::default().sm));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = BadgeTheme::from_theme_data(&data);
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
        assert_eq!(theme.success.background, data.color(ColorRole::Success));
        assert_eq!(theme.success.foreground, data.color(ColorRole::OnSuccess));
        assert_eq!(theme.outline.border, data.color(ColorRole::Outline));
        assert_eq!(
            theme.padding,
            Padding::from_vh(
                Length::px(data.spacing().xs / 2.0),
                Length::px(data.spacing().sm)
            )
        );
        assert_eq!(theme.corner_radius, Length::px(data.radius().full));
        assert_eq!(theme.icon_gap, Length::px(data.spacing().xs));
        assert_eq!(theme.dot_size, Length::px(data.spacing().sm));
    }

    #[test]
    fn variants_map_to_theme_colors() {
        let theme = BadgeTheme::default();
        assert_eq!(BadgeVariant::Primary.colors(&theme), theme.primary);
        assert_eq!(BadgeVariant::Secondary.colors(&theme), theme.secondary);
        assert_eq!(BadgeVariant::Success.colors(&theme), theme.success);
        assert_eq!(BadgeVariant::Warning.colors(&theme), theme.warning);
        assert_eq!(BadgeVariant::Danger.colors(&theme), theme.danger);
        assert_eq!(BadgeVariant::Outline.colors(&theme), theme.outline);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<BadgeTheme>();
        assert_eq!(theme.primary.background, data.color(ColorRole::Primary));
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
    }

    #[test]
    fn badge_defaults_to_labeled_mode_without_icon() {
        let view: BadgeView<(), ()> = badge("New");
        assert!(!view.dot_mode);
        assert!(view.icon.is_none());
        let theme = BadgeTheme::default();
        assert_eq!(view.effective_padding(&theme), theme.padding);
        assert!(view.visible_icon().is_none());
    }

    #[test]
    fn badge_icon_builder_preserves_value() {
        let view: BadgeView<(), ()> = badge("New").icon(label("icon"));
        assert!(view.icon.is_some());
        assert!(view.visible_icon().is_some());
    }

    #[test]
    fn badge_dot_constructors_use_circular_mode_without_padding() {
        let dot: BadgeView<(), ()> = badge_dot();
        assert!(dot.dot_mode);
        let theme = BadgeTheme::default();
        assert_eq!(dot.effective_padding(&theme), Padding::ZERO);

        let converted: BadgeView<(), ()> = badge("ignored").dot().icon(label("icon"));
        assert!(converted.dot_mode);
        assert!(converted.visible_icon().is_none());
        assert_eq!(converted.effective_padding(&theme), Padding::ZERO);
    }
}
