//! Shared focus-ring painting for interactive widgets.

use xilem::masonry::{
    core::PaintCtx,
    imaging::Painter,
    kurbo::{Rect, Stroke},
};

use crate::theme::FocusRing;

/// Paints the keyboard focus ring around `bounds` when the widget is the
/// focus target and the window is focused.
pub(crate) fn paint_focus_ring(
    ctx: &PaintCtx<'_>,
    painter: &mut Painter<'_>,
    bounds: Rect,
    corner_radius: f64,
    ring: &FocusRing,
    enabled: bool,
) {
    paint_focus_ring_when(
        ctx,
        painter,
        bounds,
        corner_radius,
        ring,
        enabled,
        ctx.is_focus_target(),
    );
}

/// Paints the keyboard focus ring around `bounds` when `focused` is true,
/// the widget is enabled and the window is focused.
///
/// Widgets that contain a focusable child use this variant and pass the
/// child focus state explicitly.
pub(crate) fn paint_focus_ring_when(
    ctx: &PaintCtx<'_>,
    painter: &mut Painter<'_>,
    bounds: Rect,
    corner_radius: f64,
    ring: &FocusRing,
    enabled: bool,
    focused: bool,
) {
    if !enabled
        || !focused
        || !ctx.is_window_focused()
        || ring.width <= 0.0
        || ring.color.components[3] <= 0.0
    {
        return;
    }

    let inflate = ring.offset + ring.width * 0.5;
    let rect = bounds.inflate(inflate, inflate);
    let shape = rect.to_rounded_rect((corner_radius + inflate).max(0.0));
    let stroke = Stroke {
        width: ring.width,
        ..Default::default()
    };
    painter.stroke(shape, &stroke, ring.color).draw();
}
