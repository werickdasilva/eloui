//! Low-level themed switch widget.

use masonry::{
    accesskit::{Action as AccessAction, Node, Role, Toggled},
    core::{
        AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut,
        PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget, WidgetMut,
        WidgetPod,
        keyboard::{Key, KeyState},
    },
    imaging::Painter,
    kurbo::{Axis, Circle, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::{ContentColor, types::AnimatedF32},
};

use crate::style::FocusRing;
use crate::widgets::{Button, ButtonStateColors, StatefulButtonColors, paint_focus_ring};

/// Duration of the thumb slide animation, in milliseconds.
const THUMB_SLIDE_MILLIS: f32 = 200.0;

/// The action emitted by [`Switch`] when it is activated.
///
/// The field is the target checked state. Like [`Checkbox`](crate::widgets::Checkbox),
/// this widget does not toggle itself: the parent is expected to update
/// `checked` in response.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct SwitchToggled(pub bool);

/// A switch widget with optional label text, themed track colors and a focus
/// ring.
///
/// The widget paints its pill-shaped track and sliding thumb from the checked
/// state and the current interaction state. It keeps a single child for the
/// label.
pub struct Switch {
    label: WidgetPod<dyn Widget>,
    checked: bool,
    /// Thumb position along the track: `0.0` unchecked, `1.0` checked.
    thumb_position: AnimatedF32,
    unchecked_colors: StatefulButtonColors,
    checked_colors: StatefulButtonColors,
    label_color: masonry::peniko::Color,
    label_disabled_color: masonry::peniko::Color,
    track_width: Length,
    track_height: Length,
    thumb_size: Length,
    border_width: Length,
    gap: Length,
    focus_ring: FocusRing,
    disabled: bool,
    has_label: bool,
}

impl Switch {
    /// Creates a switch with a label child.
    ///
    /// `unchecked`/`checked` hold the colors of the track in each interaction
    /// state: `background` is the track fill, `border` the track outline and
    /// `foreground` the thumb color.
    pub fn new(
        label: NewWidget<dyn Widget>,
        unchecked: StatefulButtonColors,
        checked: StatefulButtonColors,
    ) -> Self {
        Self {
            label: label.to_pod(),
            checked: false,
            thumb_position: AnimatedF32::stable(0.0),
            unchecked_colors: unchecked,
            checked_colors: checked,
            label_color: masonry::peniko::Color::BLACK,
            label_disabled_color: masonry::peniko::Color::BLACK,
            track_width: Length::px(52.0),
            track_height: Length::px(32.0),
            thumb_size: Length::px(24.0),
            border_width: Length::px(2.0),
            gap: Length::px(8.0),
            focus_ring: FocusRing::default(),
            disabled: false,
            has_label: true,
        }
    }

    /// Sets the checked state.
    ///
    /// The initial state is applied without animation; later changes through
    /// [`Switch::set_checked`] slide the thumb over 200 milliseconds.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self.thumb_position = AnimatedF32::stable(if checked { 1.0 } else { 0.0 });
        self
    }

    /// Sets the label text colors for the normal and disabled states.
    pub fn label_colors(
        mut self,
        color: masonry::peniko::Color,
        disabled_color: masonry::peniko::Color,
    ) -> Self {
        self.label_color = color;
        self.label_disabled_color = disabled_color;
        self
    }

    /// Sets the track dimensions.
    pub fn track_size(mut self, width: Length, height: Length) -> Self {
        self.track_width = width;
        self.track_height = height;
        self
    }

    /// Sets the diameter of the thumb.
    pub fn thumb_size(mut self, size: Length) -> Self {
        self.thumb_size = size;
        self
    }

    /// Sets the track border width.
    pub fn border_width(mut self, width: Length) -> Self {
        self.border_width = width;
        self
    }

    /// Sets the gap between the track and the label.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = gap;
        self
    }

    /// Sets whether the label contributes to layout and spacing.
    pub fn has_label(mut self, has_label: bool) -> Self {
        self.has_label = has_label;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the switch is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the checked state at runtime, animating the thumb position.
    pub fn set_checked(this: &mut WidgetMut<'_, Self>, checked: bool) {
        if this.widget.checked != checked {
            this.widget.checked = checked;
            this.widget
                .thumb_position
                .move_to(if checked { 1.0 } else { 0.0 }, THUMB_SLIDE_MILLIS);
            this.ctx.request_pre_paint();
            this.ctx.request_anim_frame();
            this.ctx.request_accessibility_update();
        }
    }

    /// Updates the state colors at runtime.
    pub fn set_state_colors(
        this: &mut WidgetMut<'_, Self>,
        unchecked: StatefulButtonColors,
        checked: StatefulButtonColors,
    ) {
        if this.widget.unchecked_colors != unchecked || this.widget.checked_colors != checked {
            this.widget.unchecked_colors = unchecked;
            this.widget.checked_colors = checked;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the label colors at runtime.
    pub fn set_label_colors(
        this: &mut WidgetMut<'_, Self>,
        color: masonry::peniko::Color,
        disabled_color: masonry::peniko::Color,
    ) {
        if this.widget.label_color != color || this.widget.label_disabled_color != disabled_color {
            this.widget.label_color = color;
            this.widget.label_disabled_color = disabled_color;
            Self::sync_label_color_mut(this);
        }
    }

    /// Updates the switch metrics at runtime.
    pub fn set_metrics(
        this: &mut WidgetMut<'_, Self>,
        track_width: Length,
        track_height: Length,
        thumb_size: Length,
        border_width: Length,
        gap: Length,
    ) {
        let widget = &mut this.widget;
        if widget.track_width != track_width
            || widget.track_height != track_height
            || widget.thumb_size != thumb_size
            || widget.border_width != border_width
            || widget.gap != gap
        {
            widget.track_width = track_width;
            widget.track_height = track_height;
            widget.thumb_size = thumb_size;
            widget.border_width = border_width;
            widget.gap = gap;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Updates whether the label contributes to layout.
    pub fn set_has_label(this: &mut WidgetMut<'_, Self>, has_label: bool) {
        if this.widget.has_label != has_label {
            this.widget.has_label = has_label;
            this.ctx.request_layout();
        }
    }

    /// Updates the focus ring at runtime.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring != focus_ring {
            this.widget.focus_ring = focus_ring;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            this.ctx.set_disabled(disabled);
            Self::sync_label_color_mut(this);
            this.ctx.request_pre_paint();
            this.ctx.request_cursor_icon_change();
        }
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    fn track_colors(
        &self,
        is_disabled: bool,
        is_active: bool,
        is_hovered: bool,
    ) -> ButtonStateColors {
        let colors = if self.checked {
            self.checked_colors
        } else {
            self.unchecked_colors
        };
        Button::state_colors(is_disabled, is_active, is_hovered, colors)
    }

    fn label_color(&self, is_disabled: bool) -> masonry::peniko::Color {
        if self.disabled || is_disabled {
            self.label_disabled_color
        } else {
            self.label_color
        }
    }

    fn sync_label_color(&mut self, ctx: &mut UpdateCtx<'_>) {
        let color = self.label_color(ctx.is_disabled());
        ctx.mutate_child_later(&mut self.label, move |mut label| {
            label.insert_prop(ContentColor::new(color));
        });
    }

    fn sync_label_color_mut(this: &mut WidgetMut<'_, Self>) {
        let color = this.widget.label_color(this.ctx.is_disabled());
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                label.insert_prop(ContentColor::new(color));
            });
    }
}

impl Widget for Switch {
    type Action = SwitchToggled;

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
            }
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                ..
            }) if ctx.is_active() && ctx.is_hovered() => {
                ctx.submit_action::<Self::Action>(SwitchToggled(!self.checked));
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
            && event.state == KeyState::Up
            && matches!(&event.key, Key::Character(c) if c == " ")
        {
            ctx.submit_action::<Self::Action>(SwitchToggled(!self.checked));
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
            ctx.submit_action::<Self::Action>(SwitchToggled(!self.checked));
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                self.sync_label_color(ctx);
            }
            Update::DisabledChanged(_) => {
                self.sync_label_color(ctx);
                ctx.request_pre_paint();
            }
            Update::HoveredChanged(_) | Update::ActiveChanged(_) | Update::FocusChanged(_) => {
                ctx.request_pre_paint();
            }
            _ => {}
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        if self.thumb_position.value() == self.thumb_position.target() {
            return;
        }
        let millis = (interval as f64 * 1e-6) as f32;
        self.thumb_position.advance(millis);
        ctx.request_pre_paint();
        if self.thumb_position.value() != self.thumb_position.target() {
            ctx.request_anim_frame();
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.label);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        if !self.has_label {
            return match axis {
                Axis::Horizontal => self.track_width,
                Axis::Vertical => self.track_height,
            };
        }

        let track_and_gap = self.track_width.saturating_add(self.gap);
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);

        match axis {
            Axis::Horizontal => {
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| length.saturating_sub(track_and_gap)),
                );
                label_len.saturating_add(track_and_gap)
            }
            Axis::Vertical => {
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                self.track_height.max(label_len)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let track_width = self.track_width.get();
        let track_and_gap = track_width + self.gap.get();
        let label_width = if self.has_label {
            (size.width - track_and_gap).max(0.0)
        } else {
            0.0
        };
        let label_height = size.height;
        let label_space = Size::new(label_width, label_height);
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        ctx.run_layout(&mut self.label, label_size);

        let label_y = ((label_height - label_size.height) * 0.5).max(0.0);
        ctx.place_child(&mut self.label, Point::new(track_and_gap, label_y));
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let content = ctx.content_box();
        let track_width = self.track_width.get();
        let track_height = self.track_height.get();
        let track_rect = Rect::new(
            content.x0,
            content.y0 + (content.height() - track_height) * 0.5,
            content.x0 + track_width,
            content.y0 + (content.height() + track_height) * 0.5,
        );
        let radius = track_height * 0.5;
        let shape = track_rect.to_rounded_rect(radius);
        let colors = self.track_colors(
            self.disabled || ctx.is_disabled(),
            ctx.is_active(),
            ctx.is_hovered(),
        );

        if colors.background.components[3] > 0.0 {
            painter.fill(shape, colors.background).draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0 && colors.border.components[3] > 0.0 {
            // `Rect::inset` expands on positive values, so negate to shrink.
            let inset = border_width * 0.5;
            let border_rect = track_rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((radius - inset).max(0.0));
            painter
                .stroke(border_shape, &Stroke::new(border_width), colors.border)
                .draw();
        }

        if colors.foreground.components[3] > 0.0 {
            let thumb_size = self.thumb_size.get();
            let thumb_inset = (track_height - thumb_size) * 0.5;
            let travel = track_width - thumb_size - 2.0 * thumb_inset;
            let thumb_x = track_rect.x0 + thumb_inset + self.thumb_position.value() as f64 * travel;
            let thumb_y = track_rect.y0 + thumb_inset;
            let thumb = Circle::new(
                Point::new(thumb_x + thumb_size * 0.5, thumb_y + thumb_size * 0.5),
                thumb_size * 0.5,
            );
            painter.fill(thumb, colors.foreground).draw();
        }

        paint_focus_ring(
            ctx,
            painter,
            track_rect,
            radius,
            &self.focus_ring,
            !(self.disabled || ctx.is_disabled()),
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
        Role::Switch
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.disabled {
            node.set_disabled();
        } else {
            node.add_action(AccessAction::Click);
        }
        node.set_toggled(if self.checked {
            Toggled::True
        } else {
            Toggled::False
        });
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
    use masonry::core::{PointerButton, TextEvent, keyboard::Key};

    fn switch(disabled: bool) -> Switch {
        Switch::new(
            test_support::label("Label"),
            test_support::stateful_button_colors(),
            test_support::stateful_button_colors(),
        )
        .disabled(disabled)
    }

    #[test]
    fn click_toggles_switch() {
        let mut harness = test_support::harness(switch(false));
        let tag = harness.root_tag();
        let id = harness.root_id();

        harness.mouse_click_on(tag, Some(PointerButton::Primary));
        assert_eq!(
            harness.pop_action::<SwitchToggled>(),
            Some((SwitchToggled(true), id))
        );

        harness.edit_root_widget(|mut widget| Switch::set_checked(&mut widget, true));
        harness.mouse_click_on(tag, Some(PointerButton::Primary));
        assert_eq!(
            harness.pop_action::<SwitchToggled>(),
            Some((SwitchToggled(false), id))
        );
    }

    #[test]
    fn space_key_toggles_focused_switch() {
        let mut harness = test_support::harness(switch(false));
        let tag = harness.root_tag();
        harness.focus_on(tag);

        harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
        assert_eq!(
            harness
                .pop_action::<SwitchToggled>()
                .map(|(action, _)| action),
            Some(SwitchToggled(true))
        );
    }

    #[test]
    fn toggled_state_is_exposed_in_access_tree() {
        let mut harness = test_support::harness(switch(false));

        harness.edit_root_widget(|mut widget| Switch::set_checked(&mut widget, true));
        harness.redraw();
        let tag = harness.root_tag();
        let node = harness
            .access_node(tag)
            .expect("switch should have an access node");
        assert_eq!(node.toggled(), Some(Toggled::True));

        harness.edit_root_widget(|mut widget| Switch::set_checked(&mut widget, false));
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("switch should have an access node");
        assert_eq!(node.toggled(), Some(Toggled::False));
    }

    #[test]
    fn disabled_switch_ignores_pointer_and_keyboard() {
        let mut harness = test_support::harness(switch(true));
        let tag = harness.root_tag();

        harness.mouse_click_on(tag, Some(PointerButton::Primary));
        assert!(harness.pop_action_erased().is_none());

        harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
        assert!(harness.pop_action_erased().is_none());
    }

    #[test]
    fn set_checked_animates_thumb_position() {
        let mut harness = test_support::harness(switch(false));

        harness.edit_root_widget(|mut widget| Switch::set_checked(&mut widget, true));
        harness.edit_root_widget(|widget| {
            assert_eq!(widget.widget.thumb_position.target(), 1.0);
            assert_eq!(widget.widget.thumb_position.value(), 0.0);
        });

        harness.advance_time(std::time::Duration::from_millis(100));
        harness.edit_root_widget(|widget| {
            let position = widget.widget.thumb_position.value();
            assert!(position > 0.0 && position < 1.0, "position: {position}");
        });

        harness.advance_time(std::time::Duration::from_millis(200));
        harness.edit_root_widget(|widget| {
            assert_eq!(widget.widget.thumb_position.value(), 1.0);
        });
    }

    #[test]
    fn initial_checked_state_is_not_animated() {
        let mut harness = test_support::harness(switch(false).checked(true));
        harness.edit_root_widget(|widget| {
            assert_eq!(widget.widget.thumb_position.value(), 1.0);
            assert_eq!(widget.widget.thumb_position.target(), 1.0);
        });
    }
}
