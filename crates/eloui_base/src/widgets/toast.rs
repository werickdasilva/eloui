//! Low-level transient toast notification widget.
//!
//! [`Toast`] wraps a content widget and opens a non-modal notification panel
//! in an [`Overlay`] subwindow. The overlay covers the whole window with a
//! transparent layer that lets pointer events outside the panel pass through
//! to the wrapped content. The panel sits in a configurable corner or edge of
//! the window with a margin from the window bounds.
//!
//! Toasts are intended to be ephemeral: opening one arms an optional
//! auto-dismiss timer, and when it fires the toast closes and notifies its
//! [`on_open_change`](Toast::on_open_change) callback. Unlike modal dialogs,
//! toasts do not dim the window, steal focus, or dismiss on outside clicks,
//! Escape, or window focus loss.

use std::sync::Arc;
use std::time::Duration;

use super::{
    Overlay, OverlayAlign, OverlayPlacement, OverlaySide, ScrollArea, Surface, SurfaceStyle,
    overlay::{HIDDEN_OVERLAY_POSITION, SharedOpenState},
};
use masonry::peniko::Color;
use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesMut, PropertiesRef, RegisterCtx, SubwindowType, TimerKey, Update, UpdateCtx,
        Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size},
    layout::{LenDef, LenReq, Length, SizeDef},
    properties::{BoxShadow, Padding},
};

/// Default auto-dismiss delay for a [`Toast`].
pub const DEFAULT_TOAST_DURATION: Duration = Duration::from_secs(4);

/// Widget-local key for the deferred open-on-attach timer.
const OPEN_ON_ATTACH_TIMER_KEY: TimerKey = TimerKey::new(0xD3);

/// Widget-local key for the auto-dismiss timer.
const DISMISS_TIMER_KEY: TimerKey = TimerKey::new(0xD4);

/// Where a [`Toast`] panel is placed inside the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastPosition {
    /// Top edge, aligned to the start (left in left-to-right layouts).
    TopStart,
    /// Top edge, horizontally centered.
    TopCenter,
    /// Top edge, aligned to the end (right in left-to-right layouts).
    TopEnd,
    /// Bottom edge, aligned to the start.
    BottomStart,
    /// Bottom edge, horizontally centered.
    BottomCenter,
    /// Bottom edge, aligned to the end.
    #[default]
    BottomEnd,
}

impl ToastPosition {
    fn origin(self, window: Size, panel: Size, margin: Length) -> Point {
        let margin = margin.get().max(0.0);
        let x = match self {
            Self::TopStart | Self::BottomStart => margin,
            Self::TopCenter | Self::BottomCenter => (window.width - panel.width) / 2.0,
            Self::TopEnd | Self::BottomEnd => window.width - panel.width - margin,
        };
        let y = match self {
            Self::TopStart | Self::TopCenter | Self::TopEnd => margin,
            Self::BottomStart | Self::BottomCenter | Self::BottomEnd => {
                window.height - panel.height - margin
            }
        };
        Point::new(x.max(0.0), y.max(0.0))
    }
}

/// Surface style of a [`Toast`] panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastPanelStyle {
    /// Fill color of the toast panel.
    pub background: Color,
    /// Color of the panel border.
    pub border_color: Color,
    /// Width of the panel border.
    pub border_width: Length,
    /// Corner radius of the panel.
    pub corner_radius: Length,
    /// Optional drop shadow painted beneath the panel.
    pub shadow: Option<BoxShadow>,
    /// Padding between the panel border and its content.
    pub padding: Padding,
}

/// A transient toast notification wrapping a content widget.
///
/// The widget delegates layout, painting and pointer interaction to `content`
/// and only owns the toast panel's [`Overlay`] subwindow and auto-dismiss
/// timer. The panel is supplied as a low-level widget tree and is wrapped in a
/// [`Surface`] using [`ToastPanelStyle`].
pub struct Toast {
    content: WidgetPod<dyn Widget>,
    /// Panel content waiting to be attached, consumed by `build_overlay`.
    pending_panel: Option<Box<NewWidget<dyn Widget>>>,
    panel_style: ToastPanelStyle,
    position: ToastPosition,
    margin: Length,
    max_width: Option<Length>,
    max_height: Option<Length>,
    duration: Option<Duration>,
    open_state: SharedOpenState,
    open_on_attach: bool,
    disabled: bool,
}

