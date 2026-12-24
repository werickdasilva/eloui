//! Themed tooltip view.

use std::{marker::PhantomData, time::Duration};

pub use eloui_base::widgets::{OverlayAlign, OverlayPlacement, OverlaySide};
use eloui_base::widgets::{Tooltip as LowLevelTooltip, TooltipBubbleStyle};
use eloui_theme::{
    Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
    ThemeData, resolve_component,
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length, properties::Padding},
};

/// The theme of [`TooltipView`]s.
///
/// A `TooltipTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one tooltip with [`TooltipView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipTheme {
    /// Background color of the tooltip bubble.
    pub background: Color,
    /// Text color of the tooltip label.
    ///
    /// This overrides the color stored in [`label_style`](Self::label_style).
    pub foreground: Color,
    /// Border color of the tooltip bubble.
    pub border_color: Color,
    /// Label typography. Size, weight and spacing are used; the color comes
    /// from [`foreground`](Self::foreground).
    pub label_style: TextStyle,
    /// Padding between the bubble border and its text.
    pub padding: Padding,
    /// Corner radius of the bubble.
    pub corner_radius: Length,
    /// Border width of the bubble.
    pub border_width: Length,
    /// Gap between the anchor content and the bubble.
    pub gap: Length,
    /// Maximum outer width of the bubble.
    ///
    /// Longer text wraps within this width. `None` leaves it unbounded.
    pub max_width: Option<Length>,
    /// How long the pointer must dwell before the tooltip appears.
    pub delay: Duration,
}

impl TooltipTheme {
    /// Derives tooltip colors, typography and metrics from a color scheme.
    ///
    /// The bubble uses the `inverse_surface` and `inverse_on_surface` roles,
    /// with `label_medium` typography and metrics from the default
    /// [`Spacing`] and [`Radius`] scales.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(scheme);
        let spacing = Spacing::default();
        let radius = Radius::default();

        Self {
            background: scheme.inverse_surface,
            foreground: scheme.inverse_on_surface,
            border_color: scheme.outline_variant,
            label_style: text_theme.style(TextVariant::LabelMedium),
            padding: Padding::from_vh(Length::px(spacing.xs), Length::px(spacing.sm)),
            corner_radius: Length::px(radius.sm),
            border_width: Length::ZERO,
            gap: Length::px(spacing.xs),
            max_width: Some(Length::px(320.0)),
            delay: Duration::from_millis(300),
        }
    }

    /// Derives tooltip colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        theme.label_style = data.text_style(TextVariant::LabelMedium);
        theme.padding = Padding::from_vh(Length::px(spacing.xs), Length::px(spacing.sm));
        theme.corner_radius = Length::px(radius.sm);
        theme.gap = Length::px(spacing.xs);
        theme
    }
}

impl Default for TooltipTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for TooltipTheme {}

impl ComponentTheme for TooltipTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        TooltipTheme::from_theme_data(data)
    }
}

impl From<&TooltipTheme> for TooltipBubbleStyle {
    fn from(theme: &TooltipTheme) -> Self {
        Self {
            background: theme.background,
            foreground: theme.foreground,
            border_color: theme.border_color,
            border_width: theme.border_width,
            label_style: theme.label_style,
            padding: theme.padding,
            corner_radius: theme.corner_radius,
        }
    }
}

