//! Low-level hover tooltip widget.
//!
//! [`Tooltip`] hosts an anchor content widget and, after a configurable hover
//! delay, attaches a floating bubble as a Masonry subwindow. Subwindows are
//! composited as overlay layers after the regular widget tree, so the bubble
//! appears above all normal widgets, including later siblings and clipped
//! regions.

use std::time::Duration;

use super::{Overlay, OverlayPlacement, overlay::SharedAnchorGeometry};
use crate::style::TextStyle;
use masonry::peniko::Color;
use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ArcStr, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
        PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, PropertySet, RegisterCtx,
        StyleProperty, SubwindowType, TextEvent, TimerKey, Update, UpdateCtx, Widget, WidgetMut,
        WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size},
    layout::Length,
    parley::LineHeight,
    properties::{
        Background, BorderColor, BorderWidth, ContentColor, CornerRadius, LineBreaking, Padding,
    },
    widgets::Label,
};

/// Default delay before a hovered tooltip appears.
pub const DEFAULT_TOOLTIP_DELAY: Duration = Duration::from_millis(300);

/// Widget-local key for the hover dwell timer.
const TOOLTIP_TIMER_KEY: TimerKey = TimerKey::new(1);

/// Visual style of a tooltip bubble.
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipBubbleStyle {
    /// Background color of the bubble.
    pub background: Color,
    /// Text color of the tooltip label.
    ///
    /// This overrides the color stored in [`label_style`](Self::label_style).
    pub foreground: Color,
    /// Border color of the bubble.
    pub border_color: Color,
    /// Border width of the bubble.
    pub border_width: Length,
    /// Label typography. Size, weight, line height and spacing are used; the
    /// color comes from [`foreground`](Self::foreground).
    pub label_style: TextStyle,
    /// Padding between the bubble border and its text.
    pub padding: Padding,
    /// Corner radius of the bubble.
    pub corner_radius: Length,
}

/// A widget that reveals a floating bubble after the pointer dwells on it.
///
/// The bubble is attached as a subwindow rooted at an [`Overlay`], so it is
/// painted above every regular widget, including later siblings and clipping
/// ancestors. The tooltip sizes itself to its anchor `content` only, starts
/// hidden, and waits `delay` while the pointer remains hovered before showing
/// the bubble. Keyboard focus on the anchor or a descendant shows the bubble
/// through the same delay, and Escape dismisses a visible bubble. The bubble
/// stays hidden after a press until the pointer leaves and re-enters.
///
/// The bubble tracks its anchor through a `SharedAnchorGeometry`: the
/// overlay recomputes window-aware flipping, clamping and anchor exclusion
/// against the anchor's latest geometry, and the subwindow is repositioned
/// when the tooltip is laid out at a new window position.
pub struct Tooltip {
    content: WidgetPod<dyn Widget>,
    text: ArcStr,
    bubble_style: TooltipBubbleStyle,
    delay: Duration,
    placement: OverlayPlacement,
    gap: Length,
    max_overlay_width: Option<Length>,
    disabled: bool,
    anchor_size: Size,
    shared_anchor: SharedAnchorGeometry,
    /// Window position where the bubble subwindow was last placed, used to
    /// detect anchor moves that require a `reposition_subwindow`.
    subwindow_origin: Option<Point>,
    hovered: bool,
    focused: bool,
    dismissed: bool,
}

impl Tooltip {
    /// Creates a tooltip around `content` with bubble `text` and visual style.
    ///
    /// The bubble starts hidden. Use [`Tooltip::placement`], [`Tooltip::gap`],
    /// [`Tooltip::max_overlay_width`] and [`Tooltip::delay`] to configure it.
    pub fn new(
        content: NewWidget<dyn Widget>,
        text: impl Into<ArcStr>,
        bubble_style: TooltipBubbleStyle,
    ) -> Self {
        Self {
            content: content.to_pod(),
            text: text.into(),
            bubble_style,
            delay: DEFAULT_TOOLTIP_DELAY,
            placement: OverlayPlacement::default(),
            gap: Length::ZERO,
            max_overlay_width: None,
            disabled: false,
            anchor_size: Size::ZERO,
            shared_anchor: SharedAnchorGeometry::new(Size::ZERO),
            subwindow_origin: None,
            hovered: false,
            focused: false,
            dismissed: false,
        }
    }

