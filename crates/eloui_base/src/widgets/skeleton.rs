//! Low-level skeleton placeholder widget.
//!
//! [`Skeleton`] paints a rounded rectangle that fills the space offered to
//! it, optionally animated with a diagonal shimmer sweep. It has no content
//! child: size it with explicit `width`/`height` or by composing it inside
//! layouts that give it a size (for example `flex_row` rows or `sized_box`).
//!
//! When [`animated`](SkeletonStyle::animated) is set, the widget runs a
//! repeating timer that advances the shimmer phase and requests a paint.
//! Passing `animated = false` (or disabling it at runtime) leaves a static
//! base-colored block, which is also the fallback when the widget is
//! disabled.

use std::time::Duration;

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesMut,
        PropertiesRef, RegisterCtx, TimerKey, Update, UpdateCtx, Widget, WidgetMut,
    },
    imaging::{BrushRef, Painter, peniko},
    kurbo::{Axis, Point, Size},
    layout::{LenReq, Length},
};

use masonry::peniko::Color;

/// Widget-local key for the shimmer animation timer.
const SHIMMER_TIMER_KEY: TimerKey = TimerKey::new(0xE5);

/// Interval between shimmer animation frames.
const SHIMMER_INTERVAL: Duration = Duration::from_millis(60);

/// Visual style of a [`Skeleton`] placeholder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkeletonStyle {
    /// Base fill color of the placeholder.
    pub color: Color,
    /// Peak color of the shimmer sweep.
    ///
    /// The sweep interpolates from transparent `color` to this color and
    /// back, so it should contrast with [`color`](Self::color).
    pub highlight_color: Color,
    /// Corner radius of the placeholder.
    pub corner_radius: Length,
    /// Whether the shimmer sweep animates.
    ///
    /// When `false`, only the base color is painted.
    pub animated: bool,
}

/// A shimmering placeholder block shown while content loads.
pub struct Skeleton {
    style: SkeletonStyle,
    width: Option<Length>,
    height: Option<Length>,
    /// Shimmer phase in `0.0..1.0`, advanced by the animation timer.
    phase: f32,
}

impl Skeleton {
    /// Creates a skeleton with the given style.
    ///
    /// The skeleton fills the space offered to it unless `width`/`height`
    /// are set. See [`width`](Self::width) and [`height`](Self::height).
    pub fn new(style: SkeletonStyle) -> Self {
        Self {
            style,
            width: None,
            height: None,
            phase: 0.0,
        }
    }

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

    /// Sets whether the shimmer sweep animates.
    pub fn animated(mut self, animated: bool) -> Self {
        self.style.animated = animated;
        self
    }

    /// Updates the skeleton style at runtime.
    pub fn set_style(this: &mut WidgetMut<'_, Self>, style: SkeletonStyle) {
        if this.widget.style == style {
            return;
        }
        this.widget.style = style;
        Self::sync_timer(this);
        this.ctx.request_paint_only();
    }

    /// Updates the explicit width at runtime.
    pub fn set_width(this: &mut WidgetMut<'_, Self>, width: Option<Length>) {
        if this.widget.width == width {
            return;
        }
        this.widget.width = width;
        this.ctx.request_layout();
    }

    /// Updates the explicit height at runtime.
    pub fn set_height(this: &mut WidgetMut<'_, Self>, height: Option<Length>) {
        if this.widget.height == height {
            return;
        }
        this.widget.height = height;
        this.ctx.request_layout();
    }

    /// Returns the current shimmer phase in `0.0..1.0`.
    pub fn phase(this: &WidgetMut<'_, Self>) -> f32 {
        this.widget.phase
    }

    fn sync_timer(this: &mut WidgetMut<'_, Self>) {
        let should_run = this.widget.style.animated && !this.ctx.is_disabled();
        if should_run {
            this.ctx.set_timer(SHIMMER_TIMER_KEY, SHIMMER_INTERVAL);
        } else {
            this.ctx.cancel_timer(SHIMMER_TIMER_KEY);
        }
    }
}

