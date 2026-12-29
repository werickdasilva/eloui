//! Low-level click-triggered popover widget.
//!
//! [`Popover`] wraps an anchor content widget and toggles a floating panel on
//! primary click. The panel is attached as a Masonry subwindow rooted at an
//! [`Overlay`], so it paints and hit-tests above all regular widgets,
//! including later siblings and clipped regions. An open popover dismisses on
//! an outside pointer press, a cancelled pointer gesture, Escape, or window
//! focus loss.

use std::sync::Arc;
use std::time::Duration;

use super::{
    Overlay, OverlayPlacement, ScrollArea,
    overlay::{HIDDEN_OVERLAY_POSITION, SharedAnchorGeometry, SharedOpenState},
};
use crate::style::TextStyle;
use masonry::peniko::Color;
use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ArcStr, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
        PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef,
        PropertySet, RegisterCtx, StyleProperty, SubwindowType, TextEvent, TimerKey, Update,
        UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size},
    layout::{LenDef, LenReq, Length, SizeDef},
    parley::LineHeight,
    properties::{
        Background, BorderColor, BorderWidth, ContentColor, CornerRadius, LineBreaking, Padding,
    },
    widgets::Label,
};

/// Visual style of a popover panel.
#[derive(Clone, Debug, PartialEq)]
pub struct PopoverPanelStyle {
    /// Background color of the panel.
    pub background: Color,
    /// Title text color.
    ///
    /// This overrides the color stored in [`title_style`](Self::title_style).
    pub title_color: Color,
    /// Body text color.
    ///
    /// This overrides the color stored in [`body_style`](Self::body_style).
    pub body_color: Color,
    /// Border color of the panel.
    pub border_color: Color,
    /// Border width of the panel.
    pub border_width: Length,
    /// Title typography. Size, weight, line height and spacing are used; the
    /// color comes from [`title_color`](Self::title_color).
    pub title_style: TextStyle,
    /// Body typography. Size, weight, line height and spacing are used; the
    /// color comes from [`body_color`](Self::body_color).
    pub body_style: TextStyle,
    /// Padding between the panel border and its content.
    pub padding: Padding,
    /// Corner radius of the panel.
    pub corner_radius: Length,
    /// Gap between the title and the body.
    pub content_gap: Length,
}

/// Placement and size constraints applied to the floating panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverOptions {
    /// Placement of the panel relative to the anchor content.
    pub placement: OverlayPlacement,
    /// Gap between the anchor content and the panel.
    pub gap: Length,
    /// Maximum outer width of the panel.
    pub max_overlay_width: Option<Length>,
    /// Maximum height of the panel's scrollable content area.
    pub max_height: Option<Length>,
    /// Whether a pointer press outside the panel dismisses it.
    ///
    /// When `false`, only the anchor toggle, Escape and window focus loss
    /// close the panel, which is useful for panels that require an explicit
    /// confirmation.
    pub close_on_outside_click: bool,
}

/// How a [`Popover`] builds the widget tree hosted by its floating panel.
enum PanelMode {
    /// A data-driven title/body panel built from [`PopoverPanelStyle`].
    Text,
    /// An arbitrary custom widget tree, stored until the panel is first built.
    Custom {
        pending: Option<Box<NewWidget<dyn Widget>>>,
    },
}

/// A widget that toggles a floating panel when its anchor content is clicked.
///
/// The anchor content is measured and laid out as the widget's only normal
/// child. A primary click toggles the panel, which is attached as an
/// [`Overlay`] subwindow. By default the panel is data-driven: a title line
/// (when non-empty), a body label, and the panel background, border, padding
/// and wrapping width. Construct a custom panel with [`Popover::with_panel`].
///
/// The popover sizes itself to its anchor content and starts closed. Once
/// attached, the panel subwindow is retained while closed and parked
/// offscreen, so custom panel widgets preserve their state across close and
/// reopen operations.
///
/// Runtime option setters (`set_text`, `set_panel_style`, `set_placement`,
/// `set_gap`, `set_max_overlay_width` and `set_max_height`) rebuild a
/// data-driven text panel.
/// A custom panel's prepared widget tree is owned by its attached subwindow
/// and cannot be rebuilt without fresh content, so apply option changes to a
/// custom panel by calling [`Popover::set_panel`] with its updated style. The
/// view-level custom panel API handles this automatically.
///
/// While open, pressing outside the panel dismisses it without stealing that
/// press from the widget under the pointer. Presses on the anchor itself are
/// handled by the click toggle, so clicking the anchor again closes the panel.
///
/// Opening moves keyboard focus into the panel: the first text event after
/// opening transfers focus to the overlay subwindow (see
/// [`Overlay::focus_on_open`]), so Escape and Tab work without requiring a
/// click inside the panel first.
pub struct Popover {
    content: WidgetPod<dyn Widget>,
    text: ArcStr,
    title: ArcStr,
    panel_style: PopoverPanelStyle,
    placement: OverlayPlacement,
    gap: Length,
    max_overlay_width: Option<Length>,
    max_height: Option<Length>,
    close_on_outside_click: bool,
    disabled: bool,
    anchor_size: Size,
    pressed_inside: bool,
    panel_mode: PanelMode,
    open_state: SharedOpenState,
    shared_anchor: SharedAnchorGeometry,
    open_on_attach: bool,
    overlay_widget_id: Option<WidgetId>,
    pending_panel_focus: Option<WidgetId>,
}

