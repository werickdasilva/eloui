//! Low-level themed tag widget.

use xilem::masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut,
        PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget, WidgetMut,
        WidgetPod,
        keyboard::{Key, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, BezPath, Cap, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
};

use crate::{
    theme::FocusRing,
    widgets::{ButtonStateColors, StatefulButtonColors, paint_focus_ring},
};

/// The action emitted by a [`Tag`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagAction {
    /// The tag body was activated by pointer, keyboard, or accessibility.
    Click,
    /// The trailing close affordance was activated.
    Close,
}

/// A compact interactive tag.
///
/// The higher-level [`TagView`](crate::view::TagView) creates this widget and
/// supplies its label, optional leading icon, state colors and metrics. The
/// widget paints the tag itself and reserves a trailing close zone when it is
/// closable.
pub struct Tag {
    content: WidgetPod<dyn Widget>,
    icon: Option<WidgetPod<dyn Widget>>,
    icon_gap: Length,
    selected: bool,
    colors: StatefulButtonColors,
    selected_colors: StatefulButtonColors,
    corner_radius: Length,
    border_width: Length,
    close_zone: Length,
    focus_ring: FocusRing,
    disabled: bool,
}

impl Tag {
    /// Creates a new tag with the provided content child.
    pub fn new(
        content: NewWidget<dyn Widget>,
        colors: StatefulButtonColors,
        selected_colors: StatefulButtonColors,
    ) -> Self {
        Self {
            content: content.erased().to_pod(),
            icon: None,
            icon_gap: Length::ZERO,
            selected: false,
            colors,
            selected_colors,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            close_zone: Length::ZERO,
            focus_ring: FocusRing::default(),
            disabled: false,
        }
    }

    /// Sets an optional leading icon child shown before the content.
    pub fn icon(mut self, icon: NewWidget<dyn Widget>) -> Self {
        self.icon = Some(icon.to_pod());
        self
    }

    /// Sets the gap between the leading icon and the content.
    pub fn icon_gap(mut self, gap: Length) -> Self {
        self.icon_gap = gap;
        self
    }

    /// Sets whether the tag is selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the corner radius.
    pub fn corner_radius(mut self, corner_radius: Length) -> Self {
        self.corner_radius = corner_radius;
        self
    }

    /// Sets the border width.
    pub fn border_width(mut self, border_width: Length) -> Self {
        self.border_width = border_width;
        self
    }

    /// Sets the width reserved for the trailing close affordance.
    ///
    /// A zero width hides the affordance.
    pub fn close_zone(mut self, close_zone: Length) -> Self {
        self.close_zone = close_zone;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the tag is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Replaces the leading icon child, or adds one when the tag has no icon.
    pub fn set_icon(this: &mut WidgetMut<'_, Self>, icon: NewWidget<dyn Widget>) {
        let icon = icon.to_pod();
        if let Some(old_icon) = this.widget.icon.replace(icon) {
            this.ctx.remove_child(old_icon);
        }
        this.ctx.children_changed();
    }

    /// Removes the leading icon child, if present.
    pub fn remove_icon(this: &mut WidgetMut<'_, Self>) {
        if let Some(icon) = this.widget.icon.take() {
            this.ctx.remove_child(icon);
            this.ctx.children_changed();
        }
    }

    /// Updates the gap between the leading icon and content at runtime.
    pub fn set_icon_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.icon_gap == gap {
            return;
        }
        this.widget.icon_gap = gap;
        this.ctx.request_layout();
    }

    /// Updates the tag colors at runtime.
    pub fn set_colors(
        this: &mut WidgetMut<'_, Self>,
        colors: StatefulButtonColors,
        selected_colors: StatefulButtonColors,
    ) {
        if this.widget.colors == colors && this.widget.selected_colors == selected_colors {
            return;
        }
        this.widget.colors = colors;
        this.widget.selected_colors = selected_colors;
        Self::sync_content_color(this);
        this.ctx.request_pre_paint();
    }

    /// Updates the selected state at runtime.
    pub fn set_selected(this: &mut WidgetMut<'_, Self>, selected: bool) {
        if this.widget.selected == selected {
            return;
        }
        this.widget.selected = selected;
        Self::sync_content_color(this);
        this.ctx.request_pre_paint();
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        Self::sync_content_color(this);
        this.ctx.request_pre_paint();
        this.ctx.request_cursor_icon_change();
        this.ctx.request_accessibility_update();
    }