impl Toast {
    /// Creates a closed toast wrapping `content`, hosting `panel` with the
    /// given surface style.
    ///
    /// The toast defaults to [`ToastPosition::BottomEnd`], a margin of 16
    /// logical pixels, unlimited width and height, and
    /// [`DEFAULT_TOAST_DURATION`] as its auto-dismiss delay.
    pub fn new(
        content: NewWidget<dyn Widget>,
        panel: NewWidget<dyn Widget>,
        panel_style: ToastPanelStyle,
    ) -> Self {
        Self {
            content: content.to_pod(),
            pending_panel: Some(Box::new(panel)),
            panel_style,
            position: ToastPosition::BottomEnd,
            margin: Length::px(16.0),
            max_width: None,
            max_height: None,
            duration: Some(DEFAULT_TOAST_DURATION),
            open_state: SharedOpenState::new(),
            open_on_attach: false,
            disabled: false,
        }
    }

    /// Sets a callback invoked with the new open state whenever the toast
    /// opens or closes, including auto-dismissal when its timer expires.
    pub fn on_open_change(mut self, on_change: impl Fn(bool) + Send + Sync + 'static) -> Self {
        self.open_state.set_on_change(Arc::new(on_change));
        self
    }

    /// Opens the toast as soon as the widget is attached and laid out.
    ///
    /// The open is deferred to a zero-delay timer because the subwindow needs
    /// a completed layout pass before it can cover the window.
    pub fn open_on_attach(mut self, open: bool) -> Self {
        self.open_on_attach = open;
        self
    }

    /// Clears a pending open-on-attach request, e.g. when the view's desired
    /// open state changes before the timer fires.
    #[doc(hidden)]
    pub fn clear_open_on_attach(this: &mut WidgetMut<'_, Self>) {
        this.widget.open_on_attach = false;
    }

    /// Sets where the panel is placed inside the window.
    pub fn position(mut self, position: ToastPosition) -> Self {
        self.position = position;
        self
    }

    /// Sets the margin between the panel and the window edges.
    pub fn margin(mut self, margin: Length) -> Self {
        self.margin = margin;
        self
    }

    /// Sets the maximum outer width of the panel.
    ///
    /// `None` leaves the width bounded only by the window.
    pub fn max_width(mut self, max_width: impl Into<Option<Length>>) -> Self {
        self.max_width = max_width.into();
        self
    }

    /// Sets the maximum height of the panel's scrollable content area.
    ///
    /// When the panel content is taller than this, it is wrapped in a
    /// [`ScrollArea`] that scrolls inside the panel. `None` leaves the height
    /// unbounded. The panel's padding and border are added on top of this
    /// limit.
    pub fn max_height(mut self, max_height: impl Into<Option<Length>>) -> Self {
        self.max_height = max_height.into();
        self
    }

    /// Sets how long the toast stays open before dismissing itself.
    ///
    /// Pass `None` to disable auto-dismissal. The timer starts whenever the
    /// toast opens and is canceled when it closes.
    pub fn duration(mut self, duration: impl Into<Option<Duration>>) -> Self {
        self.duration = duration.into();
        self
    }

    /// Updates the auto-dismiss delay at runtime, rescheduling the timer if
    /// the toast is open.
    pub fn set_duration(this: &mut WidgetMut<'_, Self>, duration: Option<Duration>) {
        if this.widget.duration == duration {
            return;
        }
        this.widget.duration = duration;
        if this.widget.open_state.get() {
            Self::reschedule_timer(this);
        }
    }

