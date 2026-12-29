//! Low-level themed progress indicator widget.

use std::time::Duration;

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Arc, Axis, Cap, Point, Rect, Size, Stroke, Vec2},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
    widgets::Label as MasonryLabel,
};

use crate::widgets::spinner::advance_phase;
use masonry::peniko::Color;

/// The shape of a [`Progress`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressShape {
    /// A horizontal bar that fills from left to right.
    #[default]
    Linear,
    /// A ring that fills clockwise from the top.
    Circular,
}

/// The colors of a [`Progress`] indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressColors {
    /// The color of the unfilled track.
    pub track: Color,
    /// The color of the filled portion.
    pub indicator: Color,
}

impl ProgressColors {
    /// Creates a set of progress indicator colors.
    pub const fn new(track: Color, indicator: Color) -> Self {
        Self { track, indicator }
    }
}

/// A non-interactive progress indicator, linear or circular.
///
/// The higher-level `eloui::view::ProgressView` creates this
/// widget and supplies its value, colors and metrics. The widget paints a
/// rounded track and the filled portion for the clamped `0.0..=1.0` value.
/// In [`indeterminate`](Self::indeterminate) mode it instead animates an
/// indeterminate indicator and ignores `value`.
pub struct Progress {
    label: WidgetPod<dyn Widget>,
    shape: ProgressShape,
    value: f64,
    indeterminate: bool,
    indeterminate_duration: Duration,
    phase: f64,
    colors: ProgressColors,
    label_color: masonry::peniko::Color,
    label_disabled_color: masonry::peniko::Color,
    has_label: bool,
    label_gap: Length,
    /// Width of the bar area assigned by the last layout; only used by the
    /// linear shape when `has_label` is set.
    track_width: f64,
    track_height: Length,
    stroke_width: Length,
    diameter: Length,
}

impl Progress {
    /// Creates a progress indicator of the given `shape` at `value`.
    ///
    /// `value` is clamped to `0.0..=1.0`. `colors` supplies the track and
    /// filled indicator colors.
    pub fn new(shape: ProgressShape, value: f64, colors: ProgressColors) -> Self {
        Self {
            label: MasonryLabel::new("").prepare().erased().to_pod(),
            shape,
            value: value.clamp(0.0, 1.0),
            indeterminate: false,
            indeterminate_duration: Duration::from_millis(1600),
            phase: 0.0,
            colors,
            label_color: masonry::peniko::Color::BLACK,
            label_disabled_color: masonry::peniko::Color::BLACK,
            has_label: false,
            label_gap: Length::px(8.0),
            track_width: 0.0,
            track_height: Length::px(6.0),
            stroke_width: Length::px(4.0),
            diameter: Length::px(48.0),
        }
    }

    /// Creates a horizontal linear progress bar at `value`.
    pub fn linear(value: f64, colors: ProgressColors) -> Self {
        Self::new(ProgressShape::Linear, value, colors)
    }

    /// Creates a circular progress ring at `value`.
    pub fn circular(value: f64, colors: ProgressColors) -> Self {
        Self::new(ProgressShape::Circular, value, colors)
    }

    /// Sets the bar thickness of a linear progress indicator.
    pub fn track_height(mut self, height: Length) -> Self {
        self.track_height = height;
        self
    }

    /// Sets the ring thickness of a circular progress indicator.
    pub fn stroke_width(mut self, width: Length) -> Self {
        self.stroke_width = width;
        self
    }

    /// Sets the outer diameter of a circular progress indicator.
    pub fn diameter(mut self, diameter: Length) -> Self {
        self.diameter = diameter;
        self
    }

    /// Sets the colors of the track and indicator.
    pub fn colors(mut self, colors: ProgressColors) -> Self {
        self.colors = colors;
        self
    }

    /// Enables or disables the animated indeterminate mode.
    ///
    /// While enabled the widget ignores `value` and loops an indeterminate
    /// animation over [`indeterminate_duration`](Self::indeterminate_duration).
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Sets the duration of one indeterminate animation cycle.
    ///
    /// A zero duration stops the animation at its current phase.
    pub fn indeterminate_duration(mut self, duration: Duration) -> Self {
        self.indeterminate_duration = duration;
        self
    }