    /// Sets how long the pointer must dwell before the tooltip shows.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Sets the placement of the bubble relative to the anchor content.
    pub fn placement(mut self, placement: OverlayPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Sets the gap between the anchor content and the bubble.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = gap;
        self
    }

    /// Sets the maximum outer width of the bubble.
    pub fn max_overlay_width(mut self, max_overlay_width: impl Into<Option<Length>>) -> Self {
        self.max_overlay_width = max_overlay_width.into();
        self
    }

    /// Sets whether the tooltip is disabled.
    ///
    /// A disabled tooltip never shows: hovering schedules no dwell timer and
    /// a pending or visible bubble is dismissed. The anchor content keeps
    /// receiving pointer events.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Updates the disabled state at runtime.
    ///
    /// Disabling a visible or pending tooltip dismisses it.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        if disabled {
            this.widget.hovered = false;
            this.widget.focused = false;
            this.widget.dismissed = false;
            this.ctx.cancel_timer(TOOLTIP_TIMER_KEY);
            if let Some(id) = this.ctx.get_attached_subwindow::<Overlay>() {
                this.ctx.remove_subwindow(id);
            }
        }
    }

    /// Updates the tooltip text at runtime.
    pub fn set_text(this: &mut WidgetMut<'_, Self>, text: impl Into<ArcStr>) {
        let text = text.into();
        if this.widget.text == text {
            return;
        }
        this.widget.text = text;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the bubble style at runtime.
    pub fn set_bubble_style(this: &mut WidgetMut<'_, Self>, bubble_style: TooltipBubbleStyle) {
        if this.widget.bubble_style == bubble_style {
            return;
        }
        this.widget.bubble_style = bubble_style;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the hover delay at runtime.
    pub fn set_delay(this: &mut WidgetMut<'_, Self>, delay: Duration) {
        this.widget.delay = delay;
    }

    /// Updates the bubble placement at runtime.
    pub fn set_placement(this: &mut WidgetMut<'_, Self>, placement: OverlayPlacement) {
        if this.widget.placement == placement {
            return;
        }
        this.widget.placement = placement;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the bubble gap at runtime.
    pub fn set_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.gap == gap {
            return;
        }
        this.widget.gap = gap;
        Self::refresh_visible_overlay(this);
    }

    /// Updates the maximum outer width of the bubble at runtime.
    pub fn set_max_overlay_width(
        this: &mut WidgetMut<'_, Self>,
        max_overlay_width: Option<Length>,
    ) {
        if this.widget.max_overlay_width == max_overlay_width {
            return;
        }
        this.widget.max_overlay_width = max_overlay_width;
        Self::refresh_visible_overlay(this);
    }

    /// Replaces the anchor content widget.
    pub fn set_content(this: &mut WidgetMut<'_, Self>, content: NewWidget<dyn Widget>) {
        this.ctx.remove_child(std::mem::replace(
            &mut this.widget.content,
            content.to_pod(),
        ));
    }

    /// Returns a mutable reference to the anchor content widget.
    pub fn content_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.content)
    }

    /// Synchronizes all tooltip options in one widget mutation.
    #[doc(hidden)]
    pub fn sync_options(
        this: &mut WidgetMut<'_, Self>,
        text: ArcStr,
        bubble_style: TooltipBubbleStyle,
        placement: OverlayPlacement,
        gap: Length,
        delay: Duration,
        max_overlay_width: Option<Length>,
    ) {
        let changed = this.widget.text != text
            || this.widget.bubble_style != bubble_style
            || this.widget.placement != placement
            || this.widget.gap != gap
            || this.widget.delay != delay
            || this.widget.max_overlay_width != max_overlay_width;
        if !changed {
            return;
        }

        this.widget.text = text;
        this.widget.bubble_style = bubble_style;
        this.widget.placement = placement;
        this.widget.gap = gap;
        this.widget.delay = delay;
        this.widget.max_overlay_width = max_overlay_width;
        Self::refresh_visible_overlay(this);
    }

    fn build_bubble(&self) -> NewWidget<Label> {
        let style = &self.bubble_style;
        let props = PropertySet::new()
            .with(Background::Color(style.background))
            .with(ContentColor::new(style.foreground))
            .with(BorderColor::new(style.border_color))
            .with(BorderWidth::all(style.border_width))
            .with(CornerRadius::all(style.corner_radius))
            .with(style.padding)
            .with(LineBreaking::WordWrap);

        Label::new(self.text.clone())
            .with_style(StyleProperty::FontSize(style.label_style.font_size))
            .with_style(StyleProperty::FontWeight(style.label_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.label_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(
                style.label_style.letter_spacing,
            ))
            .prepare()
            .with_props(props)
    }

    fn build_overlay(&self) -> NewWidget<Overlay> {
        Overlay::new(self.build_bubble().erased(), self.anchor_size)
            .placement(self.placement)
            .gap(self.gap)
            .max_overlay_width(self.max_overlay_width)
            .shared_anchor(self.shared_anchor.clone())
            .role(Role::Tooltip)
            .prepare()
    }

    fn refresh_visible_overlay(this: &mut WidgetMut<'_, Self>) {
        let Some(old_id) = this.ctx.get_attached_subwindow::<Overlay>() else {
            return;
        };
        // Remove first: `create_attached_subwindow` replaces the attachment, but
        // its internal cleanup also drops the fresh map entry when replacing.
        this.ctx.remove_subwindow(old_id);
        let overlay = this.widget.build_overlay();
        let position = this.ctx.to_window(Point::ZERO);
        this.widget.shared_anchor.set_origin(position);
        this.widget.subwindow_origin = Some(position);
        let subwindow_type = SubwindowType::Tooltip(this.widget.text.to_string());
        this.ctx
            .create_attached_subwindow(subwindow_type, overlay, position);
    }

    fn show_in_update(&mut self, ctx: &mut UpdateCtx<'_>) {
        if self.disabled || ctx.is_disabled() {
            return;
        }
        if ctx.get_attached_subwindow::<Overlay>().is_some() {
            return;
        }
        let overlay = self.build_overlay();
        let position = ctx.to_window(Point::ZERO);
        self.shared_anchor.set_origin(position);
        self.subwindow_origin = Some(position);
        let subwindow_type = SubwindowType::Tooltip(self.text.to_string());
        ctx.create_attached_subwindow(subwindow_type, overlay, position);
    }

    fn hide_in_update(&self, ctx: &mut UpdateCtx<'_>) {
        if let Some(id) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.remove_subwindow(id);
        }
    }

    fn hide_in_event(&self, ctx: &mut EventCtx<'_>) {
        if let Some(id) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.remove_subwindow(id);
        }
    }

    fn cancel_hover(&mut self, ctx: &mut EventCtx<'_>) {
        ctx.cancel_timer(TOOLTIP_TIMER_KEY);
        self.hovered = false;
        self.dismissed = false;
        self.hide_in_event(ctx);
    }

    /// Arms the dwell timer or shows the bubble immediately, shared by the
    /// hover and keyboard-focus triggers.
    fn arm_tooltip(&mut self, ctx: &mut UpdateCtx<'_>) {
        if self.disabled
            || ctx.is_disabled()
            || self.dismissed
            || ctx.get_attached_subwindow::<Overlay>().is_some()
        {
            return;
        }
        if self.delay.is_zero() {
            self.show_in_update(ctx);
        } else if !ctx.has_timer(TOOLTIP_TIMER_KEY) {
            ctx.set_timer(TOOLTIP_TIMER_KEY, self.delay);
        }
    }
}