impl Widget for Skeleton {
    type Action = NoAction;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::default()
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                if self.style.animated && !ctx.is_disabled() {
                    ctx.set_timer(SHIMMER_TIMER_KEY, SHIMMER_INTERVAL);
                }
            }
            Update::TimerFired(key) if *key == SHIMMER_TIMER_KEY => {
                if !self.style.animated || ctx.is_disabled() {
                    ctx.cancel_timer(SHIMMER_TIMER_KEY);
                    return;
                }
                self.phase = (self.phase + 0.05).rem_euclid(1.0);
                ctx.set_timer(SHIMMER_TIMER_KEY, SHIMMER_INTERVAL);
                ctx.request_paint_only();
            }
            Update::DisabledChanged(disabled) => {
                if *disabled {
                    ctx.cancel_timer(SHIMMER_TIMER_KEY);
                } else if self.style.animated {
                    ctx.set_timer(SHIMMER_TIMER_KEY, SHIMMER_INTERVAL);
                }
            }
            _ => {}
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        let explicit = match axis {
            Axis::Horizontal => self.width,
            Axis::Vertical => self.height,
        };
        explicit.unwrap_or_else(|| ctx.context_size().length(axis).unwrap_or(Length::ZERO))
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        let radius = self.style.corner_radius.get().max(0.0);
        let shape = rect.to_rounded_rect(radius);
        painter.fill(shape, self.style.color).draw();

        if !self.style.animated {
            return;
        }

        // The highlight band is twice as wide as the block so the sweep has
        // fully transparent edges; its leading edge travels from just off
        // the left side to just off the right side over one cycle.
        let width = rect.width();
        if width <= 0.0 {
            return;
        }
        let band = width * 0.5;
        let start = rect.x0 - band + (width + 2.0 * band) * f64::from(self.phase);
        let mut gradient = peniko::Gradient::new_linear(
            Point::new(start, rect.y0),
            Point::new(start + band, rect.y0),
        );
        gradient.extend = peniko::Extend::Pad;
        let transparent = peniko::ColorStop {
            offset: 0.0,
            color: self.style.color.with_alpha(0.0).into(),
        };
        let peak = peniko::ColorStop {
            offset: 0.5,
            color: self.style.highlight_color.into(),
        };
        let end = peniko::ColorStop {
            offset: 1.0,
            color: self.style.color.with_alpha(0.0).into(),
        };
        gradient.stops.push(transparent);
        gradient.stops.push(peak);
        gradient.stops.push(end);
        painter.fill(shape, BrushRef::Gradient(&gradient)).draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;

    fn style(animated: bool) -> SkeletonStyle {
        SkeletonStyle {
            color: Color::from_rgb8(200, 200, 200),
            highlight_color: Color::from_rgb8(240, 240, 240),
            corner_radius: Length::px(4.0),
            animated,
        }
    }

    #[test]
    fn accessibility_exposes_disabled_state() {
        let mut harness = test_support::harness(Skeleton::new(style(false)));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("skeleton should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
        assert!(!node.is_disabled());
    }

    #[test]
    fn style_builders_preserve_values() {
        let skeleton = Skeleton::new(style(true))
            .width(Length::px(120.0))
            .height(Length::px(16.0))
            .animated(false);
        assert_eq!(skeleton.width, Some(Length::px(120.0)));
        assert_eq!(skeleton.height, Some(Length::px(16.0)));
        assert!(!skeleton.style.animated);
        assert_eq!(skeleton.style.corner_radius, Length::px(4.0));
    }

    #[test]
    fn animated_skeleton_arms_shimmer_timer_on_attach() {
        let mut harness = test_support::harness(Skeleton::new(style(true)));
        harness.edit_root_widget(|widget| {
            assert!(widget.ctx.has_timer(SHIMMER_TIMER_KEY));
        });
    }

    #[test]
    fn static_skeleton_does_not_arm_timer() {
        let mut harness = test_support::harness(Skeleton::new(style(false)));
        harness.edit_root_widget(|widget| {
            assert!(!widget.ctx.has_timer(SHIMMER_TIMER_KEY));
        });
    }

    #[test]
    fn shimmer_timer_advances_phase_and_rearms() {
        let mut harness = test_support::harness(Skeleton::new(style(true)));
        harness.advance_time(SHIMMER_INTERVAL + Duration::from_millis(1));
        harness.edit_root_widget(|widget| {
            assert!(Skeleton::phase(&widget) > 0.0);
            assert!(widget.ctx.has_timer(SHIMMER_TIMER_KEY));
        });
    }

    #[test]
    fn set_style_disables_animation_and_cancels_timer() {
        let mut harness = test_support::harness(Skeleton::new(style(true)));
        harness.edit_root_widget(|mut widget| {
            Skeleton::set_style(&mut widget, style(false));
            assert!(!widget.ctx.has_timer(SHIMMER_TIMER_KEY));
        });
    }

    #[test]
    fn explicit_size_is_used_for_measure() {
        use masonry::widgets::Flex;
        let skeleton = Skeleton::new(style(false))
            .width(Length::px(100.0))
            .height(Length::px(20.0));
        let mut harness =
            test_support::harness(Flex::column().with_fixed(skeleton.prepare().erased()));
        harness.render();
        let child = harness
            .root_widget()
            .children()
            .into_iter()
            .next()
            .expect("skeleton child");
        let size = child.ctx().border_box().size();
        assert_eq!(size.width, 100.0);
        assert_eq!(size.height, 20.0);
    }
}