/// Widget-local key for the deferred open-on-attach timer.
const OPEN_ON_ATTACH_TIMER_KEY: TimerKey = TimerKey::new(0xB0);

impl Popover {
    /// Creates a popover around `content` with body `text` and panel style.
    ///
    /// The panel starts closed and uses [`OverlayPlacement::bottom`] by
    /// default. Use [`Popover::title`], [`Popover::placement`],
    /// [`Popover::gap`] and [`Popover::max_overlay_width`] to configure it.
    pub fn new(
        content: NewWidget<dyn Widget>,
        text: impl Into<ArcStr>,
        panel_style: PopoverPanelStyle,
    ) -> Self {
        Self {
            content: content.to_pod(),
            text: text.into(),
            title: ArcStr::default(),
            panel_style,
            placement: OverlayPlacement::bottom(),
            gap: Length::ZERO,
            max_overlay_width: None,
            max_height: None,
            close_on_outside_click: true,
            disabled: false,
            anchor_size: Size::ZERO,
            pressed_inside: false,
            panel_mode: PanelMode::Text,
            open_state: SharedOpenState::new(),
            shared_anchor: SharedAnchorGeometry::new(Size::ZERO),
            open_on_attach: false,
            overlay_widget_id: None,
            pending_panel_focus: None,
        }
    }

    /// Creates a popover with an arbitrary widget tree as its panel content.
    ///
    /// `panel` is wrapped in a surface carrying `panel_style`'s background,
    /// border, corner radius and padding when the panel is first shown. The
    /// panel tree is built once and retained while closed; use
    /// [`Popover::set_panel`] to replace it at runtime.
    pub fn with_panel(
        content: NewWidget<dyn Widget>,
        panel: NewWidget<dyn Widget>,
        panel_style: PopoverPanelStyle,
    ) -> Self {
        Self {
            content: content.to_pod(),
            text: ArcStr::default(),
            title: ArcStr::default(),
            panel_style,
            placement: OverlayPlacement::bottom(),
            gap: Length::ZERO,
            max_overlay_width: None,
            max_height: None,
            close_on_outside_click: true,
            disabled: false,
            anchor_size: Size::ZERO,
            pressed_inside: false,
            panel_mode: PanelMode::Custom {
                pending: Some(Box::new(panel)),
            },
            open_state: SharedOpenState::new(),
            shared_anchor: SharedAnchorGeometry::new(Size::ZERO),
            open_on_attach: false,
            overlay_widget_id: None,
            pending_panel_focus: None,
        }
    }

