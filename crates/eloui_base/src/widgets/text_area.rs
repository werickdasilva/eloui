//! Low-level themed multiline text area widget.

use masonry::{
    TextAlign,
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
        PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef,
        Property, QueryCtx, RegisterCtx, StyleProperty, Update, UpdateCtx, Widget, WidgetId,
        WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    parley::LineHeight,
    properties::{LineBreaking, Padding},
    widgets::{InsertNewline, Label, TextArea as MasonryTextArea, TextInput as MasonryTextInput},
};

use crate::style::{FocusRing, TextStyle};
use crate::widgets::ReadOnlyText;
use crate::widgets::paint_focus_ring_when;
use crate::widgets::text_input::wrap_icon;

/// The background and border colors of a [`TextArea`] in one state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextAreaColors {
    /// The fill color inside the border.
    pub background: masonry::peniko::Color,
    /// The border color.
    pub border: masonry::peniko::Color,
}

impl TextAreaColors {
    /// Creates background and border colors for one interaction state.
    pub const fn new(background: masonry::peniko::Color, border: masonry::peniko::Color) -> Self {
        Self { background, border }
    }
}

/// The [`TextAreaColors`] for each interaction state.
///
/// The error state takes precedence over focus and hover; disabled takes
/// precedence over everything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextAreaStateColors {
    /// Colors in the default state.
    pub normal: TextAreaColors,
    /// Colors while the pointer is over the field.
    pub hovered: TextAreaColors,
    /// Colors while the field is focused.
    pub focused: TextAreaColors,
    /// Colors while the field is in an error state.
    pub error: TextAreaColors,
    /// Colors while the field is disabled.
    pub disabled: TextAreaColors,
}

impl TextAreaStateColors {
    /// Creates a set of state colors.
    pub const fn new(
        normal: TextAreaColors,
        hovered: TextAreaColors,
        focused: TextAreaColors,
        error: TextAreaColors,
        disabled: TextAreaColors,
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

/// A multiline text area with themed colors and a focus ring.
///
/// This widget wraps Masonry's [`TextInput`](masonry::widgets::TextInput)
/// in editable mode (which in turn wraps a multiline
/// [`TextArea`](masonry::widgets::TextArea)) and
/// [`ReadOnlyText`] in read-only mode. The child handles editing, caret
/// movement, selection, word wrapping and accessibility, while this widget
/// paints the themed background, border, optional helper child and focus ring.
///
/// The higher-level `eloui::view::TextAreaView` creates this
/// widget and supplies its initial text, typography and callbacks.
pub struct TextArea {
    input: WidgetPod<dyn Widget>,
    helper: Option<WidgetPod<dyn Widget>>,
    text_area_id: WidgetId,
    read_only: bool,
    helper_gap: Length,
    helper_height: f64,
    colors: TextAreaStateColors,
    error: bool,
    disabled: bool,
    focused: bool,
    corner_radius: Length,
    border_width: Length,
    min_height: Length,
    focus_ring: FocusRing,
    placeholder_style: Option<TextStyle>,
}

impl TextArea {
    /// Creates an editable text area wrapping a Masonry [`TextInput`](MasonryTextInput).
    pub fn new(input: NewWidget<MasonryTextInput>, colors: TextAreaStateColors) -> Self {
        let text_area_id = input.widget.area_pod().id();
        Self::with_inner(input.erased(), colors, text_area_id, false)
    }

    /// Creates a read-only text area wrapping a [`ReadOnlyText`].
    pub fn new_read_only(input: NewWidget<ReadOnlyText>, colors: TextAreaStateColors) -> Self {
        let text_area_id = input.widget.area_pod().id();
        Self::with_inner(input.erased(), colors, text_area_id, true)
    }

    fn with_inner(
        input: NewWidget<dyn Widget>,
        colors: TextAreaStateColors,
        text_area_id: WidgetId,
        read_only: bool,
    ) -> Self {
        Self {
            input: input.to_pod(),
            helper: None,
            text_area_id,
            read_only,
            helper_gap: Length::ZERO,
            helper_height: 0.0,
            colors,
            error: false,
            disabled: false,
            focused: false,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            min_height: Length::px(80.0),
            focus_ring: FocusRing::default(),
            placeholder_style: None,
        }
    }

    /// Sets an optional helper child shown below the field.
    ///
    /// The helper is laid out under the bordered field area and does not
    /// affect the field's own height. Pointer events pass through to the
    /// field, so clicking the helper focuses the text area.
    pub fn helper(mut self, helper: NewWidget<dyn Widget>) -> Self {
        self.helper = Some(wrap_icon(helper));
        self
    }

    /// Sets the gap between the field and the helper child.
    pub fn helper_gap(mut self, gap: Length) -> Self {
        self.helper_gap = gap;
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

    /// Sets the initial typography used for the placeholder label.
    #[doc(hidden)]
    pub fn placeholder_style(mut self, style: TextStyle) -> Self {
        self.placeholder_style = Some(style);
        self
    }

    /// Returns a mutable reference to the inner text widget.
    ///
    /// The concrete type depends on the read-only state: it is Masonry's
    /// [`TextInput`](MasonryTextInput) when editable and [`ReadOnlyText`]
    /// when read-only. Use the [`TextArea::text`], [`TextArea::reset_text`]
    /// and [`TextArea::insert_style`] helpers to access the text area in a
    /// mode-agnostic way.
    pub fn input_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.input)
    }

    /// Replaces the helper child, adds one when absent, or removes it when
    /// `None` is passed.
    pub fn set_helper(this: &mut WidgetMut<'_, Self>, helper: Option<NewWidget<dyn Widget>>) {
        match helper {
            Some(helper) => {
                let helper = wrap_icon(helper);
                if let Some(old) = this.widget.helper.replace(helper) {
                    this.ctx.remove_child(old);
                }
            }
            None => {
                if let Some(old) = this.widget.helper.take() {
                    this.ctx.remove_child(old);
                }
            }
        }
        this.ctx.children_changed();
        this.ctx.request_layout();
    }

    /// Updates the gap between the field and the helper child at runtime.
    pub fn set_helper_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.helper_gap != gap {
            this.widget.helper_gap = gap;
            this.ctx.request_layout();
        }
    }