    /// Sets whether the toast is disabled.
    ///
    /// A disabled toast never opens: programmatic [`open`](Self::open) calls
    /// and the open-on-attach timer are ignored, and disabling an open toast
    /// closes it. The wrapped content keeps receiving pointer and keyboard
    /// events.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        if disabled {
            Self::close(this);
        }
    }

    /// Opens the toast if it is closed.
    ///
    /// Does nothing while the toast is disabled or already open.
    pub fn open(this: &mut WidgetMut<'_, Self>) {
        if this.widget.disabled || this.ctx.is_disabled() {
            return;
        }
        if this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some() {
            return;
        }
        this.widget.open_on_attach = false;
        if let Some(subwindow_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.reposition_subwindow(subwindow_id, Point::ZERO);
            this.widget.open_state.set(true);
        } else {
            Self::create_overlay(this);
        }
        if this.widget.open_state.get() {
            Self::reschedule_timer(this);
            this.ctx.request_accessibility_update();
        }
    }

    /// Closes the toast if it is open and cancels its auto-dismiss timer.
    pub fn close(this: &mut WidgetMut<'_, Self>) {
        this.widget.open_on_attach = false;
        this.widget.open_state.set(false);
        this.ctx.cancel_timer(DISMISS_TIMER_KEY);
        if let Some(subwindow_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx
                .reposition_subwindow(subwindow_id, HIDDEN_OVERLAY_POSITION);
        }
        this.ctx.request_accessibility_update();
    }

    /// Returns whether the toast panel is currently open.
    pub fn is_open(this: &WidgetMut<'_, Self>) -> bool {
        this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some()
    }

    /// Returns a mutable handle to the wrapped content widget.
    pub fn content_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.content)
    }

    /// Replaces the panel content, surface style, placement and limits,
    /// rebuilding the overlay subwindow when the toast is open.
    ///
    /// The open state and running auto-dismiss timer are preserved unless the
    /// duration itself changes.
    #[allow(clippy::too_many_arguments)]
    #[doc(hidden)]
    pub fn sync_panel(
        this: &mut WidgetMut<'_, Self>,
        panel: NewWidget<dyn Widget>,
        panel_style: ToastPanelStyle,
        position: ToastPosition,
        margin: Length,
        max_width: Option<Length>,
        max_height: Option<Length>,
        duration: Option<Duration>,
    ) {
        let was_open = this.widget.open_state.get();
        let duration_changed = this.widget.duration != duration;
        if let Some(old_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.remove_subwindow(old_id);
        }
        this.widget.pending_panel = Some(Box::new(panel));
        this.widget.panel_style = panel_style;
        this.widget.position = position;
        this.widget.margin = margin;
        this.widget.max_width = max_width;
        this.widget.max_height = max_height;
        this.widget.duration = duration;
        if was_open {
            Self::create_overlay(this);
            if duration_changed {
                Self::reschedule_timer(this);
            }
        }
        this.ctx.request_accessibility_update();
    }

    fn reschedule_timer(this: &mut WidgetMut<'_, Self>) {
        this.ctx.cancel_timer(DISMISS_TIMER_KEY);
        if let Some(duration) = this.widget.duration {
            this.ctx.set_timer(DISMISS_TIMER_KEY, duration);
        }
    }

    fn create_overlay(this: &mut WidgetMut<'_, Self>) {
        if let Some(overlay) = Self::build_overlay(this.widget) {
            this.ctx
                .create_attached_subwindow(SubwindowType::Other, overlay, Point::ZERO);
            this.widget.open_state.set(true);
        }
    }

    fn build_overlay(widget: &mut Toast) -> Option<NewWidget<Overlay>> {
        let panel = widget.pending_panel.take()?;
        let content: NewWidget<dyn Widget> = (*panel).erased();
        let content = match widget.max_height {
            Some(max_height) => ScrollArea::new(content)
                .constrain_horizontal(true)
                .reserve_scrollbar_gutter(true)
                .max_height(max_height)
                .prepare()
                .erased(),
            None => content,
        };
        let mut surface_style = SurfaceStyle::new(widget.panel_style.background)
            .border(
                widget.panel_style.border_color,
                widget.panel_style.border_width,
            )
            .corner_radius(widget.panel_style.corner_radius);
        if let Some(shadow) = widget.panel_style.shadow {
            surface_style = surface_style.shadow(shadow);
        }
        let surface = Surface::new(content, surface_style)
            .prepare()
            .with_props(widget.panel_style.padding)
            .erased();
        let layer = ToastSurface::new(surface, widget.position, widget.margin, widget.max_width)
            .prepare()
            .erased();
        // A bottom/start placement with a zero-size anchor resolves to the
        // subwindow origin, so the full-window layer covers the window.
        Some(
            Overlay::new(layer, Size::ZERO)
                .placement(OverlayPlacement::new(
                    OverlaySide::Bottom,
                    OverlayAlign::Start,
                ))
                .gap(Length::ZERO)
                .role(Role::Status)
                .dismiss_on_outside_click(false)
                .dismiss_on_escape(false)
                .dismiss_on_window_focus_loss(false)
                .focus_on_open(false)
                .persistent_open(widget.open_state.clone())
                .prepare(),
        )
    }

    /// Opens the toast from an [`UpdateCtx`], used by the deferred
    /// open-on-attach timer once the first layout pass has completed.
    fn open_in_update(&mut self, ctx: &mut UpdateCtx<'_>) {
        if self.disabled || ctx.is_disabled() || self.open_state.get() {
            return;
        }
        let Some(overlay) = Self::build_overlay(self) else {
            return;
        };
        ctx.create_attached_subwindow(SubwindowType::Other, overlay, Point::ZERO);
        self.open_state.set(true);
        ctx.cancel_timer(DISMISS_TIMER_KEY);
        if let Some(duration) = self.duration {
            ctx.set_timer(DISMISS_TIMER_KEY, duration);
        }
        ctx.request_accessibility_update();
    }

    fn close_in_update(&mut self, ctx: &mut UpdateCtx<'_>) {
        ctx.cancel_timer(DISMISS_TIMER_KEY);
        if !self.open_state.get() {
            return;
        }
        self.open_state.set(false);
        if let Some(subwindow_id) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(subwindow_id, HIDDEN_OVERLAY_POSITION);
        }
        ctx.request_accessibility_update();
    }
}

