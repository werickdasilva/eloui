//! Low-level themed text input widget.

use xilem::masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
        PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef,
        QueryCtx, RegisterCtx, Update, UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, BezPath, Cap, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::Padding,
    widgets::TextInput as MasonryTextInput,
};

use crate::theme::FocusRing;
use crate::widgets::paint_focus_ring_when;
use xilem::dpi::PhysicalPosition;

/// The background and border colors of a [`TextInput`] in one state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputColors {
    /// The fill color inside the border.
    pub background: xilem::Color,
    /// The border color.
    pub border: xilem::Color,
}

impl TextInputColors {
    /// Creates background and border colors for one interaction state.
    pub const fn new(background: xilem::Color, border: xilem::Color) -> Self {
        Self { background, border }
    }
}

/// The [`TextInputColors`] for each interaction state.
///
/// The error state takes precedence over focus and hover; disabled takes
/// precedence over everything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputStateColors {
    /// Colors in the default state.
    pub normal: TextInputColors,
    /// Colors while the pointer is over the field.
    pub hovered: TextInputColors,
    /// Colors while the field is focused.
    pub focused: TextInputColors,
    /// Colors while the field is in an error state.
    pub error: TextInputColors,
    /// Colors while the field is disabled.
    pub disabled: TextInputColors,
}

impl TextInputStateColors {
    /// Creates a set of state colors.
    pub const fn new(
        normal: TextInputColors,
        hovered: TextInputColors,
        focused: TextInputColors,
        error: TextInputColors,
        disabled: TextInputColors,
    ) -> Self {
        Self {
            normal,
            hovered,
            focused,
            error,
            disabled,
        }
    }
}

/// An action emitted by a [`TextInput`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputAction {
    /// The trailing clear affordance was activated.
    Clear,
}

/// A transparent wrapper that lets pointer events pass through an icon child.
pub(crate) struct PointerTransparent {
    inner: WidgetPod<dyn Widget>,
}

impl PointerTransparent {
    fn new(inner: NewWidget<dyn Widget>) -> Self {
        Self {
            inner: inner.to_pod(),
        }
    }

    pub(crate) fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.inner)
    }
}

impl Widget for PointerTransparent {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.inner);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.inner, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.inner, size);
        ctx.place_child(&mut self.inner, Point::ORIGIN);
        ctx.derive_baselines(&self.inner);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.inner.id()])
    }

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn accepts_focus(&self) -> bool {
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
}

fn wrap_icon(icon: NewWidget<dyn Widget>) -> WidgetPod<dyn Widget> {
    NewWidget::new(PointerTransparent::new(icon))
        .erased()
        .to_pod()
}

/// A single-line text input widget with themed colors and a focus ring.
///
/// This widget wraps Masonry's
/// [`TextInput`](xilem::masonry::widgets::TextInput): the child handles text
/// editing, caret movement, selection and accessibility, while this widget
/// paints the themed background, border, optional prefix/suffix icons,
/// optional clear affordance and focus ring.
///
/// The higher-level [`TextInputView`](crate::view::TextInputView) creates this
/// widget and supplies its initial text, typography and callbacks.
pub struct TextInput {
    input: WidgetPod<MasonryTextInput>,
    prefix_icon: Option<WidgetPod<dyn Widget>>,
    suffix_icon: Option<WidgetPod<dyn Widget>>,
    text_area_id: WidgetId,
    icon_gap: Length,
    clear_zone: Length,
    clear_color: xilem::Color,
    colors: TextInputStateColors,
    error: bool,
    disabled: bool,
    focused: bool,
    corner_radius: Length,
    border_width: Length,
    min_height: Length,
    focus_ring: FocusRing,
}

impl TextInput {
    /// Creates a text input wrapping a Masonry [`TextInput`].
    pub fn new(input: NewWidget<MasonryTextInput>, colors: TextInputStateColors) -> Self {
        let text_area_id = input.widget.area_pod().id();
        let clear_color = colors.normal.border;
        Self {
            input: input.to_pod(),
            prefix_icon: None,
            suffix_icon: None,
            text_area_id,
            icon_gap: Length::ZERO,
            clear_zone: Length::ZERO,
            clear_color,
            colors,
            error: false,
            disabled: false,
            focused: false,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            min_height: Length::px(40.0),
            focus_ring: FocusRing::default(),
        }
    }

    /// Sets an optional prefix icon child shown before the text.
    pub fn prefix_icon(mut self, icon: NewWidget<dyn Widget>) -> Self {
        self.prefix_icon = Some(wrap_icon(icon));
        self
    }

