//! Themed slider view.

use std::{marker::PhantomData, sync::Arc};

use super::color::{darken, lighten, mix};
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, TextStyle, TextTheme, TextVariant,
        ThemeData, focus_ring, resolve_component,
    },
    widgets::{Slider, SliderMoved, SliderStateColors, StatefulSliderColors, format_value},
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length, parley::LineHeight, widgets::Label as MasonryLabel},
    style::Style,
    view::label,
};

/// The theme of [`SliderView`]s.
///
/// A `SliderTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one slider with [`SliderView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct SliderTheme {
    /// Colors of the track and thumb per interaction state.
    pub colors: StatefulSliderColors,
    /// Typography of the label. Its color is used while enabled.
    pub label_style: TextStyle,
    /// Label color while disabled.
    pub label_disabled_color: Color,
    /// Height of the track.
    pub track_height: Length,
    /// Diameter of the thumb.
    pub thumb_size: Length,
    /// Gap between the track and the label.
    pub gap: Length,
}

impl SliderTheme {
    /// Derives slider colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let hovered_primary = darken(scheme.primary, 0.15);
        let active_primary = darken(scheme.primary, 0.30);
        let disabled = SliderStateColors::new(
            scheme.on_surface_variant,
            mix(scheme.on_surface, scheme.surface, 0.88),
            scheme.on_surface_variant,
            scheme.on_surface_variant,
        );

        Self {
            colors: StatefulSliderColors::new(
                SliderStateColors::new(
                    scheme.primary,
                    scheme.surface_container_highest,
                    scheme.primary,
                    scheme.on_surface_variant,
                ),
                SliderStateColors::new(
                    hovered_primary,
                    lighten(scheme.surface_container_highest, 0.04),
                    hovered_primary,
                    scheme.on_surface_variant,
                ),
                SliderStateColors::new(
                    active_primary,
                    lighten(scheme.surface_container_highest, 0.08),
                    active_primary,
                    scheme.on_surface_variant,
                ),
                disabled,
            ),
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium),
            label_disabled_color: scheme.on_surface_variant,
            track_height: Length::px(4.0),
            thumb_size: Length::px(20.0),
            gap: Length::px(8.0),
        }
    }

    /// Derives slider colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut slider = Self::from_color_scheme(data.color_scheme());
        slider.label_style = data.text_style(TextVariant::BodyMedium);
        slider.gap = Length::px(data.spacing().sm);
        slider
    }
}

impl Default for SliderTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for SliderTheme {}

impl ComponentTheme for SliderTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        SliderTheme::from_theme_data(data)
    }
}

type SliderCallback<State, Action> = Arc<dyn Fn(&mut State, f64) -> Action + Send + Sync>;

