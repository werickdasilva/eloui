//! Themed skeleton placeholder view.

use std::marker::PhantomData;

use crate::view::color::mix;
use eloui_base::widgets::{Skeleton as LowLevelSkeleton, SkeletonStyle};
use eloui_theme::{Color, ColorScheme, ComponentTheme, Radius, ThemeData, resolve_component};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::layout::Length,
};

/// The theme of [`SkeletonView`]s.
///
/// A `SkeletonTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one skeleton with [`SkeletonView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonTheme {
    /// Base fill color of the placeholder.
    pub color: Color,
    /// Peak color of the shimmer sweep.
    pub highlight_color: Color,
    /// Corner radius of the placeholder.
    pub corner_radius: Length,
    /// Whether the shimmer sweep animates.
    pub animated: bool,
}

impl SkeletonTheme {
    /// Derives skeleton colors, radius and animation from a color scheme.
    ///
    /// The base color is `surface_container_high` and the shimmer highlight
    /// is the base color lightened toward `on_surface`, so the sweep reads on
    /// both light and dark schemes. The radius comes from the default
    /// [`Radius`] scale's `md` step.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let radius = Radius::default();
        let base = scheme.surface_container_high;
        Self {
            color: base,
            highlight_color: mix(base, scheme.on_surface, 0.12),
            corner_radius: Length::px(radius.md),
            animated: true,
        }
    }

    /// Derives skeleton colors, radius and animation from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        theme.corner_radius = Length::px(data.radius().md);
        theme
    }
}

impl Default for SkeletonTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for SkeletonTheme {}

impl ComponentTheme for SkeletonTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        SkeletonTheme::from_theme_data(data)
    }
}

/// Creates a shimmering skeleton placeholder.
///
/// The skeleton fills the space offered to it. Give it an explicit size with
/// [`SkeletonView::width`] and [`SkeletonView::height`], or compose it inside
/// layouts that size their children (rows of a list, a `sized_box`, a flex
/// with fixed cross axis). For a circular placeholder set a square size and a
/// large [`SkeletonView::corner_radius`].
///
/// While [`animated`](SkeletonTheme::animated) is set, a shimmer sweep runs
/// continuously; pass `.animated(false)` for a static block.
pub fn skeleton<State: 'static, Action: 'static>() -> SkeletonView<State, Action> {
    SkeletonView {
        width: None,
        height: None,
        corner_radius: None,
        animated: None,
        theme: None,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`skeleton`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct SkeletonView<State: 'static, Action: 'static> {
    width: Option<Length>,
    height: Option<Length>,
    corner_radius: Option<Length>,
    animated: Option<bool>,
    theme: Option<SkeletonTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> SkeletonView<State, Action> {
    /// Sets an explicit width, overriding the offered width.
    pub fn width(mut self, width: impl Into<Option<Length>>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets an explicit height, overriding the offered height.
    pub fn height(mut self, height: impl Into<Option<Length>>) -> Self {
        self.height = height.into();
        self
    }

    /// Overrides the corner radius for this instance.
    ///
    /// Set a large value together with a square [`width`](Self::width) and
    /// [`height`](Self::height) for a circular placeholder.
    pub fn corner_radius(mut self, corner_radius: impl Into<Option<Length>>) -> Self {
        self.corner_radius = corner_radius.into();
        self
    }

    /// Overrides whether the shimmer sweep animates for this instance.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = Some(animated);
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `SkeletonTheme` provided in the
    /// environment and over the skeleton theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: SkeletonTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> SkeletonTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn style(&self, theme: &SkeletonTheme) -> SkeletonStyle {
        SkeletonStyle {
            color: theme.color,
            highlight_color: theme.highlight_color,
            corner_radius: self.corner_radius.unwrap_or(theme.corner_radius),
            animated: self.animated.unwrap_or(theme.animated),
        }
    }
}

/// The resolved state retained by a [`SkeletonView`] between rebuilds.
pub struct SkeletonViewState {
    style: SkeletonStyle,
    width: Option<Length>,
    height: Option<Length>,
}

impl<State: 'static, Action: 'static> ViewMarker for SkeletonView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for SkeletonView<State, Action> {
    type Element = Pod<LowLevelSkeleton>;
    type ViewState = SkeletonViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let style = self.style(&theme);
        let widget = LowLevelSkeleton::new(style)
            .width(self.width)
            .height(self.height);
        (
            ctx.create_pod(widget),
            SkeletonViewState {
                style,
                width: self.width,
                height: self.height,
            },
        )
    }

    fn rebuild(
        &self,
        _prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        let style = self.style(&theme);
        if style != view_state.style {
            LowLevelSkeleton::set_style(&mut element, style);
            view_state.style = style;
        }
        if self.width != view_state.width {
            LowLevelSkeleton::set_width(&mut element, self.width);
            view_state.width = self.width;
        }
        if self.height != view_state.height {
            LowLevelSkeleton::set_height(&mut element, self.height);
            view_state.height = self.height;
        }
    }

    fn teardown(
        &self,
        _view_state: &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        _element: Mut<'_, Self::Element>,
    ) {
    }

    fn message(
        &self,
        _view_state: &mut Self::ViewState,
        _message_ctx: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) -> MessageResult<Action> {
        MessageResult::Nop
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_uses_surface_high_with_on_surface_sheen() {
        let scheme = ColorScheme::default();
        let radius = Radius::default();
        let theme = SkeletonTheme::default();
        assert_eq!(theme.color, scheme.surface_container_high);
        assert_eq!(
            theme.highlight_color,
            mix(scheme.surface_container_high, scheme.on_surface, 0.12)
        );
        assert_eq!(theme.corner_radius, Length::px(radius.md));
        assert!(theme.animated);
    }

    #[test]
    fn from_theme_data_uses_active_radius() {
        let radius = Radius {
            md: 7.0,
            ..Radius::default()
        };
        let data = ThemeData::dark().with_radius(radius);
        let theme = SkeletonTheme::from_theme_data(&data);
        assert_eq!(theme.corner_radius, Length::px(7.0));
        assert_eq!(theme.color, data.color_scheme().surface_container_high);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<SkeletonTheme>();
        assert_eq!(theme.color, data.color_scheme().surface_container_high);
    }

    #[test]
    fn skeleton_builder_preserves_options() {
        let view = skeleton::<(), ()>()
            .width(Length::px(120.0))
            .height(Length::px(16.0))
            .corner_radius(Length::px(999.0))
            .animated(false)
            .theme(SkeletonTheme {
                color: Color::from_rgb8(1, 2, 3),
                ..SkeletonTheme::default()
            });
        assert_eq!(view.width, Some(Length::px(120.0)));
        assert_eq!(view.height, Some(Length::px(16.0)));
        assert_eq!(view.corner_radius, Some(Length::px(999.0)));
        assert_eq!(view.animated, Some(false));
        assert_eq!(
            view.theme.as_ref().unwrap().color,
            Color::from_rgb8(1, 2, 3)
        );
    }

    #[test]
    fn style_resolution_applies_overrides() {
        let view = skeleton::<(), ()>()
            .corner_radius(Length::px(2.0))
            .animated(false);
        let theme = SkeletonTheme::default();
        let style = view.style(&theme);
        assert_eq!(style.corner_radius, Length::px(2.0));
        assert!(!style.animated);
        assert_eq!(style.color, theme.color);
        assert_eq!(style.highlight_color, theme.highlight_color);
    }
}