impl Widget for Tooltip {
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
        match event {
            PointerEvent::Down(_) => {
                ctx.cancel_timer(TOOLTIP_TIMER_KEY);
                self.dismissed = true;
                self.hide_in_event(ctx);
            }
            PointerEvent::Leave(_) | PointerEvent::Cancel(_) => {
                self.cancel_hover(ctx);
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
        match event {
            // Escape reaches this widget through ancestor bubbling whenever a
            // descendant anchor holds focus, which is exactly when a
            // focus-triggered bubble can be visible.
            TextEvent::Keyboard(key_event)
                if key_event.state == KeyState::Up
                    && key_event.key == Key::Named(NamedKey::Escape)
                    && ctx.get_attached_subwindow::<Overlay>().is_some() =>
            {
                ctx.cancel_timer(TOOLTIP_TIMER_KEY);
                self.dismissed = true;
                self.hide_in_event(ctx);
                ctx.set_handled();
            }
            TextEvent::WindowFocusChange(false) => {
                ctx.cancel_timer(TOOLTIP_TIMER_KEY);
                self.hide_in_event(ctx);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::ChildHoveredChanged(true) | Update::HoveredChanged(true) => {
                self.hovered = true;
                self.arm_tooltip(ctx);
            }
            Update::ChildHoveredChanged(false) | Update::HoveredChanged(false) => {
                ctx.cancel_timer(TOOLTIP_TIMER_KEY);
                self.hovered = false;
                self.dismissed = false;
                self.hide_in_update(ctx);
            }
            Update::ChildFocusChanged(true) | Update::FocusChanged(true) => {
                self.focused = true;
                self.arm_tooltip(ctx);
            }
            Update::ChildFocusChanged(false) | Update::FocusChanged(false) => {
                ctx.cancel_timer(TOOLTIP_TIMER_KEY);
                self.focused = false;
                self.dismissed = false;
                self.hide_in_update(ctx);
            }
            Update::ChildActiveChanged(true) | Update::ActiveChanged(true) => {
                ctx.cancel_timer(TOOLTIP_TIMER_KEY);
                self.dismissed = true;
                self.hide_in_update(ctx);
            }
            Update::TimerFired(key)
                if *key == TOOLTIP_TIMER_KEY
                    && !self.disabled
                    && !ctx.is_disabled()
                    && (self.hovered || self.focused)
                    && !self.dismissed
                    && ctx.get_attached_subwindow::<Overlay>().is_none() =>
            {
                self.show_in_update(ctx);
            }
            _ => {}
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: masonry::layout::LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.content, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.anchor_size = size;
        self.shared_anchor.set_size(size);
        // LayoutCtx has no `to_window`, so refresh the shared origin and
        // reposition the bubble through a deferred mutation: if the anchor
        // moved while the tooltip is visible, the subwindow follows it.
        if ctx.get_attached_subwindow::<Overlay>().is_some() {
            ctx.mutate_self_later(|mut tooltip| {
                let mut tooltip = tooltip.downcast::<Tooltip>();
                let position = tooltip.ctx.to_window(Point::ZERO);
                tooltip.widget.shared_anchor.set_origin(position);
                if tooltip.widget.subwindow_origin != Some(position)
                    && let Some(id) = tooltip.ctx.get_attached_subwindow::<Overlay>()
                {
                    tooltip.widget.subwindow_origin = Some(position);
                    tooltip.ctx.reposition_subwindow(id, position);
                }
            });
        }
        ctx.run_layout(&mut self.content, size);
        ctx.place_child(&mut self.content, Point::ORIGIN);
        ctx.derive_baselines(&self.content);
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
        // Ancestor moves do not rerun `layout`, but they do damage and
        // repaint this widget. Refresh the shared anchor origin here so the
        // overlay keeps computing flip/clamp and anchor exclusion against
        // the anchor's current window position.
        let position = ctx.to_window(Point::ZERO);
        if self.shared_anchor.get().0 != Some(position) {
            self.shared_anchor.set_origin(position);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
        // The accessibility pass runs whenever the widget's transform
        // changes, so it is the most reliable place to keep the shared
        // anchor origin fresh while an assistive technology is attached.
        let position = ctx.to_window(Point::ZERO);
        if self.shared_anchor.get().0 != Some(position) {
            self.shared_anchor.set_origin(position);
        }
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

    fn style() -> TooltipBubbleStyle {
        TooltipBubbleStyle {
            background: Color::WHITE,
            foreground: Color::BLACK,
            border_color: Color::BLACK,
            border_width: Length::ZERO,
            label_style: crate::style::defaults::LABEL_MEDIUM,
            padding: Padding::ZERO,
            corner_radius: Length::ZERO,
        }
    }

    #[test]
    fn accessibility_exposes_generic_container_role() {
        let mut harness = crate::widgets::test_support::harness(Tooltip::new(
            label("anchor"),
            "tooltip",
            style(),
        ));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("tooltip should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
    }

    #[test]
    fn tooltip_starts_with_delayed_defaults() {
        let tooltip = Tooltip::new(label("anchor"), "tooltip", style());
        assert_eq!(&*tooltip.text, "tooltip");
        assert_eq!(tooltip.delay, DEFAULT_TOOLTIP_DELAY);
        assert_eq!(tooltip.placement, OverlayPlacement::top());
        assert_eq!(tooltip.gap, Length::ZERO);
        assert_eq!(tooltip.max_overlay_width, None);
        assert!(!tooltip.disabled);
        assert_eq!(tooltip.anchor_size, Size::ZERO);
        assert!(!tooltip.hovered);
        assert!(!tooltip.dismissed);
    }

    #[test]
    fn tooltip_builders_update_options() {
        let placement = OverlayPlacement::bottom().with_offset(masonry::kurbo::Vec2::new(2.0, 3.0));
        let tooltip = Tooltip::new(label("anchor"), "tooltip", style())
            .delay(Duration::from_millis(50))
            .placement(placement)
            .gap(Length::px(6.0))
            .max_overlay_width(Length::px(240.0))
            .disabled(true);

        assert_eq!(tooltip.delay, Duration::from_millis(50));
        assert_eq!(tooltip.placement, placement);
        assert_eq!(tooltip.gap, Length::px(6.0));
        assert_eq!(tooltip.max_overlay_width, Some(Length::px(240.0)));
        assert!(tooltip.disabled);
        assert!(!tooltip.focused);
    }

    mod focus {
        use super::*;
        use crate::widgets::test_support;
        use masonry::{testing::TestHarness, widgets::Button};

        fn tooltip_harness() -> TestHarness<Tooltip> {
            let tooltip = Tooltip::new(
                Button::new(label("anchor")).prepare().erased(),
                "tip",
                style(),
            );
            test_support::harness(tooltip)
        }

        fn overlay_attached(harness: &mut TestHarness<Tooltip>) -> bool {
            harness
                .edit_root_widget(|widget| widget.ctx.get_attached_subwindow::<Overlay>().is_some())
        }

        fn tab(harness: &mut TestHarness<Tooltip>) {
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Tab)));
            harness.render();
        }

        #[test]
        fn keyboard_focus_shows_tooltip_after_delay() {
            let mut harness = tooltip_harness();
            harness.render();
            assert!(!overlay_attached(&mut harness));

            // Tab moves focus into the anchor button; the tooltip arms its
            // dwell timer just like a hover would.
            tab(&mut harness);
            assert!(!overlay_attached(&mut harness));

            harness.advance_time(DEFAULT_TOOLTIP_DELAY);
            harness.render();
            assert!(overlay_attached(&mut harness));
        }

        #[test]
        fn escape_dismisses_focus_shown_tooltip() {
            let mut harness = tooltip_harness();
            harness.render();

            tab(&mut harness);
            harness.advance_time(DEFAULT_TOOLTIP_DELAY);
            harness.render();
            assert!(overlay_attached(&mut harness));

            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Escape)));
            harness.render();
            assert!(!overlay_attached(&mut harness));
        }

        #[test]
        fn focus_loss_hides_tooltip() {
            let mut harness = tooltip_harness();
            harness.render();

            tab(&mut harness);
            harness.advance_time(DEFAULT_TOOLTIP_DELAY);
            harness.render();
            assert!(overlay_attached(&mut harness));

            harness.clear_focus();
            harness.render();
            assert!(!overlay_attached(&mut harness));
        }
    }

