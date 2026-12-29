//! Low-level themed spinner widget.

use std::time::Duration;

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesMut,
        PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut,
    },
    imaging::Painter,
    kurbo::{Arc, Axis, Cap, Point, Size, Stroke, Vec2},
    layout::{LenReq, Length},
};

use masonry::peniko::Color;

/// The colors of a [`Spinner`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinnerColors {
    /// The color of the full circular track.
    pub track: Color,
    /// The color of the rotating arc.
    pub indicator: Color,
}

impl SpinnerColors {
    /// Creates a set of spinner colors.
    pub const fn new(track: Color, indicator: Color) -> Self {
        Self { track, indicator }
    }
}

/// A non-interactive indeterminate spinner.
///
/// The higher-level `eloui::view::SpinnerView` creates this
/// widget and supplies its colors, diameter, stroke width and rotation
/// duration. The widget animates a rotating arc over a full circular track.
pub struct Spinner {
    colors: SpinnerColors,
    diameter: Length,
    stroke_width: Length,
    duration: Duration,
    rotation_progress: f64,
}

impl Spinner {
    /// Creates a spinner with the given colors and default metrics.
    pub fn new(colors: SpinnerColors) -> Self {
        Self {
            colors,
            diameter: Length::px(32.0),
            stroke_width: Length::px(4.0),
            duration: Duration::from_millis(1000),
            rotation_progress: 0.0,
        }
    }

    /// Sets the outer diameter of the spinner.
    pub fn diameter(mut self, diameter: Length) -> Self {
        self.diameter = diameter;
        self
    }

    /// Sets the thickness of the spinner ring and rotating arc.
    pub fn stroke_width(mut self, width: Length) -> Self {
        self.stroke_width = width;
        self
    }

    /// Sets the full rotation period of the spinner.
    ///
    /// A zero duration stops the animation at its current rotation.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the track and indicator colors.
    pub fn colors(mut self, colors: SpinnerColors) -> Self {
        self.colors = colors;
        self
    }

    /// Updates the track and indicator colors.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: SpinnerColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.ctx.request_paint_only();
        }
    }

    /// Updates the outer diameter at runtime.
    pub fn set_diameter(this: &mut WidgetMut<'_, Self>, diameter: Length) {
        if this.widget.diameter != diameter {
            this.widget.diameter = diameter;
            this.ctx.request_layout();
            this.ctx.request_paint_only();
        }
    }

    /// Updates the ring thickness at runtime.
    pub fn set_stroke_width(this: &mut WidgetMut<'_, Self>, width: Length) {
        if this.widget.stroke_width != width {
            this.widget.stroke_width = width;
            this.ctx.request_paint_only();
        }
    }

    /// Updates the full rotation period at runtime.
    ///
    /// A zero duration stops the animation at its current rotation.
    pub fn set_duration(this: &mut WidgetMut<'_, Self>, duration: Duration) {
        if this.widget.duration != duration {
            this.widget.duration = duration;
            if !duration.is_zero() {
                this.ctx.request_anim_frame();
            }
        }
    }
}

impl Widget for Spinner {
    type Action = NoAction;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::WidgetAdded) && !self.duration.is_zero() {
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        if self.duration.is_zero() {
            return;
        }

        self.rotation_progress = advance_phase(self.rotation_progress, interval, self.duration);
        ctx.request_anim_frame();
        ctx.request_paint_only();
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        self.diameter
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        let side = rect.width().min(rect.height());
        let stroke_width = self.stroke_width.get().min(side * 0.5);
        if side <= 0.0 || stroke_width <= 0.0 {
            return;
        }

        let center = Point::new(rect.x0 + rect.width() * 0.5, rect.y0 + rect.height() * 0.5);
        let radius = (side - stroke_width) * 0.5;
        if radius <= 0.0 {
            return;
        }
        let stroke = Stroke::new(stroke_width);

        if self.colors.track.components[3] > 0.0 {
            let ring = Arc::new(
                center,
                Vec2::new(radius, radius),
                0.0,
                std::f64::consts::TAU,
                0.0,
            );
            painter.stroke(ring, &stroke, self.colors.track).draw();
        }

        if self.colors.indicator.components[3] > 0.0 {
            let sweep = std::f64::consts::PI * 5.0 / 8.0;
            let start =
                -std::f64::consts::FRAC_PI_2 + self.rotation_progress * std::f64::consts::TAU;
            let arc = Arc::new(center, Vec2::new(radius, radius), start, sweep, 0.0);
            let cap_stroke = Stroke {
                start_cap: Cap::Round,
                end_cap: Cap::Round,
                ..stroke
            };
            painter
                .stroke(arc, &cap_stroke, self.colors.indicator)
                .draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::ProgressIndicator
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// Advances a looping `0.0..=1.0` phase by one frame and wraps it.
pub(crate) fn advance_phase(progress: f64, interval_ns: u64, duration: Duration) -> f64 {
    let duration_secs = duration.as_secs_f64();
    if duration_secs <= 0.0 {
        return progress;
    }
    let frame_secs = interval_ns as f64 * 1e-9;
    (progress + frame_secs / duration_secs).rem_euclid(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::harness;

    #[test]
    fn accessibility_exposes_progress_indicator_role() {
        let mut harness = harness(Spinner::new(colors()));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("spinner should have an access node");
        assert_eq!(node.role(), Role::ProgressIndicator);
    }

    fn colors() -> SpinnerColors {
        SpinnerColors::new(Color::BLACK, Color::WHITE)
    }

    #[test]
    fn rotation_advances_and_wraps() {
        let duration = Duration::from_secs(1);
        assert!((advance_phase(0.0, 500_000_000, duration) - 0.5).abs() < 1e-9);
        assert!((advance_phase(0.75, 500_000_000, duration) - 0.25).abs() < 1e-9);
        assert_eq!(advance_phase(0.4, 500_000_000, Duration::ZERO), 0.4);
    }

    #[test]
    fn builders_update_default_metrics() {
        let spinner = Spinner::new(colors())
            .diameter(Length::px(48.0))
            .stroke_width(Length::px(6.0))
            .duration(Duration::from_millis(800));
        assert_eq!(spinner.diameter, Length::px(48.0));
        assert_eq!(spinner.stroke_width, Length::px(6.0));
        assert_eq!(spinner.duration, Duration::from_millis(800));
    }
}
