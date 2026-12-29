//! Low-level modal dialog widget.
//!
//! [`Dialog`] wraps a content widget and opens a modal panel in an [`Overlay`]
//! subwindow. While open, the subwindow covers the whole window: a dimming
//! scrim painted by [`DialogSurface`] blocks every pointer interaction with
//! the regular widget tree, and the panel content is centered inside the
//! window.
//!
//! Because the dialog is an ancestor of the wrapped content, keyboard events
//! from any focused descendant bubble through it: the first key event after
//! opening moves focus into the panel (the same deferred-focus mechanism as
//! [`Popover`](super::Popover)), and Escape or window focus loss dismisses
//! the dialog. A primary click on the scrim outside the panel also dismisses
//! it, as do programmatic [`Dialog::close`] calls.
//!
//! Note that only keyboard events from widgets inside the wrapped subtree
//! reach the dialog; wrap the content the dialog should modal over.

use std::sync::Arc;
use std::time::Duration;

use super::popover::PopoverSurface;
use super::{
    Overlay, OverlayAlign, OverlayPlacement, OverlaySide, PopoverPanelStyle, ScrollArea,
    overlay::{HIDDEN_OVERLAY_POSITION, SharedOpenState},
};
use masonry::peniko::Color;
use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef, PropertySet,
        RegisterCtx, SubwindowType, TextEvent, TimerKey, Update, UpdateCtx, Widget, WidgetId,
        WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Rect, Size},
    layout::{LenDef, LenReq, Length, SizeDef},
    properties::{Background, BorderColor, BorderWidth, CornerRadius},
};

/// Widget-local key for the deferred open-on-attach timer.
const OPEN_ON_ATTACH_TIMER_KEY: TimerKey = TimerKey::new(0xD1);

/// A modal dialog wrapping a content widget.
///
/// The widget delegates layout, painting and pointer interaction to `content`
/// unchanged; it only owns the open state and the dialog's [`Overlay`]
/// subwindow. The panel content is supplied once as a low-level widget tree
/// and is wrapped in the themed panel surface (background, border, corner
/// radius and padding from `panel_style`).
pub struct Dialog {
    content: WidgetPod<dyn Widget>,
    /// Panel content waiting to be attached, consumed by `build_overlay`.
    pending_panel: Option<Box<NewWidget<dyn Widget>>>,
    panel_style: PopoverPanelStyle,
    scrim_color: Color,
    max_width: Option<Length>,
    max_height: Option<Length>,
    open_state: SharedOpenState,
    open_on_attach: bool,
    disabled: bool,
    overlay_widget_id: Option<WidgetId>,
    pending_panel_focus: Option<WidgetId>,
}

impl Dialog {
    /// Creates a closed dialog wrapping `content`, hosting `panel` with the
    /// given surface style and scrim color.
    pub fn new(
        content: NewWidget<dyn Widget>,
        panel: NewWidget<dyn Widget>,
        panel_style: PopoverPanelStyle,
        scrim_color: Color,
    ) -> Self {
        Self {
            content: content.to_pod(),
            pending_panel: Some(Box::new(panel)),
            panel_style,
            scrim_color,
            max_width: None,
            max_height: None,
            open_state: SharedOpenState::new(),
            open_on_attach: false,
            disabled: false,
            overlay_widget_id: None,
            pending_panel_focus: None,
        }
    }

    /// Sets a callback invoked with the new open state whenever the dialog
    /// opens or closes, including dismissals initiated inside the panel
    /// (Escape, scrim click, panel actions).
    pub fn on_open_change(mut self, on_change: impl Fn(bool) + Send + Sync + 'static) -> Self {
        self.open_state.set_on_change(Arc::new(on_change));
        self
    }

    /// Opens the dialog as soon as the widget is attached and laid out.
    ///
    /// The open is deferred to a zero-delay timer because the subwindow needs
    /// a completed layout pass before it can be positioned.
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