    /// Sets an optional panel title. An empty title is not shown.
    ///
    /// Titles apply to the default text panel; custom panel builders can use
    /// their own labels with the resolved theme.
    pub fn title(mut self, title: impl Into<ArcStr>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the placement of the panel relative to the anchor content.
    pub fn placement(mut self, placement: OverlayPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the gap between the anchor content and the panel.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = gap;
        self
    }

    /// Sets the maximum outer width of the panel.
    pub fn max_overlay_width(mut self, max_overlay_width: impl Into<Option<Length>>) -> Self {
        self.max_overlay_width = max_overlay_width.into();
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

    /// Sets whether a pointer press outside the panel dismisses it.
    ///
    /// Defaults to `true`. Pass `false` for panels that require an explicit
    /// dismissal — the anchor toggle, Escape and window focus loss still
    /// close the panel.
    pub fn close_on_outside_click(mut self, close: bool) -> Self {
        self.close_on_outside_click = close;
        self
    }

    /// Sets whether the popover is disabled.
    ///
    /// A disabled popover never opens: anchor clicks, the open-on-attach
    /// timer and programmatic [`open`](Self::open) calls are all ignored.
    /// Disabling an open popover closes its panel. The anchor content keeps
    /// receiving pointer events.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a callback invoked with the new open state whenever the panel
    /// opens or closes.
    ///
    /// The callback runs for every transition, including dismissals initiated
    /// inside the overlay subwindow (outside presses, Escape, window focus
    /// loss) and programmatic [`open`](Self::open)/[`close`](Self::close)
    /// calls. It runs synchronously on the UI thread, so it should be cheap.
    ///
    /// This must be called before the popover is attached; builder methods
    /// always run at construction time.
    pub fn on_open_change(mut self, on_change: impl Fn(bool) + Send + Sync + 'static) -> Self {
        self.open_state.set_on_change(Arc::new(on_change));
        self
    }

    /// Opens the panel automatically once the widget has been attached and
    /// laid out.
    ///
    /// The open is deferred to a zero-delay timer because the anchor's window
    /// position is not valid during the `WidgetAdded` update.
    pub fn open_on_attach(mut self, open: bool) -> Self {
        self.open_on_attach = open;
        self
    }

    /// Opens the popover panel if it is closed.
    ///
    /// Does nothing while the popover is disabled.
    pub fn open(this: &mut WidgetMut<'_, Self>) {
        if this.widget.disabled || this.ctx.is_disabled() {
            return;
        }
        if this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some() {
            return;
        }
        if let Some(subwindow_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            let position = this.ctx.to_window(Point::ZERO);
            this.widget.shared_anchor.set_origin(position);
            this.ctx.reposition_subwindow(subwindow_id, position);
            this.widget.pending_panel_focus = this.widget.overlay_widget_id;
            this.widget.open_state.set(true);
        } else {
            Self::create_overlay(this);
        }
        this.ctx.request_accessibility_update();
    }

    /// Closes the popover panel if it is open.
    pub fn close(this: &mut WidgetMut<'_, Self>) {
        this.widget.pressed_inside = false;
        this.widget.open_on_attach = false;
        this.widget.pending_panel_focus = None;
        this.widget.open_state.set(false);
        if let Some(subwindow_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx
                .reposition_subwindow(subwindow_id, HIDDEN_OVERLAY_POSITION);
        }
        this.ctx.request_accessibility_update();
    }

    #[doc(hidden)]
    pub fn clear_open_on_attach(this: &mut WidgetMut<'_, Self>) {
        this.widget.open_on_attach = false;
    }

    /// Returns whether the popover panel is currently open.
    pub fn is_open(this: &WidgetMut<'_, Self>) -> bool {
        this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some()
    }

    /// Replaces a custom panel's widget tree and surface style.
    ///
    /// Also applies the popover's current placement, gap and maximum width
    /// options. If the popover is open the subwindow is rebuilt in place and
    /// remains open; if it is closed the new panel is stored for the next
    /// open. This switches a text panel to custom panel mode.
    pub fn set_panel(
        this: &mut WidgetMut<'_, Self>,
        panel: NewWidget<dyn Widget>,
        panel_style: PopoverPanelStyle,
    ) {
        let options = PopoverOptions {
            placement: this.widget.placement,
            gap: this.widget.gap,
            max_overlay_width: this.widget.max_overlay_width,
            max_height: this.widget.max_height,
            close_on_outside_click: this.widget.close_on_outside_click,
        };
        Self::sync_custom_panel(this, panel, panel_style, options);
    }

    /// Updates the disabled state at runtime.
    ///
    /// Disabling an open popover closes its panel.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        if disabled {
            this.widget.pressed_inside = false;
            Self::close(this);
        }
    }