    /// Updates the layout metrics at runtime.
    pub fn set_metrics(
        this: &mut WidgetMut<'_, Self>,
        corner_radius: Length,
        border_width: Length,
    ) {
        let widget = &mut this.widget;
        if widget.corner_radius == corner_radius && widget.border_width == border_width {
            return;
        }
        widget.corner_radius = corner_radius;
        widget.border_width = border_width;
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
    }

    /// Updates the trailing close zone width at runtime.
    pub fn set_close_zone(this: &mut WidgetMut<'_, Self>, close_zone: Length) {
        if this.widget.close_zone == close_zone {
            return;
        }
        this.widget.close_zone = close_zone;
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

    /// Returns a mutable reference to the content child.
    pub fn content_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.content)
    }

    /// Returns a mutable reference to the leading icon child, if present.
    pub fn icon_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> Option<WidgetMut<'t, dyn Widget>> {
        let icon = this.widget.icon.as_mut()?;
        Some(this.ctx.get_mut(icon))
    }

    fn state_colors(
        &self,
        is_disabled: bool,
        is_active: bool,
        is_hovered: bool,
    ) -> ButtonStateColors {
        let set = if self.selected {
            self.selected_colors
        } else {
            self.colors
        };
        crate::widgets::Button::state_colors(is_disabled, is_active, is_hovered, set)
    }

    fn sync_content_color(this: &mut WidgetMut<'_, Self>) {
        let color = this
            .widget
            .state_colors(
                this.widget.disabled || this.ctx.is_disabled(),
                this.ctx.is_active(),
                this.ctx.is_hovered(),
            )
            .foreground;
        this.ctx
            .mutate_child_later(&mut this.widget.content, move |mut content| {
                content.insert_prop(ContentColor::new(color));
            });
    }
}

