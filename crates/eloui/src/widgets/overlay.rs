//! Reusable low-level overlay foundation.
//!
//! [`Overlay`] is a subwindow root that hosts a floating widget relative to an
//! anchor of known size. Masonry renders attached subwindows as overlay layers
//! painted after the regular widget tree, so an overlay appears above all other
//! widgets, including later siblings and clipping ancestors.
//!
//! Higher-level anchored widgets, such as [`Tooltip`](crate::widgets::Tooltip),
//! create an [`Overlay`] and attach it with `create_attached_subwindow` when
//! they become visible. Hover timers and visibility triggers belong to those
//! wrappers.

use xilem::masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Subwindow, Update, UpdateCtx,
        Widget, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size, Vec2},
    layout::{LenDef, LenReq, Length, SizeDef},
};

/// The side of the anchor content on which an overlay is placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlaySide {
    /// Above the anchor content.
    #[default]
    Top,
    /// Below the anchor content.
    Bottom,
    /// To the left of the anchor content.
    Left,
    /// To the right of the anchor content.
    Right,
}

/// How an overlay is aligned along the side it is placed on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlayAlign {
    /// Align with the start edge of the anchor content.
    Start,
    /// Center the overlay on the anchor content.
    #[default]
    Center,
    /// Align with the end edge of the anchor content.
    End,
}

/// The placement of an overlay relative to its anchor content.
///
/// The final position is computed by placing the overlay on
/// [`side`](Self::side), separated by the overlay's `gap`, aligned according
/// to [`align`](Self::align), and then shifted by [`offset`](Self::offset).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlayPlacement {
    /// Which side of the content the overlay is placed on.
    pub side: OverlaySide,
    /// How the overlay is aligned along that side.
    pub align: OverlayAlign,
    /// Extra offset applied after placement.
    pub offset: Vec2,
}

impl OverlayPlacement {
    /// Creates a placement with the given side and alignment and no offset.
    pub const fn new(side: OverlaySide, align: OverlayAlign) -> Self {
        Self {
            side,
            align,
            offset: Vec2::ZERO,
        }
    }

    /// Places the overlay above the content, centered by default.
    pub const fn top() -> Self {
        Self::new(OverlaySide::Top, OverlayAlign::Center)
    }

    /// Places the overlay below the content, centered by default.
    pub const fn bottom() -> Self {
        Self::new(OverlaySide::Bottom, OverlayAlign::Center)
    }

    /// Places the overlay to the left of the content, centered by default.
    pub const fn left() -> Self {
        Self::new(OverlaySide::Left, OverlayAlign::Center)
    }

    /// Places the overlay to the right of the content, centered by default.
    pub const fn right() -> Self {
        Self::new(OverlaySide::Right, OverlayAlign::Center)
    }

    /// Returns a copy of this placement on another side.
    pub const fn with_side(mut self, side: OverlaySide) -> Self {
        self.side = side;
        self
    }

    /// Returns a copy of this placement with another alignment.
    pub const fn with_align(mut self, align: OverlayAlign) -> Self {
        self.align = align;
        self
    }

    /// Returns a copy of this placement with an additional offset.
    pub fn with_offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    /// Resolves the overlay origin relative to the content origin.
    ///
    /// `gap` is the distance between the anchor edge and the overlay edge on
    /// the chosen side. The result may be negative and is in the coordinate
    /// space of the overlay's parent.
    pub fn origin(&self, content: Size, overlay: Size, gap: Length) -> Point {
        let gap = gap.get();
        let (x, y) = match self.side {
            OverlaySide::Top => {
                let x = match self.align {
                    OverlayAlign::Start => 0.0,
                    OverlayAlign::Center => (content.width - overlay.width) / 2.0,
                    OverlayAlign::End => content.width - overlay.width,
                };
                (x, -overlay.height - gap)
            }
            OverlaySide::Bottom => {
                let x = match self.align {
                    OverlayAlign::Start => 0.0,
                    OverlayAlign::Center => (content.width - overlay.width) / 2.0,
                    OverlayAlign::End => content.width - overlay.width,
                };
                (x, content.height + gap)
            }
            OverlaySide::Left => {
                let y = match self.align {
                    OverlayAlign::Start => 0.0,
                    OverlayAlign::Center => (content.height - overlay.height) / 2.0,
                    OverlayAlign::End => content.height - overlay.height,
                };
                (-overlay.width - gap, y)
            }
            OverlaySide::Right => {
                let y = match self.align {
                    OverlayAlign::Start => 0.0,
                    OverlayAlign::Center => (content.height - overlay.height) / 2.0,
                    OverlayAlign::End => content.height - overlay.height,
                };
                (content.width + gap, y)
            }
        };
        Point::new(x + self.offset.x, y + self.offset.y)
    }
}

/// A reusable floating overlay surface intended to be attached as a subwindow.
///
/// The overlay wraps a single `child` widget and positions it relative to an
/// anchor of `anchor_size`. The subwindow root must be placed at the anchor's
/// window-space origin, typically through
/// [`create_attached_subwindow`](xilem::masonry::core::UpdateCtx::create_attached_subwindow).
/// The child is measured at its natural size, capped by
/// [`max_overlay_width`](Self::max_overlay_width), and placed according to
/// [`placement`](Self::placement) and [`gap`](Self::gap).
///
/// Because attached subwindows are composited as separate layers after the
/// regular widget tree, the floating child paints and hit-tests above every
/// normal widget, including later siblings and content clipped by ancestors.
pub struct Overlay {
    child: WidgetPod<dyn Widget>,
    anchor_size: Size,
    placement: OverlayPlacement,
    gap: Length,
    max_overlay_width: Option<Length>,
    role: Role,
}

