//! Themed spinner view.

use std::{marker::PhantomData, time::Duration};

use super::color::mix;
use eloui_base::widgets::Spinner as LowLevelSpinner;
pub use eloui_base::widgets::SpinnerColors;
use eloui_theme::{ColorScheme, ComponentTheme, Spacing, ThemeData, resolve_component};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::layout::Length,
};

/// The theme of [`SpinnerView`]s.
///
/// A `SpinnerTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one spinner with [`SpinnerView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct SpinnerTheme {
    /// Colors in the normal state.
    pub colors: SpinnerColors,
    /// Muted colors used when [`SpinnerView::disabled`] is enabled.
    pub disabled_colors: SpinnerColors,
    /// Outer diameter of the spinner.
    pub diameter: Length,
    /// Thickness of the spinner ring and rotating arc.
    pub stroke_width: Length,
    /// Full rotation period of the spinner.
    pub duration: Duration,
}

impl SpinnerTheme {
    /// Derives spinner colors and metrics from a color scheme.
    ///
    /// The rotating arc uses the `primary` role over a
    /// `surface_container_highest` track.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        Self {
            colors: SpinnerColors::new(scheme.surface_container_highest, scheme.primary),
            disabled_colors: SpinnerColors::new(
                mix(scheme.on_surface, scheme.surface, 0.88),
                scheme.on_surface_variant,
            ),
            diameter: Length::px(spacing.xxl),
            stroke_width: Length::px(spacing.xs),
            duration: Duration::from_millis(1000),
        }
    }

    /// Derives spinner colors and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let mut spinner = Self::from_color_scheme(data.color_scheme());
        spinner.diameter = Length::px(spacing.xxl);
        spinner.stroke_width = Length::px(spacing.xs);
        spinner
    }
}

impl Default for SpinnerTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for SpinnerTheme {}

impl ComponentTheme for SpinnerTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        SpinnerTheme::from_theme_data(data)
    }
}

/// Creates an indeterminate themed spinner.
///
/// The spinner animates continuously and is display-only. Use
/// [`SpinnerView::diameter`], [`SpinnerView::stroke_width`] and
/// [`SpinnerView::duration`] to override the theme metrics.
pub fn spinner<State: 'static, Action: 'static>() -> SpinnerView<State, Action> {
    SpinnerView {
        disabled: false,
        diameter: None,
        stroke_width: None,
        duration: None,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`spinner`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct SpinnerView<State: 'static, Action: 'static> {
    disabled: bool,
    diameter: Option<Length>,
    stroke_width: Option<Length>,
    duration: Option<Duration>,
    theme: Option<SpinnerTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> SpinnerView<State, Action> {
    /// Overrides the outer diameter of the spinner.
    pub fn diameter(mut self, diameter: Length) -> Self {
        self.diameter = Some(diameter);
        self
    }

    /// Overrides the thickness of the spinner ring and rotating arc.
    pub fn stroke_width(mut self, width: Length) -> Self {
        self.stroke_width = Some(width);
        self
    }

    /// Overrides the full rotation period of the spinner.
    ///
    /// A zero duration stops the animation at its current rotation.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Uses muted disabled colors for the spinner.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `SpinnerTheme` provided in the
    /// environment and over the spinner theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: SpinnerTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> SpinnerTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn colors(&self, theme: &SpinnerTheme) -> SpinnerColors {
        if self.disabled {
            theme.disabled_colors
        } else {
            theme.colors
        }
    }

    fn metrics(&self, theme: &SpinnerTheme) -> (Length, Length, Duration) {
        (
            self.diameter.unwrap_or(theme.diameter),
            self.stroke_width.unwrap_or(theme.stroke_width),
            self.duration.unwrap_or(theme.duration),
        )
    }
}

/// The resolved state retained by a [`SpinnerView`] between rebuilds.
pub struct SpinnerViewState {
    theme: SpinnerTheme,
}

impl<State: 'static, Action: 'static> ViewMarker for SpinnerView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for SpinnerView<State, Action> {
    type Element = Pod<LowLevelSpinner>;
    type ViewState = SpinnerViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let colors = self.colors(&theme);
        let (diameter, stroke_width, duration) = self.metrics(&theme);

        let widget = LowLevelSpinner::new(colors)
            .diameter(diameter)
            .stroke_width(stroke_width)
            .duration(duration);

        (ctx.create_pod(widget), SpinnerViewState { theme })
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
            LowLevelSpinner::set_colors(&mut element, colors);
        }

        let metrics = self.metrics(&theme);
        let previous_metrics = prev.metrics(&previous_theme);
        if metrics.0 != previous_metrics.0 {
            LowLevelSpinner::set_diameter(&mut element, metrics.0);
        }
        if metrics.1 != previous_metrics.1 {
            LowLevelSpinner::set_stroke_width(&mut element, metrics.1);
        }
        if metrics.2 != previous_metrics.2 {
            LowLevelSpinner::set_duration(&mut element, metrics.2);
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
    use eloui_theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors_and_spacing() {
        let scheme = ColorScheme::default();
        let theme = SpinnerTheme::default();
        assert_eq!(
            theme.colors,
            SpinnerColors::new(scheme.surface_container_highest, scheme.primary)
        );
        assert_eq!(
            theme.disabled_colors,
            SpinnerColors::new(
                mix(scheme.on_surface, scheme.surface, 0.88),
                scheme.on_surface_variant
            )
        );
        let spacing = Spacing::default();
        assert_eq!(theme.diameter, Length::px(spacing.xxl));
        assert_eq!(theme.stroke_width, Length::px(spacing.xs));
        assert_eq!(theme.duration, Duration::from_millis(1000));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_spacing() {
        let data = ThemeData::dark();
        let theme = SpinnerTheme::from_theme_data(&data);
        assert_eq!(
            theme.colors,
            SpinnerColors::new(
                data.color(ColorRole::SurfaceContainerHighest),
                data.color(ColorRole::Primary)
            )
        );
        assert_eq!(
            theme.disabled_colors.indicator,
            data.color(ColorRole::OnSurfaceVariant)
        );
        assert_eq!(theme.diameter, Length::px(data.spacing().xxl));
        assert_eq!(theme.stroke_width, Length::px(data.spacing().xs));
        assert_eq!(theme.duration, Duration::from_millis(1000));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<SpinnerTheme>();
        assert_eq!(
            theme.colors,
            SpinnerColors::new(
                data.color(ColorRole::SurfaceContainerHighest),
                data.color(ColorRole::Primary)
            )
        );
    }

    #[test]
    fn metric_overrides_and_disabled_colors_win_over_theme() {
        let theme = SpinnerTheme::default();
        let view: SpinnerView<(), ()> = spinner()
            .diameter(Length::px(48.0))
            .stroke_width(Length::px(6.0))
            .duration(Duration::from_millis(800))
            .disabled(true);
        assert_eq!(
            view.metrics(&theme),
            (
                Length::px(48.0),
                Length::px(6.0),
                Duration::from_millis(800)
            )
        );
        assert_eq!(view.colors(&theme), theme.disabled_colors);
    }
}