    /// Sets an optional suffix icon child shown after the text.
    pub fn suffix_icon(mut self, icon: NewWidget<dyn Widget>) -> Self {
        self.suffix_icon = Some(wrap_icon(icon));
        self
    }

    /// Sets the gap between an optional icon and the text.
    pub fn icon_gap(mut self, gap: Length) -> Self {
        self.icon_gap = gap;
        self
    }

    /// Sets the width reserved for the trailing clear affordance.
    ///
    /// A zero width hides the affordance.
    pub fn clear_zone(mut self, clear_zone: Length) -> Self {
        self.clear_zone = clear_zone;
        self
    }

    /// Sets the color used to paint the clear affordance.
    pub fn clear_color(mut self, color: xilem::Color) -> Self {
        self.clear_color = color;
        self
    }

    /// Sets the corner radius and minimum height of the field.
    pub fn metrics(mut self, corner_radius: Length, min_height: Length) -> Self {
        self.corner_radius = corner_radius;
        self.min_height = min_height;
        self
    }

    /// Sets the border width of the field.
    pub fn border_width(mut self, border_width: Length) -> Self {
        self.border_width = border_width;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the field is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether the field is in an error state.
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    /// Returns a mutable reference to the inner Masonry text input.
    pub fn input_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, MasonryTextInput> {
        this.ctx.get_mut(&mut this.widget.input)
    }

    /// Returns a mutable reference to the prefix icon child, if present.
    pub(crate) fn prefix_icon_mut<'t>(
        this: &'t mut WidgetMut<'_, Self>,
    ) -> Option<WidgetMut<'t, dyn Widget>> {
        let icon = this.widget.prefix_icon.as_mut()?;
        Some(this.ctx.get_mut(icon))
    }

    /// Returns a mutable reference to the suffix icon child, if present.
    pub(crate) fn suffix_icon_mut<'t>(
        this: &'t mut WidgetMut<'_, Self>,
    ) -> Option<WidgetMut<'t, dyn Widget>> {
        let icon = this.widget.suffix_icon.as_mut()?;
        Some(this.ctx.get_mut(icon))
    }

    /// Replaces the prefix icon child, or adds one when absent.
    pub fn set_prefix_icon(this: &mut WidgetMut<'_, Self>, icon: NewWidget<dyn Widget>) {
        let icon = wrap_icon(icon);
        if let Some(old_icon) = this.widget.prefix_icon.replace(icon) {
            this.ctx.remove_child(old_icon);
        }
        this.ctx.children_changed();
    }

    /// Removes the prefix icon child, if present.
    pub fn remove_prefix_icon(this: &mut WidgetMut<'_, Self>) {
        if let Some(icon) = this.widget.prefix_icon.take() {
            this.ctx.remove_child(icon);
            this.ctx.children_changed();
        }
    }

    /// Replaces the suffix icon child, or adds one when absent.
    pub fn set_suffix_icon(this: &mut WidgetMut<'_, Self>, icon: NewWidget<dyn Widget>) {
        let icon = wrap_icon(icon);
        if let Some(old_icon) = this.widget.suffix_icon.replace(icon) {
            this.ctx.remove_child(old_icon);
        }
        this.ctx.children_changed();
    }

    /// Removes the suffix icon child, if present.
    pub fn remove_suffix_icon(this: &mut WidgetMut<'_, Self>) {
        if let Some(icon) = this.widget.suffix_icon.take() {
            this.ctx.remove_child(icon);
            this.ctx.children_changed();
        }
    }

    /// Updates the state colors at runtime.
    pub fn set_state_colors(this: &mut WidgetMut<'_, Self>, colors: TextInputStateColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the error state at runtime.
    pub fn set_error(this: &mut WidgetMut<'_, Self>, error: bool) {
        if this.widget.error != error {
            this.widget.error = error;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            this.ctx.set_disabled(disabled);
            this.ctx.request_pre_paint();
            this.ctx.request_cursor_icon_change();
        }
    }

    /// Updates the corner radius and minimum height at runtime.
    pub fn set_metrics(this: &mut WidgetMut<'_, Self>, corner_radius: Length, min_height: Length) {
        let widget = &mut this.widget;
        if widget.corner_radius != corner_radius || widget.min_height != min_height {
            widget.corner_radius = corner_radius;
            widget.min_height = min_height;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the border width at runtime.
    pub fn set_border_width(this: &mut WidgetMut<'_, Self>, border_width: Length) {
        if this.widget.border_width != border_width {
            this.widget.border_width = border_width;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the gap between an optional icon and the text at runtime.
    pub fn set_icon_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.icon_gap != gap {
            this.widget.icon_gap = gap;
            this.ctx.request_layout();
        }
    }

    /// Updates the width reserved for the trailing clear affordance at runtime.
    pub fn set_clear_zone(this: &mut WidgetMut<'_, Self>, clear_zone: Length) {
        if this.widget.clear_zone != clear_zone {
            this.widget.clear_zone = clear_zone;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the color of the clear affordance at runtime.
    pub fn set_clear_color(this: &mut WidgetMut<'_, Self>, color: xilem::Color) {
        if this.widget.clear_color != color {
            this.widget.clear_color = color;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the focus ring at runtime.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring != focus_ring {
            this.widget.focus_ring = focus_ring;
            this.ctx.request_pre_paint();
        }
    }

    fn current_colors(&self, is_disabled: bool, is_hovered: bool) -> TextInputColors {
        let colors = &self.colors;
        if self.disabled || is_disabled {
            colors.disabled
        } else if self.error {
            colors.error
        } else if self.focused {
            colors.focused
        } else if is_hovered {
            colors.hovered
        } else {
            colors.normal
        }
    }

    fn is_over_clear_zone(&self, ctx: &EventCtx<'_>, pos: PhysicalPosition<f64>) -> bool {
        let clear_zone = self.clear_zone.get();
        if clear_zone <= 0.0 {
            return false;
        }
        let local = ctx.local_position(pos);
        let content = ctx.content_box();
        content.contains(local) && local.x > content.x1 - clear_zone
    }
}

impl Widget for TextInput {
    type Action = TextInputAction;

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
                state,
                ..
            }) => {
                // Clicking the padding or an icon should focus the text area.
                ctx.set_focus(self.text_area_id);
                if self.is_over_clear_zone(ctx, state.position) {
                    ctx.capture_pointer();
                }
            }
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) if ctx.is_active()
                && ctx.is_hovered()
                && self.is_over_clear_zone(ctx, state.position) =>
            {
                ctx.submit_action::<Self::Action>(TextInputAction::Clear);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::HoveredChanged(_) | Update::DisabledChanged(_) => {
                ctx.request_pre_paint();
            }
            Update::ChildFocusChanged(focused) => {
                self.focused = *focused;
                ctx.request_pre_paint();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.input);
        if let Some(icon) = &mut self.prefix_icon {
            ctx.register_child(icon);
        }
        if let Some(icon) = &mut self.suffix_icon {
            ctx.register_child(icon);
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        match axis {
            Axis::Horizontal => {
                let gap = self.icon_gap;
                let mut fixed = self.clear_zone;
                if let Some(prefix) = self.prefix_icon.as_mut() {
                    let prefix_length = ctx.compute_length(
                        prefix,
                        LenReq::MaxContent.into(),
                        context_size,
                        axis,
                        cross_length,
                    );
                    fixed = fixed.saturating_add(prefix_length).saturating_add(gap);
                }
                if let Some(suffix) = self.suffix_icon.as_mut() {
                    let suffix_length = ctx.compute_length(
                        suffix,
                        LenReq::MaxContent.into(),
                        context_size,
                        axis,
                        cross_length,
                    );
                    fixed = fixed.saturating_add(suffix_length).saturating_add(gap);
                }
                let input_req = len_req.reduce(fixed);
                let input_length = ctx.compute_length(
                    &mut self.input,
                    input_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                fixed.saturating_add(input_length)
            }
            Axis::Vertical => {
                let padding = *props.get::<Padding>(ctx.property_cache());
                let min_content_height = self
                    .min_height
                    .saturating_sub(padding.top.saturating_add(padding.bottom));
                let auto_length = len_req.into();
                let mut measured = ctx.compute_length(
                    &mut self.input,
                    auto_length,
                    context_size,
                    axis,
                    cross_length,
                );
                if let Some(prefix) = self.prefix_icon.as_mut() {
                    measured = measured.max(ctx.compute_length(
                        prefix,
                        auto_length,
                        context_size,
                        axis,
                        cross_length,
                    ));
                }
                if let Some(suffix) = self.suffix_icon.as_mut() {
                    measured = measured.max(ctx.compute_length(
                        suffix,
                        auto_length,
                        context_size,
                        axis,
                        cross_length,
                    ));
                }
                measured.max(min_content_height)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let gap = self.icon_gap.get().max(0.0);
        let clear_zone = self.clear_zone.get().max(0.0);
        let available_width = (size.width - clear_zone).max(0.0);
        let max_content = Size::new(available_width, size.height);
        let prefix_size = self
            .prefix_icon
            .as_mut()
            .map(|icon| ctx.compute_size(icon, SizeDef::fit(max_content), max_content.into()));
        let suffix_size = self
            .suffix_icon
            .as_mut()
            .map(|icon| ctx.compute_size(icon, SizeDef::fit(max_content), max_content.into()));
        let prefix_total = prefix_size.map(|size| size.width + gap).unwrap_or(0.0);
        let suffix_total = suffix_size.map(|size| size.width + gap).unwrap_or(0.0);
        let input_width = (available_width - prefix_total - suffix_total).max(0.0);
        let input_size = Size::new(input_width, size.height);

        ctx.run_layout(&mut self.input, input_size);
        ctx.place_child(&mut self.input, Point::new(prefix_total, 0.0));

        if let Some(prefix) = self.prefix_icon.as_mut() {
            let icon_size = prefix_size.expect("prefix icon size missing");
            ctx.run_layout(prefix, icon_size);
            let y = (size.height - icon_size.height) * 0.5;
            ctx.place_child(prefix, Point::new(0.0, y));
        }
        if let Some(suffix) = self.suffix_icon.as_mut() {
            let icon_size = suffix_size.expect("suffix icon size missing");
            ctx.run_layout(suffix, icon_size);
            let x = prefix_total + input_width + gap;
            let y = (size.height - icon_size.height) * 0.5;
            ctx.place_child(suffix, Point::new(x, y));
        }
        ctx.derive_baselines(&self.input);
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
        let colors = self.current_colors(ctx.is_disabled(), ctx.is_hovered());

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

        let clear_zone = self.clear_zone.get();
        if clear_zone > 0.0 {
            let color = if self.disabled || ctx.is_disabled() {
                self.colors.disabled.border
            } else {
                self.clear_color
            };
            if color.components[3] > 0.0 {
                let content_box = ctx.content_box();
                let zone = Rect::new(
                    content_box.x1 - clear_zone,
                    content_box.y0,
                    content_box.x1,
                    content_box.y1,
                );
                let arm = (clear_zone * 0.25).clamp(3.0, 5.0);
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
                painter.stroke(path, &stroke, color).draw();
            }
        }

        paint_focus_ring_when(
            ctx,
            painter,
            border_box,
            radius,
            &self.focus_ring,
            !(self.disabled || ctx.is_disabled()),
            self.focused,
        );
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        if self.disabled || ctx.is_disabled() {
            return CursorIcon::NotAllowed;
        }
        let clear_zone = self.clear_zone.get();
        if clear_zone > 0.0 {
            let local = ctx.to_local(pos);
            let content = ctx.content_box();
            if content.contains(local) && local.x > content.x1 - clear_zone {
                return CursorIcon::Pointer;
            }
        }
        CursorIcon::Text
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = ChildrenIds::new();
        ids.push(self.input.id());
        if let Some(icon) = &self.prefix_icon {
            ids.push(icon.id());
        }
        if let Some(icon) = &self.suffix_icon {
            ids.push(icon.id());
        }
        ids
    }

    fn propagates_pointer_interaction(&self) -> bool {
        // The child text input must be hit-testable for clicks, caret
        // placement and selection to work.
        true
    }

    fn accepts_focus(&self) -> bool {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use xilem::masonry::widgets::Label;

    fn test_colors() -> TextInputStateColors {
        let state = TextInputColors::new(xilem::Color::TRANSPARENT, xilem::Color::TRANSPARENT);
        TextInputStateColors::new(state, state, state, state, state)
    }

    fn test_input() -> TextInput {
        TextInput::new(NewWidget::new(MasonryTextInput::new("")), test_colors())
    }

    #[test]
    fn defaults_to_no_icons_and_no_clear_affordance() {
        let input = test_input();
        assert!(input.prefix_icon.is_none());
        assert!(input.suffix_icon.is_none());
        assert_eq!(input.icon_gap, Length::ZERO);
        assert_eq!(input.clear_zone, Length::ZERO);
        assert_eq!(input.children_ids().len(), 1);
    }

    #[test]
    fn builder_options_preserve_icon_and_clear_configuration() {
        let input = test_input()
            .prefix_icon(Label::new("P").prepare().erased())
            .suffix_icon(Label::new("S").prepare().erased())
            .icon_gap(Length::px(8.0))
            .clear_zone(Length::px(24.0))
            .clear_color(xilem::Color::BLACK)
            .border_width(Length::px(2.0));
        assert!(input.prefix_icon.is_some());
        assert!(input.suffix_icon.is_some());
        assert_eq!(input.icon_gap, Length::px(8.0));
        assert_eq!(input.clear_zone, Length::px(24.0));
        assert_eq!(input.clear_color, xilem::Color::BLACK);
        assert_eq!(input.border_width, Length::px(2.0));
        assert_eq!(input.children_ids().len(), 3);
    }
}
