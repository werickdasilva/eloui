use masonry::{
    accesskit::{Action, ActionData, Node, Orientation, Role, ScrollUnit},
    core::{
        AccessCtx, AccessEvent, ChildrenIds, ComposeCtx, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, NoAction, PaintCtx, PointerButtonEvent, PointerEvent, PointerScrollEvent,
        PointerUpdate, PropertiesMut, PropertiesRef, RegisterCtx, TextEvent, Update, UpdateCtx,
        Widget, WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    dpi::{LogicalPosition, PhysicalPosition},
    imaging::{Composite, GroupRef, Painter},
    kurbo::{Axis, Point, Rect, Size, Vec2},
    layout::{AsUnit, LayoutSize, LenDef, LenReq, Length, SizeDef},
    peniko::BlendMode,
    properties::types::AnimatedF32,
};

use masonry::peniko::Color;

/// Visual style and auto-hide configuration of a [`ScrollArea`] scrollbar.
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub struct ScrollAreaStyle {
    pub thumb_color: Color,
    pub track_color: Option<Color>,
    pub width: f64,
    pub corner_radius: f64,
    pub min_thumb_size: f64,
    pub edge_padding: f64,
    pub auto_hide: bool,
    pub auto_hide_delay_millis: u64,
}

impl Default for ScrollAreaStyle {
    fn default() -> Self {
        Self {
            thumb_color: Color::from_rgb8(120, 120, 120),
            track_color: None,
            width: 8.0,
            corner_radius: 4.0,
            min_thumb_size: 24.0,
            edge_padding: 2.0,
            auto_hide: false,
            auto_hide_delay_millis: 400,
        }
    }
}

/// Which scrollbar is being dragged, and where on the thumb the pointer grabbed it.
#[derive(Clone, Copy, Debug)]
struct DragState {
    axis: Axis,
    /// Fraction of the thumb length (0..1) where the pointer grabbed it.
    grab_anchor: f64,
}

/// A scrolling container with a single child and themed scrollbars.
///
/// A simplified alternative to Masonry's portal: it supports scrolling with
/// the mouse wheel, keyboard (when focused), accessibility actions and by
/// dragging the scrollbars. It clips the child to the viewport and exposes a
/// [`Role::ScrollView`] accessibility node.
///
/// When nested inside another scrolling container, the child scroll widget should call
/// [`EventCtx::set_handled`] after scrolling to prevent accidental double-scrolling.
pub struct ScrollArea {
    child: WidgetPod<dyn Widget>,
    content_size: Size,
    scroll_pos: Point,
    constrain_horizontal: bool,
    constrain_vertical: bool,
    must_fill: bool,
    reserve_scrollbar_gutter: bool,
    max_width: Option<Length>,
    max_height: Option<Length>,
    style: ScrollAreaStyle,
    drag: Option<DragState>,
    /// Opacity of the scrollbars, animated for the auto-hide effect.
    scrollbar_opacity: AnimatedF32,
    /// Nanoseconds since the last pointer/scroll activity, used by auto-hide.
    activity_nanos: u64,
}

/// Lane and thumb rectangles of each visible scrollbar, in content-box coordinates.
type ScrollbarRects = (Option<(Rect, Rect)>, Option<(Rect, Rect)>);

/// Fade duration of the scrollbars when auto-hide is enabled, in milliseconds.
const SCROLLBAR_FADE_MILLIS: f32 = 200.0;

impl ScrollArea {
    /// Creates a scrolling container around `child`.
    pub fn new(child: NewWidget<dyn Widget>) -> Self {
        Self {
            child: child.to_pod(),
            content_size: Size::ZERO,
            scroll_pos: Point::ORIGIN,
            constrain_horizontal: false,
            constrain_vertical: false,
            must_fill: false,
            reserve_scrollbar_gutter: false,
            max_width: None,
            max_height: None,
            style: ScrollAreaStyle::default(),
            drag: None,
            scrollbar_opacity: AnimatedF32::stable(1.0),
            activity_nanos: 0,
        }
    }

    /// Builder-style method for constraining the child vertically.
    ///
    /// When `true`, the child does not receive an upper bound on its height and
    /// there is no vertical scrollbar or wheel scrolling in that direction.
    pub fn constrain_vertical(mut self, constrain: bool) -> Self {
        self.constrain_vertical = constrain;
        self
    }

    /// Builder-style method for constraining the child horizontally.
    ///
    /// When `true`, the child does not receive an upper bound on its width and
    /// there is no horizontal scrollbar or wheel scrolling in that direction.
    pub fn constrain_horizontal(mut self, constrain: bool) -> Self {
        self.constrain_horizontal = constrain;
        self
    }

    /// Builder-style method to set whether the child must fill the view.
    ///
    /// If `true`, the child size is guaranteed to be at least the size of the area.
    pub fn content_must_fill(mut self, must_fill: bool) -> Self {
        self.must_fill = must_fill;
        self
    }

    /// Builder-style method to reserve horizontal space for the vertical
    /// scrollbar when vertical scrolling is active, so it does not overlap
    /// child content.
    pub fn reserve_scrollbar_gutter(mut self, reserve: bool) -> Self {
        self.reserve_scrollbar_gutter = reserve;
        self
    }

    /// Builder-style method to set the maximum width the area can take.
    ///
    /// The area shrinks to fit smaller contents but never exceeds this width.
    /// `None` (the default) means no limit.
    pub fn max_width(mut self, max_width: Length) -> Self {
        self.max_width = Some(max_width);
        self
    }

    /// Builder-style method to set the maximum height the area can take.
    ///
    /// The area shrinks to fit smaller contents but never exceeds this height;
    /// taller contents scroll. `None` (the default) means no limit.
    pub fn max_height(mut self, max_height: Length) -> Self {
        self.max_height = Some(max_height);
        self
    }

    /// Builder-style method to set the scrollbar style.
    #[doc(hidden)]
    pub fn with_style(mut self, style: ScrollAreaStyle) -> Self {
        self.style = style;
        self
    }

    /// Returns the scrolling position of the container.
    pub fn scroll_pos(&self) -> Point {
        self.scroll_pos
    }

    /// Scrolls the viewport so that `target`, given in the child's
    /// coordinate space, becomes visible, moving the minimum amount needed.
    ///
    /// This is a no-op when the target is already fully visible or when the
    /// relevant axis is constrained.
    pub fn scroll_to_show(this: &mut WidgetMut<'_, Self>, target: Rect) {
        let viewport = this.ctx.content_box().size();
        this.widget
            .scroll_to_reveal(viewport, this.widget.content_size, target);
        this.ctx.request_compose();
        this.ctx.request_post_paint();
    }

    // --- MARK: METHODS

    fn scrollbar_visible(&self, axis: Axis, viewport: Size) -> bool {
        match axis {
            Axis::Vertical => {
                !self.constrain_vertical && viewport.height < self.content_size.height
            }
            Axis::Horizontal => {
                !self.constrain_horizontal && viewport.width < self.content_size.width
            }
        }
    }

    /// Returns the lane and thumb rectangles of each visible scrollbar, in
    /// content-box coordinates. `None` when the scrollbar is not visible.
    fn scrollbar_rects(&self, viewport: Size) -> ScrollbarRects {
        let t = &self.style;
        let vertical = if self.scrollbar_visible(Axis::Vertical, viewport) {
            let lane = Rect::new(
                viewport.width - t.edge_padding - t.width,
                t.edge_padding,
                viewport.width - t.edge_padding,
                viewport.height - t.edge_padding,
            );
            let scroll_range = self.content_size.height - viewport.height;
            let thumb_len = (viewport.height * viewport.height / self.content_size.height)
                .max(t.min_thumb_size)
                .min(lane.height());
            let travel = (lane.height() - thumb_len).max(0.0);
            let progress = if scroll_range > 1e-12 {
                (self.scroll_pos.y / scroll_range).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let thumb_y = lane.y0 + progress * travel;
            Some((
                lane,
                Rect::new(lane.x0, thumb_y, lane.x1, thumb_y + thumb_len),
            ))
        } else {
            None
        };
        let horizontal = if self.scrollbar_visible(Axis::Horizontal, viewport) {
            let lane = Rect::new(
                t.edge_padding,
                viewport.height - t.edge_padding - t.width,
                viewport.width - t.edge_padding,
                viewport.height - t.edge_padding,
            );
            let scroll_range = self.content_size.width - viewport.width;
            let thumb_len = (viewport.width * viewport.width / self.content_size.width)
                .max(t.min_thumb_size)
                .min(lane.width());
            let travel = (lane.width() - thumb_len).max(0.0);
            let progress = if scroll_range > 1e-12 {
                (self.scroll_pos.x / scroll_range).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let thumb_x = lane.x0 + progress * travel;
            Some((
                lane,
                Rect::new(thumb_x, lane.y0, thumb_x + thumb_len, lane.y1),
            ))
        } else {
            None
        };
        (vertical, horizontal)
    }

    fn set_scroll_pos_raw(&mut self, viewport: Size, content_size: Size, pos: Point) -> bool {
        let pos = clamp_scroll_position(viewport, content_size, pos);
        if (pos - self.scroll_pos).hypot2() > 1e-12 {
            self.scroll_pos = pos;
            true
        } else {
            false
        }
    }

    fn scroll_by(
        &mut self,
        ctx: &mut EventCtx<'_>,
        viewport: Size,
        content_size: Size,
        mut delta: Vec2,
    ) -> bool {
        if self.constrain_horizontal {
            delta.x = 0.0;
        }
        if self.constrain_vertical {
            delta.y = 0.0;
        }
        if delta.x == 0.0 && delta.y == 0.0 {
            return false;
        }
        if self.set_scroll_pos_raw(viewport, content_size, self.scroll_pos + delta) {
            ctx.request_compose();
            ctx.request_post_paint();
            true
        } else {
            false
        }
    }

    /// Marks pointer/scroll activity so that auto-hiding scrollbars become
    /// visible and stay visible for `auto_hide_delay_millis`.
    fn note_scrollbar_activity(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.style.auto_hide {
            return;
        }
        self.activity_nanos = 0;
        if self.scrollbar_opacity.target() < 1.0 {
            self.scrollbar_opacity.move_to(1.0, SCROLLBAR_FADE_MILLIS);
            ctx.request_post_paint();
        }
        ctx.request_anim_frame();
    }

    /// Sets the scroll position so that `target` (in content coordinates)
    /// becomes visible, moving the viewport the minimum amount needed.
    fn scroll_to_reveal(&mut self, viewport: Size, content_size: Size, target: Rect) {
        let viewport_rect = Rect::from_origin_size(self.scroll_pos, viewport);
        let mut new_pos = self.scroll_pos;

        for axis in [Axis::Vertical, Axis::Horizontal] {
            if axis == Axis::Vertical && self.constrain_vertical
                || axis == Axis::Horizontal && self.constrain_horizontal
            {
                continue;
            }
            let (view_start, view_end) = match axis {
                Axis::Vertical => (viewport_rect.y0, viewport_rect.y1),
                Axis::Horizontal => (viewport_rect.x0, viewport_rect.x1),
            };
            let (t_start, t_end) = match axis {
                Axis::Vertical => (target.y0, target.y1),
                Axis::Horizontal => (target.x0, target.x1),
            };
            let scroll = if t_start < view_start {
                t_start - view_start
            } else if t_end > view_end {
                t_end - view_end
            } else {
                0.0
            };
            match axis {
                Axis::Vertical => new_pos.y += scroll,
                Axis::Horizontal => new_pos.x += scroll,
            }
        }
        self.set_scroll_pos_raw(viewport, content_size, new_pos);
    }

    fn vertical_scrollbar_gutter(&self) -> f64 {
        self.style.width + self.style.edge_padding * 2.0
    }

    /// The cross-axis length constraint passed down to the child, honoring
    /// the `constrain_*` flags.
    fn cross_space(&self, axis: Axis, cross_length: Option<Length>) -> Option<Length> {
        cross_length.filter(|_| match axis.cross() {
            Axis::Horizontal => self.constrain_horizontal,
            Axis::Vertical => self.constrain_vertical,
        })
    }

    /// Updates the scroll position from a pointer position on a scrollbar.
    fn scroll_from_pointer(
        &mut self,
        viewport: Size,
        content_size: Size,
        axis: Axis,
        mouse: Point,
        grab_anchor: f64,
    ) -> bool {
        let bar = match axis {
            Axis::Vertical => self.scrollbar_rects(viewport).0,
            Axis::Horizontal => self.scrollbar_rects(viewport).1,
        };
        let Some((lane, thumb)) = bar else {
            return false;
        };
        let (lane_start, lane_len, thumb_len, scroll_range) = match axis {
            Axis::Vertical => (
                lane.y0,
                lane.height(),
                thumb.height(),
                content_size.height - viewport.height,
            ),
            Axis::Horizontal => (
                lane.x0,
                lane.width(),
                thumb.width(),
                content_size.width - viewport.width,
            ),
        };
        let travel = (lane_len - thumb_len).max(0.0);
        if travel <= 1e-12 {
            return false;
        }
        let mouse_major = match axis {
            Axis::Vertical => mouse.y,
            Axis::Horizontal => mouse.x,
        };
        let progress =
            ((mouse_major - lane_start - grab_anchor * thumb_len) / travel).clamp(0.0, 1.0);
        let offset = progress * scroll_range.max(0.0);
        let pos = match axis {
            Axis::Vertical => Point::new(self.scroll_pos.x, offset),
            Axis::Horizontal => Point::new(offset, self.scroll_pos.y),
        };
        self.set_scroll_pos_raw(viewport, content_size, pos)
    }
}

// --- MARK: WIDGETMUT
impl ScrollArea {
    /// Replaces the child widget with a new one.
    pub fn set_child(this: &mut WidgetMut<'_, Self>, child: NewWidget<dyn Widget>) {
        this.ctx
            .remove_child(std::mem::replace(&mut this.widget.child, child.to_pod()));
    }

    /// Returns mutable reference to the child widget.
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    /// Sets whether to constrain the child vertically.
    pub fn set_constrain_vertical(this: &mut WidgetMut<'_, Self>, constrain: bool) {
        if this.widget.constrain_vertical != constrain {
            this.widget.constrain_vertical = constrain;
            this.ctx.request_layout();
        }
    }

    /// Sets whether to constrain the child horizontally.
    pub fn set_constrain_horizontal(this: &mut WidgetMut<'_, Self>, constrain: bool) {
        if this.widget.constrain_horizontal != constrain {
            this.widget.constrain_horizontal = constrain;
            this.ctx.request_layout();
        }
    }

    /// Sets whether the child must fill the view.
    pub fn set_content_must_fill(this: &mut WidgetMut<'_, Self>, must_fill: bool) {
        if this.widget.must_fill != must_fill {
            this.widget.must_fill = must_fill;
            this.ctx.request_layout();
        }
    }

    /// Updates the scrollbar style and auto-hide behavior.
    #[doc(hidden)]
    pub fn set_style(this: &mut WidgetMut<'_, Self>, style: ScrollAreaStyle) {
        if this.widget.style != style {
            let auto_hide_changed = this.widget.style.auto_hide != style.auto_hide;
            this.widget.style = style;
            if auto_hide_changed {
                this.widget.activity_nanos = 0;
                this.widget.scrollbar_opacity.move_to(
                    1.0,
                    if this.widget.style.auto_hide {
                        SCROLLBAR_FADE_MILLIS
                    } else {
                        0.0
                    },
                );
                this.ctx.request_anim_frame();
            }
            this.ctx.request_post_paint();
        }
    }

    /// Sets whether to reserve horizontal space for the vertical scrollbar
    /// when vertical scrolling is active.
    pub fn set_reserve_scrollbar_gutter(this: &mut WidgetMut<'_, Self>, reserve: bool) {
        if this.widget.reserve_scrollbar_gutter != reserve {
            this.widget.reserve_scrollbar_gutter = reserve;
            this.ctx.request_layout();
        }
    }

    /// Sets the maximum width the area can take.
    pub fn set_max_width(this: &mut WidgetMut<'_, Self>, max_width: Option<Length>) {
        if this.widget.max_width != max_width {
            this.widget.max_width = max_width;
            this.ctx.request_layout();
        }
    }

    /// Sets the maximum height the area can take.
    pub fn set_max_height(this: &mut WidgetMut<'_, Self>, max_height: Option<Length>) {
        if this.widget.max_height != max_height {
            this.widget.max_height = max_height;
            this.ctx.request_layout();
        }
    }
}

// --- MARK: IMPL WIDGET
impl Widget for ScrollArea {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let viewport = ctx.content_box().size();
        let content_size = self.content_size;

        match event {
            PointerEvent::Scroll(PointerScrollEvent { delta, .. }) => {
                self.note_scrollbar_activity(ctx);
                let scale_factor = ctx.scale_factor();
                let line_px = PhysicalPosition {
                    x: 120.0 * scale_factor,
                    y: 120.0 * scale_factor,
                };
                let page_px = PhysicalPosition {
                    x: viewport.width * scale_factor,
                    y: viewport.height * scale_factor,
                };
                let delta_px = delta.to_pixel_delta(line_px, page_px);
                let LogicalPosition { x, y } = delta_px.to_logical::<f64>(scale_factor);
                // Scroll deltas are positive when scrolling down/right; negate so
                // that the content follows the pointer direction convention.
                if self.scroll_by(ctx, viewport, content_size, Vec2::new(-x, -y)) {
                    ctx.set_handled();
                }
            }
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                self.note_scrollbar_activity(ctx);
                let mouse = ctx.local_position(state.position);
                let (vertical, horizontal) = self.scrollbar_rects(viewport);
                // Vertical scrollbar takes precedence in the corner overlap.
                for (axis, bar) in [(Axis::Vertical, vertical), (Axis::Horizontal, horizontal)] {
                    let Some((lane, thumb)) = bar else { continue };
                    if !lane.contains(mouse) {
                        continue;
                    }
                    ctx.request_focus();
                    ctx.capture_pointer();
                    let grab_anchor = if thumb.contains(mouse) {
                        let thumb_start = match axis {
                            Axis::Vertical => thumb.y0,
                            Axis::Horizontal => thumb.x0,
                        };
                        let thumb_len = match axis {
                            Axis::Vertical => thumb.height(),
                            Axis::Horizontal => thumb.width(),
                        };
                        let mouse_major = match axis {
                            Axis::Vertical => mouse.y,
                            Axis::Horizontal => mouse.x,
                        };
                        ((mouse_major - thumb_start) / thumb_len).clamp(0.0, 1.0)
                    } else {
                        // Click on the track: center the thumb on the pointer and drag from there.
                        0.5
                    };
                    self.drag = Some(DragState { axis, grab_anchor });
                    if !thumb.contains(mouse)
                        && self.scroll_from_pointer(
                            viewport,
                            content_size,
                            axis,
                            mouse,
                            grab_anchor,
                        )
                    {
                        ctx.request_compose();
                        ctx.request_post_paint();
                    }
                    ctx.set_handled();
                    break;
                }
            }
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                self.note_scrollbar_activity(ctx);
                if ctx.is_active()
                    && let Some(drag) = self.drag
                    && self.scroll_from_pointer(
                        viewport,
                        content_size,
                        drag.axis,
                        ctx.local_position(current.position),
                        drag.grab_anchor,
                    )
                {
                    ctx.request_compose();
                    ctx.request_post_paint();
                    ctx.set_handled();
                }
            }
            PointerEvent::Up(..) | PointerEvent::Cancel(..) => {
                self.drag = None;
            }
            _ => (),
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let viewport = ctx.content_box().size();
        let content_size = self.content_size;

        if let TextEvent::Keyboard(event) = event
            && event.state == KeyState::Down
        {
            let line = 120.0;
            let mut did_scroll = false;
            match &event.key {
                Key::Named(NamedKey::PageDown) => {
                    did_scroll |= self.scroll_by(
                        ctx,
                        viewport,
                        content_size,
                        Vec2::new(0.0, viewport.height),
                    );
                }
                Key::Named(NamedKey::PageUp) => {
                    did_scroll |= self.scroll_by(
                        ctx,
                        viewport,
                        content_size,
                        Vec2::new(0.0, -viewport.height),
                    );
                }
                Key::Named(NamedKey::ArrowDown) => {
                    did_scroll |= self.scroll_by(ctx, viewport, content_size, Vec2::new(0.0, line));
                }
                Key::Named(NamedKey::ArrowUp) => {
                    did_scroll |=
                        self.scroll_by(ctx, viewport, content_size, Vec2::new(0.0, -line));
                }
                Key::Named(NamedKey::ArrowRight) => {
                    did_scroll |= self.scroll_by(ctx, viewport, content_size, Vec2::new(line, 0.0));
                }
                Key::Named(NamedKey::ArrowLeft) => {
                    did_scroll |=
                        self.scroll_by(ctx, viewport, content_size, Vec2::new(-line, 0.0));
                }
                Key::Named(NamedKey::Home) => {
                    did_scroll |=
                        self.set_scroll_pos_raw(viewport, content_size, Point::new(0.0, 0.0));
                }
                Key::Named(NamedKey::End) => {
                    let scroll_range = (content_size - viewport).max(Size::ZERO);
                    did_scroll |= self.set_scroll_pos_raw(
                        viewport,
                        content_size,
                        Point::new(scroll_range.width, scroll_range.height),
                    );
                }
                _ => {}
            }
            if did_scroll {
                self.note_scrollbar_activity(ctx);
                ctx.request_compose();
                ctx.request_post_paint();
                ctx.set_handled();
            }
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if !matches!(
            event.action,
            Action::ScrollUp | Action::ScrollDown | Action::ScrollLeft | Action::ScrollRight
        ) {
            return;
        }
        let viewport = ctx.content_box().size();
        let content_size = self.content_size;
        let unit = if let Some(ActionData::ScrollUnit(unit)) = &event.data {
            *unit
        } else {
            ScrollUnit::Item
        };
        let line = 120.0;
        let amount = match unit {
            ScrollUnit::Item => line,
            ScrollUnit::Page => match event.action {
                Action::ScrollLeft | Action::ScrollRight => viewport.width,
                _ => viewport.height,
            },
        };
        let delta = match event.action {
            Action::ScrollUp => Vec2::new(0.0, -amount),
            Action::ScrollDown => Vec2::new(0.0, amount),
            Action::ScrollLeft => Vec2::new(-amount, 0.0),
            Action::ScrollRight => Vec2::new(amount, 0.0),
            _ => Vec2::ZERO,
        };
        if self.scroll_by(ctx, viewport, content_size, delta) {
            self.note_scrollbar_activity(ctx);
            ctx.set_handled();
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        let millis = (interval as f64 * 1e-6) as f32;
        let mut animating = false;

        if self.scrollbar_opacity.value() != self.scrollbar_opacity.target() {
            self.scrollbar_opacity.advance(millis);
            animating = true;
            ctx.request_post_paint();
        }

        if self.style.auto_hide && self.scrollbar_opacity.target() > 0.0 {
            self.activity_nanos = self.activity_nanos.saturating_add(interval);
            let delay_nanos = self.style.auto_hide_delay_millis.saturating_mul(1_000_000);
            if self.activity_nanos >= delay_nanos {
                self.scrollbar_opacity.move_to(0.0, SCROLLBAR_FADE_MILLIS);
            }
            animating = true;
        }

        if animating {
            ctx.request_anim_frame();
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::RequestPanToChild(target) = event {
            let viewport = ctx.content_box().size();
            self.scroll_to_reveal(viewport, self.content_size, *target);
            ctx.request_compose();
            ctx.request_post_paint();
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        match len_req {
            LenReq::MinContent => Length::ZERO,
            // Shrink-wrap: report the child's preferred length, capped by the
            // configured max. The child itself is always laid out unbounded on
            // unconstrained axes so it can grow and scroll.
            LenReq::MaxContent | LenReq::FitContent(_) => {
                let auto_length = len_req.into();
                let context_size = LayoutSize::maybe(axis.cross(), cross_length);
                let cross_space = self.cross_space(axis, cross_length);
                let max = match axis {
                    Axis::Horizontal => self.max_width,
                    Axis::Vertical => self.max_height,
                };
                let mut length = ctx.compute_length(
                    &mut self.child,
                    auto_length,
                    context_size,
                    axis,
                    cross_space,
                );
                if axis == Axis::Horizontal
                    && self.reserve_scrollbar_gutter
                    && !self.constrain_vertical
                    && let Some(max_height) = self.max_height
                {
                    let child_height = ctx.compute_length(
                        &mut self.child,
                        LenDef::MaxContent,
                        LayoutSize::maybe(Axis::Horizontal, Some(length)),
                        Axis::Vertical,
                        self.constrain_horizontal.then_some(length),
                    );
                    if child_height.get() > max_height.get() {
                        let with_gutter =
                            Length::px(length.get() + self.vertical_scrollbar_gutter());
                        length = match len_req {
                            LenReq::FitContent(available) => with_gutter.min(available),
                            _ => with_gutter,
                        };
                    }
                }
                match max {
                    Some(max) => length.min(max),
                    None => length,
                }
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let auto_size = |width: f64| {
            SizeDef::new(
                match self.constrain_horizontal {
                    true => LenDef::FitContent(width.px()),
                    false => LenDef::MaxContent,
                },
                match self.constrain_vertical {
                    true => LenDef::FitContent(size.height.px()),
                    false => LenDef::MaxContent,
                },
            )
        };
        let mut inner_width = size.width;
        let mut content_size =
            ctx.compute_size(&mut self.child, auto_size(inner_width), size.into());
        if self.reserve_scrollbar_gutter
            && !self.constrain_vertical
            && content_size.height > size.height
        {
            inner_width = (size.width - self.vertical_scrollbar_gutter()).max(0.0);
            let inner_size = Size::new(inner_width, size.height);
            content_size =
                ctx.compute_size(&mut self.child, auto_size(inner_width), inner_size.into());
        }
        if self.must_fill {
            content_size = content_size.max(Size::new(inner_width, size.height));
        }
        ctx.run_layout(&mut self.child, content_size);
        self.content_size = content_size;

        // Re-clamp the scroll position for the new layout.
        self.set_scroll_pos_raw(size, content_size, self.scroll_pos);

        ctx.set_clip_path(size.to_rect());
        ctx.place_child(&mut self.child, Point::ZERO);
        ctx.derive_baselines(&self.child);
    }

    fn compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        ctx.set_child_scroll_translation(
            &mut self.child,
            Vec2::new(-self.scroll_pos.x, -self.scroll_pos.y),
        );
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn post_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let opacity = self.scrollbar_opacity.value();
        if opacity <= 0.0 {
            return;
        }
        if opacity < 1.0 {
            painter.push_group(
                GroupRef::new().with_composite(Composite::new(BlendMode::default(), opacity)),
            );
        }

        let viewport = ctx.content_box().size();
        let (vertical, horizontal) = self.scrollbar_rects(viewport);
        let radius = self.style.corner_radius.max(0.0);

        for bar in [vertical, horizontal].into_iter().flatten() {
            let (lane, thumb) = bar;
            if let Some(track) = self.style.track_color {
                painter.fill(lane.to_rounded_rect(radius), track).draw();
            }
            painter
                .fill(thumb.to_rounded_rect(radius), self.style.thumb_color)
                .draw();
        }

        if opacity < 1.0 {
            painter.pop_group();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::ScrollView
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_clips_children();

        let viewport = ctx.content_box().size();
        let scroll_range = (self.content_size - viewport).max(Size::ZERO);
        let can_scroll_x = !self.constrain_horizontal && scroll_range.width > 1e-12;
        let can_scroll_y = !self.constrain_vertical && scroll_range.height > 1e-12;

        if can_scroll_x {
            node.set_scroll_x_min(0.0);
            node.set_scroll_x_max(scroll_range.width);
            node.set_scroll_x(self.scroll_pos.x);
            if self.scroll_pos.x > 1e-12 {
                node.add_action(Action::ScrollLeft);
            }
            if self.scroll_pos.x + 1e-12 < scroll_range.width {
                node.add_action(Action::ScrollRight);
            }
        }
        if can_scroll_y {
            node.set_scroll_y_min(0.0);
            node.set_scroll_y_max(scroll_range.height);
            node.set_scroll_y(self.scroll_pos.y);
            if self.scroll_pos.y > 1e-12 {
                node.add_action(Action::ScrollUp);
            }
            if self.scroll_pos.y + 1e-12 < scroll_range.height {
                node.add_action(Action::ScrollDown);
            }
        }
        if can_scroll_y && !can_scroll_x {
            node.set_orientation(Orientation::Vertical);
        } else if can_scroll_x && !can_scroll_y {
            node.set_orientation(Orientation::Horizontal);
        }
        node.add_child_action(Action::ScrollIntoView);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }

    fn accepts_focus(&self) -> bool {
        !(self.constrain_horizontal && self.constrain_vertical)
    }
}

/// Clamps a scroll position to the valid range for the viewport and content size.
fn clamp_scroll_position(viewport: Size, content_size: Size, pos: Point) -> Point {
    let max_pos = (content_size - viewport).max(Size::ZERO);
    Point::new(
        pos.x.clamp(0.0, max_pos.width),
        pos.y.clamp(0.0, max_pos.height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{harness, label};

    #[test]
    fn accessibility_exposes_scroll_view_role() {
        let mut harness = harness(ScrollArea::new(label("content")));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("scroll area should have an access node");
        assert_eq!(node.role(), Role::ScrollView);
    }

    #[test]
    fn mouse_wheel_and_keyboard_scroll_update_accessibility() {
        let large_child = masonry::widgets::SizedBox::new(label("content"))
            .width(Length::px(5000.0))
            .height(Length::px(5000.0))
            .prepare()
            .erased();
        let area = ScrollArea::new(large_child)
            .max_width(Length::px(200.0))
            .max_height(Length::px(100.0));
        let mut harness = harness(area);
        harness.redraw();

        harness.mouse_move((200.0, 200.0));
        harness.mouse_wheel(Vec2::new(0.0, -40.0));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("scroll area should have an access node");
        assert_eq!(node.scroll_y(), Some(40.0));

        harness.focus_on(harness.root_tag());
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowDown)));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("scroll area should have an access node");
        assert_eq!(node.scroll_y(), Some(160.0));
    }

    #[test]
    fn scroll_position_is_clamped_to_scroll_range() {
        let viewport = Size::new(200.0, 100.0);
        let content = Size::new(500.0, 300.0);
        assert_eq!(
            clamp_scroll_position(viewport, content, Point::new(-10.0, 50.0)),
            Point::new(0.0, 50.0)
        );
        assert_eq!(
            clamp_scroll_position(viewport, content, Point::new(400.0, 400.0)),
            Point::new(300.0, 200.0)
        );
    }

    #[test]
    fn scroll_position_stays_zero_when_content_fits() {
        let viewport = Size::new(200.0, 100.0);
        let content = Size::new(150.0, 80.0);
        assert_eq!(
            clamp_scroll_position(viewport, content, Point::new(50.0, 50.0)),
            Point::new(0.0, 0.0)
        );
    }
}
