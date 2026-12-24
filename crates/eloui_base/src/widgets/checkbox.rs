//! Low-level themed checkbox widget.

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
    kurbo::{Axis, BezPath, Cap, Join, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
};

use crate::style::FocusRing;
use crate::widgets::{Button, ButtonStateColors, StatefulButtonColors, paint_focus_ring};

/// The action emitted by [`Checkbox`] when it is activated.
///
/// The field is the target checked state. Clicking an indeterminate
/// checkbox reports `true`, matching the platform convention of resolving
/// "mixed" to checked. Like Masonry's `Checkbox`, this widget does not
/// toggle itself: the parent is expected to update `checked` in response.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct CheckboxToggled(pub bool);

/// A checkbox widget with optional label text, themed state colors and a
/// focus ring.
///
/// The widget paints its own box and checkmark from the checked state and
/// the current interaction state. It keeps a single child for the label.
///
/// The checked state is tri-state: `Some(true)` draws a check, `Some(false)`
/// an empty box and `None` a horizontal dash (indeterminate), useful for
/// "select all" style parents.
pub struct Checkbox {
    label: WidgetPod<dyn Widget>,
    checked: Option<bool>,
    unchecked_colors: StatefulButtonColors,
    checked_colors: StatefulButtonColors,
    label_color: masonry::peniko::Color,
    label_disabled_color: masonry::peniko::Color,
    size: Length,
    border_width: Length,
    corner_radius: Length,
    check_width: Length,
    gap: Length,
    focus_ring: FocusRing,
    disabled: bool,
    has_label: bool,
}

impl Checkbox {
    /// Creates a checkbox with a label child.
    ///
    /// `unchecked`/`checked` hold the colors of the box in each interaction
    /// state: `background` is the fill, `border` the outline and `foreground`
    /// the checkmark color when checked.
    pub fn new(
        label: NewWidget<dyn Widget>,
        unchecked: StatefulButtonColors,
        checked: StatefulButtonColors,
    ) -> Self {
        Self {
            label: label.to_pod(),
            checked: Some(false),
            unchecked_colors: unchecked,
            checked_colors: checked,
            label_color: masonry::peniko::Color::BLACK,
            label_disabled_color: masonry::peniko::Color::BLACK,
            size: Length::px(20.0),
            border_width: Length::px(2.0),
            corner_radius: Length::px(4.0),
            check_width: Length::px(2.0),
            gap: Length::px(8.0),
            focus_ring: FocusRing::default(),
            disabled: false,
            has_label: true,
        }
    }

