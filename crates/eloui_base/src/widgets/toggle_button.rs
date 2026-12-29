//! Low-level themed toggle button widget.

use masonry::{
    accesskit::{Action as AccessAction, Node, Role, Toggled},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut,
        PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget, WidgetMut,
        WidgetPod,
        keyboard::{Key, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
};

use crate::style::FocusRing;
use crate::widgets::{StatefulButtonColors, paint_focus_ring};

/// The action emitted by [`ToggleButton`] when it is activated.
///
/// The field is the target selected state. Like [`Checkbox`](crate::widgets::Checkbox),
/// this widget does not toggle itself: the parent is expected to update
/// `selected` in response.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct ToggleButtonToggled(pub bool);

/// A button-like toggle with themed state colors, a border and a focus ring.
///
/// Unlike [`Button`](crate::widgets::Button), this widget carries a selected
/// state and exposes it to accessibility services as a toggle button.
pub struct ToggleButton {
    label: WidgetPod<dyn Widget>,
    selected: bool,
    unselected_colors: StatefulButtonColors,
    selected_colors: StatefulButtonColors,
    corner_radius: Length,
    border_width: Length,
    focus_ring: FocusRing,
    disabled: bool,
    accessibility_label: Option<ArcStr>,
}

impl ToggleButton {
    /// Creates a toggle button with a label child.
    pub fn new(
        label: NewWidget<dyn Widget>,
        unselected: StatefulButtonColors,
        selected: StatefulButtonColors,
        corner_radius: Length,
        border_width: Length,
    ) -> Self {
        Self {
            label: label.to_pod(),
            selected: false,
            unselected_colors: unselected,
            selected_colors: selected,
            corner_radius,
            border_width,
            focus_ring: FocusRing::default(),
            disabled: false,
            accessibility_label: None,
        }
    }

    /// Sets the selected state.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the toggle button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets an accessible name overriding the name derived from the label.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    /// Sets the selected state at runtime.
    pub fn set_selected(this: &mut WidgetMut<'_, Self>, selected: bool) {
        if this.widget.selected == selected {
            return;
        }
        this.widget.selected = selected;
        Self::sync_label_color(this);
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    /// Updates the state colors at runtime.
    pub fn set_state_colors(
        this: &mut WidgetMut<'_, Self>,
        unselected: StatefulButtonColors,
        selected: StatefulButtonColors,
    ) {
        if this.widget.unselected_colors == unselected && this.widget.selected_colors == selected {
            return;
        }
        this.widget.unselected_colors = unselected;
        this.widget.selected_colors = selected;
        Self::sync_label_color(this);
        this.ctx.request_pre_paint();
    }

    /// Updates the corner radius at runtime.
    pub fn set_corner_radius(this: &mut WidgetMut<'_, Self>, corner_radius: Length) {
        if this.widget.corner_radius == corner_radius {
            return;
        }
        this.widget.corner_radius = corner_radius;
        this.ctx.request_pre_paint();
    }

    /// Updates the border width at runtime.
    pub fn set_border_width(this: &mut WidgetMut<'_, Self>, border_width: Length) {
        if this.widget.border_width == border_width {
            return;
        }
        this.widget.border_width = border_width;
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
    }

    /// Updates the focus ring style at runtime.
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
        Self::sync_label_color(this);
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

    fn resolved_colors(
        &self,
        is_disabled: bool,
        is_active: bool,
        is_hovered: bool,
    ) -> crate::widgets::ButtonStateColors {
        let palette = if self.selected {
            &self.selected_colors
        } else {
            &self.unselected_colors
        };
        if is_disabled {
            palette.disabled
        } else if is_active {
            palette.active
        } else if is_hovered {
            palette.hovered
        } else {
            palette.normal
        }
    }

    fn sync_label_color(this: &mut WidgetMut<'_, Self>) {
        let colors = this.widget.resolved_colors(
            this.widget.disabled || this.ctx.is_disabled(),
            this.ctx.is_active(),
            this.ctx.is_hovered(),
        );
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut child| {
                child.insert_prop(ContentColor::new(colors.foreground));
            });
    }
}

impl Widget for ToggleButton {
    type Action = ToggleButtonToggled;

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
            PointerEvent::Down(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                ..
            }) => {
                ctx.request_focus();
                ctx.capture_pointer();
                ctx.request_pre_paint();
            }
            PointerEvent::Up(PointerButtonEvent {
                button: Some(PointerButton::Primary),
                ..
            }) if ctx.is_active() && ctx.is_hovered() => {
                ctx.submit_action::<Self::Action>(ToggleButtonToggled(!self.selected));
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
            && (event.key == Key::Named(NamedKey::Enter)
                || matches!(&event.key, Key::Character(c) if c == " "))
        {
            ctx.submit_action::<Self::Action>(ToggleButtonToggled(!self.selected));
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
            ctx.submit_action::<Self::Action>(ToggleButtonToggled(!self.selected));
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
        let colors = self.resolved_colors(ctx.is_disabled(), ctx.is_active(), ctx.is_hovered());
        ctx.mutate_child_later(&mut self.label, move |mut child| {
            child.insert_prop(ContentColor::new(colors.foreground));
        });
        ctx.request_pre_paint();
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.label);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.label, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let context_size = LayoutSize::from(size);
        let label_size = ctx.compute_size(&mut self.label, SizeDef::fit(size), context_size);
        ctx.run_layout(&mut self.label, label_size);
        let origin = Point::new(
            ((size.width - label_size.width) * 0.5).max(0.0),
            ((size.height - label_size.height) * 0.5).max(0.0),
        );
        ctx.place_child(&mut self.label, origin);
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let enabled = !(self.disabled || ctx.is_disabled());
        let colors = self.resolved_colors(!enabled, ctx.is_active(), ctx.is_hovered());
        let shape = ctx
            .border_box()
            .to_rounded_rect(self.corner_radius.get().max(0.0));

        if colors.background.components[3] > 0.0 {
            painter.fill(shape, colors.background).draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0 && colors.border.components[3] > 0.0 {
            painter
                .stroke(shape, &Stroke::new(border_width), colors.border)
                .draw();
        }

        paint_focus_ring(
            ctx,
            painter,
            ctx.border_box(),
            self.corner_radius.get().max(0.0),
            &self.focus_ring,
            enabled,
        );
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
        Role::Button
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
        node.set_toggled(if self.selected {
            Toggled::True
        } else {
            Toggled::False
        });
        if let Some(label) = &self.accessibility_label {
            node.set_label(label.to_string());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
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
    use masonry::accesskit::Toggled;
    use masonry::core::{
        PointerButton, TextEvent,
        keyboard::{Key, NamedKey},
    };

    fn toggle(selected: bool, disabled: bool) -> ToggleButton {
        ToggleButton::new(
            test_support::label("Bold"),
            test_support::stateful_button_colors(),
            test_support::stateful_button_colors(),
            Length::px(6.0),
            Length::px(1.0),
        )
        .selected(selected)
        .disabled(disabled)
    }

    mod interaction {
        use super::*;

        #[test]
        fn primary_click_reports_target_selected_state() {
            let mut harness = test_support::harness(toggle(false, false));
            let tag = harness.root_tag();
            let id = harness.root_id();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert_eq!(
                harness.pop_action::<ToggleButtonToggled>(),
                Some((ToggleButtonToggled(true), id))
            );

            harness.edit_root_widget(|mut widget| ToggleButton::set_selected(&mut widget, true));
            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert_eq!(
                harness.pop_action::<ToggleButtonToggled>(),
                Some((ToggleButtonToggled(false), id))
            );
        }

        #[test]
        fn secondary_click_does_not_toggle() {
            let mut harness = test_support::harness(toggle(false, false));
            harness.mouse_click_on(harness.root_tag(), Some(PointerButton::Secondary));
            assert!(harness.pop_action_erased().is_none());
        }

        #[test]
        fn enter_and_space_toggle() {
            let mut harness = test_support::harness(toggle(false, false));
            harness.focus_on(harness.root_tag());

            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            assert_eq!(
                harness.pop_action::<ToggleButtonToggled>(),
                Some((ToggleButtonToggled(true), harness.root_id()))
            );

            harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
            assert_eq!(
                harness.pop_action::<ToggleButtonToggled>(),
                Some((ToggleButtonToggled(true), harness.root_id()))
            );
        }

        #[test]
        fn accessibility_exposes_toggled_state_and_label() {
            let mut harness =
                test_support::harness(toggle(true, false).accessibility_label("Bold"));
            harness.redraw();
            let node = harness
                .access_node(harness.root_tag())
                .expect("toggle button should have an access node");
            assert_eq!(node.role(), Role::Button);
            assert_eq!(node.label().as_deref(), Some("Bold"));
            assert_eq!(node.toggled(), Some(Toggled::True));
        }

        #[test]
        fn disabled_toggle_button_is_disabled_and_ignores_activation() {
            let mut harness = test_support::harness(toggle(false, true));
            harness.redraw();
            let tag = harness.root_tag();
            let node = harness
                .access_node(tag)
                .expect("toggle button should have an access node");
            assert!(node.is_disabled());

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            harness.focus_on(tag);
            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            assert!(harness.pop_action_erased().is_none());
        }
    }
}