    /// Sets whether the dialog is disabled.
    ///
    /// A disabled dialog never opens: programmatic [`open`](Self::open)
    /// calls and the open-on-attach timer are ignored, and disabling an open
    /// dialog closes it.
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
            this.widget.pending_panel_focus = None;
            Self::close(this);
        }
    }

    /// Sets the maximum outer width of the centered panel.
    ///
    /// `None` leaves the width bounded only by the window.
    pub fn max_width(mut self, max_width: impl Into<Option<Length>>) -> Self {
        self.max_width = max_width.into();
        self
    }

    /// Sets the maximum height of the panel's scrollable content area.
    ///
    /// When the panel content is taller than this, it is wrapped in a
    /// [`ScrollArea`] that scrolls inside the panel. `None` (the default)
    /// leaves the height unbounded. The panel's padding and border are added
    /// on top of this limit.
    pub fn max_height(mut self, max_height: impl Into<Option<Length>>) -> Self {
        self.max_height = max_height.into();
        self
    }

    /// Opens the dialog if it is closed.
    ///
    /// Does nothing while the dialog is disabled or already open.
    pub fn open(this: &mut WidgetMut<'_, Self>) {
        if this.widget.disabled || this.ctx.is_disabled() {
            return;
        }
        if this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some() {
            return;
        }
        if let Some(subwindow_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.reposition_subwindow(subwindow_id, Point::ZERO);
            this.widget.pending_panel_focus = this.widget.overlay_widget_id;
            this.widget.open_state.set(true);
        } else {
            Self::create_overlay(this);
        }
        this.ctx.request_accessibility_update();
    }

    /// Closes the dialog if it is open.
    pub fn close(this: &mut WidgetMut<'_, Self>) {
        this.widget.pending_panel_focus = None;
        this.widget.open_on_attach = false;
        this.widget.open_state.set(false);
        if let Some(subwindow_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx
                .reposition_subwindow(subwindow_id, HIDDEN_OVERLAY_POSITION);
        }
        this.ctx.request_accessibility_update();
    }

    /// Returns whether the dialog panel is currently open.
    pub fn is_open(this: &WidgetMut<'_, Self>) -> bool {
        this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some()
    }

    /// Returns a mutable handle to the wrapped content widget.
    pub fn content_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.content)
    }

    /// Replaces the panel content, surface style, scrim color and width cap,
    /// rebuilding the overlay subwindow when the dialog is open.
    #[doc(hidden)]
    pub fn sync_panel(
        this: &mut WidgetMut<'_, Self>,
        panel: NewWidget<dyn Widget>,
        panel_style: PopoverPanelStyle,
        scrim_color: Color,
        max_width: Option<Length>,
        max_height: Option<Length>,
    ) {
        let was_open = this.widget.open_state.get();
        if let Some(old_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.remove_subwindow(old_id);
        }
        this.widget.pending_panel = Some(Box::new(panel));
        this.widget.panel_style = panel_style;
        this.widget.scrim_color = scrim_color;
        this.widget.max_width = max_width;
        this.widget.max_height = max_height;
        if was_open {
            Self::create_overlay(this);
        }
        this.ctx.request_accessibility_update();
    }

    fn create_overlay(this: &mut WidgetMut<'_, Self>) {
        if let Some(overlay) = Self::build_overlay(this.widget) {
            this.widget.overlay_widget_id = Some(overlay.id());
            this.widget.pending_panel_focus = this.widget.overlay_widget_id;
            this.ctx
                .create_attached_subwindow(SubwindowType::Other, overlay, Point::ZERO);
            this.widget.open_state.set(true);
        }
    }

    fn build_overlay(widget: &mut Dialog) -> Option<NewWidget<Overlay>> {
        let panel = widget.pending_panel.take()?;
        // The panel surface keeps the themed background, border and padding
        // outside the scroll viewport, like the popover panel.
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
        let props = Self::surface_properties(&widget.panel_style);
        let surface = PopoverSurface::new(content)
            .prepare()
            .with_props(props)
            .erased();
        let surface = DialogSurface::new(
            surface,
            widget.scrim_color,
            widget.max_width,
            widget.open_state.clone(),
        )
        .prepare()
        .erased();
        // A bottom/start placement with a zero-size anchor resolves to the
        // subwindow origin, so the full-window surface covers the window.
        Some(
            Overlay::new(surface, Size::ZERO)
                .placement(OverlayPlacement::new(
                    OverlaySide::Bottom,
                    OverlayAlign::Start,
                ))
                .gap(Length::ZERO)
                .role(Role::Dialog)
                .dismiss_on_outside_click(false)
                .dismiss_on_escape(true)
                .focus_on_open(true)
                .persistent_open(widget.open_state.clone())
                .prepare(),
        )
    }

    /// Opens the panel from an [`UpdateCtx`], used by the deferred
    /// open-on-attach timer once the first layout pass has completed.
    fn open_in_update(&mut self, ctx: &mut UpdateCtx<'_>) {
        if self.disabled
            || ctx.is_disabled()
            || (self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some())
        {
            return;
        }
        if let Some(overlay) = Self::build_overlay(self) {
            self.overlay_widget_id = Some(overlay.id());
            self.pending_panel_focus = self.overlay_widget_id;
            ctx.create_attached_subwindow(SubwindowType::Other, overlay, Point::ZERO);
        } else {
            return;
        }
        self.open_state.set(true);
        ctx.request_accessibility_update();
    }

    fn close_in_event(&mut self, ctx: &mut EventCtx<'_>) {
        self.pending_panel_focus = None;
        if !self.open_state.get() {
            return;
        }
        self.open_state.set(false);
        if let Some(subwindow_id) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(subwindow_id, HIDDEN_OVERLAY_POSITION);
        }
        ctx.request_accessibility_update();
    }

    fn surface_properties(style: &PopoverPanelStyle) -> PropertySet {
        PropertySet::new()
            .with(Background::Color(style.background))
            .with(BorderColor::new(style.border_color))
            .with(BorderWidth::all(style.border_width))
            .with(CornerRadius::all(style.corner_radius))
            .with(style.padding)
    }
}

