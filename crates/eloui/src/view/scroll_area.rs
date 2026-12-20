//! Themed scroll area view.

use std::{marker::PhantomData, time::Duration};

use crate::{
    theme::{Color, ColorScheme, ComponentTheme, Radius, Spacing, ThemeData, resolve_component},
    widgets::{ScrollArea, ScrollAreaStyle},
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::layout::Length,
};

/// The theme of [`ScrollAreaView`]s.
///
/// A `ScrollTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one scroll area with [`ScrollAreaView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollTheme {
    /// Color of the draggable scrollbar thumb.
    pub thumb_color: Color,
    /// Color of the scrollbar lane behind the thumb.
    ///
    /// `None` draws no track, which is the default.
    pub track_color: Option<Color>,
    /// Thickness of the scrollbar lane.
    pub width: Length,
    /// Corner radius of the scrollbar thumb and track.
    pub corner_radius: Length,
    /// Minimum length of the scrollbar thumb.
    pub min_thumb_size: Length,
    /// Inset between the scrollbar lane and the viewport edges.
    pub edge_padding: Length,
    /// Whether scrollbars fade out when the area is idle.
    ///
    /// When `true`, scrollbars appear while the pointer moves over the area
    /// or while content scrolls, then fade after
    /// [`auto_hide_delay`](Self::auto_hide_delay).
    pub auto_hide: bool,
    /// How long scrollbars stay visible without pointer or scroll activity.
    ///
    /// Only used when [`auto_hide`](Self::auto_hide) is `true`.
    pub auto_hide_delay: Duration,
}

impl ScrollTheme {
    /// Derives scrollbar colors and metrics from a color scheme.
    ///
    /// The thumb uses the `on_surface_variant` role and metrics come from the
    /// default [`Spacing`] and [`Radius`] scales.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let radius = Radius::default();
        Self {
            thumb_color: scheme.on_surface_variant,
            track_color: None,
            width: Length::px(spacing.sm),
            corner_radius: Length::px(radius.sm),
            min_thumb_size: Length::px(spacing.xl),
            edge_padding: Length::px(radius.xs),
            auto_hide: false,
            auto_hide_delay: Duration::from_millis(400),
        }
    }

    /// Derives scrollbar colors and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let radius = data.radius();
        let mut theme = Self::from_color_scheme(data.color_scheme());
        theme.width = Length::px(spacing.sm);
        theme.corner_radius = Length::px(radius.sm);
        theme.min_thumb_size = Length::px(spacing.xl);
        theme.edge_padding = Length::px(radius.xs);
        theme
    }
}

impl Default for ScrollTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for ScrollTheme {}

impl ComponentTheme for ScrollTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        ScrollTheme::from_theme_data(data)
    }
}

fn scroll_area_style(theme: &ScrollTheme) -> ScrollAreaStyle {
    ScrollAreaStyle {
        thumb_color: theme.thumb_color,
        track_color: theme.track_color,
        width: theme.width.get().max(0.0),
        corner_radius: theme.corner_radius.get().max(0.0),
        min_thumb_size: theme.min_thumb_size.get().max(0.0),
        edge_padding: theme.edge_padding.get().max(0.0),
        auto_hide: theme.auto_hide,
        auto_hide_delay_millis: theme.auto_hide_delay.as_millis().min(u64::MAX as u128) as u64,
    }
}

