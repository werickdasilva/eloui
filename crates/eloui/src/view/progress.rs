//! Themed progress indicator view.

use std::marker::PhantomData;

use super::color::mix;
pub use crate::widgets::{ProgressColors, ProgressShape};
use crate::{
    theme::{ColorScheme, ComponentTheme, Spacing, ThemeData, resolve_component},
    widgets::Progress as LowLevelProgress,
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::layout::Length,
};

/// The theme of [`ProgressView`]s.
///
/// A `ProgressTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one progress indicator with [`ProgressView::theme`]. When no theme
/// is provided, it is derived from the active [`ThemeData`], then falls back
/// to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressTheme {
    /// Colors in the normal state.
    pub colors: ProgressColors,
    /// Muted colors used when [`ProgressView::disabled`] is enabled.
    pub disabled_colors: ProgressColors,
    /// Thickness of a linear progress bar.
    pub track_height: Length,
    /// Thickness of a circular progress ring.
    pub stroke_width: Length,
    /// Outer diameter of a circular progress ring.
    pub diameter: Length,
}

impl ProgressTheme {
    /// Derives progress colors and metrics from a color scheme.
    ///
    /// The indicator uses the `primary` role over a
    /// `surface_container_highest` track.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        Self {
            colors: ProgressColors::new(scheme.surface_container_highest, scheme.primary),
            disabled_colors: ProgressColors::new(
                mix(scheme.on_surface, scheme.surface, 0.88),
                scheme.on_surface_variant,
            ),
            track_height: Length::px(spacing.xs * 1.5),
            stroke_width: Length::px(spacing.xs),
            diameter: Length::px(spacing.xxxl),
        }
    }

    /// Derives progress colors and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let mut progress = Self::from_color_scheme(data.color_scheme());
        progress.track_height = Length::px(spacing.xs * 1.5);
        progress.stroke_width = Length::px(spacing.xs);
        progress.diameter = Length::px(spacing.xxxl);
        progress
    }
}

impl Default for ProgressTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for ProgressTheme {}

impl ComponentTheme for ProgressTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        ProgressTheme::from_theme_data(data)
    }
}

/// Creates a horizontal linear progress bar at `value`.
///
/// `value` ranges from `0.0` (empty) to `1.0` (full) and is clamped by the
/// widget. The bar fills the width offered by the layout; wrap it in a
/// stretched container to control its width. Use [`progress_circular`] for a
/// ring, or [`ProgressView::indeterminate`] for an animated bar of unknown
/// duration.
pub fn progress<State: 'static, Action: 'static>(value: f64) -> ProgressView<State, Action> {
    ProgressView::new(ProgressShape::Linear, value)
}

/// Creates a circular progress ring at `value`.
///
/// `value` ranges from `0.0` (empty) to `1.0` (full) and is clamped by the
/// widget. The ring is sized by the theme [`diameter`](ProgressTheme::diameter)
/// or [`ProgressView::diameter`]. Use [`ProgressView::indeterminate`] for an
/// animated ring of unknown progress.
pub fn progress_circular<State: 'static, Action: 'static>(
    value: f64,
) -> ProgressView<State, Action> {
    ProgressView::new(ProgressShape::Circular, value)
}

/// A progress indicator, linear or circular, determinate or indeterminate.
///
/// Build with [`progress`] or [`progress_circular`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ProgressView<State: 'static, Action: 'static> {
    shape: ProgressShape,
    value: f64,
    indeterminate: bool,
    disabled: bool,
    track_height: Option<Length>,
    stroke_width: Option<Length>,
    diameter: Option<Length>,
    theme: Option<ProgressTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> ProgressView<State, Action> {
    fn new(shape: ProgressShape, value: f64) -> Self {
        Self {
            shape,
            value,
            indeterminate: false,
            disabled: false,
            track_height: None,
            stroke_width: None,
            diameter: None,
            theme: None,
            phantom: PhantomData,
        }
    }

    /// Overrides the thickness of a linear progress bar.
    pub fn track_height(mut self, height: Length) -> Self {
        self.track_height = Some(height);
        self
    }

    /// Overrides the thickness of a circular progress ring.
    pub fn stroke_width(mut self, width: Length) -> Self {
        self.stroke_width = Some(width);
        self
    }

    /// Overrides the outer diameter of a circular progress ring.
    pub fn diameter(mut self, diameter: Length) -> Self {
        self.diameter = Some(diameter);
        self
    }

    /// Enables or disables the animated indeterminate mode.
    ///
    /// While enabled the indicator loops an animation for work of unknown
    /// duration and `value` is ignored. Works for both linear bars and
    /// circular rings.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Uses muted disabled colors for the indicator.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `ProgressTheme` provided in the
    /// environment and over the progress theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: ProgressTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ProgressTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn colors(&self, theme: &ProgressTheme) -> ProgressColors {
        if self.disabled {
            theme.disabled_colors
        } else {
            theme.colors
        }
    }

    fn metrics(&self, theme: &ProgressTheme) -> (Length, Length, Length) {
        (
            self.track_height.unwrap_or(theme.track_height),
            self.stroke_width.unwrap_or(theme.stroke_width),
            self.diameter.unwrap_or(theme.diameter),
        )
    }
}