impl Widget for Dialog {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.content);
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        // The panel subwindow cannot be focused when it is created (it is
        // registered only after the current event's rewrite passes), so the
        // first text event after opening moves focus into it. Tab is marked
        // handled so the default focus traversal does not override the move.
        // A dismissal inside the subwindow (scrim click, Escape there) clears
        // the shared open flag without reaching this widget, so drop any
        // pending focus while closed to avoid focusing a hidden overlay.
        if !self.open_state.get() {
            self.pending_panel_focus = None;
        } else if let Some(panel_id) = self.pending_panel_focus.take() {
            ctx.set_focus(panel_id);
            if matches!(
                event,
                TextEvent::Keyboard(key_event)
                    if key_event.state == KeyState::Down
                        && key_event.key == Key::Named(NamedKey::Tab)
            ) {
                ctx.set_handled();
            }
        }
        match event {
            TextEvent::Keyboard(key_event)
                if key_event.state == KeyState::Up
                    && key_event.key == Key::Named(NamedKey::Escape) =>
            {
                self.close_in_event(ctx);
            }
            TextEvent::WindowFocusChange(false) => {
                self.close_in_event(ctx);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded if self.open_on_attach => {
                // The first layout pass must complete before the subwindow can
                // cover the window, so the open is deferred to a zero-delay
                // timer.
                ctx.set_timer(OPEN_ON_ATTACH_TIMER_KEY, Duration::ZERO);
            }
            Update::TimerFired(key) if *key == OPEN_ON_ATTACH_TIMER_KEY && self.open_on_attach => {
                self.open_on_attach = false;
                self.open_in_update(ctx);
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
        node: &mut Node,
    ) {
        node.set_expanded(self.open_state.get());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.content.id()])
    }
}

/// The full-window surface hosted inside a dialog's [`Overlay`] subwindow.
///
/// It fills the window offered by the subwindow, paints the dimming scrim,
/// centers the panel child and dismisses the dialog on a primary click
/// outside the panel rect.
struct DialogSurface {
    panel: WidgetPod<dyn Widget>,
    scrim_color: Color,
    max_width: Option<Length>,
    open_state: SharedOpenState,
    panel_rect: Rect,
}

impl DialogSurface {
    fn new(
        panel: NewWidget<dyn Widget>,
        scrim_color: Color,
        max_width: Option<Length>,
        open_state: SharedOpenState,
    ) -> Self {
        Self {
            panel: panel.to_pod(),
            scrim_color,
            max_width,
            open_state,
            panel_rect: Rect::ZERO,
        }
    }

    fn dismiss(&self, ctx: &mut EventCtx<'_>) {
        self.open_state.set(false);
        if ctx.has_focus_target() {
            ctx.resign_focus();
        }
        if let Some(subwindow_id) = ctx.subwindow_id() {
            ctx.reposition_subwindow(subwindow_id, HIDDEN_OVERLAY_POSITION);
        }
        ctx.request_accessibility_update();
    }
}