/// Wraps `content` so that a tooltip bubble with `text` appears when the
/// pointer rests over it.
///
/// The tooltip uses the resolved [`TooltipTheme`], waits for its configured
/// [`delay`](TooltipTheme::delay) before showing, and places the bubble on the
/// top side centered over the content by default. Use
/// [`TooltipView::placement`] to choose another side, alignment or offset,
/// and [`TooltipView::theme`] to override the theme for one instance.
///
/// The bubble is attached as a subwindow overlay layer, so it paints above all
/// regular widgets, including later siblings and content clipped by ancestors
/// such as scroll areas.
pub fn tooltip<State: 'static, Action: 'static, V>(
    content: V,
    text: impl Into<ArcStr>,
) -> TooltipView<V, State, Action>
where
    V: WidgetView<State, Action>,
    TooltipView<V, State, Action>: WidgetView<State, Action>,
{
    TooltipView {
        content,
        text: text.into(),
        placement: OverlayPlacement::top(),
        theme: None,
        disabled: false,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`tooltip`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct TooltipView<V, State: 'static, Action: 'static> {
    content: V,
    text: ArcStr,
    placement: OverlayPlacement,
    theme: Option<TooltipTheme>,
    disabled: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> TooltipView<V, State, Action> {
    /// Sets the bubble placement relative to the anchor content.
    ///
    /// The resolved theme's [`gap`](TooltipTheme::gap) is still applied.
    pub fn placement(mut self, placement: OverlayPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `TooltipTheme` provided in the environment
    /// and over the tooltip theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: TooltipTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets whether the tooltip is disabled.
    ///
    /// A disabled tooltip never shows: hovering schedules no dwell timer and
    /// a pending or visible bubble is dismissed. The anchor content keeps
    /// receiving pointer events.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> TooltipTheme {
        resolve_component(ctx, self.theme.as_ref())
    }
}

/// View id for the anchor content view.
const CONTENT_VIEW_ID: ViewId = ViewId::new(0x7001_0001);

/// The resolved state retained by a [`TooltipView`] between rebuilds.
pub struct TooltipViewState<InnerState> {
    inner: InnerState,
    theme: TooltipTheme,
}

impl<V, State: 'static, Action: 'static> ViewMarker for TooltipView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for TooltipView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<LowLevelTooltip>;
    type ViewState = TooltipViewState<V::ViewState>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let (content_element, content_state) =
            ctx.with_id(CONTENT_VIEW_ID, |ctx| self.content.build(ctx, app_state));

        let widget = LowLevelTooltip::new(
            content_element.new_widget.erased(),
            self.text.clone(),
            TooltipBubbleStyle::from(&theme),
        )
        .placement(self.placement)
        .gap(theme.gap)
        .delay(theme.delay)
        .max_overlay_width(theme.max_width)
        .disabled(self.disabled);

        (
            ctx.create_pod(widget),
            TooltipViewState {
                inner: content_state,
                theme,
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
        if self.disabled != prev.disabled {
            LowLevelTooltip::set_disabled(&mut element, self.disabled);
        }
        LowLevelTooltip::sync_options(
            &mut element,
            self.text.clone(),
            TooltipBubbleStyle::from(&theme),
            self.placement,
            theme.gap,
            theme.delay,
            theme.max_width,
        );

        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.rebuild(
                &prev.content,
                &mut view_state.inner,
                ctx,
                LowLevelTooltip::content_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.teardown(
                &mut view_state.inner,
                ctx,
                LowLevelTooltip::content_mut(&mut element).downcast(),
            );
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message_ctx: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message_ctx.take_first() {
            Some(CONTENT_VIEW_ID) => self.content.message(
                &mut view_state.inner,
                message_ctx,
                LowLevelTooltip::content_mut(&mut element).downcast(),
                app_state,
            ),
            Some(_) | None => MessageResult::Nop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::text;
    use eloui_theme::ColorRole;

    #[test]
    fn default_theme_uses_inverse_surface_and_default_scale() {
        let scheme = ColorScheme::default();
        let spacing = Spacing::default();
        let radius = Radius::default();
        let theme = TooltipTheme::default();
        assert_eq!(theme.background, scheme.inverse_surface);
        assert_eq!(theme.foreground, scheme.inverse_on_surface);
        assert_eq!(theme.border_color, scheme.outline_variant);
        assert_eq!(
            theme.label_style,
            TextTheme::from_color_scheme(&scheme).style(TextVariant::LabelMedium)
        );
        assert_eq!(
            theme.padding,
            Padding::from_vh(Length::px(spacing.xs), Length::px(spacing.sm))
        );
        assert_eq!(theme.corner_radius, Length::px(radius.sm));
        assert_eq!(theme.border_width, Length::ZERO);
        assert_eq!(theme.gap, Length::px(spacing.xs));
        assert_eq!(theme.max_width, Some(Length::px(320.0)));
        assert_eq!(theme.delay, Duration::from_millis(300));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let spacing = Spacing {
            xs: 6.0,
            sm: 10.0,
            ..Spacing::default()
        };
        let radius = Radius {
            sm: 7.0,
            ..Radius::default()
        };
        let data = ThemeData::dark().with_spacing(spacing).with_radius(radius);
        let theme = TooltipTheme::from_theme_data(&data);
        assert_eq!(theme.background, data.color(ColorRole::InverseSurface));
        assert_eq!(theme.foreground, data.color(ColorRole::InverseOnSurface));
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
        assert_eq!(
            theme.padding,
            Padding::from_vh(Length::px(spacing.xs), Length::px(spacing.sm))
        );
        assert_eq!(theme.corner_radius, Length::px(7.0));
        assert_eq!(theme.gap, Length::px(6.0));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<TooltipTheme>();
        assert_eq!(theme.background, data.color(ColorRole::InverseSurface));
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
    }

    #[test]
    fn builder_options_preserve_values() {
        let theme = TooltipTheme {
            background: Color::from_rgb8(1, 2, 3),
            foreground: Color::from_rgb8(4, 5, 6),
            border_color: Color::from_rgb8(7, 8, 9),
            label_style: TextStyle {
                font_size: 14.0,
                ..TooltipTheme::default().label_style
            },
            padding: Padding::all(Length::px(6.0)),
            corner_radius: Length::px(8.0),
            border_width: Length::px(1.0),
            gap: Length::px(10.0),
            max_width: Some(Length::px(280.0)),
            delay: Duration::from_millis(150),
        };
        let placement =
            OverlayPlacement::bottom().with_align(eloui_base::widgets::OverlayAlign::Start);
        let view: TooltipView<_, (), ()> = tooltip(text("Hover me"), "Helpful text")
            .placement(placement)
            .theme(theme.clone())
            .disabled(true);
        assert_eq!(view.placement, placement);
        assert_eq!(view.theme, Some(theme.clone()));
        assert_eq!(&*view.text, "Helpful text");
        assert!(view.disabled);

        let default_view: TooltipView<_, (), ()> = tooltip(text("Hover me"), "Default");
        assert_eq!(default_view.placement, OverlayPlacement::top());
        assert_eq!(default_view.theme, None);
        assert!(!default_view.disabled);
    }
}