    /// Updates the state colors at runtime.
    pub fn set_state_colors(this: &mut WidgetMut<'_, Self>, colors: TextAreaStateColors) {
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

    /// Updates the read-only state at runtime.
    ///
    /// Switching modes replaces the inner text widget while preserving its
    /// text, but selection, placeholder and text styles are reset; callers
    /// should re-apply styling after this call. Returns the [`WidgetId`] of
    /// the new inner text area, which changes on every swap.
    pub fn set_read_only(this: &mut WidgetMut<'_, Self>, read_only: bool) -> WidgetId {
        if this.widget.read_only == read_only {
            return this.widget.text_area_id;
        }

        let text = Self::text(this);
        this.widget.read_only = read_only;
        let (input, text_area_id) = if read_only {
            let widget = ReadOnlyText::from_text_area(NewWidget::new(
                MasonryTextArea::new_immutable(&text).with_text_alignment(TextAlign::Start),
            ))
            .clip(true)
            .multiline(true);
            let id = widget.area_pod().id();
            (NewWidget::new(widget).erased().to_pod(), id)
        } else {
            let widget = MasonryTextInput::new(&text)
                .with_clip(true)
                .with_text_alignment(TextAlign::Start);
            let id = widget.area_pod().id();
            (NewWidget::new(widget).erased().to_pod(), id)
        };
        this.widget.text_area_id = text_area_id;
        let old = std::mem::replace(&mut this.widget.input, input);
        this.ctx.remove_child(old);
        this.ctx.children_changed();
        this.ctx.request_layout();
        text_area_id
    }

    /// Returns the text currently shown in the inner text area.
    pub fn text(this: &mut WidgetMut<'_, Self>) -> String {
        let read_only = this.widget.read_only;
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        if read_only {
            let mut area = input.downcast::<ReadOnlyText>();
            let area = ReadOnlyText::area_mut(&mut area);
            area.widget.text().to_string()
        } else {
            let mut input = input.downcast::<MasonryTextInput>();
            let area = MasonryTextInput::text_mut(&mut input);
            area.widget.text().to_string()
        }
    }

    /// Replaces the text of the inner text area.
    pub fn reset_text(this: &mut WidgetMut<'_, Self>, text: &str) {
        let read_only = this.widget.read_only;
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        if read_only {
            let mut area = input.downcast::<ReadOnlyText>();
            let mut area = ReadOnlyText::area_mut(&mut area);
            MasonryTextArea::reset_text(&mut area, text);
        } else {
            let mut input = input.downcast::<MasonryTextInput>();
            let mut area = MasonryTextInput::text_mut(&mut input);
            MasonryTextArea::reset_text(&mut area, text);
        }
    }

    /// Inserts a parley style on the inner text area.
    pub fn insert_style(
        this: &mut WidgetMut<'_, Self>,
        style: StyleProperty,
    ) -> Option<StyleProperty> {
        let read_only = this.widget.read_only;
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        if read_only {
            let mut area = input.downcast::<ReadOnlyText>();
            let mut area = ReadOnlyText::area_mut(&mut area);
            MasonryTextArea::insert_style(&mut area, style)
        } else {
            let mut input = input.downcast::<MasonryTextInput>();
            let mut area = MasonryTextInput::text_mut(&mut input);
            MasonryTextArea::insert_style(&mut area, style)
        }
    }

    /// Inserts a property on the inner text area.
    pub fn insert_area_prop<P: Property>(this: &mut WidgetMut<'_, Self>, prop: P) -> Option<P> {
        let read_only = this.widget.read_only;
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        if read_only {
            let mut area = input.downcast::<ReadOnlyText>();
            let mut area = ReadOnlyText::area_mut(&mut area);
            area.insert_prop(prop)
        } else {
            let mut input = input.downcast::<MasonryTextInput>();
            let mut area = MasonryTextInput::text_mut(&mut input);
            area.insert_prop(prop)
        }
    }

    /// Updates the placeholder text shown while the field is empty.
    ///
    /// Read-only text areas do not draw a placeholder.
    pub fn set_placeholder(
        this: &mut WidgetMut<'_, Self>,
        placeholder: impl Into<masonry::core::ArcStr>,
    ) {
        if this.widget.read_only {
            return;
        }
        let placeholder = placeholder.into();
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        if let Some(mut input) = input.try_downcast::<MasonryTextInput>() {
            MasonryTextInput::set_placeholder(&mut input, placeholder);
        }
    }

    /// Updates how the text area handles the Enter key.
    pub fn set_insert_newline(this: &mut WidgetMut<'_, Self>, insert_newline: InsertNewline) {
        if this.widget.read_only {
            return;
        }
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        if let Some(mut input) = input.try_downcast::<MasonryTextInput>() {
            let mut area = MasonryTextInput::text_mut(&mut input);
            MasonryTextArea::set_insert_newline(&mut area, insert_newline);
        }
    }

    /// Updates the typography of the placeholder label.
    #[doc(hidden)]
    pub fn set_placeholder_style(this: &mut WidgetMut<'_, Self>, style: TextStyle) {
        this.widget.placeholder_style = Some(style);
        if this.widget.read_only {
            return;
        }
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        if let Some(mut input) = input.try_downcast::<MasonryTextInput>() {
            let mut placeholder = MasonryTextInput::placeholder_mut(&mut input);
            apply_placeholder_style(&mut placeholder, style);
        }
    }

    /// Returns the [`WidgetId`] of the inner text area.
    pub fn text_area_id(this: &WidgetMut<'_, Self>) -> WidgetId {
        this.widget.text_area_id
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

    /// Updates the focus ring at runtime.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring != focus_ring {
            this.widget.focus_ring = focus_ring;
            this.ctx.request_pre_paint();
        }
    }