impl Widget for DialogSurface {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.panel);
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if !self.open_state.get() {
            return;
        }
        if let PointerEvent::Up(PointerButtonEvent {
            button: None | Some(PointerButton::Primary),
            state,
            ..
        }) = event
        {
            let position = ctx.local_position(state.position);
            if !self.panel_rect.contains(position) {
                self.dismiss(ctx);
            }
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
        // The surface always fills the window offered by the subwindow.
        ctx.context_size().length(axis).unwrap_or(Length::ZERO)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let size_def = match self.max_width {
            Some(max_width) => SizeDef::fit(size).with_width(LenDef::FitContent(Length::px(
                max_width.get().min(size.width),
            ))),
            None => SizeDef::fit(size),
        };
        let panel_size = ctx.compute_size(&mut self.panel, size_def, size.into());
        ctx.run_layout(&mut self.panel, panel_size);
        let origin = Point::new(
            ((size.width - panel_size.width) / 2.0).max(0.0),
            ((size.height - panel_size.height) / 2.0).max(0.0),
        );
        ctx.place_child(&mut self.panel, origin);
        self.panel_rect = Rect::from_origin_size(origin, panel_size);
        ctx.derive_baselines(&self.panel);
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        painter.fill(ctx.border_box(), self.scrim_color).draw();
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
        properties::Padding,
        widgets::{Button, Label},
    };

    const CONTENT_TAG: WidgetTag<Button> = WidgetTag::named("dialog_content");

    fn panel() -> NewWidget<dyn Widget> {
        Label::new("Dialog body").prepare().erased()
    }

    fn content() -> NewWidget<dyn Widget> {
        Button::with_text("Page content")
            .prepare()
            .with_tag(CONTENT_TAG)
            .erased()
    }

    fn style() -> PopoverPanelStyle {
        PopoverPanelStyle {
            background: Color::WHITE,
            title_color: Color::BLACK,
            body_color: Color::BLACK,
            border_color: Color::BLACK,
            border_width: Length::ZERO,
            title_style: crate::style::defaults::TITLE_MEDIUM,
            body_style: crate::style::defaults::BODY_MEDIUM,
            padding: Padding::ZERO,
            corner_radius: Length::ZERO,
            content_gap: Length::ZERO,
        }
    }

    fn dialog() -> Dialog {
        Dialog::new(
            content(),
            panel(),
            style(),
            Color::new([0.0, 0.0, 0.0, 0.5]),
        )
    }

    #[test]
    fn accessibility_exposes_expanded_state() {
        let mut harness = test_support::harness(dialog());
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("dialog should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
        assert_eq!(node.data().is_expanded(), Some(false));

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        harness.redraw();
        assert_eq!(
            harness
                .access_node(harness.root_tag())
                .expect("dialog should have an access node")
                .data()
                .is_expanded(),
            Some(true)
        );
    }

    #[test]
    fn dialog_starts_closed_with_pending_panel() {
        let widget = dialog();
        assert!(!widget.open_state.get());
        assert!(widget.pending_panel.is_some());
        assert!(widget.overlay_widget_id.is_none());
        assert_eq!(widget.children_ids().len(), 1);
    }

    #[test]
    fn open_attaches_overlay_subwindow() {
        let mut harness = test_support::harness(dialog());

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        harness.edit_root_widget(|widget| {
            assert!(Dialog::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_some());
        });
    }

    #[test]
    fn escape_bubbling_from_content_closes_open_dialog() {
        let mut harness = test_support::harness(dialog());

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        // Focus a descendant so the key event bubbles through the Dialog.
        harness.focus_on(CONTENT_TAG);
        harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Escape)));
        harness.edit_root_widget(|widget| {
            assert!(!Dialog::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_some());
        });
    }

    #[test]
    fn close_and_reopen_reuse_parked_subwindow() {
        let mut harness = test_support::harness(dialog());

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        harness.edit_root_widget(|mut widget| Dialog::close(&mut widget));
        harness.edit_root_widget(|widget| assert!(!Dialog::is_open(&widget)));

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        harness.edit_root_widget(|widget| assert!(Dialog::is_open(&widget)));
    }

    #[test]
    fn disabled_dialog_does_not_open() {
        let mut harness = test_support::harness(dialog().disabled(true));

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        harness.edit_root_widget(|widget| assert!(!Dialog::is_open(&widget)));
    }

    #[test]
    fn scrim_click_outside_panel_closes_dialog() {
        let mut harness = test_support::harness(dialog());

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        harness.render();
        // Click near the window corner, far from the centered panel.
        harness.mouse_move(Point::new(5.0, 5.0));
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_button_release(Some(PointerButton::Primary));
        harness.edit_root_widget(|widget| {
            assert!(!Dialog::is_open(&widget));
        });
    }

    #[test]
    fn click_inside_panel_keeps_dialog_open() {
        let mut harness = test_support::harness(dialog());

        harness.edit_root_widget(|mut widget| Dialog::open(&mut widget));
        harness.render();
        // The panel is centered; click the window center.
        harness.mouse_move(Point::new(200.0, 200.0));
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_button_release(Some(PointerButton::Primary));
        harness.edit_root_widget(|widget| {
            assert!(Dialog::is_open(&widget));
        });
    }
}
