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

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Subwindow,
        TextEvent, Update, UpdateCtx, Widget, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Rect, Size, Vec2},
    layout::{LenDef, LenReq, Length, SizeDef},
};

/// Window-space position used to park a persistent overlay while it is closed.
pub(crate) const HIDDEN_OVERLAY_POSITION: Point = Point::new(-1_000_000.0, -1_000_000.0);

/// Shared open state for a persistent [`Overlay`], with change notification.
///
/// The flag is shared between the widget that owns the overlay and the
/// overlay itself, so dismissals initiated inside the subwindow (outside
/// presses, Escape, window focus loss) are still observed by the owner.
/// `on_change` runs synchronously on the UI thread whenever the flag actually
/// changes.
#[derive(Clone)]
pub(crate) struct SharedOpenState {
    open: Arc<AtomicBool>,
    on_change: Arc<dyn Fn(bool) + Send + Sync>,
}

impl SharedOpenState {
    /// Creates a closed state with no change notification.
    pub(crate) fn new() -> Self {
        Self {
            open: Arc::new(AtomicBool::new(false)),
            on_change: Arc::new(|_| {}),
        }
    }

    /// Returns the current open flag.
    pub(crate) fn get(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }

    /// Sets the flag, invoking `on_change` only when the value changes.
    pub(crate) fn set(&self, open: bool) {
        if self.open.swap(open, Ordering::Relaxed) != open {
            (self.on_change)(open);
        }
    }

    /// Replaces the change notification callback.
    ///
    /// This only affects clones made after the call, so it must be set before
    /// the owning widget attaches its overlay.
    pub(crate) fn set_on_change(&mut self, on_change: Arc<dyn Fn(bool) + Send + Sync>) {
        self.on_change = on_change;
    }
}

impl Default for SharedOpenState {
    fn default() -> Self {
        Self::new()
    }
}

/// Shared anchor geometry for a persistent [`Overlay`].
///
/// When a persistent overlay is parked offscreen and later reopened at a new
/// anchor position or size, the owning widget updates this shared state so
/// `Overlay` computes window-aware flipping, clamping, and outside-click
/// anchor exclusion against the current anchor geometry.
#[derive(Clone)]
pub(crate) struct SharedAnchorGeometry {
    inner: Arc<Mutex<(Option<Point>, Size)>>,
}

impl SharedAnchorGeometry {
    pub(crate) fn new(anchor_size: Size) -> Self {
        Self {
            inner: Arc::new(Mutex::new((None, anchor_size))),
        }
    }

    pub(crate) fn set_origin(&self, origin: Point) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.0 = Some(origin);
        }
    }

    pub(crate) fn set_size(&self, size: Size) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.1 = size;
        }
    }

    pub(crate) fn get(&self) -> (Option<Point>, Size) {
        self.inner
            .lock()
            .map(|guard| *guard)
            .unwrap_or((None, Size::ZERO))
    }
}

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

impl OverlaySide {
    /// Returns the side opposite to this one.
    pub const fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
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
    /// Whether to flip to the opposite side when the preferred side does not
    /// have enough room inside the window, and to clamp the final position to
    /// the window bounds.
    ///
    /// This only takes effect when the overlay knows the anchor's window-space
    /// origin, which widgets provide when creating it (see
    /// [`Overlay::anchor_window_origin`]).
    pub flip: bool,
}