impl Widget for Toast {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.content);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded if self.open_on_attach && !self.disabled => {
                // The first layout pass must complete before the subwindow can
                // cover the window, so the open is deferred to a zero-delay
                // timer.
                ctx.set_timer(OPEN_ON_ATTACH_TIMER_KEY, Duration::ZERO);
            }
            Update::TimerFired(key) if *key == OPEN_ON_ATTACH_TIMER_KEY && self.open_on_attach => {
                self.open_on_attach = false;
                self.open_in_update(ctx);
            }
            Update::TimerFired(key) if *key == DISMISS_TIMER_KEY && self.open_state.get() => {
                self.close_in_update(ctx);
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
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.content, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.content, size);
        ctx.place_child(&mut self.content, Point::ORIGIN);
        ctx.derive_baselines(&self.content);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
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

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.content.id()])
    }
}

/// The full-window transparent layer hosted inside a toast's [`Overlay`].
///
/// The layer fills the window, paints nothing, and positions the toast panel
/// inset by the configured margin. It refuses pointer interaction so clicks
/// outside the panel pass through to the regular widget tree below.
struct ToastSurface {
    panel: WidgetPod<dyn Widget>,
    position: ToastPosition,
    margin: Length,
    max_width: Option<Length>,
}

impl ToastSurface {
    fn new(
        panel: NewWidget<dyn Widget>,
        position: ToastPosition,
        margin: Length,
        max_width: Option<Length>,
    ) -> Self {
        Self {
            panel: panel.to_pod(),
            position,
            margin,
            max_width,
        }
    }
}