impl Widget for Tag {
    type Action = TagAction;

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
                state,
                ..
            }) if ctx.is_active() && ctx.is_hovered() => {
                let x = ctx.local_position(state.position).x;
                let right_edge = ctx.content_box().x1;
                let action =
                    if self.close_zone.get() > 0.0 && x > right_edge - self.close_zone.get() {
                        TagAction::Close
                    } else {
                        TagAction::Click
                    };
                ctx.submit_action::<Self::Action>(action);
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
        if self.disabled || ctx.is_disabled() || !ctx.is_focus_target() {
            return;
        }

        if let TextEvent::Keyboard(key_event) = event
            && key_event.state.is_up()
            && (matches!(&key_event.key, Key::Character(c) if c == " ")
                || key_event.key == Key::Named(NamedKey::Enter))
        {
            ctx.submit_action::<Self::Action>(TagAction::Click);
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
            ctx.submit_action::<Self::Action>(TagAction::Click);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::HoveredChanged(_) | Update::ActiveChanged(_) | Update::DisabledChanged(_) => {
                let color = self
                    .state_colors(
                        self.disabled || ctx.is_disabled(),
                        ctx.is_active(),
                        ctx.is_hovered(),
                    )
                    .foreground;
                ctx.mutate_child_later(&mut self.content, move |mut content| {
                    content.insert_prop(ContentColor::new(color));
                });
                ctx.request_pre_paint();
            }
            Update::FocusChanged(_) => ctx.request_pre_paint(),
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.content);
        if let Some(icon) = &mut self.icon {
            ctx.register_child(icon);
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
        let close_zone = self.close_zone;
        let available = len_req.reduce(close_zone);
        let auto_length = available.into();
        let cross_length = if axis == Axis::Vertical {
            cross_length.map(|length| length.saturating_sub(close_zone))
        } else {
            cross_length
        };
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        let Some(icon) = self.icon.as_mut() else {
            let measured = ctx.compute_length(
                &mut self.content,
                auto_length,
                context_size,
                axis,
                cross_length,
            );
            return if axis == Axis::Horizontal {
                measured.saturating_add(close_zone)
            } else {
                measured
            };
        };

        let measured = match axis {
            Axis::Horizontal => {
                let icon_length = ctx.compute_length(
                    icon,
                    LenReq::MaxContent.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                let gap = self.icon_gap;
                let content_req = available.reduce(icon_length.saturating_add(gap));
                let content_length = ctx.compute_length(
                    &mut self.content,
                    content_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                content_length
                    .saturating_add(icon_length)
                    .saturating_add(gap)
            }
            Axis::Vertical => {
                let content_length = ctx.compute_length(
                    &mut self.content,
                    auto_length,
                    context_size,
                    axis,
                    cross_length,
                );
                let icon_length =
                    ctx.compute_length(icon, auto_length, context_size, axis, cross_length);
                content_length.max(icon_length)
            }
        };

        if axis == Axis::Horizontal {
            measured.saturating_add(close_zone)
        } else {
            measured
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let content_w = (size.width - self.close_zone.get()).max(0.0);
        let inner = Size::new(content_w, size.height);
        let Some(icon) = self.icon.as_mut() else {
            let content_size =
                ctx.compute_size(&mut self.content, SizeDef::fit(inner), inner.into());
            ctx.run_layout(&mut self.content, content_size);

            let x = (content_w - content_size.width) * 0.5;
            let y = (size.height - content_size.height) * 0.5;
            ctx.place_child(&mut self.content, Point::new(x, y));
            ctx.derive_baselines(&self.content);
            return;
        };

        let gap = self.icon_gap.get().max(0.0);
        let icon_size = ctx.compute_size(icon, SizeDef::fit(inner), inner.into());
        let content_space = Size::new((content_w - icon_size.width - gap).max(0.0), size.height);
        let content_size = ctx.compute_size(
            &mut self.content,
            SizeDef::fit(content_space),
            content_space.into(),
        );
        ctx.run_layout(&mut self.content, content_size);
        ctx.run_layout(icon, icon_size);

        let group_width = icon_size.width + gap + content_size.width;
        let start_x = (content_w - group_width) * 0.5;
        let icon_x = start_x;
        let content_x = start_x + icon_size.width + gap;
        let content_y = (size.height - content_size.height) * 0.5;
        let icon_y = (size.height - icon_size.height) * 0.5;
        ctx.place_child(icon, Point::new(icon_x, icon_y));
        ctx.place_child(&mut self.content, Point::new(content_x, content_y));
        ctx.derive_baselines(&self.content);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let border_box = ctx.border_box();
        let radius = self.corner_radius.get();
        let shape = border_box.to_rounded_rect(radius);
        let colors = self.state_colors(
            self.disabled || ctx.is_disabled(),
            ctx.is_active(),
            ctx.is_hovered(),
        );

        if colors.background.components[3] > 0.0 {
            painter.fill(shape, colors.background).draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0
            && colors.border.components[3] > 0.0
            && colors.border != colors.background
        {
            let half = border_width * 0.5;
            let border_rect = border_box
                .inset((-half, -half, -half, -half))
                .to_rounded_rect((radius - half).max(0.0));
            let stroke = Stroke {
                width: border_width,
                ..Default::default()
            };
            painter.stroke(border_rect, &stroke, colors.border).draw();
        }

        let close_zone = self.close_zone.get();
        if close_zone > 0.0 && colors.foreground.components[3] > 0.0 {
            let content_box = ctx.content_box();
            let zone = Rect::new(
                content_box.x1 - close_zone,
                content_box.y0,
                content_box.x1,
                content_box.y1,
            );
            let arm = (close_zone * 0.25).clamp(3.0, 5.0);
            let cx = zone.center().x;
            let cy = zone.center().y;
            let mut path = BezPath::new();
            path.move_to((cx - arm, cy - arm));
            path.line_to((cx + arm, cy + arm));
            path.move_to((cx + arm, cy - arm));
            path.line_to((cx - arm, cy + arm));
            let stroke = Stroke {
                width: 1.5,
                start_cap: Cap::Round,
                end_cap: Cap::Round,
                ..Default::default()
            };
            painter.stroke(path, &stroke, colors.foreground).draw();
        }

        paint_focus_ring(
            ctx,
            painter,
            border_box,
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
    }

    fn children_ids(&self) -> ChildrenIds {
        match &self.icon {
            Some(icon) => ChildrenIds::from_slice(&[self.content.id(), icon.id()]),
            None => ChildrenIds::from_slice(&[self.content.id()]),
        }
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
    use xilem::masonry::widgets::Label;

    fn test_colors() -> StatefulButtonColors {
        let state = ButtonStateColors::new(
            xilem::Color::TRANSPARENT,
            xilem::Color::TRANSPARENT,
            xilem::Color::BLACK,
        );
        StatefulButtonColors::new(state, state, state, state)
    }

    #[test]
    fn defaults_to_no_icon() {
        let tag = Tag::new(
            Label::new("Tag").prepare().erased(),
            test_colors(),
            test_colors(),
        );
        assert!(tag.icon.is_none());
        assert_eq!(tag.icon_gap, Length::ZERO);
    }

    #[test]
    fn builder_options_preserve_icon_configuration() {
        let tag = Tag::new(
            Label::new("Tag").prepare().erased(),
            test_colors(),
            test_colors(),
        )
        .icon(Label::new("Icon").prepare().erased())
        .icon_gap(Length::px(4.0));
        assert!(tag.icon.is_some());
        assert_eq!(tag.icon_gap, Length::px(4.0));
        assert_eq!(tag.children_ids().len(), 2);
    }

    mod interaction {
        use super::*;
        use crate::widgets::test_support;
        use xilem::masonry::{
            core::{
                PointerButton, TextEvent,
                keyboard::{Key, NamedKey},
            },
            kurbo::Point,
        };

        fn tag(disabled: bool, close_zone: Length) -> Tag {
            Tag::new(
                test_support::label("Tag"),
                test_support::stateful_button_colors(),
                test_support::stateful_button_colors(),
            )
            .close_zone(close_zone)
            .disabled(disabled)
        }

        /// A point inside the widget's border box, in window coordinates.
        fn point_in_widget(
            harness: &xilem::masonry::testing::TestHarness<Tag>,
            x_offset: f64,
        ) -> Point {
            let widget = harness.root_widget();
            let rect = widget.ctx().border_box();
            let transform = widget.ctx().window_transform();
            transform * Point::new(x_offset, rect.center().y)
        }

        fn click_at(harness: &mut xilem::masonry::testing::TestHarness<Tag>, pos: Point) {
            harness.mouse_move(pos);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
        }

        #[test]
        fn click_on_body_emits_click_action() {
            let mut harness = test_support::harness(tag(false, Length::ZERO));
            let tag = harness.root_tag();
            let id = harness.root_id();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert_eq!(
                harness.pop_action::<TagAction>(),
                Some((TagAction::Click, id))
            );
        }

        #[test]
        fn click_in_close_zone_emits_close_action() {
            let mut harness = test_support::harness(tag(false, Length::px(24.0)));

            // Click 4px inside the right edge, within the 24px close zone.
            let widget = harness.root_widget();
            let rect = widget.ctx().border_box();
            let transform = widget.ctx().window_transform();
            let pos = transform * Point::new(rect.x1 - 4.0, rect.center().y);
            click_at(&mut harness, pos);

            let (action, _) = harness
                .pop_action::<TagAction>()
                .expect("close-zone click should emit an action");
            assert_eq!(action, TagAction::Close);
        }

        #[test]
        fn space_key_emits_click_on_focused_tag() {
            let mut harness = test_support::harness(tag(false, Length::ZERO));
            let tag = harness.root_tag();
            harness.focus_on(tag);

            harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
            assert_eq!(
                harness.pop_action::<TagAction>().map(|(action, _)| action),
                Some(TagAction::Click)
            );
        }

        #[test]
        fn enter_key_emits_click_on_focused_tag() {
            let mut harness = test_support::harness(tag(false, Length::ZERO));
            let tag = harness.root_tag();
            harness.focus_on(tag);

            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            assert_eq!(
                harness.pop_action::<TagAction>().map(|(action, _)| action),
                Some(TagAction::Click)
            );
        }

        #[test]
        fn disabled_tag_is_disabled_in_access_tree() {
            let mut harness = test_support::harness(tag(true, Length::ZERO));
            harness.redraw();
            let tag = harness.root_tag();

            let node = harness
                .access_node(tag)
                .expect("tag should have an access node");
            assert!(node.is_disabled());
        }

        #[test]
        fn disabled_tag_ignores_pointer_and_keyboard() {
            let mut harness = test_support::harness(tag(true, Length::px(24.0)));
            let tag = harness.root_tag();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert!(harness.pop_action_erased().is_none());

            let pos = point_in_widget(&harness, 0.0);
            click_at(&mut harness, pos);
            assert!(harness.pop_action_erased().is_none());

            harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
            assert!(harness.pop_action_erased().is_none());
        }
    }
}