    fn current_colors(&self, is_disabled: bool, is_hovered: bool) -> TextAreaColors {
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
}

fn apply_placeholder_style(label: &mut WidgetMut<'_, Label>, style: TextStyle) {
    Label::insert_style(label, StyleProperty::FontSize(style.font_size));
    Label::insert_style(label, StyleProperty::FontWeight(style.font_weight));
    Label::insert_style(
        label,
        StyleProperty::LineHeight(LineHeight::Absolute(style.line_height)),
    );
    Label::insert_style(label, StyleProperty::LetterSpacing(style.letter_spacing));
    label.insert_prop(LineBreaking::WordWrap);
}

impl Widget for TextArea {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if self.disabled || ctx.is_disabled() {
            return;
        }

        if let PointerEvent::Down(PointerButtonEvent {
            button: None | Some(PointerButton::Primary),
            ..
        }) = event
        {
            // Clicking the padding or helper should focus the text area.
            ctx.set_focus(self.text_area_id);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                if let Some(style) = self.placeholder_style
                    && !self.read_only
                {
                    let input_id = self.input.id();
                    ctx.mutate_later(input_id, move |mut input| {
                        if let Some(mut input) = input.try_downcast::<MasonryTextInput>() {
                            let mut placeholder = MasonryTextInput::placeholder_mut(&mut input);
                            apply_placeholder_style(&mut placeholder, style);
                        }
                    });
                }
            }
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
        if let Some(helper) = &mut self.helper {
            ctx.register_child(helper);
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
                if let LenReq::FitContent(space) = len_req {
                    return space;
                }
                ctx.compute_length(
                    &mut self.input,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                )
            }
            Axis::Vertical => {
                let padding = *props.get::<Padding>(ctx.property_cache());
                let min_content_height = self
                    .min_height
                    .saturating_sub(padding.top.saturating_add(padding.bottom));
                let measured = ctx.compute_length(
                    &mut self.input,
                    LenReq::MaxContent.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                let field = measured.max(min_content_height);
                let length = match self.helper.as_mut() {
                    Some(helper) => {
                        let helper_height = ctx.compute_length(
                            helper,
                            LenReq::MaxContent.into(),
                            context_size,
                            Axis::Vertical,
                            cross_length,
                        );
                        field
                            .saturating_add(self.helper_gap)
                            .saturating_add(helper_height)
                    }
                    None => field,
                };
                match len_req {
                    LenReq::FitContent(space) => length.min(space),
                    _ => length,
                }
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let helper_gap = self.helper_gap.get().max(0.0);
        // The bottom border-box inset (padding plus border width) separates
        // the content box from the widget's bottom edge; the helper is
        // placed inside that strip so it starts `helper_gap` below the
        // visible border instead of overlapping it.
        let bottom_inset = ctx.border_box_insets().y1;

        // The helper occupies the bottom strip below the bordered field;
        // the field keeps the remaining height on top.
        let (field_height, helper_height) = match self.helper.as_mut() {
            Some(helper) => {
                let avail = (size.height - helper_gap).max(0.0);
                let max_content = Size::new(size.width, avail);
                let helper_size =
                    ctx.compute_size(helper, SizeDef::fit(max_content), max_content.into());
                let helper_height = helper_size.height.min(avail);
                ctx.run_layout(helper, Size::new(size.width, helper_height));
                ctx.place_child(
                    helper,
                    Point::new(0.0, size.height - helper_height + bottom_inset),
                );
                (
                    (size.height - helper_gap - helper_height).max(0.0),
                    helper_height,
                )
            }
            None => (size.height, 0.0),
        };
        self.helper_height = helper_height;

        let input_size = Size::new(size.width, field_height);
        ctx.run_layout(&mut self.input, input_size);
        ctx.place_child(&mut self.input, Point::ORIGIN);
        ctx.derive_baselines(&self.input);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // The bordered field occupies the top of the widget; the helper
        // strip below it is outside the border.
        let helper_strip = if self.helper.is_some() {
            self.helper_gap.get().max(0.0) + self.helper_height
        } else {
            0.0
        };
        let widget_box = ctx.border_box();
        let border_box = Rect::new(
            widget_box.x0,
            widget_box.y0,
            widget_box.x1,
            widget_box.y0 + (widget_box.height() - helper_strip).max(0.0),
        );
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

    fn get_cursor(&self, ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        if self.disabled || ctx.is_disabled() {
            return CursorIcon::NotAllowed;
        }
        CursorIcon::Text
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = ChildrenIds::new();
        ids.push(self.input.id());
        if let Some(helper) = &self.helper {
            ids.push(helper.id());
        }
        ids
    }

    fn propagates_pointer_interaction(&self) -> bool {
        // The child text area must be hit-testable for clicks, caret
        // placement and selection to work.
        true
    }

    fn accepts_focus(&self) -> bool {
        false
    }

    fn accessibility_role(&self) -> Role {
        // In editable mode the inner text area provides the accessible input
        // node. In read-only mode the wrapped ReadOnlyText also provides it;
        // this widget reports the matching role for the outer field node.
        if self.read_only {
            Role::MultilineTextInput
        } else {
            Role::GenericContainer
        }
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.read_only {
            node.set_read_only();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::widgets::Label;

    fn test_colors() -> TextAreaStateColors {
        let state = TextAreaColors::new(
            masonry::peniko::Color::TRANSPARENT,
            masonry::peniko::Color::TRANSPARENT,
        );
        TextAreaStateColors::new(state, state, state, state, state)
    }

    fn editable_area(text: &str) -> TextArea {
        let input = MasonryTextInput::from_text_area(NewWidget::new(
            MasonryTextArea::new_editable(text)
                .with_insert_newline(InsertNewline::OnEnter)
                .with_text_alignment(TextAlign::Start),
        ))
        .with_clip(true)
        .with_text_alignment(TextAlign::Start);
        TextArea::new(NewWidget::new(input), test_colors())
    }

    fn read_only_area(text: &str) -> TextArea {
        TextArea::new_read_only(
            NewWidget::new(
                ReadOnlyText::from_text_area(NewWidget::new(
                    MasonryTextArea::new_immutable(text).with_text_alignment(TextAlign::Start),
                ))
                .clip(true)
                .multiline(true),
            ),
            test_colors(),
        )
    }

    #[test]
    fn accessibility_exposes_multiline_text_input_and_read_only_state() {
        let mut harness = crate::widgets::test_support::harness(editable_area("hello"));
        harness.redraw();
        let root = harness
            .access_node(harness.root_tag())
            .expect("text area should have an access node");
        assert!(
            root.children()
                .flat_map(|child| std::iter::once(child).chain(child.children()))
                .any(|node| node.role() == masonry::accesskit::Role::MultilineTextInput)
        );

        let mut harness = crate::widgets::test_support::harness(read_only_area("hello"));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("read-only text area should have an access node");
        assert_eq!(node.role(), masonry::accesskit::Role::MultilineTextInput);
        assert!(node.is_read_only());
    }

    #[test]
    fn defaults_to_no_helper() {
        let area = editable_area("");
        assert!(area.helper.is_none());
        assert_eq!(area.helper_gap, Length::ZERO);
        assert_eq!(area.children_ids().len(), 1);
        assert_eq!(area.border_width, Length::px(1.0));
    }

    #[test]
    fn builder_options_preserve_helper_and_metrics() {
        let area = editable_area("hello")
            .helper(NewWidget::new(Label::new("hint")).erased())
            .helper_gap(Length::px(6.0))
            .border_width(Length::px(2.0))
            .metrics(Length::px(10.0), Length::px(120.0));
        assert!(area.helper.is_some());
        assert_eq!(area.helper_gap, Length::px(6.0));
        assert_eq!(area.border_width, Length::px(2.0));
        assert_eq!(area.corner_radius, Length::px(10.0));
        assert_eq!(area.min_height, Length::px(120.0));
        assert_eq!(area.children_ids().len(), 2);
    }

    #[test]
    fn helper_builder_and_setter_manage_child() {
        let area = editable_area("hello").helper(NewWidget::new(Label::new("hint")).erased());
        assert_eq!(area.children_ids().len(), 2);

        let mut harness = crate::widgets::test_support::harness(area);
        harness.edit_root_widget(|mut area| {
            assert_eq!(area.widget.children_ids().len(), 2);
            TextArea::set_helper(&mut area, None);
            assert!(area.widget.helper.is_none());
            assert_eq!(area.widget.children_ids().len(), 1);
            TextArea::set_helper(
                &mut area,
                Some(NewWidget::new(Label::new("other")).erased()),
            );
            assert_eq!(area.widget.children_ids().len(), 2);
        });
    }

    #[test]
    fn read_only_constructor_uses_read_only_inner() {
        let area = read_only_area("hello");
        assert!(area.read_only);
        assert!(!editable_area("").read_only);
        assert_eq!(area.children_ids().len(), 1);
    }

    mod interaction {
        use super::*;
        use crate::widgets::test_support;
        use masonry::{
            core::{
                KeyboardEvent, Modifiers, PointerButton, TextEvent,
                keyboard::{Key, NamedKey},
            },
            widgets::TextAction,
        };

        fn focus_and_key(
            harness: &mut masonry::testing::TestHarness<TextArea>,
            key: Key,
            modifiers: Modifiers,
        ) {
            let tag = harness.root_tag();
            harness.mouse_move_to_unchecked(tag);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
                key,
                modifiers,
                ..Default::default()
            }));
        }

        #[test]
        fn typing_edits_and_enter_inserts_newline() {
            let mut harness = test_support::harness(editable_area("hello"));
            let tag = harness.root_tag();

            harness.mouse_move_to_unchecked(tag);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.process_text_event(TextEvent::key_down(Key::Character("x".into())));
            let (action, _) = harness.pop_action::<TextAction>().expect("changed action");
            assert_eq!(action, TextAction::Changed("hellox".into()));

            harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
                key: Key::Named(NamedKey::Enter),
                modifiers: Modifiers::default(),
                ..Default::default()
            }));
            let (action, _) = harness.pop_action::<TextAction>().expect("changed action");
            assert_eq!(action, TextAction::Changed("hellox\n".into()));
            harness.edit_root_widget(|mut area| {
                assert_eq!(TextArea::text(&mut area), "hellox\n");
            });
        }