/// The resolved state retained by a [`ProgressView`] between rebuilds.
pub struct ProgressViewState {
    theme: ProgressTheme,
}

impl<State: 'static, Action: 'static> ViewMarker for ProgressView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for ProgressView<State, Action> {
    type Element = Pod<LowLevelProgress>;
    type ViewState = ProgressViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let colors = self.colors(&theme);
        let (track_height, stroke_width, diameter) = self.metrics(&theme);

        let widget = LowLevelProgress::new(self.shape, self.value, colors)
            .track_height(track_height)
            .stroke_width(stroke_width)
            .diameter(diameter)
            .indeterminate(self.indeterminate);

        (ctx.create_pod(widget), ProgressViewState { theme })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        let previous_theme = view_state.theme.clone();

        let colors = self.colors(&theme);
        if colors != prev.colors(&previous_theme) {
            LowLevelProgress::set_colors(&mut element, colors);
        }
        if self.value != prev.value {
            LowLevelProgress::set_value(&mut element, self.value);
        }
        if self.indeterminate != prev.indeterminate {
            LowLevelProgress::set_indeterminate(&mut element, self.indeterminate);
        }

        let metrics = self.metrics(&theme);
        let previous_metrics = prev.metrics(&previous_theme);
        if metrics.0 != previous_metrics.0 {
            LowLevelProgress::set_track_height(&mut element, metrics.0);
        }
        if metrics.1 != previous_metrics.1 {
            LowLevelProgress::set_stroke_width(&mut element, metrics.1);
        }
        if metrics.2 != previous_metrics.2 {
            LowLevelProgress::set_diameter(&mut element, metrics.2);
        }

        view_state.theme = theme;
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
        _message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) -> MessageResult<Action> {
        MessageResult::Nop
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors_and_spacing() {
        let scheme = ColorScheme::default();
        let theme = ProgressTheme::default();
        assert_eq!(
            theme.colors,
            ProgressColors::new(scheme.surface_container_highest, scheme.primary)
        );
        assert_eq!(
            theme.disabled_colors,
            ProgressColors::new(
                mix(scheme.on_surface, scheme.surface, 0.88),
                scheme.on_surface_variant
            )
        );
        let spacing = Spacing::default();
        assert_eq!(theme.track_height, Length::px(spacing.xs * 1.5));
        assert_eq!(theme.stroke_width, Length::px(spacing.xs));
        assert_eq!(theme.diameter, Length::px(spacing.xxxl));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_spacing() {
        let data = ThemeData::dark();
        let theme = ProgressTheme::from_theme_data(&data);
        assert_eq!(
            theme.colors,
            ProgressColors::new(
                data.color(ColorRole::SurfaceContainerHighest),
                data.color(ColorRole::Primary)
            )
        );
        assert_eq!(
            theme.disabled_colors.indicator,
            data.color(ColorRole::OnSurfaceVariant)
        );
        assert_eq!(theme.track_height, Length::px(data.spacing().xs * 1.5));
        assert_eq!(theme.stroke_width, Length::px(data.spacing().xs));
        assert_eq!(theme.diameter, Length::px(data.spacing().xxxl));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<ProgressTheme>();
        assert_eq!(
            theme.colors,
            ProgressColors::new(
                data.color(ColorRole::SurfaceContainerHighest),
                data.color(ColorRole::Primary)
            )
        );
    }

    #[test]
    fn metric_overrides_and_disabled_colors_win_over_theme() {
        let theme = ProgressTheme::default();
        let view: ProgressView<(), ()> = progress(0.5)
            .track_height(Length::px(10.0))
            .stroke_width(Length::px(5.0))
            .diameter(Length::px(64.0))
            .disabled(true);
        assert_eq!(
            view.metrics(&theme),
            (Length::px(10.0), Length::px(5.0), Length::px(64.0))
        );
        assert_eq!(view.colors(&theme), theme.disabled_colors);
    }

    #[test]
    fn indeterminate_builder_preserves_value() {
        let view: ProgressView<(), ()> = progress(0.5);
        assert!(!view.indeterminate);
        let view: ProgressView<(), ()> = progress_circular(0.5).indeterminate(true);
        assert!(view.indeterminate);
        assert_eq!(view.shape, ProgressShape::Circular);
    }
}