impl Overlay {
    /// Creates an overlay around `child` for an anchor of `anchor_size`.
    ///
    /// The subwindow root should be positioned at the anchor's window-space
    /// origin. By default the child is centered above the anchor with no gap
    /// and no width cap.
    pub fn new(child: NewWidget<dyn Widget>, anchor_size: Size) -> Self {
        Self {
            child: child.to_pod(),
            anchor_size,
            placement: OverlayPlacement::default(),
            gap: Length::ZERO,
            max_overlay_width: None,
            role: Role::GenericContainer,
        }
    }

    /// Sets the placement relative to the anchor.
    pub fn placement(mut self, placement: OverlayPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the gap between the anchor and the overlay on its chosen side.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = gap;
        self
    }

    /// Sets the maximum outer width of the overlay.
    ///
    /// The overlay shrinks to fit narrower content and wraps where supported.
    /// `None` leaves the width unconstrained.
    pub fn max_overlay_width(mut self, max_overlay_width: impl Into<Option<Length>>) -> Self {
        self.max_overlay_width = max_overlay_width.into();
        self
    }

    /// Sets the accessibility role exposed by the subwindow root.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
}

impl Widget for Overlay {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn on_pointer_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &PointerEvent,
    ) {
    }

    fn update(
        &mut self,
        _ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &Update,
    ) {
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let auto_length = match self.max_overlay_width {
            Some(max_width) => LenDef::FitContent(max_width),
            None => LenDef::MaxContent,
        };
        let context_size = ctx.context_size();
        let length = ctx.compute_length(
            &mut self.child,
            auto_length,
            context_size,
            axis,
            match axis {
                Axis::Horizontal => cross_length,
                Axis::Vertical => cross_length.or(self.max_overlay_width),
            },
        );
        match (axis, self.max_overlay_width) {
            (Axis::Horizontal, Some(max_width)) => {
                Length::px(length.get().min(max_width.get()).max(0.0))
            }
            _ => length,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.child, child_size);
        let origin = self
            .placement
            .origin(self.anchor_size, child_size, self.gap);
        ctx.place_child(&mut self.child, origin);
        ctx.derive_baselines(&self.child);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        self.role
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }

    fn as_subwindow(&mut self) -> Option<&mut dyn Subwindow> {
        Some(self)
    }

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }
}

impl Subwindow for Overlay {
    fn capture_pointer_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &PointerEvent,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_constructors_center_on_their_side() {
        assert_eq!(
            OverlayPlacement::top(),
            OverlayPlacement::new(OverlaySide::Top, OverlayAlign::Center)
        );
        assert_eq!(
            OverlayPlacement::bottom(),
            OverlayPlacement::new(OverlaySide::Bottom, OverlayAlign::Center)
        );
        assert_eq!(
            OverlayPlacement::left(),
            OverlayPlacement::new(OverlaySide::Left, OverlayAlign::Center)
        );
        assert_eq!(
            OverlayPlacement::right(),
            OverlayPlacement::new(OverlaySide::Right, OverlayAlign::Center)
        );
    }

    #[test]
    fn top_center_places_overlay_above_with_gap() {
        let content = Size::new(100.0, 40.0);
        let overlay = Size::new(60.0, 20.0);
        let origin = OverlayPlacement::top().origin(content, overlay, Length::px(8.0));
        assert_eq!(origin, Point::new(20.0, -28.0));
    }

    #[test]
    fn bottom_start_and_end_align_horizontally() {
        let content = Size::new(100.0, 40.0);
        let overlay = Size::new(60.0, 20.0);
        let start = OverlayPlacement::bottom().with_align(OverlayAlign::Start);
        let end = OverlayPlacement::bottom().with_align(OverlayAlign::End);
        assert_eq!(
            start.origin(content, overlay, Length::px(4.0)),
            Point::new(0.0, 44.0)
        );
        assert_eq!(
            end.origin(content, overlay, Length::px(4.0)),
            Point::new(40.0, 44.0)
        );
    }

    #[test]
    fn left_and_right_align_vertically() {
        let content = Size::new(100.0, 40.0);
        let overlay = Size::new(60.0, 20.0);
        assert_eq!(
            OverlayPlacement::left().origin(content, overlay, Length::px(4.0)),
            Point::new(-64.0, 10.0)
        );
        assert_eq!(
            OverlayPlacement::right().origin(content, overlay, Length::px(4.0)),
            Point::new(104.0, 10.0)
        );
        let right_end = OverlayPlacement::right()
            .with_align(OverlayAlign::End)
            .origin(content, overlay, Length::px(4.0));
        assert_eq!(right_end, Point::new(104.0, 20.0));
    }

    #[test]
    fn offset_is_applied_after_side_placement() {
        let placement = OverlayPlacement::top().with_offset(Vec2::new(5.0, -3.0));
        let origin = placement.origin(
            Size::new(100.0, 40.0),
            Size::new(60.0, 20.0),
            Length::px(8.0),
        );
        assert_eq!(origin, Point::new(25.0, -31.0));
    }
}