        #[test]
        fn submit_on_shift_enter_emits_entered_for_plain_enter() {
            let input = MasonryTextInput::from_text_area(NewWidget::new(
                MasonryTextArea::new_editable("hello")
                    .with_insert_newline(InsertNewline::OnShiftEnter)
                    .with_text_alignment(TextAlign::Start),
            ))
            .with_clip(true)
            .with_text_alignment(TextAlign::Start);
            let mut harness =
                test_support::harness(TextArea::new(NewWidget::new(input), test_colors()));

            focus_and_key(
                &mut harness,
                Key::Named(NamedKey::Enter),
                Modifiers::default(),
            );
            let (action, _) = harness.pop_action::<TextAction>().expect("entered action");
            assert_eq!(action, TextAction::Entered("hello".into()));

            focus_and_key(&mut harness, Key::Named(NamedKey::Enter), Modifiers::SHIFT);
            let (action, _) = harness.pop_action::<TextAction>().expect("changed action");
            assert_eq!(action, TextAction::Changed("hello\n".into()));
        }

        #[test]
        fn read_only_area_ignores_typing_and_deletion() {
            let mut harness = test_support::harness(read_only_area("hello"));
            let tag = harness.root_tag();

            harness.mouse_move_to_unchecked(tag);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.process_text_event(TextEvent::key_down(Key::Character("x".into())));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));

            assert!(harness.pop_action_erased().is_none());
            harness.edit_root_widget(|mut area| {
                assert_eq!(TextArea::text(&mut area), "hello");
            });
        }

        #[test]
        fn set_read_only_swaps_inner_widget_and_preserves_text() {
            let mut harness = test_support::harness(editable_area("hello"));

            harness.edit_root_widget(|mut area| {
                assert!(!area.widget.read_only);
                let editable_id = TextArea::text_area_id(&area);
                let read_only_id = TextArea::set_read_only(&mut area, true);
                assert!(area.widget.read_only);
                assert_ne!(editable_id, read_only_id);
            });

            harness.edit_root_widget(|mut area| {
                assert_eq!(TextArea::text(&mut area), "hello");
                let read_only_id = TextArea::text_area_id(&area);
                let editable_id = TextArea::set_read_only(&mut area, false);
                assert!(!area.widget.read_only);
                assert_ne!(read_only_id, editable_id);
            });

            harness.edit_root_widget(|mut area| {
                assert_eq!(TextArea::text(&mut area), "hello");
            });
        }
    }
}
