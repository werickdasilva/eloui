//! Low-level themed link widget for text navigation.

use masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef,
        QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
        keyboard::{Key, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Rect},
    layout::{LenReq, Length},
    peniko::Color,
    properties::ContentColor,
};

use crate::style::FocusRing;
use crate::widgets::paint_focus_ring;

/// The foreground colors of a [`Link`] in each interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkColors {
    /// Color when the link is idle.
    pub normal: Color,
    /// Color while the pointer hovers over the link.
    pub hovered: Color,
    /// Color while the link is pressed.
    pub active: Color,
    /// Color when the link is disabled.
    pub disabled: Color,
}

impl LinkColors {
    /// Creates a set of link foreground colors.
    pub const fn new(normal: Color, hovered: Color, active: Color, disabled: Color) -> Self {
        Self {
            normal,
            hovered,
            active,
            disabled,
        }
    }
}

/// The action emitted when a [`Link`] is activated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkActivated;

/// A focusable link widget with state colors and an optional hover/focus underline.
///
/// The higher-level `eloui::view::LinkView` creates this widget and supplies its
/// child and [`LinkColors`]. The child can be any widget, from a plain label to
/// a flex row combining an icon and text. The link pushes its current foreground
/// color to the child through the [`ContentColor`] property.
///
/// Activation happens on primary pointer click, `Enter`, or the accessibility
/// `Click` action. Unlike buttons, `Space` does not activate a link, matching
/// the expected behavior of links inside rich content.
pub struct Link {
    child: WidgetPod<dyn Widget>,
    colors: LinkColors,
    underline_width: Length,
    focus_ring: FocusRing,
    disabled: bool,
    accessibility_label: Option<ArcStr>,
}

impl Link {
    /// Creates a link with `child` as its content and the given state colors and
    /// underline width.
    ///
    /// An underline width of [`Length::ZERO`] disables the underline.
    pub fn new(child: NewWidget<dyn Widget>, colors: LinkColors, underline_width: Length) -> Self {
        Self {
            child: child.to_pod(),
            colors,
            underline_width,
            focus_ring: FocusRing::default(),
            disabled: false,
            accessibility_label: None,
        }
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the link is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets an accessible name overriding the name derived from the child.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Returns a mutable reference to the content child.
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    /// Updates the state colors at runtime.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: LinkColors) {
        if this.widget.colors == colors {
            return;
        }
        this.widget.colors = colors;
        Self::sync_child_color(this);
        this.ctx.request_pre_paint();
    }

    /// Updates the underline width at runtime.
    pub fn set_underline_width(this: &mut WidgetMut<'_, Self>, underline_width: Length) {
        if this.widget.underline_width == underline_width {
            return;
        }
        this.widget.underline_width = underline_width;
        this.ctx.request_pre_paint();
    }

    /// Updates the focus ring at runtime.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring == focus_ring {
            return;
        }
        this.widget.focus_ring = focus_ring;
        this.ctx.request_pre_paint();
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        Self::sync_child_color(this);
        this.ctx.request_pre_paint();
        this.ctx.request_cursor_icon_change();
        this.ctx.request_accessibility_update();
    }

    /// Updates the accessible name at runtime.
    pub fn set_accessibility_label(this: &mut WidgetMut<'_, Self>, label: Option<ArcStr>) {
        if this.widget.accessibility_label == label {
            return;
        }
        this.widget.accessibility_label = label;
        this.ctx.request_accessibility_update();
    }

    fn foreground(&self, is_disabled: bool, is_active: bool, is_hovered: bool) -> Color {
        if is_disabled {
            self.colors.disabled
        } else if is_active {
            self.colors.active
        } else if is_hovered {
            self.colors.hovered
        } else {
            self.colors.normal
        }
    }

    fn sync_child_color(this: &mut WidgetMut<'_, Self>) {
        let foreground = this.widget.foreground(
            this.widget.disabled || this.ctx.is_disabled(),
            this.ctx.is_active(),
            this.ctx.is_hovered(),
        );
        this.ctx
            .mutate_child_later(&mut this.widget.child, move |mut child| {
                child.insert_prop(ContentColor::new(foreground));
            });
    }
}

impl Widget for Link {
    type Action = LinkActivated;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if self.disabled || ctx.is_disabled() {
            return;
        }

