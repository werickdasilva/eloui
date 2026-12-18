//! Low-level themed progress indicator widget.

use xilem::masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesMut,
        PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut,
    },
    imaging::Painter,
    kurbo::{Arc, Axis, Cap, Point, Rect, Size, Stroke, Vec2},
    layout::{LenReq, Length},
};

use crate::theme::Color;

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

/// A non-interactive determinate progress indicator, linear or circular.
///
/// The higher-level [`ProgressView`](crate::view::ProgressView) creates this
/// widget and supplies its value, colors and metrics. The widget paints a
/// rounded track and the filled portion for the clamped `0.0..=1.0` value.
pub struct Progress {
    shape: ProgressShape,
    value: f64,
    colors: ProgressColors,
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
            shape,
            value: value.clamp(0.0, 1.0),
            colors,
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
}

impl Widget for Progress {
    type Action = NoAction;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn update(
        &mut self,
        _ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &Update,
    ) {
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        match (self.shape, axis) {
            // Fill the offered horizontal space, like a flexible bar in a
            // stretched row, with a sensible fallback for unconstrained rows.
            (ProgressShape::Linear, Axis::Horizontal) => match len_req {
                LenReq::FitContent(space) => space,
                LenReq::MinContent | LenReq::MaxContent => Length::px(120.0),
            },
            (ProgressShape::Linear, Axis::Vertical) => self.track_height,
            (ProgressShape::Circular, _) => self.diameter,
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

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
        node.set_numeric_value(self.value);
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

impl Progress {
    /// Paints the linear bar: a full-width rounded track plus the filled
    /// portion up to `value`.
    fn paint_linear(&self, ctx: &PaintCtx<'_>, painter: &mut Painter<'_>) {
        let rect = ctx.border_box();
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

        let fill_width = track.width() * self.value;
        if fill_width > 0.0 && self.colors.indicator.components[3] > 0.0 {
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

        if self.value > 0.0 && self.colors.indicator.components[3] > 0.0 {
            // Arc angles start at the positive x axis; rotate so 0 is top.
            let start = -std::f64::consts::FRAC_PI_2;
            let sweep = self.value * std::f64::consts::TAU;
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn constructors_select_the_requested_shape() {
        assert_eq!(Progress::linear(0.0, colors()).shape, ProgressShape::Linear);
        assert_eq!(
            Progress::circular(1.0, colors()).shape,
            ProgressShape::Circular
        );
    }
}