    mod anchor_tracking {
        use super::*;
        use crate::widgets::test_support;
        use masonry::{
            core::WidgetId,
            testing::TestHarness,
            widgets::{Button, Flex, Label},
        };

        fn shared_anchor(harness: &mut TestHarness<Flex>, id: WidgetId) -> (Option<Point>, Size) {
            harness.edit_widget_with_id(id, |mut widget| {
                widget.downcast::<Tooltip>().widget.shared_anchor.get()
            })
        }

        #[test]
        fn shared_anchor_tracks_origin_and_size_when_shown() {
            let tooltip = Tooltip::new(
                Button::new(label("anchor")).prepare().erased(),
                "tip",
                style(),
            )
            .delay(Duration::ZERO);
            let tooltip = tooltip.prepare();
            let tooltip_id = tooltip.id();
            let root = Flex::row().with_fixed(tooltip.erased());
            let mut harness = test_support::harness(root);
            harness.render();

            let widget = harness.get_widget_with_id(tooltip_id);
            let center = widget.ctx().window_transform() * widget.ctx().border_box().center();
            harness.mouse_move(center);
            harness.render();

            let (origin, size) = shared_anchor(&mut harness, tooltip_id);
            assert!(origin.is_some(), "shared anchor origin should be set");
            assert!(size.width > 0.0 && size.height > 0.0);
        }