/// Creates a themed slider at `value`, over the default range `0.0..=1.0`.
///
/// Use [`SliderView::range`] to set another range, [`SliderView::step`] for
/// discrete values, [`SliderView::label`] for a label to the right of the
/// track and [`SliderView::on_change`] to handle value changes.
pub fn slider<State: 'static, Action: 'static>(value: f64) -> SliderView<State, Action> {
    SliderView {
        label: ArcStr::default(),
        value,
        min: 0.0,
        max: 1.0,
        step: None,
        show_ticks: true,
        show_value: false,
        on_change: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`slider`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct SliderView<State: 'static, Action: 'static> {
    label: ArcStr,
    value: f64,
    min: f64,
    max: f64,
    step: Option<f64>,
    show_ticks: bool,
    show_value: bool,
    on_change: Option<SliderCallback<State, Action>>,
    disabled: bool,
    theme: Option<SliderTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> SliderView<State, Action> {
    /// Sets the label shown to the right of the track.
    pub fn label(mut self, label: impl Into<ArcStr>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets the value range (`min..=max`).
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Sets the stepping interval: values snap to `min + k * step`.
    /// Non-positive steps are ignored by the widget (continuous slider).
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// Sets whether tick marks are painted at each step position.
    ///
    /// Ticks only appear when [`SliderView::step`] is set; enabled by
    /// default.
    pub fn show_ticks(mut self, show_ticks: bool) -> Self {
        self.show_ticks = show_ticks;
        self
    }

    /// Sets whether the current value is shown next to the label.
    ///
    /// The value is appended to the label text as `"label: value"` (or shown
    /// alone when there is no label) and updates live while dragging, since
    /// the controlled value flows back through rebuilds.
    pub fn show_value(mut self, show_value: bool) -> Self {
        self.show_value = show_value;
        self
    }

    /// Sets the callback invoked with the new value when the slider moves
    /// (pointer drag, keyboard or accessibility actions).
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, f64) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether the slider is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `SliderTheme` provided in the environment
    /// and over the slider theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: SliderTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> SliderTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    /// The text shown next to the track: the label, plus the current value
    /// when [`SliderView::show_value`] is enabled.
    fn display_text(&self) -> ArcStr {
        if !self.show_value {
            return self.label.clone();
        }
        let value = format_value(self.value);
        if self.label.is_empty() {
            value.into()
        } else {
            format!("{}: {}", self.label, value).into()
        }
    }

    fn styled_label(
        &self,
        theme: &SliderTheme,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let color = if self.disabled {
            theme.label_disabled_color
        } else {
            theme.label_style.color
        };
        label(self.display_text())
            .text_size(theme.label_style.font_size)
            .weight(theme.label_style.font_weight)
            .line_height(LineHeight::Absolute(theme.label_style.line_height))
            .letter_spacing(theme.label_style.letter_spacing)
            .color(color)
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0x5c31_d3a9);

/// The resolved state retained by a [`SliderView`] between rebuilds.
pub struct SliderViewState {
    theme: SliderTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for SliderView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for SliderView<State, Action> {
    type Element = Pod<Slider>;
    type ViewState = SliderViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme).build(ctx, app_state)
        });

        let mut widget = Slider::new(
            label_element.new_widget.erased(),
            self.min,
            self.max,
            self.value,
            theme.colors,
        )
        .label_colors(theme.label_style.color, theme.label_disabled_color)
        .track_height(theme.track_height)
        .thumb_size(theme.thumb_size)
        .gap(theme.gap)
        .has_label(!self.display_text().is_empty())
        .show_ticks(self.show_ticks)
        .focus_ring(focus_ring)
        .disabled(self.disabled);
        if let Some(step) = self.step {
            widget = widget.step(step);
        }

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, SliderViewState { theme, focus_ring })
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
            Slider::set_colors(&mut element, theme.colors);
            Slider::set_label_colors(
                &mut element,
                theme.label_style.color,
                theme.label_disabled_color,
            );
            Slider::set_metrics(
                &mut element,
                theme.track_height,
                theme.thumb_size,
                theme.gap,
            );
        }
        if !self.display_text().is_empty() != !prev.display_text().is_empty() {
            Slider::set_has_label(&mut element, !self.display_text().is_empty());
        }
        if self.show_ticks != prev.show_ticks {
            Slider::set_show_ticks(&mut element, self.show_ticks);
        }
        if focus_ring != view_state.focus_ring {
            Slider::set_focus_ring(&mut element, focus_ring);
        }

        let range_changed = self.min != prev.min || self.max != prev.max;
        if range_changed {
            Slider::set_range(&mut element, self.min, self.max);
            Slider::set_value(&mut element, self.value);
        }
        if self.step != prev.step {
            Slider::set_step(&mut element, self.step);
            Slider::set_value(&mut element, self.value);
        } else if !range_changed && self.value != prev.value {
            Slider::set_value(&mut element, self.value);
        }
        if self.disabled != prev.disabled {
            Slider::set_disabled(&mut element, self.disabled);
        }

        let label_view = self.styled_label(&theme);
        let prev_label_view = prev.styled_label(&previous_theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                Slider::label_mut(&mut element).downcast(),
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
                Slider::label_mut(&mut element).downcast(),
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
                    Slider::label_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<SliderMoved>() {
                Some(moved) => match &self.on_change {
                    Some(on_change) => MessageResult::Action(on_change(app_state, moved.0)),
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
        let theme = SliderTheme::default();
        assert_eq!(theme.colors.normal.active_track, scheme.primary);
        assert_eq!(
            theme.colors.normal.inactive_track,
            scheme.surface_container_highest
        );
        assert_eq!(theme.colors.normal.thumb, scheme.primary);
        assert_eq!(theme.colors.normal.tick, scheme.on_surface_variant);
        assert_eq!(
            theme.label_style,
            TextTheme::from_color_scheme(&scheme).style(TextVariant::BodyMedium)
        );
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = SliderTheme::from_theme_data(&data);
        assert_eq!(
            theme.colors.normal.active_track,
            data.color(ColorRole::Primary)
        );
        assert_eq!(
            theme.colors.normal.inactive_track,
            data.color(ColorRole::SurfaceContainerHighest)
        );
        assert_eq!(theme.label_style, data.text_style(TextVariant::BodyMedium));
        assert_eq!(theme.gap, Length::px(data.spacing().sm));
    }

    #[test]
    fn interaction_and_disabled_states_differ() {
        let theme = SliderTheme::default();
        assert_ne!(
            theme.colors.normal.active_track,
            theme.colors.hovered.active_track
        );
        assert_ne!(
            theme.colors.hovered.active_track,
            theme.colors.active.active_track
        );
        assert_ne!(
            theme.colors.normal.inactive_track,
            theme.colors.hovered.inactive_track
        );
        assert_ne!(
            theme.colors.disabled.active_track,
            theme.colors.normal.active_track
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let slider = data.component::<SliderTheme>();
        assert_eq!(
            slider.colors.normal.active_track,
            data.color(ColorRole::Primary)
        );
        assert_eq!(slider.label_style, data.text_style(TextVariant::BodyMedium));
    }

    #[test]
    fn show_ticks_builder_preserves_value() {
        let view: SliderView<(), ()> = slider(0.5);
        assert!(view.show_ticks);

        let view: SliderView<(), ()> = slider(0.5).step(0.1).show_ticks(false);
        assert!(!view.show_ticks);
        assert_eq!(view.step, Some(0.1));
    }

    #[test]
    fn show_value_builder_preserves_value() {
        let view: SliderView<(), ()> = slider(0.5);
        assert!(!view.show_value);

        let view: SliderView<(), ()> = slider(0.5).show_value(true);
        assert!(view.show_value);
    }

    #[test]
    fn display_text_appends_value_only_when_enabled() {
        let plain: SliderView<(), ()> = slider(42.0).label("Volume");
        assert_eq!(&*plain.display_text(), "Volume");

        let with_value: SliderView<(), ()> =
            slider(42.0).label("Volume").show_value(true);
        assert_eq!(&*with_value.display_text(), "Volume: 42");

        // Without a label the value stands alone and still counts as label
        // content for layout.
        let value_only: SliderView<(), ()> = slider(0.5).range(0.0, 1.0).show_value(true);
        assert_eq!(&*value_only.display_text(), "0.5");
        assert!(!value_only.display_text().is_empty());

        let off: SliderView<(), ()> = slider(42.0).show_value(false);
        assert!(off.display_text().is_empty());
    }
}