    /// Sets the checked state.
    ///
    /// This clears the indeterminate state: the box becomes checked or
    /// unchecked. Use [`Self::indeterminate`] for the mixed state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Sets whether the checkbox is indeterminate.
    ///
    /// An indeterminate checkbox paints a horizontal dash instead of the
    /// checkmark and reports [`Toggled::Mixed`] to accessibility services.
    /// Passing `false` restores the current checked state, defaulting to
    /// unchecked when none was set.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.checked = if indeterminate {
            None
        } else {
            Some(self.checked.unwrap_or(false))
        };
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

    /// Sets the side length of the box.
    pub fn size(mut self, size: Length) -> Self {
        self.size = size;
        self
    }

    /// Sets the border width of the box.
    pub fn border_width(mut self, width: Length) -> Self {
        self.border_width = width;
        self
    }

    /// Sets the corner radius of the box.
    pub fn corner_radius(mut self, radius: Length) -> Self {
        self.corner_radius = radius;
        self
    }

    /// Sets the stroke width of the checkmark.
    pub fn check_width(mut self, width: Length) -> Self {
        self.check_width = width;
        self
    }

    /// Sets the gap between the box and the label.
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

    /// Sets whether the checkbox is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the checked state at runtime, clearing indeterminate.
    pub fn set_checked(this: &mut WidgetMut<'_, Self>, checked: bool) {
        Self::set_state(this, checked, false);
    }

    /// Sets both the checked and indeterminate states at runtime.
    ///
    /// When `indeterminate` is true the checked value is retained but not
    /// painted; the box shows the dash and reports [`Toggled::Mixed`].
    pub fn set_state(this: &mut WidgetMut<'_, Self>, checked: bool, indeterminate: bool) {
        let state = if indeterminate { None } else { Some(checked) };
        if this.widget.checked != state {
            this.widget.checked = state;
            this.ctx.request_render();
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

    /// Updates the box metrics at runtime.
    pub fn set_metrics(
        this: &mut WidgetMut<'_, Self>,
        size: Length,
        border_width: Length,
        corner_radius: Length,
        check_width: Length,
        gap: Length,
    ) {
        let widget = &mut this.widget;
        if widget.size != size
            || widget.border_width != border_width
            || widget.corner_radius != corner_radius
            || widget.check_width != check_width
            || widget.gap != gap
        {
            widget.size = size;
            widget.border_width = border_width;
            widget.corner_radius = corner_radius;
            widget.check_width = check_width;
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

    fn box_colors(
        &self,
        is_disabled: bool,
        is_active: bool,
        is_hovered: bool,
    ) -> ButtonStateColors {
        let colors = if self.checked.is_some() {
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

impl Widget for Checkbox {
    type Action = CheckboxToggled;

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
                ctx.submit_action::<Self::Action>(CheckboxToggled(self.checked != Some(true)));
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
            ctx.submit_action::<Self::Action>(CheckboxToggled(self.checked != Some(true)));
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
            ctx.submit_action::<Self::Action>(CheckboxToggled(self.checked != Some(true)));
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
            return self.size;
        }

        let box_and_gap = self.size.saturating_add(self.gap);
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);

        match axis {
            Axis::Horizontal => {
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| length.saturating_sub(box_and_gap)),
                );
                label_len.saturating_add(box_and_gap)
            }
            Axis::Vertical => {
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                self.size.max(label_len)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let box_size = self.size.get();
        let box_and_gap = box_size + self.gap.get();
        let label_width = if self.has_label {
            (size.width - box_and_gap).max(0.0)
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
        ctx.place_child(&mut self.label, Point::new(box_and_gap, label_y));
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let content = ctx.content_box();
        let size = self.size.get();
        let box_rect = Rect::new(
            content.x0,
            content.y0 + (content.height() - size) * 0.5,
            content.x0 + size,
            content.y0 + (content.height() + size) * 0.5,
        );
        let corner_radius = self.corner_radius.get().max(0.0);
        let colors = self.box_colors(
            self.disabled || ctx.is_disabled(),
            ctx.is_active(),
            ctx.is_hovered(),
        );

        if colors.background.components[3] > 0.0 {
            painter
                .fill(box_rect.to_rounded_rect(corner_radius), colors.background)
                .draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0 && colors.border.components[3] > 0.0 {
            let inset = border_width * 0.5;
            let border_rect = box_rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((corner_radius - inset).max(0.0));
            painter
                .stroke(border_shape, &Stroke::new(border_width), colors.border)
                .draw();
        }

        if self.checked.is_some() && colors.foreground.components[3] > 0.0 {
            let mut path = BezPath::new();
            path.move_to((box_rect.x0 + 0.22 * size, box_rect.y0 + 0.52 * size));
            path.line_to((box_rect.x0 + 0.44 * size, box_rect.y0 + 0.72 * size));
            path.line_to((box_rect.x0 + 0.78 * size, box_rect.y0 + 0.30 * size));
            let stroke = Stroke {
                width: self.check_width.get(),
                join: Join::Round,
                start_cap: Cap::Round,
                end_cap: Cap::Round,
                ..Default::default()
            };
            painter.stroke(path, &stroke, colors.foreground).draw();
        } else if self.checked.is_none() && colors.foreground.components[3] > 0.0 {
            let mid_y = box_rect.y0 + size * 0.5;
            let mut path = BezPath::new();
            path.move_to((box_rect.x0 + 0.28 * size, mid_y));
            path.line_to((box_rect.x1 - 0.28 * size, mid_y));
            let stroke = Stroke {
                width: self.check_width.get(),
                start_cap: Cap::Round,
                end_cap: Cap::Round,
                ..Default::default()
            };
            painter.stroke(path, &stroke, colors.foreground).draw();
        }

        paint_focus_ring(
            ctx,
            painter,
            box_rect,
            corner_radius,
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
        Role::CheckBox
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
        node.set_toggled(match self.checked {
            Some(true) => Toggled::True,
            Some(false) => Toggled::False,
            None => Toggled::Mixed,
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

    fn checkbox(disabled: bool) -> Checkbox {
        Checkbox::new(
            test_support::label("Label"),
            test_support::stateful_button_colors(),
            test_support::stateful_button_colors(),
        )
        .disabled(disabled)
    }

    #[test]
    fn click_toggles_checkbox() {
        let mut harness = test_support::harness(checkbox(false));
        let tag = harness.root_tag();
        let id = harness.root_id();

        harness.mouse_click_on(tag, Some(PointerButton::Primary));
        assert_eq!(
            harness.pop_action::<CheckboxToggled>(),
            Some((CheckboxToggled(true), id))
        );

        // The widget is controlled: the parent updates `checked`, and the next
        // click reports the inverted state.
        harness.edit_root_widget(|mut widget| Checkbox::set_checked(&mut widget, true));
        harness.mouse_click_on(tag, Some(PointerButton::Primary));
        assert_eq!(
            harness.pop_action::<CheckboxToggled>(),
            Some((CheckboxToggled(false), id))
        );
    }

    #[test]
    fn space_key_toggles_focused_checkbox() {
        let mut harness = test_support::harness(checkbox(false));
        let tag = harness.root_tag();
        harness.focus_on(tag);

        harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
        assert_eq!(
            harness
                .pop_action::<CheckboxToggled>()
                .map(|(action, _)| action),
            Some(CheckboxToggled(true))
        );
    }

    #[test]
    fn disabled_checkbox_ignores_pointer_and_keyboard() {
        let mut harness = test_support::harness(checkbox(true));
        let tag = harness.root_tag();

        harness.mouse_click_on(tag, Some(PointerButton::Primary));
        assert!(harness.pop_action_erased().is_none());

        harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
        assert!(harness.pop_action_erased().is_none());
    }

    #[test]
    fn indeterminate_checkbox_reports_mixed_and_resolves_to_checked() {
        let widget = checkbox(false).indeterminate(true);
        let mut harness = test_support::harness(widget);
        harness.redraw();
        let tag = harness.root_tag();

        let node = harness
            .access_node(tag)
            .expect("checkbox should have an access node");
        assert_eq!(node.toggled(), Some(Toggled::Mixed));

        // Activating a mixed checkbox resolves to checked, like platform
        // "select all" parents.
        harness.mouse_click_on(tag, Some(PointerButton::Primary));
        assert_eq!(
            harness.pop_action::<CheckboxToggled>(),
            Some((CheckboxToggled(true), harness.root_id()))
        );
    }

    #[test]
    fn set_state_updates_indeterminate_at_runtime() {
        let mut harness = test_support::harness(checkbox(false));
        let tag = harness.root_tag();

        harness.edit_root_widget(|mut widget| Checkbox::set_state(&mut widget, true, true));
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("checkbox should have an access node");
        assert_eq!(node.toggled(), Some(Toggled::Mixed));

        harness.edit_root_widget(|mut widget| Checkbox::set_state(&mut widget, false, false));
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("checkbox should have an access node");
        assert_eq!(node.toggled(), Some(Toggled::False));
    }
}