        #[test]
        fn shared_anchor_origin_follows_anchor_moves() {
            let sibling = Label::new("x").prepare();
            let sibling_id = sibling.id();
            let (mut harness, tooltip_id) = flex_tooltip_harness(sibling);
            harness.render();
            show_tooltip(&mut harness, tooltip_id);

            let (origin_before, _) = shared_anchor(&mut harness, tooltip_id);

            // Nudge the sibling so the tooltip shifts right but stays under
            // the pointer, then force a repaint: `paint` refreshes the shared
            // anchor origin even though ancestor moves skip `layout`.
            nudge_sibling(&mut harness, sibling_id);
            harness.edit_widget_with_id(tooltip_id, |mut widget| {
                widget.ctx.request_paint_only();
            });
            harness.render();

            let (origin_after, _) = shared_anchor(&mut harness, tooltip_id);
            assert!(
                origin_after.unwrap().x > origin_before.unwrap().x,
                "shared anchor origin should follow the moved tooltip"
            );
        }

        #[test]
        fn visible_tooltip_repositions_when_anchor_moves() {
            let sibling = Label::new("x").prepare();
            let sibling_id = sibling.id();
            let (mut harness, tooltip_id) = flex_tooltip_harness(sibling);
            harness.render();
            show_tooltip(&mut harness, tooltip_id);

            let subwindow_before = harness
                .render_root()
                .get_subwindow_root(1)
                .ctx()
                .window_transform()
                * Point::ZERO;

            // Move the anchor a small amount (keeping the tooltip hovered),
            // then force its own layout pass: the deferred mutation it queues
            // repositions the bubble subwindow.
            nudge_sibling(&mut harness, sibling_id);
            harness.render();
            harness.edit_widget_with_id(tooltip_id, |mut widget| {
                widget.ctx.request_layout();
            });
            harness.render();

            let subwindow_after = harness
                .render_root()
                .get_subwindow_root(1)
                .ctx()
                .window_transform()
                * Point::ZERO;
            assert!(
                subwindow_after.x > subwindow_before.x,
                "the bubble subwindow should be repositioned with the anchor"
            );
        }