impl Widget for ToastSurface {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.panel);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        // The layer always fills the window offered by the subwindow.
        ctx.context_size().length(axis).unwrap_or(Length::ZERO)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let margin = self.margin.get().max(0.0);
        let available = Size::new(
            (size.width - 2.0 * margin).max(0.0),
            (size.height - 2.0 * margin).max(0.0),
        );
        let size_def = match self.max_width {
            Some(max_width) => SizeDef::fit(available).with_width(LenDef::FitContent(Length::px(
                max_width.get().max(0.0).min(available.width),
            ))),
            None => SizeDef::fit(available),
        };
        let panel_size = ctx.compute_size(&mut self.panel, size_def, available.into());
        ctx.run_layout(&mut self.panel, panel_size);
        let origin = self.position.origin(size, panel_size, self.margin);
        ctx.place_child(&mut self.panel, origin);
        ctx.derive_baselines(&self.panel);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accepts_pointer_interaction(&self) -> bool {
        false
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

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.panel.id()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use masonry::{
        core::WidgetTag,
        widgets::{Button, Label},
    };
    use std::sync::Mutex;

    const CONTENT_TAG: WidgetTag<Button> = WidgetTag::named("toast_content");

    fn panel() -> NewWidget<dyn Widget> {
        Label::new("Toast body").prepare().erased()
    }

    fn content() -> NewWidget<dyn Widget> {
        Button::with_text("Page content")
            .prepare()
            .with_tag(CONTENT_TAG)
            .erased()
    }

    fn style() -> ToastPanelStyle {
        ToastPanelStyle {
            background: Color::WHITE,
            border_color: Color::BLACK,
            border_width: Length::px(1.0),
            corner_radius: Length::px(8.0),
            shadow: None,
            padding: Padding::all(Length::px(8.0)),
        }
    }

    fn toast() -> Toast {
        Toast::new(content(), panel(), style())
    }

    #[test]
    fn accessibility_exposes_generic_container_role() {
        let mut harness = test_support::harness(toast());
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("toast should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
    }

    #[test]
    fn toast_starts_closed_with_pending_panel() {
        let widget = toast();
        assert!(!widget.open_state.get());
        assert!(widget.pending_panel.is_some());
        assert_eq!(widget.position, ToastPosition::BottomEnd);
        assert_eq!(widget.margin, Length::px(16.0));
        assert_eq!(widget.duration, Some(DEFAULT_TOAST_DURATION));
        assert_eq!(widget.children_ids().len(), 1);
    }

    #[test]
    fn toast_position_origin_places_panel_in_each_region() {
        let window = Size::new(400.0, 300.0);
        let panel = Size::new(100.0, 50.0);
        let margin = Length::px(10.0);
        let cases = [
            (ToastPosition::TopStart, Point::new(10.0, 10.0)),
            (ToastPosition::TopCenter, Point::new(150.0, 10.0)),
            (ToastPosition::TopEnd, Point::new(290.0, 10.0)),
            (ToastPosition::BottomStart, Point::new(10.0, 240.0)),
            (ToastPosition::BottomCenter, Point::new(150.0, 240.0)),
            (ToastPosition::BottomEnd, Point::new(290.0, 240.0)),
        ];
        for (position, expected) in cases {
            assert_eq!(position.origin(window, panel, margin), expected);
        }
    }

    #[test]
    fn open_attaches_overlay_subwindow_and_arms_timer() {
        let mut harness = test_support::harness(toast());

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.edit_root_widget(|widget| {
            assert!(Toast::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_some());
            assert!(widget.ctx.has_timer(DISMISS_TIMER_KEY));
        });
    }

    #[test]
    fn auto_dismiss_timer_closes_toast_and_notifies_callback() {
        let changes = Arc::new(Mutex::new(Vec::new()));
        let changes_clone = changes.clone();
        let widget = toast()
            .duration(Some(Duration::from_secs(4)))
            .on_open_change(move |open| changes_clone.lock().unwrap().push(open));
        let mut harness = test_support::harness(widget);
        harness.render();

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.advance_time(Duration::from_secs(3));
        harness.edit_root_widget(|widget| assert!(Toast::is_open(&widget)));

        harness.advance_time(Duration::from_secs(1));
        harness.edit_root_widget(|widget| {
            assert!(!Toast::is_open(&widget));
            assert!(!widget.ctx.has_timer(DISMISS_TIMER_KEY));
        });
        assert_eq!(*changes.lock().unwrap(), vec![true, false]);
    }

    #[test]
    fn close_cancels_auto_dismiss_timer_until_reopened() {
        let mut harness = test_support::harness(toast().duration(Duration::from_secs(4)));

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.edit_root_widget(|mut widget| Toast::close(&mut widget));
        harness.edit_root_widget(|widget| {
            assert!(!Toast::is_open(&widget));
            assert!(!widget.ctx.has_timer(DISMISS_TIMER_KEY));
        });

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.advance_time(Duration::from_secs(3));
        harness.edit_root_widget(|widget| assert!(Toast::is_open(&widget)));
        harness.advance_time(Duration::from_secs(1));
        harness.edit_root_widget(|widget| assert!(!Toast::is_open(&widget)));
    }

    #[test]
    fn open_on_attach_opens_after_deferred_timer() {
        let mut harness = test_support::harness(
            toast()
                .open_on_attach(true)
                .duration(Some(Duration::from_secs(4))),
        );
        harness.render();
        harness.advance_time(Duration::ZERO);
        harness.edit_root_widget(|widget| assert!(Toast::is_open(&widget)));
    }

    #[test]
    fn disabled_toast_does_not_open() {
        let mut harness = test_support::harness(toast().disabled(true));

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.edit_root_widget(|widget| {
            assert!(!Toast::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_none());
        });
    }

    #[test]
    fn disabling_an_open_toast_closes_it() {
        let mut harness = test_support::harness(toast());

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.edit_root_widget(|mut widget| Toast::set_disabled(&mut widget, true));
        harness.edit_root_widget(|widget| assert!(!Toast::is_open(&widget)));
    }

    #[test]
    fn outside_and_inside_clicks_do_not_dismiss_toast() {
        let mut harness = test_support::harness(toast());

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.render();
        // Top-left corner is far from the bottom-end panel.
        harness.mouse_move(Point::new(5.0, 5.0));
        harness.mouse_button_press(Some(masonry::core::PointerButton::Primary));
        harness.mouse_button_release(Some(masonry::core::PointerButton::Primary));
        harness.edit_root_widget(|widget| assert!(Toast::is_open(&widget)));

        harness.mouse_move(Point::new(390.0, 290.0));
        harness.mouse_button_press(Some(masonry::core::PointerButton::Primary));
        harness.mouse_button_release(Some(masonry::core::PointerButton::Primary));
        harness.edit_root_widget(|widget| assert!(Toast::is_open(&widget)));
    }

    #[test]
    fn sync_panel_keeps_toast_open_and_replaces_layer() {
        let mut harness = test_support::harness(toast());

        harness.edit_root_widget(|mut widget| Toast::open(&mut widget));
        harness.edit_root_widget(|mut widget| {
            Toast::sync_panel(
                &mut widget,
                test_support::label("Updated body"),
                style(),
                ToastPosition::TopStart,
                Length::px(24.0),
                Some(Length::px(300.0)),
                Some(Length::px(160.0)),
                Some(Duration::from_secs(5)),
            );
        });
        harness.edit_root_widget(|widget| {
            assert!(Toast::is_open(&widget));
            assert_eq!(widget.widget.position, ToastPosition::TopStart);
            assert_eq!(widget.widget.margin, Length::px(24.0));
            assert_eq!(widget.widget.duration, Some(Duration::from_secs(5)));
        });
        harness.render();
    }

    #[test]
    fn layer_is_pointer_transparent_and_wraps_panel() {
        let layer = ToastSurface::new(
            panel(),
            ToastPosition::BottomEnd,
            Length::px(16.0),
            Some(Length::px(360.0)),
        );
        assert!(!layer.accepts_pointer_interaction());
        assert_eq!(layer.accessibility_role(), Role::GenericContainer);
        assert_eq!(layer.children_ids().len(), 1);
    }
}