        match event {
            PointerEvent::Down(..) => {
                ctx.request_focus();
                ctx.capture_pointer();
                ctx.request_pre_paint();
            }
            PointerEvent::Up(PointerButtonEvent { button, .. }) => {
                if *button == Some(masonry::core::PointerButton::Primary)
                    && ctx.is_active()
                    && ctx.is_hovered()
                {
                    ctx.submit_action::<Self::Action>(LinkActivated);
                }
                ctx.request_pre_paint();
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
        if self.disabled || ctx.is_disabled() {
            return;
        }

        if let TextEvent::Keyboard(event) = event
            && event.state.is_up()
            && event.key == Key::Named(NamedKey::Enter)
        {
            ctx.submit_action::<Self::Action>(LinkActivated);
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if self.disabled || ctx.is_disabled() {
            return;
        }
        if event.action == AccessAction::Click {
            ctx.submit_action::<Self::Action>(LinkActivated);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded
            | Update::HoveredChanged(_)
            | Update::ActiveChanged(_)
            | Update::DisabledChanged(_)
            | Update::FocusChanged(_) => {}
            _ => return,
        }
        let foreground = self.foreground(
            self.disabled || ctx.is_disabled(),
            ctx.is_active(),
            ctx.is_hovered(),
        );
        ctx.mutate_child_later(&mut self.child, move |mut child| {
            child.insert_prop(ContentColor::new(foreground));
        });
        ctx.request_pre_paint();
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.child, axis, cross_length)
    }

    fn layout(
        &mut self,
        ctx: &mut LayoutCtx<'_>,
        _props: &PropertiesRef<'_>,
        size: masonry::kurbo::Size,
    ) {
        ctx.run_layout(&mut self.child, size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
        ctx.derive_baselines(&self.child);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let bounds = ctx.border_box();
        let enabled = !(self.disabled || ctx.is_disabled());
        let foreground = self.foreground(!enabled, ctx.is_active(), ctx.is_hovered());
        let width = self.underline_width.get();

        if enabled && width > 0.0 && (ctx.is_hovered() || ctx.is_active() || ctx.is_focus_target())
        {
            let y = (bounds.y1 - width).max(bounds.y0);
            painter
                .fill(Rect::new(bounds.x0, y, bounds.x1, bounds.y1), foreground)
                .draw();
        }

        paint_focus_ring(ctx, painter, bounds, 0.0, &self.focus_ring, enabled);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        if self.disabled || ctx.is_disabled() {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Link
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.disabled || ctx.is_disabled() {
            node.set_disabled();
        } else {
            node.add_action(AccessAction::Click);
        }
        if let Some(label) = &self.accessibility_label {
            node.set_label(label.to_string());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use masonry::core::{
        PointerButton, TextEvent,
        keyboard::{Key, NamedKey},
    };

    fn colors() -> LinkColors {
        LinkColors::new(
            Color::from_rgb8(1, 2, 3),
            Color::from_rgb8(4, 5, 6),
            Color::from_rgb8(7, 8, 9),
            Color::from_rgb8(10, 11, 12),
        )
    }

    fn link(disabled: bool) -> Link {
        Link::new(test_support::label("Read more"), colors(), Length::px(1.0)).disabled(disabled)
    }

    #[test]
    fn foreground_follows_interaction_state() {
        let widget = link(false);
        let c = colors();
        assert_eq!(widget.foreground(false, false, false), c.normal);
        assert_eq!(widget.foreground(false, false, true), c.hovered);
        assert_eq!(widget.foreground(false, true, true), c.active);
        assert_eq!(widget.foreground(true, false, false), c.disabled);
    }

    mod interaction {
        use super::*;

        #[test]
        fn primary_click_emits_link_activated() {
            let mut harness = test_support::harness(link(false));
            let tag = harness.root_tag();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert!(harness.pop_action::<LinkActivated>().is_some());
        }

        #[test]
        fn secondary_click_does_not_activate() {
            let mut harness = test_support::harness(link(false));
            let tag = harness.root_tag();

            harness.mouse_click_on(tag, Some(PointerButton::Secondary));
            assert!(harness.pop_action_erased().is_none());
        }

        #[test]
        fn enter_activates_but_space_does_not() {
            let mut harness = test_support::harness(link(false));
            let tag = harness.root_tag();
            harness.focus_on(tag);

            harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
            assert!(harness.pop_action_erased().is_none());

            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            assert!(harness.pop_action::<LinkActivated>().is_some());
        }

        #[test]
        fn accessibility_label_is_exposed_in_access_tree() {
            let mut harness =
                test_support::harness(link(false).accessibility_label("Read the documentation"));
            harness.redraw();
            let tag = harness.root_tag();

            let node = harness
                .access_node(tag)
                .expect("link should have an access node");
            assert_eq!(node.role(), Role::Link);
            assert_eq!(node.label().as_deref(), Some("Read the documentation"));
        }

        #[test]
        fn disabled_link_is_disabled_and_ignores_activation() {
            let mut harness = test_support::harness(link(true));
            harness.redraw();
            let tag = harness.root_tag();

            let node = harness
                .access_node(tag)
                .expect("link should have an access node");
            assert!(node.is_disabled());

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            harness.focus_on(tag);
            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            assert!(harness.pop_action_erased().is_none());
        }

        #[test]
        fn child_receives_current_foreground_color() {
            let harness = test_support::harness(link(false));
            let children = harness.root_widget().children();
            let child = children
                .first()
                .expect("link should have a child")
                .downcast::<masonry::widgets::Label>()
                .expect("child should be a label");
            assert!(child.contains_prop::<ContentColor>());
            assert_eq!(child.get_prop::<ContentColor>().color, colors().normal);
        }
    }
}