    /// Updates the panel body text at runtime.
    pub fn set_text(this: &mut WidgetMut<'_, Self>, text: impl Into<ArcStr>) {
        let text = text.into();
        if this.widget.text == text {
            return;
        }
        this.widget.text = text;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the optional panel title at runtime.
    pub fn set_title(this: &mut WidgetMut<'_, Self>, title: impl Into<ArcStr>) {
        let title = title.into();
        if this.widget.title == title {
            return;
        }
        this.widget.title = title;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the panel style at runtime.
    pub fn set_panel_style(this: &mut WidgetMut<'_, Self>, panel_style: PopoverPanelStyle) {
        if this.widget.panel_style == panel_style {
            return;
        }
        this.widget.panel_style = panel_style;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the panel placement at runtime.
    pub fn set_placement(this: &mut WidgetMut<'_, Self>, placement: OverlayPlacement) {
        if this.widget.placement == placement {
            return;
        }
        this.widget.placement = placement;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the panel gap at runtime.
    pub fn set_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.gap == gap {
            return;
        }
        this.widget.gap = gap;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the maximum outer width of the panel at runtime.
    pub fn set_max_overlay_width(
        this: &mut WidgetMut<'_, Self>,
        max_overlay_width: impl Into<Option<Length>>,
    ) {
        let max_overlay_width = max_overlay_width.into();
        if this.widget.max_overlay_width == max_overlay_width {
            return;
        }
        this.widget.max_overlay_width = max_overlay_width;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the maximum height of the panel's scrollable content area at runtime.
    pub fn set_max_height(this: &mut WidgetMut<'_, Self>, max_height: impl Into<Option<Length>>) {
        let max_height = max_height.into();
        if this.widget.max_height == max_height {
            return;
        }
        this.widget.max_height = max_height;
        Self::refresh_visible_overlay(this);
    }

    /// Replaces the anchor content widget.
    ///
    /// An open panel is closed, since the anchor it was positioned against is
    /// being replaced.
    pub fn set_content(this: &mut WidgetMut<'_, Self>, content: NewWidget<dyn Widget>) {
        Self::close(this);
        this.ctx.remove_child(std::mem::replace(
            &mut this.widget.content,
            content.to_pod(),
        ));
    }

    /// Returns a mutable reference to the anchor content widget.
    pub fn content_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.content)
    }

    /// Synchronizes all popover options in one widget mutation.
    #[doc(hidden)]
    pub fn sync_options(
        this: &mut WidgetMut<'_, Self>,
        text: ArcStr,
        title: ArcStr,
        panel_style: PopoverPanelStyle,
        options: PopoverOptions,
    ) {
        let changed = this.widget.text != text
            || this.widget.title != title
            || this.widget.panel_style != panel_style
            || this.widget.placement != options.placement
            || this.widget.gap != options.gap
            || this.widget.max_overlay_width != options.max_overlay_width
            || this.widget.max_height != options.max_height
            || this.widget.close_on_outside_click != options.close_on_outside_click;
        if !changed {
            return;
        }

        this.widget.text = text;
        this.widget.title = title;
        this.widget.panel_style = panel_style;
        this.widget.placement = options.placement;
        this.widget.gap = options.gap;
        this.widget.max_overlay_width = options.max_overlay_width;
        this.widget.max_height = options.max_height;
        this.widget.close_on_outside_click = options.close_on_outside_click;
        Self::refresh_visible_overlay(this);
    }

    /// Replaces a custom panel and synchronizes its placement options.
    #[doc(hidden)]
    pub fn sync_custom_panel(
        this: &mut WidgetMut<'_, Self>,
        panel: NewWidget<dyn Widget>,
        panel_style: PopoverPanelStyle,
        options: PopoverOptions,
    ) {
        let was_open = this.widget.open_state.get();
        if let Some(old_id) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.remove_subwindow(old_id);
        }
        this.widget.panel_style = panel_style;
        this.widget.placement = options.placement;
        this.widget.gap = options.gap;
        this.widget.max_overlay_width = options.max_overlay_width;
        this.widget.max_height = options.max_height;
        this.widget.close_on_outside_click = options.close_on_outside_click;
        this.widget.panel_mode = PanelMode::Custom {
            pending: Some(Box::new(panel)),
        };
        // The open flag stays untouched: the panel is rebuilt in place and the
        // logical open state never changes, so no change notification fires.
        if was_open {
            Self::attach_overlay(this);
        }
        this.ctx.request_accessibility_update();
    }

    fn create_overlay(this: &mut WidgetMut<'_, Self>) {
        if Self::attach_overlay(this) {
            this.widget.open_state.set(true);
        }
    }

    /// Attaches a fresh overlay subwindow without touching the open flag.
    ///
    /// Returns `false` when the panel mode has no pending content to build.
    fn attach_overlay(this: &mut WidgetMut<'_, Self>) -> bool {
        let position = this.ctx.to_window(Point::ZERO);
        this.widget.shared_anchor.set_origin(position);
        let Some(overlay) = this.widget.build_overlay(position) else {
            return false;
        };
        this.widget.overlay_widget_id = Some(overlay.id());
        this.widget.pending_panel_focus = this.widget.overlay_widget_id;
        this.ctx
            .create_attached_subwindow(SubwindowType::Other, overlay, position);
        true
    }

    fn styled_label(text: &ArcStr, style: &TextStyle, color: Color) -> WidgetPod<Label> {
        let props = PropertySet::new()
            .with(ContentColor::new(color))
            .with(LineBreaking::WordWrap);
        Label::new(text.clone())
            .with_style(StyleProperty::FontSize(style.font_size))
            .with_style(StyleProperty::FontWeight(style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(style.letter_spacing))
            .prepare()
            .with_props(props)
            .to_pod()
    }

    fn surface_properties(style: &PopoverPanelStyle) -> PropertySet {
        PropertySet::new()
            .with(Background::Color(style.background))
            .with(BorderColor::new(style.border_color))
            .with(BorderWidth::all(style.border_width))
            .with(CornerRadius::all(style.corner_radius))
            .with(style.padding)
    }

    fn build_panel(&self) -> NewWidget<PopoverPanel> {
        let style = &self.panel_style;
        let title = (!self.title.is_empty())
            .then(|| Self::styled_label(&self.title, &style.title_style, style.title_color));
        let body = Self::styled_label(&self.text, &style.body_style, style.body_color);
        PopoverPanel::new(title, body, style.content_gap).prepare()
    }

    fn build_overlay(&mut self, anchor_window_origin: Point) -> Option<NewWidget<Overlay>> {
        let content: NewWidget<dyn Widget> = if matches!(&self.panel_mode, PanelMode::Text) {
            self.build_panel().erased()
        } else {
            let PanelMode::Custom { pending } = &mut self.panel_mode else {
                unreachable!()
            };
            pending.take().map(|panel| *panel)?
        };
        // Taller content scrolls inside the panel instead of overflowing the
        // window. The surface below keeps the background, border and padding
        // outside the scroll viewport.
        let content = match self.max_height {
            Some(max_height) => ScrollArea::new(content)
                .constrain_horizontal(true)
                .reserve_scrollbar_gutter(true)
                .max_height(max_height)
                .prepare()
                .erased(),
            None => content,
        };
        let props = Self::surface_properties(&self.panel_style);
        let child = PopoverSurface::new(content)
            .prepare()
            .with_props(props)
            .erased();
        Some(
            Overlay::new(child, self.anchor_size)
                .placement(self.placement)
                .gap(self.gap)
                .max_overlay_width(self.max_overlay_width)
                .anchor_window_origin(anchor_window_origin)
                .shared_anchor(self.shared_anchor.clone())
                .role(Role::Dialog)
                .dismiss_on_outside_click(self.close_on_outside_click)
                .dismiss_on_escape(true)
                .focus_on_open(true)
                .persistent_open(self.open_state.clone())
                .prepare(),
        )
    }

    fn refresh_visible_overlay(this: &mut WidgetMut<'_, Self>) {
        let Some(old_id) = this.ctx.get_attached_subwindow::<Overlay>() else {
            return;
        };
        if matches!(&this.widget.panel_mode, PanelMode::Custom { pending: None }) {
            // A custom panel's widget tree already lives inside the attached
            // subwindow, so it cannot be rebuilt without fresh content. The
            // PopoverView uses `sync_custom_panel` to supply a new tree.
            return;
        }
        let was_open = this.widget.open_state.get();
        // Remove first: `create_attached_subwindow` replaces the attachment, but
        // its internal cleanup also drops the fresh map entry when replacing.
        this.ctx.remove_subwindow(old_id);
        if was_open {
            Self::create_overlay(this);
        }
    }

    fn open_in_event(&mut self, ctx: &mut EventCtx<'_>) {
        if self.disabled || ctx.is_disabled() || self.open_state.get() {
            return;
        }
        let position = ctx.to_window(Point::ZERO);
        self.shared_anchor.set_origin(position);
        if let Some(subwindow_id) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(subwindow_id, position);
            self.pending_panel_focus = self.overlay_widget_id;
        } else {
            let Some(overlay) = self.build_overlay(position) else {
                return;
            };
            let overlay_id = overlay.id();
            ctx.create_attached_subwindow(SubwindowType::Other, overlay, position);
            self.overlay_widget_id = Some(overlay_id);
            self.pending_panel_focus = Some(overlay_id);
        }
        // The panel subwindow is registered only after this event's rewrite
        // passes, so it cannot be focused yet. Focus this widget instead: it
        // is already in the tree, and the first text event flushes
        // `pending_panel_focus` onto the panel (see `on_text_event`).
        ctx.request_focus();
        self.open_state.set(true);
        ctx.request_accessibility_update();
    }

    fn close_in_event(&mut self, ctx: &mut EventCtx<'_>) {
        self.pressed_inside = false;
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

    fn toggle_overlay(&mut self, ctx: &mut EventCtx<'_>) {
        if self.open_state.get() {
            self.close_in_event(ctx);
        } else {
            self.open_in_event(ctx);
        }
    }

    /// Opens the panel from an [`UpdateCtx`], used by the deferred
    /// open-on-attach timer once the anchor's window position is valid.
    fn open_in_update(&mut self, ctx: &mut UpdateCtx<'_>) {
        if self.disabled
            || ctx.is_disabled()
            || (self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some())
        {
            return;
        }
        let position = ctx.to_window(Point::ZERO);
        self.shared_anchor.set_origin(position);
        if let Some(subwindow_id) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(subwindow_id, position);
            self.pending_panel_focus = self.overlay_widget_id;
        } else {
            let Some(overlay) = self.build_overlay(position) else {
                return;
            };
            self.overlay_widget_id = Some(overlay.id());
            self.pending_panel_focus = self.overlay_widget_id;
            ctx.create_attached_subwindow(SubwindowType::Other, overlay, position);
        }
        self.open_state.set(true);
        ctx.request_accessibility_update();
    }
}

/// Surface wrapper that lets arbitrary custom panel content inherit popover styling.
pub(crate) struct PopoverSurface {
    child: WidgetPod<dyn Widget>,
}

impl PopoverSurface {
    pub(crate) fn new(child: NewWidget<dyn Widget>) -> Self {
        Self {
            child: child.to_pod(),
        }
    }
}

impl Widget for PopoverSurface {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let context_size = ctx.context_size();
        match axis {
            Axis::Horizontal => match len_req {
                LenReq::FitContent(available) => {
                    let natural = ctx.compute_length(
                        &mut self.child,
                        LenDef::MaxContent,
                        context_size,
                        axis,
                        cross_length,
                    );
                    if natural.get() <= available.get() {
                        natural
                    } else {
                        ctx.compute_length(
                            &mut self.child,
                            LenDef::FitContent(available),
                            context_size,
                            axis,
                            cross_length,
                        )
                    }
                }
                LenReq::MinContent | LenReq::MaxContent => ctx.compute_length(
                    &mut self.child,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                ),
            },
            Axis::Vertical => ctx.compute_length(
                &mut self.child,
                LenDef::MaxContent,
                context_size,
                axis,
                cross_length,
            ),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.child, child_size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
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
        Role::Group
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
}

/// The floating surface hosted inside a popover's [`Overlay`].
///
/// Unlike a generic flex column, this panel measures to the narrower of its
/// natural text width and the available width (from the overlay's width cap),
/// then wraps the labels inside that width. Background, border, corner radius
/// and padding are supplied as widget properties and painted by Masonry's
/// default pre-paint pass.
struct PopoverPanel {
    title: Option<WidgetPod<Label>>,
    body: WidgetPod<Label>,
    content_gap: Length,
}

impl PopoverPanel {
    fn new(title: Option<WidgetPod<Label>>, body: WidgetPod<Label>, content_gap: Length) -> Self {
        Self {
            title,
            body,
            content_gap,
        }
    }

    fn natural_width(&mut self, ctx: &mut MeasureCtx<'_>, len_req: LenReq) -> Length {
        let auto_length = len_req.into();
        let context_size = ctx.context_size();
        let body_width = ctx.compute_length(
            &mut self.body,
            auto_length,
            context_size,
            Axis::Horizontal,
            None,
        );
        let title_width = self.title.as_mut().map(|title| {
            ctx.compute_length(title, auto_length, context_size, Axis::Horizontal, None)
        });
        match title_width {
            Some(title_width) => Length::px(body_width.get().max(title_width.get())),
            None => body_width,
        }
    }
}

impl Widget for PopoverPanel {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        if let Some(title) = &mut self.title {
            ctx.register_child(title);
        }
        ctx.register_child(&mut self.body);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        match axis {
            Axis::Horizontal => self.natural_width(ctx, len_req),
            Axis::Vertical => {
                let available_width =
                    cross_length.unwrap_or_else(|| self.natural_width(ctx, LenReq::MaxContent));
                let auto_length = len_req.into();
                let context_size = ctx.context_size();
                let body_height = ctx.compute_length(
                    &mut self.body,
                    auto_length,
                    context_size,
                    Axis::Vertical,
                    Some(available_width),
                );
                let title_height = self.title.as_mut().map(|title| {
                    ctx.compute_length(
                        title,
                        auto_length,
                        context_size,
                        Axis::Vertical,
                        Some(available_width),
                    )
                });
                let total_height = body_height.get()
                    + title_height
                        .map(|height| height.get() + self.content_gap.get())
                        .unwrap_or(0.0);
                Length::px(total_height)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let width = Length::px(size.width);
        let context_size = size.into();
        let child_size_def = SizeDef::new(LenDef::Fixed(width), LenDef::MaxContent);
        let mut y = 0.0;

        if let Some(title) = &mut self.title {
            let title_size = ctx.compute_size(title, child_size_def, context_size);
            ctx.run_layout(title, title_size);
            ctx.place_child(title, Point::new(0.0, y));
            y += title_size.height + self.content_gap.get();
        }

        let body_size = ctx.compute_size(&mut self.body, child_size_def, context_size);
        ctx.run_layout(&mut self.body, body_size);
        ctx.place_child(&mut self.body, Point::new(0.0, y));
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        Role::Group
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        match &self.title {
            Some(title) => ChildrenIds::from_slice(&[title.id(), self.body.id()]),
            None => ChildrenIds::from_slice(&[self.body.id()]),
        }
    }
}

impl Widget for Popover {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.content);
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if self.disabled || ctx.is_disabled() {
            self.pressed_inside = false;
            return;
        }
        match event {
            PointerEvent::Down(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                ..
            }) => {
                self.pressed_inside = true;
            }
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                ..
            }) => {
                let activate = self.pressed_inside && ctx.has_hovered();
                self.pressed_inside = false;
                if activate {
                    self.toggle_overlay(ctx);
                }
            }
            PointerEvent::Cancel(..) => {
                self.pressed_inside = false;
            }
            _ => {}
        }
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
        if let Some(panel_id) = self.pending_panel_focus.take() {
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
                // The anchor's window position is not valid during
                // `WidgetAdded`, so the open is deferred to a zero-delay
                // timer that fires after the first layout pass.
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
        self.anchor_size = size;
        self.shared_anchor.set_size(size);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn label(text: &'static str) -> NewWidget<dyn Widget> {
        Label::new(text).prepare().erased()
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

    #[test]
    fn accessibility_exposes_expanded_state() {
        let mut harness = crate::widgets::test_support::harness(Popover::new(
            label("anchor"),
            "panel body",
            style(),
        ));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("popover should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
        assert_eq!(node.data().is_expanded(), Some(false));

        harness.edit_root_widget(|mut widget| Popover::open(&mut widget));
        harness.redraw();
        assert_eq!(
            harness
                .access_node(harness.root_tag())
                .expect("popover should have an access node")
                .data()
                .is_expanded(),
            Some(true)
        );
    }

    #[test]
    fn popover_starts_closed_with_defaults() {
        let popover = Popover::new(label("anchor"), "panel body", style());
        assert_eq!(&*popover.text, "panel body");
        assert!(popover.title.is_empty());
        assert_eq!(popover.placement, OverlayPlacement::bottom());
        assert_eq!(popover.gap, Length::ZERO);
        assert_eq!(popover.max_overlay_width, None);
        assert_eq!(popover.anchor_size, Size::ZERO);
        assert!(!popover.disabled);
        assert!(!popover.pressed_inside);
    }

    #[test]
    fn custom_panel_starts_closed_and_builds_once() {
        let placement = OverlayPlacement::top();
        let mut popover = Popover::with_panel(label("anchor"), label("custom"), style())
            .placement(placement)
            .gap(Length::px(4.0))
            .max_overlay_width(Length::px(240.0))
            .max_height(Length::px(180.0));

        assert!(popover.text.is_empty());
        assert!(popover.title.is_empty());
        assert_eq!(popover.placement, placement);
        assert_eq!(popover.gap, Length::px(4.0));
        assert_eq!(popover.max_overlay_width, Some(Length::px(240.0)));
        assert_eq!(popover.max_height, Some(Length::px(180.0)));
        assert!(!popover.open_state.get());
        assert!(matches!(
            popover.panel_mode,
            PanelMode::Custom { pending: Some(_) }
        ));

        assert!(popover.build_overlay(Point::ZERO).is_some());
        assert!(matches!(
            popover.panel_mode,
            PanelMode::Custom { pending: None }
        ));
    }

    #[test]
    fn popover_builders_update_options() {
        let placement = OverlayPlacement::top().with_offset(masonry::kurbo::Vec2::new(2.0, -3.0));
        let popover = Popover::new(label("anchor"), "panel body", style())
            .title("Details")
            .placement(placement)
            .gap(Length::px(6.0))
            .max_overlay_width(Length::px(260.0))
            .max_height(Length::px(200.0))
            .disabled(true);

        assert_eq!(&*popover.title, "Details");
        assert_eq!(popover.placement, placement);
        assert_eq!(popover.gap, Length::px(6.0));
        assert_eq!(popover.max_overlay_width, Some(Length::px(260.0)));
        assert_eq!(popover.max_height, Some(Length::px(200.0)));
        assert!(popover.disabled);
        assert!(popover.close_on_outside_click);
    }

    #[test]
    fn close_on_outside_click_builder_updates_option() {
        let popover =
            Popover::new(label("anchor"), "panel body", style()).close_on_outside_click(false);

        assert!(!popover.close_on_outside_click);
    }

    mod focus {
        use super::*;
        use crate::widgets::test_support;
        use masonry::core::{PointerButton, TextEvent};

        #[test]
        fn opening_popover_moves_focus_into_the_panel() {
            let popover = Popover::new(label("anchor"), "panel body", style());
            let mut harness = test_support::harness(popover);
            harness.render();

            let tag = harness.root_tag();
            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            harness.render();

            // The panel subwindow is not registered yet during the opening
            // event, so focus lands on the popover itself first.
            let focused_id = harness
                .focused_widget_id()
                .expect("opening the popover should move focus");
            assert!(
                harness
                    .get_widget_with_id(focused_id)
                    .downcast::<Popover>()
                    .is_some()
            );

            // The first text event flushes the pending focus onto the panel.
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Tab)));
            harness.render();

            let focused_id = harness
                .focused_widget_id()
                .expect("focus should move into the panel");
            assert!(
                harness
                    .get_widget_with_id(focused_id)
                    .downcast::<Overlay>()
                    .is_some(),
                "expected the overlay subwindow root to be focused"
            );
        }

        #[test]
        fn escape_dismisses_popover_while_panel_is_focused() {
            let popover = Popover::new(label("anchor"), "panel body", style());
            let mut harness = test_support::harness(popover);
            harness.render();

            let tag = harness.root_tag();
            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            harness.render();

            // First key press moves focus into the panel; Escape then reaches
            // the overlay and dismisses it without any click inside.
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Tab)));
            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Escape)));
            harness.render();

            harness.edit_root_widget(|widget| {
                assert!(!Popover::is_open(&widget));
            });
        }
    }

    mod outside_click {
        use super::*;
        use crate::widgets::test_support;
        use masonry::{core::PointerButton, testing::TestHarness, widgets::Flex};

        /// Wraps the popover in a row with a spacer so it does not fill the
        /// window: as root it would cover the whole canvas and every click
        /// would toggle it instead of counting as an outside click.
        fn harness_with_popover(popover: Popover) -> (TestHarness<Flex>, WidgetId) {
            let popover = popover.prepare();
            let popover_id = popover.id();
            let root = Flex::row().with_fixed(popover.erased()).with_spacer(1.0);
            (test_support::harness(root), popover_id)
        }

        fn click_at(harness: &mut TestHarness<Flex>, point: Point) {
            harness.mouse_move(point);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.render();
        }

        fn click_widget_center(harness: &mut TestHarness<Flex>, id: WidgetId) {
            let widget = harness.get_widget_with_id(id);
            let center = widget.ctx().window_transform() * widget.ctx().border_box().center();
            click_at(harness, center);
        }

        fn is_open(harness: &mut TestHarness<Flex>, id: WidgetId) -> bool {
            harness.edit_widget_with_id(id, |mut widget| {
                Popover::is_open(&widget.downcast::<Popover>())
            })
        }

        #[test]
        fn outside_click_dismisses_popover_by_default() {
            let popover = Popover::new(label("anchor"), "panel body", style());
            let (mut harness, popover_id) = harness_with_popover(popover);
            harness.render();

            click_widget_center(&mut harness, popover_id);
            assert!(is_open(&mut harness, popover_id));

            // A press well outside the anchor and panel should dismiss.
            click_at(&mut harness, Point::new(350.0, 350.0));
            assert!(!is_open(&mut harness, popover_id));
        }

        #[test]
        fn outside_click_keeps_popover_open_when_disabled() {
            let popover =
                Popover::new(label("anchor"), "panel body", style()).close_on_outside_click(false);
            let (mut harness, popover_id) = harness_with_popover(popover);
            harness.render();

            click_widget_center(&mut harness, popover_id);
            assert!(is_open(&mut harness, popover_id));

            click_at(&mut harness, Point::new(350.0, 350.0));
            assert!(is_open(&mut harness, popover_id));
        }
    }
}