impl OverlayPlacement {
    /// Creates a placement with the given side and alignment and no offset.
    pub const fn new(side: OverlaySide, align: OverlayAlign) -> Self {
        Self {
            side,
            align,
            offset: Vec2::ZERO,
            flip: false,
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

    /// Returns a copy of this placement with window-aware flipping enabled or
    /// disabled.
    ///
    /// When enabled and the overlay knows the anchor's window-space origin
    /// (see [`Overlay::anchor_window_origin`]), the overlay flips to the
    /// opposite side when the preferred side does not fit inside the window,
    /// preferring whichever side has more room when neither fits, and the
    /// final position is clamped to the window bounds.
    pub const fn with_flip(mut self, flip: bool) -> Self {
        self.flip = flip;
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
/// [`create_attached_subwindow`](masonry::core::UpdateCtx::create_attached_subwindow).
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
    child_rect: Rect,
    dismiss_on_outside_click: bool,
    dismiss_on_escape: bool,
    dismiss_on_window_focus_loss: bool,
    focus_on_open: bool,
    focus_pending: bool,
    persistent_open: Option<SharedOpenState>,
    shared_anchor: Option<SharedAnchorGeometry>,
    anchor_window_origin: Option<Point>,
    window_size: Option<Size>,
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
            child_rect: Rect::ZERO,
            dismiss_on_outside_click: false,
            dismiss_on_escape: false,
            dismiss_on_window_focus_loss: true,
            focus_on_open: false,
            focus_pending: false,
            persistent_open: None,
            shared_anchor: None,
            anchor_window_origin: None,
            window_size: None,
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

    /// Sets the anchor's origin in window coordinates.
    ///
    /// Together with the window size captured during measurement, this
    /// enables window-bounds-aware placement: [`flip`](OverlayPlacement::flip)
    /// chooses the side with enough room and the final position is clamped
    /// inside the window. Without it, placement is purely geometric.
    pub fn anchor_window_origin(mut self, origin: Point) -> Self {
        self.anchor_window_origin = Some(origin);
        self
    }

    /// Sets whether a pointer press outside the overlay dismisses it.
    ///
    /// Presses inside the anchor's original area do not dismiss the overlay,
    /// so an anchor can toggle an open overlay closed on its own click. A
    /// cancelled pointer gesture (for example, window focus loss) also
    /// dismisses a dismissible overlay.
    pub fn dismiss_on_outside_click(mut self, dismiss: bool) -> Self {
        self.dismiss_on_outside_click = dismiss;
        self
    }

    /// Sets whether pressing Escape in the overlay dismisses it.
    pub fn dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = dismiss;
        self
    }

    /// Sets whether losing window focus dismisses a persistent overlay.
    ///
    /// Defaults to `true`. Non-modal overlays such as toasts can disable it
    /// so the notification stays visible when the window loses focus.
    pub fn dismiss_on_window_focus_loss(mut self, dismiss: bool) -> Self {
        self.dismiss_on_window_focus_loss = dismiss;
        self
    }

    /// Sets whether the overlay grabs text focus the first time it becomes
    /// active and receives a pointer event.
    ///
    /// This covers openings that cannot request focus directly (for example
    /// updates driven by [`UpdateCtx`]), where the first pointer interaction
    /// inside the panel moves keyboard focus to the overlay so Escape and
    /// Tab work without an extra click.
    pub fn focus_on_open(mut self, focus: bool) -> Self {
        self.focus_on_open = focus;
        self
    }

    /// Keeps the subwindow attached when dismissed and hides it offscreen.
    ///
    /// `open` is shared with the widget that owns this overlay. While it is
    /// `false`, pointer capture and text events are ignored and dismissal
    /// repositions the subwindow to [`HIDDEN_OVERLAY_POSITION`] instead of
    /// removing it. This preserves the widget state of a persistent panel.
    pub(crate) fn persistent_open(mut self, open: SharedOpenState) -> Self {
        self.persistent_open = Some(open);
        self
    }

    /// Shares live anchor origin and size with the owning widget so a
    /// persistent overlay stays accurate across repositions and resizes.
    pub(crate) fn shared_anchor(mut self, anchor: SharedAnchorGeometry) -> Self {
        self.shared_anchor = Some(anchor);
        self
    }

    fn current_anchor_window_origin(&self) -> Option<Point> {
        self.shared_anchor
            .as_ref()
            .and_then(|shared| shared.get().0)
            .or(self.anchor_window_origin)
    }

    fn current_anchor_size(&self) -> Size {
        self.shared_anchor
            .as_ref()
            .map(|shared| shared.get().1)
            .unwrap_or(self.anchor_size)
    }

    fn is_active(&self) -> bool {
        self.persistent_open.as_ref().is_none_or(|open| open.get())
    }

    fn dismiss(&self, ctx: &mut EventCtx<'_>) {
        if let Some(open) = &self.persistent_open {
            open.set(false);
            if ctx.has_focus_target() {
                ctx.resign_focus();
            }
            if let Some(subwindow_id) = ctx.subwindow_id() {
                ctx.reposition_subwindow(subwindow_id, HIDDEN_OVERLAY_POSITION);
            }
            ctx.request_accessibility_update();
        } else if let Some(subwindow_id) = ctx.subwindow_id() {
            ctx.remove_subwindow(subwindow_id);
        }
    }

    /// The window bounds in this overlay's coordinate space, if both the
    /// anchor's window origin and the window size are known.
    fn window_bounds(&self) -> Option<Rect> {
        let origin = self.current_anchor_window_origin()?;
        let size = self.window_size?;
        Some(Rect::from_origin_size(
            Point::new(-origin.x, -origin.y),
            size,
        ))
    }

    /// Space in logical pixels between the anchor edge and the window edge on
    /// `side`, measured along the placement axis.
    fn side_space(&self, side: OverlaySide, bounds: Rect) -> f64 {
        let anchor_size = self.current_anchor_size();
        match side {
            OverlaySide::Top => -bounds.y0,
            OverlaySide::Bottom => bounds.y1 - anchor_size.height,
            OverlaySide::Left => -bounds.x0,
            OverlaySide::Right => bounds.x1 - anchor_size.width,
        }
    }

    /// The overlay's extent along the placement axis of `side`.
    fn side_extent(&self, overlay: Size, side: OverlaySide) -> f64 {
        match side {
            OverlaySide::Top | OverlaySide::Bottom => overlay.height,
            OverlaySide::Left | OverlaySide::Right => overlay.width,
        }
    }

    fn side_fits(&self, side: OverlaySide, overlay: Size, bounds: Rect) -> bool {
        self.side_space(side, bounds) >= self.side_extent(overlay, side) + self.gap.get()
    }

    /// Picks the placement side, flipping to the opposite side when the
    /// preferred side does not fit inside the window.
    fn side_with_room(&self, overlay: Size) -> OverlaySide {
        let preferred = self.placement.side;
        let Some(bounds) = self.window_bounds() else {
            return preferred;
        };
        if self.side_fits(preferred, overlay, bounds) {
            return preferred;
        }
        let opposite = preferred.opposite();
        if self.side_fits(opposite, overlay, bounds)
            || self.side_space(opposite, bounds) > self.side_space(preferred, bounds)
        {
            return opposite;
        }
        preferred
    }

    /// Clamps `origin` so the child rect stays inside the window bounds.
    fn clamp_origin(&self, mut origin: Point, child: Size) -> Point {
        let Some(bounds) = self.window_bounds() else {
            return origin;
        };
        let (min_x, max_x) = (bounds.x0, bounds.x1 - child.width);
        let (min_y, max_y) = (bounds.y0, bounds.y1 - child.height);
        if max_x >= min_x {
            origin.x = origin.x.clamp(min_x, max_x);
        }
        if max_y >= min_y {
            origin.y = origin.y.clamp(min_y, max_y);
        }
        origin
    }

    fn anchor_rect(&self) -> Rect {
        Rect::from_origin_size(Point::ZERO, self.current_anchor_size())
    }

    fn dismisses_pointer_at(&self, position: Point) -> bool {
        !self.child_rect.contains(position) && !self.anchor_rect().contains(position)
    }
}

impl Widget for Overlay {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &PointerEvent,
    ) {
        // `focus_on_open` overlays grab text focus once, on the first pointer
        // event received while active and no descendant holds focus, so
        // keyboard interaction works without an extra click.
        if self.focus_pending && self.is_active() {
            self.focus_pending = false;
            if !ctx.has_focus_target() {
                ctx.request_focus();
            }
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if !self.is_active() {
            if self.persistent_open.is_some() && ctx.has_focus_target() {
                ctx.resign_focus();
            }
            return;
        }
        if self.persistent_open.is_some()
            && self.dismiss_on_window_focus_loss
            && matches!(event, TextEvent::WindowFocusChange(false))
        {
            self.dismiss(ctx);
            return;
        }
        if !self.dismiss_on_escape {
            return;
        }
        if matches!(
            event,
            TextEvent::Keyboard(key_event)
                if key_event.state == KeyState::Up
                    && key_event.key == Key::Named(NamedKey::Escape)
        ) {
            self.dismiss(ctx);
        }
    }

    fn update(&mut self, _ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::WidgetAdded) {
            self.focus_pending = self.focus_on_open && self.is_active();
        }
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
        self.window_size = match (
            context_size.length(Axis::Horizontal),
            context_size.length(Axis::Vertical),
        ) {
            (Some(width), Some(height)) => Some(Size::new(width.get(), height.get())),
            _ => None,
        };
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
        let side = if self.placement.flip {
            self.side_with_room(child_size)
        } else {
            self.placement.side
        };
        let placement = OverlayPlacement {
            side,
            ..self.placement
        };
        let origin = self.clamp_origin(
            placement.origin(self.current_anchor_size(), child_size, self.gap),
            child_size,
        );
        self.child_rect = Rect::from_origin_size(origin, child_size);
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
        node: &mut Node,
    ) {
        if !self.is_active() {
            node.set_hidden();
        }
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
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if !self.is_active() || !self.dismiss_on_outside_click {
            return;
        }
        let dismiss = match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                self.dismisses_pointer_at(ctx.local_position(state.position))
            }
            PointerEvent::Cancel(..) => true,
            _ => false,
        };
        if dismiss {
            self.dismiss(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_exposes_configured_role_and_hidden_state() {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let overlay = Overlay::new(child, Size::new(100.0, 40.0)).role(Role::Dialog);
        let mut harness = crate::widgets::test_support::harness(overlay);
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("overlay should have an access node");
        assert_eq!(node.role(), Role::Dialog);
        assert!(!node.is_hidden());

        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let open = SharedOpenState::new();
        let overlay = Overlay::new(child, Size::new(100.0, 40.0))
            .role(Role::Dialog)
            .persistent_open(open.clone());
        let mut harness = crate::widgets::test_support::harness(overlay);
        harness.redraw();
        assert!(
            harness
                .access_node(harness.root_tag())
                .expect("overlay should have an access node")
                .is_hidden()
        );
    }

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
    fn dismissal_options_are_opt_in() {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let overlay = Overlay::new(child, Size::new(100.0, 40.0));
        assert!(!overlay.dismiss_on_outside_click);
        assert!(!overlay.dismiss_on_escape);

        let overlay = overlay
            .dismiss_on_outside_click(true)
            .dismiss_on_escape(true);
        assert!(overlay.dismiss_on_outside_click);
        assert!(overlay.dismiss_on_escape);
    }

    #[test]
    fn persistent_overlay_tracks_shared_open_flag() {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let open = SharedOpenState::new();
        let overlay = Overlay::new(child, Size::new(100.0, 40.0)).persistent_open(open.clone());

        assert!(!overlay.is_active());
        open.set(true);
        assert!(overlay.is_active());
        open.set(false);
        assert!(!overlay.is_active());
    }

    #[test]
    fn non_persistent_overlay_is_always_active() {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let overlay = Overlay::new(child, Size::new(100.0, 40.0));
        assert!(overlay.is_active());
    }

    #[test]
    fn outside_pointer_dismissal_excludes_anchor_and_child() {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let mut overlay = Overlay::new(child, Size::new(100.0, 40.0));
        overlay.child_rect = Rect::from_origin_size(Point::new(20.0, 48.0), Size::new(120.0, 60.0));

        assert!(!overlay.dismisses_pointer_at(Point::new(50.0, 20.0)));
        assert!(!overlay.dismisses_pointer_at(Point::new(80.0, 78.0)));
        assert!(overlay.dismisses_pointer_at(Point::new(50.0, 44.0)));
        assert!(overlay.dismisses_pointer_at(Point::new(200.0, 200.0)));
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

    fn overlay_in_window(anchor_origin: Point, window: Size) -> Overlay {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let mut overlay = Overlay::new(child, Size::new(100.0, 40.0));
        overlay.anchor_window_origin = Some(anchor_origin);
        overlay.window_size = Some(window);
        overlay
    }

    #[test]
    fn side_opposite_maps_each_side() {
        assert_eq!(OverlaySide::Top.opposite(), OverlaySide::Bottom);
        assert_eq!(OverlaySide::Bottom.opposite(), OverlaySide::Top);
        assert_eq!(OverlaySide::Left.opposite(), OverlaySide::Right);
        assert_eq!(OverlaySide::Right.opposite(), OverlaySide::Left);
    }

    #[test]
    fn flip_keeps_side_that_fits() {
        // Window 800x600, anchor 100x40 at window (400, 100): bounds in overlay
        // space are x in [-400, 400], y in [-100, 500]. Space above the anchor
        // is 100px, below is 460px.
        let mut overlay = overlay_in_window(Point::new(400.0, 100.0), Size::new(800.0, 600.0));
        overlay.placement = OverlayPlacement::top().with_flip(true);
        overlay.gap = Length::px(8.0);

        assert_eq!(
            overlay.side_with_room(Size::new(60.0, 50.0)),
            OverlaySide::Top
        );
        assert_eq!(
            overlay.side_with_room(Size::new(60.0, 150.0)),
            OverlaySide::Bottom
        );
        // Fits neither side: bottom has more room, so it wins.
        assert_eq!(
            overlay.side_with_room(Size::new(60.0, 600.0)),
            OverlaySide::Bottom
        );
    }

    #[test]
    fn flip_without_window_bounds_keeps_preferred_side() {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let mut overlay = Overlay::new(child, Size::new(100.0, 40.0));
        overlay.placement = OverlayPlacement::top().with_flip(true);
        assert_eq!(
            overlay.side_with_room(Size::new(60.0, 9999.0)),
            OverlaySide::Top
        );
        assert_eq!(
            overlay.clamp_origin(Point::new(20.0, 48.0), Size::new(60.0, 50.0)),
            Point::new(20.0, 48.0)
        );
    }

    #[test]
    fn clamp_origin_keeps_child_inside_window() {
        // Anchor at window (780, 560) in an 800x600 window: bounds in overlay
        // space are x in [-780, 20], y in [-560, 40].
        let overlay = overlay_in_window(Point::new(780.0, 560.0), Size::new(800.0, 600.0));
        // A 60x50 child placed at (20, 48) would overflow right and bottom.
        let clamped = overlay.clamp_origin(Point::new(20.0, 48.0), Size::new(60.0, 50.0));
        assert_eq!(clamped, Point::new(-40.0, -10.0));
        // A child that already fits is left alone.
        let inside = overlay.clamp_origin(Point::new(-20.0, -30.0), Size::new(30.0, 30.0));
        assert_eq!(inside, Point::new(-20.0, -30.0));
    }

    #[test]
    fn shared_anchor_updates_bounds_and_anchor_rect() {
        let child = masonry::widgets::Label::new("overlay").prepare().erased();
        let shared = SharedAnchorGeometry::new(Size::new(100.0, 40.0));
        let mut overlay = Overlay::new(child, Size::new(100.0, 40.0))
            .placement(OverlayPlacement::top().with_flip(true))
            .shared_anchor(shared.clone());
        overlay.window_size = Some(Size::new(800.0, 600.0));

        // Initially near top of window: not enough room above, flips to bottom.
        shared.set_origin(Point::new(200.0, 10.0));
        assert_eq!(
            overlay.side_with_room(Size::new(80.0, 50.0)),
            OverlaySide::Bottom
        );

        // Anchor moves lower and grows: now there is room above and anchor_rect reflects new size.
        shared.set_origin(Point::new(200.0, 300.0));
        shared.set_size(Size::new(140.0, 60.0));
        assert_eq!(
            overlay.side_with_room(Size::new(80.0, 50.0)),
            OverlaySide::Top
        );
        assert_eq!(
            overlay.anchor_rect(),
            Rect::from_origin_size(Point::ZERO, Size::new(140.0, 60.0))
        );
    }
}