    /// Sets whether the label child contributes to layout and spacing.
    ///
    /// Linear bars place the label to the right of the track; circular rings
    /// center it inside the ring. An empty label takes no space either way.
    pub fn has_label(mut self, has_label: bool) -> Self {
        self.has_label = has_label;
        self
    }

    /// Sets the gap between the indicator and the label.
    pub fn label_gap(mut self, gap: Length) -> Self {
        self.label_gap = gap;
        self
    }

    /// Sets the label text colors for the normal and disabled states.
    pub fn label_colors(
        mut self,
        color: masonry::peniko::Color,
        disabled_color: masonry::peniko::Color,
    ) -> Self {
        self.label_color = color;
        self.label_disabled_color = disabled_color;
        self
    }

    /// Replaces the label child widget (usually a styled
    /// [`Label`](masonry::widgets::Label)).
    pub fn label_widget(mut self, label: NewWidget<dyn Widget>) -> Self {
        self.label = label.to_pod();
        self
    }

    /// Sets the progress value (`0.0..=1.0`), clamping it to that range.
    pub fn set_value(this: &mut WidgetMut<'_, Self>, value: f64) {
        let value = value.clamp(0.0, 1.0);
        if this.widget.value != value {
            this.widget.value = value;
            this.ctx.request_paint_only();
            this.ctx.request_accessibility_update();
        }
    }

    /// Updates the track and indicator colors.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: ProgressColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.ctx.request_paint_only();
        }
    }

    /// Updates the bar thickness of a linear progress indicator.
    pub fn set_track_height(this: &mut WidgetMut<'_, Self>, height: Length) {
        if this.widget.track_height != height {
            this.widget.track_height = height;
            this.ctx.request_layout();
            this.ctx.request_paint_only();
        }
    }

    /// Updates the ring thickness of a circular progress indicator.
    pub fn set_stroke_width(this: &mut WidgetMut<'_, Self>, width: Length) {
        if this.widget.stroke_width != width {
            this.widget.stroke_width = width;
            this.ctx.request_paint_only();
        }
    }

    /// Updates the outer diameter of a circular progress indicator.
    pub fn set_diameter(this: &mut WidgetMut<'_, Self>, diameter: Length) {
        if this.widget.diameter != diameter {
            this.widget.diameter = diameter;
            this.ctx.request_layout();
            this.ctx.request_paint_only();
        }
    }

    /// Enables or disables the animated indeterminate mode.
    ///
    /// Enabling requests animation frames while the duration is non-zero;
    /// disabling stops the loop and repaints the determinate value.
    pub fn set_indeterminate(this: &mut WidgetMut<'_, Self>, indeterminate: bool) {
        if this.widget.indeterminate != indeterminate {
            this.widget.indeterminate = indeterminate;
            this.ctx.request_paint_only();
            this.ctx.request_accessibility_update();
            if indeterminate && !this.widget.indeterminate_duration.is_zero() {
                this.ctx.request_anim_frame();
            }
        }
    }

    /// Updates the indeterminate animation period.
    ///
    /// A zero duration stops the animation at its current phase.
    pub fn set_indeterminate_duration(this: &mut WidgetMut<'_, Self>, duration: Duration) {
        if this.widget.indeterminate_duration != duration {
            this.widget.indeterminate_duration = duration;
            if this.widget.indeterminate && !duration.is_zero() {
                this.ctx.request_anim_frame();
            }
        }
    }

    /// Updates whether the label child contributes to layout.
    pub fn set_has_label(this: &mut WidgetMut<'_, Self>, has_label: bool) {
        if this.widget.has_label != has_label {
            this.widget.has_label = has_label;
            this.ctx.request_layout();
            this.ctx.request_paint_only();
        }
    }

    /// Updates the gap between the indicator and the label.
    pub fn set_label_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.label_gap != gap {
            this.widget.label_gap = gap;
            this.ctx.request_layout();
        }
    }

    /// Updates the label colors at runtime.
    pub fn set_label_colors(
        this: &mut WidgetMut<'_, Self>,
        color: masonry::peniko::Color,
        disabled_color: masonry::peniko::Color,
    ) {
        if this.widget.label_color != color || this.widget.label_disabled_color != disabled_color {
            this.widget.label_color = color;
            this.widget.label_disabled_color = disabled_color;
            Self::sync_label_color_mut(this);
        }
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    fn label_color(&self, is_disabled: bool) -> masonry::peniko::Color {
        if is_disabled {
            self.label_disabled_color
        } else {
            self.label_color
        }
    }

    fn sync_label_color(&mut self, ctx: &mut UpdateCtx<'_>) {
        let color = self.label_color(ctx.is_disabled());
        ctx.mutate_child_later(&mut self.label, move |mut label| {
            label.insert_prop(ContentColor::new(color));
        });
    }

    fn sync_label_color_mut(this: &mut WidgetMut<'_, Self>) {
        let color = this.widget.label_color(this.ctx.is_disabled());
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                label.insert_prop(ContentColor::new(color));
            });
    }
}