        fn flex_tooltip_harness(
            sibling: masonry::core::NewWidget<Label>,
        ) -> (TestHarness<Flex>, WidgetId) {
            let tooltip = Tooltip::new(
                Button::new(label("anchor")).prepare().erased(),
                "tip",
                style(),
            )
            .delay(Duration::ZERO);
            let tooltip = tooltip.prepare();
            let tooltip_id = tooltip.id();
            let root = Flex::row()
                .with_fixed(sibling.erased())
                .with_fixed(tooltip.erased());
            (test_support::harness(root), tooltip_id)
        }

        fn show_tooltip(harness: &mut TestHarness<Flex>, tooltip_id: WidgetId) {
            let widget = harness.get_widget_with_id(tooltip_id);
            let center = widget.ctx().window_transform() * widget.ctx().border_box().center();
            harness.mouse_move(center);
            harness.render();
            assert!(overlay_attached_flex(harness, tooltip_id));
        }

        /// Widens the sibling just enough to shift the tooltip a few pixels,
        /// so the stationary pointer remains over it and the tooltip stays
        /// visible.
        fn nudge_sibling(harness: &mut TestHarness<Flex>, sibling_id: WidgetId) {
            harness.edit_widget_with_id(sibling_id, |mut widget| {
                Label::set_text(&mut widget.downcast::<Label>(), "xxxx");
            });
        }

        fn overlay_attached_flex(harness: &mut TestHarness<Flex>, id: WidgetId) -> bool {
            harness.edit_widget_with_id(id, |mut widget| {
                widget
                    .downcast::<Tooltip>()
                    .ctx
                    .get_attached_subwindow::<Overlay>()
                    .is_some()
            })
        }
    }
}