/// Wraps `inner` in a scrollable [`ScrollArea`].
///
/// The child keeps its natural size on scrollable axes; the area clips it to
/// its own bounds and scrolls with the mouse wheel, keyboard when focused,
/// accessibility actions, and by dragging the scrollbars. Scrollbar
/// appearance comes from the resolved [`ScrollTheme`].
pub fn scroll_area<State: 'static, Action: 'static, V>(inner: V) -> ScrollAreaView<V, State, Action>
where
    V: WidgetView<State, Action>,
    ScrollAreaView<V, State, Action>: WidgetView<State, Action>,
{
    ScrollAreaView {
        inner,
        constrain_vertical: false,
        constrain_horizontal: false,
        content_must_fill: false,
        max_width: None,
        max_height: None,
        reserve_scrollbar_gutter: false,
        theme: None,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`scroll_area`].
///
/// Use [`ScrollAreaView::max_width`] or [`ScrollAreaView::max_height`] to
/// bound the viewport while keeping the area shrink-wrapped around smaller
/// content. Use [`ScrollAreaView::constrain_vertical`] or
/// [`ScrollAreaView::constrain_horizontal`] to stop scrolling on an axis.
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ScrollAreaView<V, State: 'static, Action: 'static> {
    inner: V,
    constrain_vertical: bool,
    constrain_horizontal: bool,
    content_must_fill: bool,
    max_width: Option<Length>,
    max_height: Option<Length>,
    reserve_scrollbar_gutter: bool,
    theme: Option<ScrollTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> ScrollAreaView<V, State, Action> {
    /// Sets whether the child is constrained vertically.
    ///
    /// When `true`, the child receives the area's height as an upper bound
    /// and there is no vertical scrollbar or vertical wheel scrolling.
    /// Defaults to `false`.
    pub fn constrain_vertical(mut self, constrain: bool) -> Self {
        self.constrain_vertical = constrain;
        self
    }

    /// Sets whether the child is constrained horizontally.
    ///
    /// When `true`, the child receives the area's width as an upper bound
    /// and there is no horizontal scrollbar or horizontal wheel scrolling.
    /// Defaults to `false`.
    pub fn constrain_horizontal(mut self, constrain: bool) -> Self {
        self.constrain_horizontal = constrain;
        self
    }

    /// Sets whether the child must be at least as large as the viewport.
    ///
    /// Defaults to `false`.
    pub fn content_must_fill(mut self, content_must_fill: bool) -> Self {
        self.content_must_fill = content_must_fill;
        self
    }

    /// Sets the maximum width the area can take.
    ///
    /// The area shrinks to fit smaller content but never exceeds this width;
    /// wider content scrolls horizontally. `None` (the default) means no
    /// limit.
    pub fn max_width(mut self, max_width: impl Into<Option<Length>>) -> Self {
        self.max_width = max_width.into();
        self
    }

    /// Sets the maximum height the area can take.
    ///
    /// The area shrinks to fit smaller content but never exceeds this height;
    /// taller content scrolls vertically. `None` (the default) means no
    /// limit.
    pub fn max_height(mut self, max_height: impl Into<Option<Length>>) -> Self {
        self.max_height = max_height.into();
        self
    }

    /// Sets whether to reserve horizontal space for the vertical scrollbar
    /// when vertical scrolling is active.
    ///
    /// When `true`, the area keeps room for the scrollbar lane so it does
    /// not overlap child content. Defaults to `false`.
    pub fn reserve_scrollbar_gutter(mut self, reserve: bool) -> Self {
        self.reserve_scrollbar_gutter = reserve;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `ScrollTheme` provided in the environment
    /// and over the scroll theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: ScrollTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ScrollTheme {
        resolve_component(ctx, self.theme.as_ref())
    }
}

/// The resolved state retained by a [`ScrollAreaView`] between rebuilds.
pub struct ScrollAreaViewState<InnerState> {
    inner: InnerState,
    theme: ScrollTheme,
}

impl<V, State: 'static, Action: 'static> ViewMarker for ScrollAreaView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for ScrollAreaView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<ScrollArea>;
    type ViewState = ScrollAreaViewState<V::ViewState>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let style = scroll_area_style(&theme);
        let (child, child_state) = self.inner.build(ctx, app_state);
        let mut widget = ScrollArea::new(child.new_widget.erased())
            .constrain_vertical(self.constrain_vertical)
            .constrain_horizontal(self.constrain_horizontal)
            .content_must_fill(self.content_must_fill)
            .reserve_scrollbar_gutter(self.reserve_scrollbar_gutter)
            .with_style(style);
        if let Some(max_width) = self.max_width {
            widget = widget.max_width(max_width);
        }
        if let Some(max_height) = self.max_height {
            widget = widget.max_height(max_height);
        }
        (
            ctx.create_pod(widget),
            ScrollAreaViewState {
                inner: child_state,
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
        if self.constrain_vertical != prev.constrain_vertical {
            ScrollArea::set_constrain_vertical(&mut element, self.constrain_vertical);
        }
        if self.constrain_horizontal != prev.constrain_horizontal {
            ScrollArea::set_constrain_horizontal(&mut element, self.constrain_horizontal);
        }
        if self.content_must_fill != prev.content_must_fill {
            ScrollArea::set_content_must_fill(&mut element, self.content_must_fill);
        }
        if self.max_width != prev.max_width {
            ScrollArea::set_max_width(&mut element, self.max_width);
        }
        if self.max_height != prev.max_height {
            ScrollArea::set_max_height(&mut element, self.max_height);
        }
        if self.reserve_scrollbar_gutter != prev.reserve_scrollbar_gutter {
            ScrollArea::set_reserve_scrollbar_gutter(
                &mut element,
                self.reserve_scrollbar_gutter,
            );
        }

        let theme = self.resolve_theme(ctx);
        if theme != view_state.theme {
            ScrollArea::set_style(&mut element, scroll_area_style(&theme));
            view_state.theme = theme;
        }

        let mut child = ScrollArea::child_mut(&mut element);
        self.inner.rebuild(
            &prev.inner,
            &mut view_state.inner,
            ctx,
            child.downcast(),
            app_state,
        );
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child = ScrollArea::child_mut(&mut element);
        self.inner
            .teardown(&mut view_state.inner, ctx, child.downcast());
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message_ctx: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let mut child = ScrollArea::child_mut(&mut element);
        self.inner.message(
            &mut view_state.inner,
            message_ctx,
            child.downcast(),
            app_state,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{theme::ColorRole, view::text};

    #[test]
    fn default_theme_uses_on_surface_variant_and_default_scales() {
        let scheme = ColorScheme::default();
        let spacing = Spacing::default();
        let radius = Radius::default();
        let theme = ScrollTheme::default();
        assert_eq!(theme.thumb_color, scheme.on_surface_variant);
        assert_eq!(theme.track_color, None);
        assert_eq!(theme.width, Length::px(spacing.sm));
        assert_eq!(theme.corner_radius, Length::px(radius.sm));
        assert_eq!(theme.min_thumb_size, Length::px(spacing.xl));
        assert_eq!(theme.edge_padding, Length::px(radius.xs));
        assert!(!theme.auto_hide);
        assert_eq!(theme.auto_hide_delay, Duration::from_millis(400));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_metrics() {
        let spacing = Spacing {
            sm: 10.0,
            xl: 30.0,
            ..Spacing::default()
        };
        let radius = Radius {
            xs: 3.0,
            sm: 7.0,
            ..Radius::default()
        };
        let data = ThemeData::dark().with_spacing(spacing).with_radius(radius);
        let theme = ScrollTheme::from_theme_data(&data);
        assert_eq!(theme.thumb_color, data.color(ColorRole::OnSurfaceVariant));
        assert_eq!(theme.width, Length::px(10.0));
        assert_eq!(theme.corner_radius, Length::px(7.0));
        assert_eq!(theme.min_thumb_size, Length::px(30.0));
        assert_eq!(theme.edge_padding, Length::px(3.0));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<ScrollTheme>();
        assert_eq!(theme.thumb_color, data.color(ColorRole::OnSurfaceVariant));
    }

    #[test]
    fn view_options_and_style_conversion_preserve_values() {
        let theme = ScrollTheme {
            thumb_color: Color::from_rgb8(1, 2, 3),
            track_color: Some(Color::from_rgb8(4, 5, 6)),
            width: Length::px(12.0),
            corner_radius: Length::px(6.0),
            min_thumb_size: Length::px(36.0),
            edge_padding: Length::px(4.0),
            auto_hide: true,
            auto_hide_delay: Duration::from_millis(900),
        };
        let style = scroll_area_style(&theme);
        assert_eq!(style.thumb_color, theme.thumb_color);
        assert_eq!(style.track_color, theme.track_color);
        assert_eq!(style.width, 12.0);
        assert_eq!(style.corner_radius, 6.0);
        assert_eq!(style.min_thumb_size, 36.0);
        assert_eq!(style.edge_padding, 4.0);
        assert!(style.auto_hide);
        assert_eq!(style.auto_hide_delay_millis, 900);

        let view: ScrollAreaView<_, (), ()> = scroll_area::<(), (), _>(text("content"))
            .constrain_vertical(true)
            .constrain_horizontal(false)
            .content_must_fill(true)
            .max_width(Length::px(240.0))
            .max_height(Some(Length::px(120.0)))
            .reserve_scrollbar_gutter(true)
            .theme(theme.clone());
        assert!(view.constrain_vertical);
        assert!(!view.constrain_horizontal);
        assert!(view.content_must_fill);
        assert_eq!(view.max_width, Some(Length::px(240.0)));
        assert_eq!(view.max_height, Some(Length::px(120.0)));
        assert!(view.reserve_scrollbar_gutter);
        assert_eq!(view.theme, Some(theme));
    }
}