impl Widget for Progress {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.label);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                self.sync_label_color(ctx);
                if self.indeterminate && !self.indeterminate_duration.is_zero() {
                    ctx.request_anim_frame();
                }
            }
            Update::DisabledChanged(_) => {
                self.sync_label_color(ctx);
                ctx.request_paint_only();
            }
            _ => {}
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        if !self.indeterminate || self.indeterminate_duration.is_zero() {
            return;
        }
        self.phase = advance_phase(self.phase, interval, self.indeterminate_duration);
        ctx.request_anim_frame();
        ctx.request_paint_only();
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        match (self.shape, axis) {
            // Fill the offered horizontal space, like a flexible bar in a
            // stretched row, with a sensible fallback for unconstrained rows.
            // With a label the bar keeps the remaining space after the
            // label's natural width and the gap.
            (ProgressShape::Linear, Axis::Horizontal) => {
                if !self.has_label {
                    return match len_req {
                        LenReq::FitContent(space) => space,
                        LenReq::MinContent | LenReq::MaxContent => Length::px(120.0),
                    };
                }
                let context_size = LayoutSize::maybe(axis.cross(), cross_length);
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                let extra = if label_len.get() > 0.0 {
                    self.label_gap
                } else {
                    Length::ZERO
                };
                let bar = match len_req {
                    LenReq::FitContent(space) => {
                        (space.get() - label_len.get() - extra.get()).max(0.0)
                    }
                    LenReq::MinContent | LenReq::MaxContent => 120.0,
                };
                Length::px(label_len.get() + extra.get() + bar)
            }
            (ProgressShape::Linear, Axis::Vertical) => {
                if !self.has_label {
                    return self.track_height;
                }
                let context_size = LayoutSize::maybe(axis.cross(), cross_length);
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                self.track_height.max(label_len)
            }
            // The circular label is centered inside the ring and does not
            // affect the measured size.
            (ProgressShape::Circular, _) => self.diameter,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.track_width = size.width;

        // Every registered child must be laid out; a disabled label gets a
        // zero-size space so it collapses to nothing.
        let label_space = if self.has_label {
            match self.shape {
                // The label takes its natural width at the right edge; the
                // bar keeps the remaining space.
                ProgressShape::Linear => {
                    Size::new((size.width - self.label_gap.get()).max(0.0), size.height)
                }
                // The label is centered inside the ring, overlaying its
                // hollow center without consuming layout space.
                ProgressShape::Circular => size,
            }
        } else {
            Size::ZERO
        };
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        ctx.run_layout(&mut self.label, label_size);

        match self.shape {
            ProgressShape::Linear => {
                if self.has_label && label_size.width > 0.0 {
                    let extra = self.label_gap.get();
                    self.track_width = (size.width - label_size.width - extra).max(0.0);
                    let label_x = self.track_width + extra;
                    let label_y = ((size.height - label_size.height) * 0.5).max(0.0);
                    ctx.place_child(&mut self.label, Point::new(label_x, label_y));
                } else {
                    ctx.place_child(&mut self.label, Point::ZERO);
                }
            }
            ProgressShape::Circular => {
                let x = ((size.width - label_size.width) * 0.5).max(0.0);
                let y = ((size.height - label_size.height) * 0.5).max(0.0);
                ctx.place_child(&mut self.label, Point::new(x, y));
            }
        }
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        match self.shape {
            ProgressShape::Linear => self.paint_linear(ctx, painter),
            ProgressShape::Circular => self.paint_circular(ctx, painter),
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::ProgressIndicator
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
        if !self.indeterminate {
            node.set_numeric_value(self.value);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
    }
}

impl Progress {
    /// Paints the linear bar: a full-width rounded track plus the filled
    /// portion up to `value`.
    fn paint_linear(&self, ctx: &PaintCtx<'_>, painter: &mut Painter<'_>) {
        let border = ctx.border_box();
        // With a label the bar only spans the area assigned by layout; the
        // label child paints the remaining space.
        let bar_width = if self.has_label {
            self.track_width.min(border.width())
        } else {
            border.width()
        };
        let rect = Rect::new(border.x0, border.y0, border.x0 + bar_width, border.y1);
        let height = self.track_height.get().min(rect.height());
        if height <= 0.0 || rect.width() <= 0.0 {
            return;
        }

        let y = rect.y0 + (rect.height() - height) * 0.5;
        let track = Rect::new(rect.x0, y, rect.x1, y + height);
        let radius = height * 0.5;

        if self.colors.track.components[3] > 0.0 {
            painter
                .fill(track.to_rounded_rect(radius), self.colors.track)
                .draw();
        }

        if self.colors.indicator.components[3] <= 0.0 {
            return;
        }

        if self.indeterminate {
            // A segment a fraction of the track width slides across and back,
            // clipped to the track so it enters and exits at the edges.
            let (offset, width) = indeterminate_segment(track.width(), self.phase);
            let segment = Rect::new(
                track.x0 + offset,
                track.y0,
                track.x0 + offset + width,
                track.y1,
            );
            let visible = segment.intersect(track);
            if visible.width() > 0.0 {
                let segment_radius = radius.min(visible.width() * 0.5);
                painter
                    .fill(
                        visible.to_rounded_rect(segment_radius),
                        self.colors.indicator,
                    )
                    .draw();
            }
            return;
        }

        let fill_width = track.width() * self.value;
        if fill_width > 0.0 {
            let fill = Rect::new(track.x0, track.y0, track.x0 + fill_width, track.y1);
            let fill_radius = radius.min(fill_width * 0.5);
            painter
                .fill(fill.to_rounded_rect(fill_radius), self.colors.indicator)
                .draw();
        }
    }

    /// Paints the circular ring: a full track ring plus an arc covering
    /// `value` of the circumference, clockwise from the top.
    fn paint_circular(&self, ctx: &PaintCtx<'_>, painter: &mut Painter<'_>) {
        let rect = ctx.border_box();
        let side = rect.width().min(rect.height());
        let stroke_width = self.stroke_width.get();
        if side <= 0.0 || stroke_width <= 0.0 {
            return;
        }

        let center = Point::new(rect.x0 + rect.width() * 0.5, rect.y0 + rect.height() * 0.5);
        let radius = (side - stroke_width).max(0.0) * 0.5;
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

        if self.colors.indicator.components[3] <= 0.0 {
            return;
        }

        // Arc angles start at the positive x axis; rotate so 0 is top.
        let (start, sweep) = if self.indeterminate {
            // The arc rotates continuously while its sweep breathes between
            // a small and a large fraction of the circumference.
            let start = -std::f64::consts::FRAC_PI_2 + self.phase * std::f64::consts::TAU;
            let grow = 1.0 - (2.0 * self.phase - 1.0).abs();
            let sweep = (0.15 + 0.35 * grow) * std::f64::consts::TAU;
            (start, sweep)
        } else {
            (
                -std::f64::consts::FRAC_PI_2,
                self.value * std::f64::consts::TAU,
            )
        };

        if sweep > 0.0 {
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
}

/// Computes the offset and width of the sliding segment of an indeterminate
/// linear bar, as fractions of the track width.
///
/// The segment is 40% of the track width and travels from fully off the left
/// edge to fully off the right edge and back over one `phase` cycle, eased
/// with a smoothstep so it accelerates out of and into the edges.
fn indeterminate_segment(track_width: f64, phase: f64) -> (f64, f64) {
    let width = track_width * 0.4;
    let p = if phase < 0.5 {
        phase * 2.0
    } else {
        2.0 - phase * 2.0
    };
    let eased = p * p * (3.0 - 2.0 * p);
    (-width + eased * (track_width + width), width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::harness;

    fn colors() -> ProgressColors {
        ProgressColors::new(Color::BLACK, Color::WHITE)
    }

    #[test]
    fn value_is_clamped_to_unit_range() {
        assert_eq!(Progress::linear(1.5, colors()).value, 1.0);
        assert_eq!(Progress::circular(-0.25, colors()).value, 0.0);
        assert_eq!(Progress::linear(0.4, colors()).value, 0.4);
    }

    #[test]
    fn accessibility_exposes_determinate_value_and_range() {
        let mut harness = harness(Progress::linear(0.4, colors()));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("progress should have an access node");
        assert_eq!(node.role(), Role::ProgressIndicator);
        assert_eq!(node.min_numeric_value(), Some(0.0));
        assert_eq!(node.max_numeric_value(), Some(1.0));
        assert_eq!(node.numeric_value(), Some(0.4));
    }

    #[test]
    fn accessibility_omits_value_when_indeterminate() {
        let mut harness = harness(Progress::linear(0.4, colors()).indeterminate(true));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("progress should have an access node");
        assert_eq!(node.role(), Role::ProgressIndicator);
        assert_eq!(node.numeric_value(), None);
    }

    #[test]
    fn constructors_select_the_requested_shape() {
        assert_eq!(Progress::linear(0.0, colors()).shape, ProgressShape::Linear);
        assert_eq!(
            Progress::circular(1.0, colors()).shape,
            ProgressShape::Circular
        );
    }

    #[test]
    fn indeterminate_segment_starts_and_ends_offscreen() {
        let (x0, w) = indeterminate_segment(100.0, 0.0);
        assert_eq!(x0, -w);
        let (x1, _) = indeterminate_segment(100.0, 0.5);
        assert_eq!(x1, 100.0);
        let (x2, _) = indeterminate_segment(100.0, 1.0);
        assert_eq!(x2, -w);
    }

    #[test]
    fn indeterminate_segment_eases_through_the_middle() {
        // Smoothstep is symmetric: quarter and three-quarter phases land at
        // the same eased position.
        let (x_a, _) = indeterminate_segment(100.0, 0.25);
        let (x_b, _) = indeterminate_segment(100.0, 0.75);
        assert!((x_a - x_b).abs() < 1e-9);
        // Early in the sweep the smoothstep lags behind the linear position.
        let (x_early, _) = indeterminate_segment(100.0, 0.125);
        let linear = -40.0 + 0.25 * 140.0;
        assert!(x_early < linear);
    }

    #[test]
    fn indeterminate_builder_and_setter_toggle_mode() {
        let mut widget = harness(Progress::linear(0.5, colors()).indeterminate(true));
        widget.edit_root_widget(|progress| {
            assert!(progress.widget.indeterminate);
            assert!(!progress.widget.indeterminate_duration.is_zero());
        });
        widget.edit_root_widget(|mut progress| {
            Progress::set_indeterminate(&mut progress, false);
        });
        widget.edit_root_widget(|progress| {
            assert!(!progress.widget.indeterminate);
        });
    }

    #[test]
    fn indeterminate_mode_advances_phase_over_time() {
        let mut widget = harness(
            Progress::circular(0.0, colors())
                .indeterminate(true)
                .indeterminate_duration(Duration::from_secs(1)),
        );
        widget.animate_ms(100);
        widget.edit_root_widget(|progress| {
            assert!(progress.widget.phase > 0.0);
            assert!(progress.widget.phase < 1.0);
        });
        widget.animate_ms(2000);
        widget.edit_root_widget(|progress| {
            // The phase wraps but keeps animating.
            assert!(progress.widget.phase >= 0.0 && progress.widget.phase < 1.0);
        });
    }

    #[test]
    fn determinate_mode_does_not_animate() {
        let mut widget = harness(Progress::linear(0.5, colors()));
        widget.animate_ms(500);
        widget.edit_root_widget(|progress| {
            assert_eq!(progress.widget.phase, 0.0);
        });
    }

    #[test]
    fn has_label_and_gap_update_at_runtime() {
        let mut widget = harness(Progress::linear(0.5, colors()));
        widget.edit_root_widget(|mut progress| {
            assert!(!progress.widget.has_label);
            Progress::set_has_label(&mut progress, true);
            Progress::set_label_gap(&mut progress, Length::px(12.0));
        });
        widget.edit_root_widget(|progress| {
            assert!(progress.widget.has_label);
            assert_eq!(progress.widget.label_gap, Length::px(12.0));
        });
    }
}
