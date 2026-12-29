//! Low-level segmented one-time-code / PIN input widget.

use masonry::{
    TextAlign,
    accesskit::{Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut,
        PropertiesRef, QueryCtx, RegisterCtx, StyleProperty, TextEvent, Update, UpdateCtx, Widget,
        WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Rect, Size, Stroke},
    layout::{LenReq, Length},
    parley::LineHeight,
    peniko::Color,
    properties::{ContentColor, Padding},
    widgets::Label as MasonryLabel,
};

use crate::style::{FocusRing, TextStyle, defaults};
use crate::widgets::{TextInputColors, TextInputStateColors, paint_focus_ring};

/// The minimum width of each PIN segment, in pixels.
const SEGMENT_MIN_WIDTH: f64 = 40.0;
/// The minimum height of each PIN segment, in pixels.
const SEGMENT_MIN_HEIGHT: f64 = 48.0;

/// The action emitted by [`PinInput`] when the entered value changes.
///
/// The widget is controlled: it does not store the accepted value as application
/// truth. The parent is expected to update the value in response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinInputChanged {
    /// The full value after the edit.
    pub value: ArcStr,
}

/// A segmented text input for one-time codes and PINs.
///
/// The widget renders `length` segments and accepts focus as a single control.
/// Keyboard input fills segments left-to-right, Backspace deletes the previous
/// character, arrow keys move the active cursor, and paste distributes the
/// pasted text across remaining segments. The widget is controlled: it emits
/// [`PinInputChanged`] and the parent is expected to persist the new value.
pub struct PinInput {
    segments: Vec<WidgetPod<MasonryLabel>>,
    value: ArcStr,
    length: usize,
    cursor: usize,
    colors: TextInputStateColors,
    text_color: Color,
    disabled_text_color: Color,
    placeholder_color: Color,
    corner_radius: Length,
    border_width: Length,
    segment_width: Length,
    segment_height: Length,
    gap: Length,
    padding: Padding,
    focus_ring: FocusRing,
    text_style: TextStyle,
    disabled: bool,
    masked: bool,
    mask_char: char,
    last_layout_size: Size,
}

impl PinInput {
    /// Creates a segmented PIN input with `length` segments.
    pub fn new(value: impl Into<ArcStr>, length: usize, colors: TextInputStateColors) -> Self {
        let length = length.max(1);
        let value = sanitize_value(value.into(), length);
        let cursor = value.chars().count().min(length);
        let mut this = Self {
            segments: Vec::with_capacity(length),
            value,
            length,
            cursor,
            colors,
            text_color: defaults::ON_SURFACE,
            disabled_text_color: defaults::ON_SURFACE_VARIANT.with_alpha(0.38),
            placeholder_color: defaults::ON_SURFACE_VARIANT,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            segment_width: Length::px(SEGMENT_MIN_WIDTH),
            segment_height: Length::px(SEGMENT_MIN_HEIGHT),
            gap: Length::px(8.0),
            padding: Padding::ZERO,
            focus_ring: FocusRing::default(),
            text_style: defaults::BODY_MEDIUM,
            disabled: false,
            masked: false,
            mask_char: '•',
            last_layout_size: Size::ZERO,
        };
        this.rebuild_segments();
        this
    }

    /// Sets text, disabled text and placeholder colors.
    pub fn text_colors(mut self, text: Color, disabled: Color, placeholder: Color) -> Self {
        self.text_color = text;
        self.disabled_text_color = disabled;
        self.placeholder_color = placeholder;
        self.rebuild_segments();
        self
    }

    /// Sets the segment metrics.
    pub fn metrics(
        mut self,
        corner_radius: Length,
        border_width: Length,
        segment_width: Length,
        segment_height: Length,
        gap: Length,
        padding: Padding,
    ) -> Self {
        self.corner_radius = corner_radius;
        self.border_width = border_width;
        self.segment_width = segment_width;
        self.segment_height = segment_height;
        self.gap = gap;
        self.padding = padding;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets the text style used for segment contents.
    pub fn text_style(mut self, text_style: TextStyle) -> Self {
        self.text_style = text_style;
        self.rebuild_segments();
        self
    }

    /// Sets whether the input is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether segment values are masked.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self.rebuild_segments();
        self
    }

    /// Sets the character used when masked.
    pub fn mask_char(mut self, mask_char: char) -> Self {
        self.mask_char = mask_char;
        self.rebuild_segments();
        self
    }

    /// Returns the current value.
    pub fn value(&self) -> &ArcStr {
        &self.value
    }

    /// Returns the configured segment count.
    pub fn length(&self) -> usize {
        self.length
    }

    fn rebuild_segments(&mut self) {
        self.segments.clear();
        for index in 0..self.length {
            let label = make_label(
                self.display_char(index),
                self.text_style,
                self.segment_color(false),
            );
            self.segments.push(label.to_pod());
        }
    }

    fn display_char(&self, index: usize) -> String {
        let Some(ch) = self.value.chars().nth(index) else {
            return String::new();
        };
        if self.masked {
            self.mask_char.to_string()
        } else {
            ch.to_string()
        }
    }

    fn segment_color(&self, is_disabled: bool) -> Color {
        if is_disabled || self.disabled {
            self.disabled_text_color
        } else {
            self.text_color
        }
    }

    fn active_index(&self) -> usize {
        self.cursor.min(self.length.saturating_sub(1))
    }

    fn colors_for(&self, is_disabled: bool, is_focused: bool, index: usize) -> TextInputColors {
        if is_disabled || self.disabled {
            self.colors.disabled
        } else if is_focused && index == self.active_index() {
            self.colors.focused
        } else {
            self.colors.normal
        }
    }

    fn sync_labels_mut(this: &mut WidgetMut<'_, Self>) {
        let is_disabled = this.ctx.is_disabled() || this.widget.disabled;
        let color = this.widget.segment_color(is_disabled);
        let len = this.widget.length;
        for index in 0..len {
            let text = this.widget.display_char(index);
            let child = this.widget.segments[index].id();
            this.ctx.mutate_later(child, move |mut label| {
                let mut label = label.downcast::<MasonryLabel>();
                MasonryLabel::set_text(&mut label, text);
                label.insert_prop(ContentColor::new(color));
            });
        }
    }

    fn sync_labels_from_event(&mut self, ctx: &mut EventCtx<'_>) {
        let color = self.segment_color(self.disabled);
        for index in 0..self.length {
            let text = self.display_char(index);
            let child = self.segments[index].id();
            ctx.mutate_later(child, move |mut label| {
                let mut label = label.downcast::<MasonryLabel>();
                MasonryLabel::set_text(&mut label, text);
                label.insert_prop(ContentColor::new(color));
            });
        }
    }

    fn emit_change(&mut self, ctx: &mut EventCtx<'_>) {
        self.sync_labels_from_event(ctx);
        ctx.submit_action::<PinInputChanged>(PinInputChanged {
            value: self.value.clone(),
        });
        ctx.request_pre_paint();
        ctx.request_accessibility_update();
    }

    fn focused_index_from_point(&self, point: Point, size: Size) -> usize {
        let gap = self.gap.get().max(0.0);
        let left = self.padding.left.get();
        let inner_w = (size.width - left - self.padding.right.get()).max(0.0);
        let count = self.length.max(1) as f64;
        let seg_w = ((inner_w - gap * (count - 1.0)) / count).max(0.0);
        let mut x = left;
        for index in 0..self.length {
            let end = x + seg_w;
            if point.x < end || index + 1 == self.length {
                return index;
            }
            x = end + gap;
        }
        self.length.saturating_sub(1)
    }

    fn insert_text(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        let mut chars: Vec<char> = self.value.chars().collect();
        let mut cursor = self.cursor.min(chars.len());
        let mut changed = false;
        for ch in text.chars().filter(|ch| !ch.is_control() && *ch != ' ') {
            if chars.len() >= self.length {
                break;
            }
            chars.insert(cursor, ch);
            cursor += 1;
            changed = true;
        }
        if !changed {
            return;
        }
        self.value = sanitize_value(chars.into_iter().collect::<String>().into(), self.length);
        self.cursor = cursor.min(self.length);
        self.emit_change(ctx);
    }

    fn backspace(&mut self, ctx: &mut EventCtx<'_>) {
        let mut chars: Vec<char> = self.value.chars().collect();
        if chars.is_empty() {
            self.cursor = 0;
            return;
        }
        if self.cursor > 0 {
            let index = (self.cursor - 1).min(chars.len() - 1);
            chars.remove(index);
            self.cursor = index;
        } else {
            chars.remove(0);
        }
        self.value = sanitize_value(chars.into_iter().collect::<String>().into(), self.length);
        self.emit_change(ctx);
    }

    fn delete(&mut self, ctx: &mut EventCtx<'_>) {
        let mut chars: Vec<char> = self.value.chars().collect();
        if self.cursor >= chars.len() {
            return;
        }
        chars.remove(self.cursor);
        self.value = sanitize_value(chars.into_iter().collect::<String>().into(), self.length);
        self.emit_change(ctx);
    }

    /// Replaces the value at runtime.
    pub fn set_value(this: &mut WidgetMut<'_, Self>, value: impl Into<ArcStr>) {
        let value = sanitize_value(value.into(), this.widget.length);
        if this.widget.value == value {
            return;
        }
        this.widget.value = value;
        this.widget.cursor = this.widget.value.chars().count().min(this.widget.length);
        Self::sync_labels_mut(this);
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    /// Replaces the segment count at runtime, clamping the current value.
    pub fn set_length(this: &mut WidgetMut<'_, Self>, length: usize) {
        let length = length.max(1);
        if this.widget.length == length {
            return;
        }
        let is_disabled = this.ctx.is_disabled() || this.widget.disabled;
        let color = this.widget.segment_color(is_disabled);
        let style = this.widget.text_style;
        this.widget.length = length;
        this.widget.value = sanitize_value(this.widget.value.clone(), length);
        let filled = this.widget.value.chars().count();
        this.widget.cursor = filled.min(length);
        for old in std::mem::take(&mut this.widget.segments) {
            this.ctx.remove_child(old);
        }
        for index in 0..length {
            let label = make_label(this.widget.display_char(index), style, color);
            this.widget.segments.push(label.to_pod());
        }
        this.ctx.children_changed();
        this.ctx.request_layout();
        this.ctx.request_accessibility_update();
    }

    /// Sets the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        this.ctx.set_disabled(disabled);
        Self::sync_labels_mut(this);
        this.ctx.request_pre_paint();
        this.ctx.request_cursor_icon_change();
        this.ctx.request_accessibility_update();
    }

    /// Sets the masked state at runtime.
    pub fn set_masked(this: &mut WidgetMut<'_, Self>, masked: bool) {
        if this.widget.masked == masked {
            return;
        }
        this.widget.masked = masked;
        Self::sync_labels_mut(this);
        this.ctx.request_paint_only();
        this.ctx.request_accessibility_update();
    }

    /// Sets the masking character at runtime.
    pub fn set_mask_char(this: &mut WidgetMut<'_, Self>, mask_char: char) {
        if this.widget.mask_char == mask_char {
            return;
        }
        this.widget.mask_char = mask_char;
        Self::sync_labels_mut(this);
        this.ctx.request_paint_only();
        this.ctx.request_accessibility_update();
    }

    /// Sets the colors at runtime.
    pub fn set_state_colors(this: &mut WidgetMut<'_, Self>, colors: TextInputStateColors) {
        if this.widget.colors == colors {
            return;
        }
        this.widget.colors = colors;
        this.ctx.request_pre_paint();
    }

    /// Sets the text style at runtime.
    pub fn set_text_style(this: &mut WidgetMut<'_, Self>, text_style: TextStyle) {
        if this.widget.text_style == text_style {
            return;
        }
        this.widget.text_style = text_style;
        let len = this.widget.length;
        for index in 0..len {
            let style = this.widget.text_style;
            let child = this.widget.segments[index].id();
            this.ctx.mutate_later(child, move |mut label| {
                let mut label = label.downcast::<MasonryLabel>();
                MasonryLabel::insert_style(&mut label, StyleProperty::FontSize(style.font_size));
                MasonryLabel::insert_style(
                    &mut label,
                    StyleProperty::FontWeight(style.font_weight),
                );
                MasonryLabel::insert_style(
                    &mut label,
                    StyleProperty::LineHeight(LineHeight::Absolute(style.line_height)),
                );
                MasonryLabel::insert_style(
                    &mut label,
                    StyleProperty::LetterSpacing(style.letter_spacing),
                );
            });
        }
        this.ctx.request_layout();
    }

    /// Sets the segment metrics at runtime.
    pub fn set_metrics(
        this: &mut WidgetMut<'_, Self>,
        corner_radius: Length,
        border_width: Length,
        segment_width: Length,
        segment_height: Length,
        gap: Length,
        padding: Padding,
    ) {
        let widget = &mut this.widget;
        if widget.corner_radius == corner_radius
            && widget.border_width == border_width
            && widget.segment_width == segment_width
            && widget.segment_height == segment_height
            && widget.gap == gap
            && widget.padding == padding
        {
            return;
        }
        widget.corner_radius = corner_radius;
        widget.border_width = border_width;
        widget.segment_width = segment_width;
        widget.segment_height = segment_height;
        widget.gap = gap;
        widget.padding = padding;
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
    }

    /// Sets the focus ring style at runtime.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring == focus_ring {
            return;
        }
        this.widget.focus_ring = focus_ring;
        this.ctx.request_pre_paint();
    }

    /// Sets text, disabled text and placeholder colors at runtime.
    pub fn set_text_colors(
        this: &mut WidgetMut<'_, Self>,
        text: Color,
        disabled: Color,
        placeholder: Color,
    ) {
        if this.widget.text_color == text
            && this.widget.disabled_text_color == disabled
            && this.widget.placeholder_color == placeholder
        {
            return;
        }
        this.widget.text_color = text;
        this.widget.disabled_text_color = disabled;
        this.widget.placeholder_color = placeholder;
        Self::sync_labels_mut(this);
        this.ctx.request_paint_only();
    }
}

fn make_label(text: String, text_style: TextStyle, color: Color) -> NewWidget<MasonryLabel> {
    NewWidget::new(
        MasonryLabel::new(text)
            .with_style(StyleProperty::FontSize(text_style.font_size))
            .with_style(StyleProperty::FontWeight(text_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                text_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(text_style.letter_spacing))
            .with_text_alignment(TextAlign::Center),
    )
    .with_props(ContentColor::new(color))
}

fn sanitize_value(value: ArcStr, length: usize) -> ArcStr {
    let filtered: String = value
        .chars()
        .filter(|ch| !ch.is_control())
        .take(length)
        .collect();
    filtered.into()
}

impl Widget for PinInput {
    type Action = PinInputChanged;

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
            state,
            ..
        }) = event
        {
            ctx.request_focus();
            ctx.capture_pointer();
            let local = ctx.local_position(state.position);
            let size = self.last_layout_size;
            let index = self.focused_index_from_point(local, size);
            let filled = self.value.chars().count();
            self.cursor = index.min(filled);
            ctx.request_pre_paint();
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
        match event {
            TextEvent::Keyboard(key_event) if matches!(key_event.state, KeyState::Down) => {
                match &key_event.key {
                    Key::Named(NamedKey::Backspace) => {
                        self.backspace(ctx);
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::Delete) => {
                        self.delete(ctx);
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        self.cursor = self.cursor.saturating_sub(1);
                        ctx.request_pre_paint();
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        let filled = self.value.chars().count();
                        self.cursor = (self.cursor + 1).min(filled);
                        ctx.request_pre_paint();
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::Home) => {
                        self.cursor = 0;
                        ctx.request_pre_paint();
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::End) => {
                        self.cursor = self.value.chars().count();
                        ctx.request_pre_paint();
                        ctx.set_handled();
                    }
                    Key::Character(text)
                        if !text.is_empty()
                            && !text.chars().all(|c| c.is_control() || c == ' ') =>
                    {
                        self.insert_text(ctx, text);
                        ctx.set_handled();
                    }
                    _ => {}
                }
            }
            TextEvent::ClipboardPaste(text) => {
                self.insert_text(ctx, text);
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn on_access_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &AccessEvent,
    ) {
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                Self::sync_labels_mut_from_update(self, ctx);
            }
            Update::FocusChanged(_) | Update::HoveredChanged(_) | Update::DisabledChanged(_) => {
                if matches!(event, Update::DisabledChanged(_)) {
                    Self::sync_labels_mut_from_update(self, ctx);
                }
                ctx.request_pre_paint();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in &mut self.segments {
            ctx.register_child(child);
        }
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        let gap = self.gap.get().max(0.0);
        let count = self.length as f64;
        let pad_h = self.padding.left.get() + self.padding.right.get();
        let pad_v = self.padding.top.get() + self.padding.bottom.get();
        match axis {
            Axis::Horizontal => {
                let seg_w = self.segment_width.get().max(SEGMENT_MIN_WIDTH);
                Length::px(seg_w * count + gap * (count - 1.0).max(0.0) + pad_h)
            }
            Axis::Vertical => Length::px(self.segment_height.get().max(SEGMENT_MIN_HEIGHT) + pad_v),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.last_layout_size = size;
        let gap = self.gap.get().max(0.0);
        let count = self.length.max(1) as f64;
        let left = self.padding.left.get();
        let top = self.padding.top.get();
        let inner_w = (size.width - left - self.padding.right.get()).max(0.0);
        let inner_h = (size.height - top - self.padding.bottom.get()).max(0.0);
        let seg_w = ((inner_w - gap * (count - 1.0)) / count).max(0.0);
        let seg_h = inner_h.max(0.0);
        let text_h = self.text_style.line_height as f64;
        let y = top + (seg_h - text_h).max(0.0) * 0.5;
        let mut x = left;
        for child in &mut self.segments {
            ctx.run_layout(child, Size::new(seg_w, text_h));
            ctx.place_child(child, Point::new(x, y));
            x += seg_w + gap;
        }
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let disabled = self.disabled || ctx.is_disabled();
        let focused = ctx.is_focus_target();
        let size = self.last_layout_size;
        let gap = self.gap.get().max(0.0);
        let count = self.length.max(1) as f64;
        let left = self.padding.left.get();
        let top = self.padding.top.get();
        let inner_w = (size.width - left - self.padding.right.get()).max(0.0);
        let inner_h = (size.height - top - self.padding.bottom.get()).max(0.0);
        let seg_w = ((inner_w - gap * (count - 1.0)) / count).max(0.0);
        let seg_h = inner_h.max(0.0);
        let radius = self.corner_radius.get().max(0.0);
        let border_width = self.border_width.get().max(0.0);

        for index in 0..self.length {
            let x = left + index as f64 * (seg_w + gap);
            let rect = Rect::new(x, top, x + seg_w, top + seg_h);
            let colors = self.colors_for(disabled, focused, index);
            let shape = rect.to_rounded_rect(radius);
            if colors.background.components[3] > 0.0 {
                painter.fill(shape, colors.background).draw();
            }
            if border_width > 0.0 && colors.border.components[3] > 0.0 {
                painter
                    .stroke(shape, &Stroke::new(border_width), colors.border)
                    .draw();
            }
            if self.value.chars().nth(index).is_none()
                && !disabled
                && self.placeholder_color.components[3] > 0.0
            {
                let cx = x + seg_w * 0.5;
                let cy = top + seg_h * 0.5;
                let dash = Rect::new(cx - 6.0, cy - 1.0, cx + 6.0, cy + 1.0);
                painter
                    .fill(
                        dash.to_rounded_rect(1.0),
                        self.placeholder_color.with_alpha(0.5),
                    )
                    .draw();
            }
            if focused && index == self.active_index() && !disabled {
                paint_focus_ring(ctx, painter, rect, radius, &self.focus_ring, true);
            }
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        Role::TextInput
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.masked {
            let masked: String =
                std::iter::repeat_n(self.mask_char, self.value.chars().count()).collect();
            node.set_value(masked);
        } else {
            node.set_value(self.value.to_string());
        }
        if self.disabled {
            node.set_disabled();
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        self.segments.iter().map(|child| child.id()).collect()
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled
    }

    fn accepts_text_input(&self) -> bool {
        !self.disabled
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        if self.disabled || ctx.is_disabled() {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Text
        }
    }
}

impl PinInput {
    fn sync_labels_mut_from_update(this: &mut Self, ctx: &mut UpdateCtx<'_>) {
        let is_disabled = ctx.is_disabled() || this.disabled;
        let color = this.segment_color(is_disabled);
        for index in 0..this.length {
            let text = this.display_char(index);
            let child = this.segments[index].id();
            ctx.mutate_later(child, move |mut label| {
                let mut label = label.downcast::<MasonryLabel>();
                MasonryLabel::set_text(&mut label, text);
                label.insert_prop(ContentColor::new(color));
            });
        }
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

    fn test_colors() -> TextInputStateColors {
        let state = TextInputColors::new(Color::TRANSPARENT, Color::TRANSPARENT);
        TextInputStateColors::new(state, state, state, state, state)
    }

    fn pin(value: &str, length: usize) -> PinInput {
        PinInput::new(value, length, test_colors())
    }

    #[test]
    fn typing_fills_segments_and_emits_value() {
        let mut harness = test_support::harness(pin("", 4));
        harness.focus_on(harness.root_tag());

        harness.process_text_event(TextEvent::key_down(Key::Character("1".into())));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("1")
                },
                harness.root_id()
            ))
        );

        harness.process_text_event(TextEvent::key_down(Key::Character("2".into())));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("12")
                },
                harness.root_id()
            ))
        );
    }

    #[test]
    fn paste_distributes_text_and_clamps_to_length() {
        let mut harness = test_support::harness(pin("", 4));
        harness.focus_on(harness.root_tag());

        harness.process_text_event(TextEvent::ClipboardPaste("123456".to_string()));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("1234")
                },
                harness.root_id()
            ))
        );
    }

    #[test]
    fn backspace_removes_last_character() {
        let mut harness = test_support::harness(pin("123", 4));
        harness.focus_on(harness.root_tag());

        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("12")
                },
                harness.root_id()
            ))
        );
    }

    #[test]
    fn delete_removes_character_at_cursor() {
        let mut harness = test_support::harness(pin("1234", 4));
        harness.focus_on(harness.root_tag());
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Home)));
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Delete)));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("234")
                },
                harness.root_id()
            ))
        );
    }

    #[test]
    fn arrow_keys_move_cursor_for_insertion() {
        let mut harness = test_support::harness(pin("12", 4));
        harness.focus_on(harness.root_tag());
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Home)));
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowRight)));
        harness.process_text_event(TextEvent::key_down(Key::Character("9".into())));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("192")
                },
                harness.root_id()
            ))
        );
    }

    #[test]
    fn disabled_input_ignores_text() {
        let mut harness = test_support::harness(pin("", 4).disabled(true));
        harness.focus_on(harness.root_tag());
        harness.process_text_event(TextEvent::key_down(Key::Character("1".into())));
        assert!(harness.pop_action_erased().is_none());
    }

    #[test]
    fn masked_accessibility_value_hides_text() {
        let mut harness = test_support::harness(pin("12", 4).masked(true));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("pin input should have an access node");
        assert_eq!(node.role(), Role::TextInput);
        assert_eq!(node.value().as_deref(), Some("••"));
    }

    #[test]
    fn accessibility_reports_value_and_disabled_state() {
        let mut harness = test_support::harness(pin("123", 4).disabled(true));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("pin input should have an access node");
        assert_eq!(node.value().as_deref(), Some("123"));
        assert!(node.is_disabled());
    }

    #[test]
    fn pointer_click_focuses_control() {
        let mut harness = test_support::harness(pin("", 4));
        harness.mouse_click_on(harness.root_tag(), Some(PointerButton::Primary));
        harness.process_text_event(TextEvent::key_down(Key::Character("7".into())));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("7")
                },
                harness.root_id()
            ))
        );
    }

    #[test]
    fn set_value_updates_labels_and_accessibility() {
        let mut harness = test_support::harness(pin("", 4));
        harness.edit_root_widget(|mut widget| PinInput::set_value(&mut widget, "98765"));
        harness.redraw();

        assert_eq!(harness.root_widget().value().as_ref(), "9876");
        let node = harness
            .access_node(harness.root_tag())
            .expect("pin input should have an access node");
        assert_eq!(node.value().as_deref(), Some("9876"));
    }

    #[test]
    fn set_length_rebuilds_segments_and_clamps_value() {
        let mut harness = test_support::harness(pin("123456", 6));
        harness.edit_root_widget(|mut widget| PinInput::set_length(&mut widget, 4));
        harness.redraw();

        assert_eq!(harness.root_widget().length(), 4);
        assert_eq!(harness.root_widget().value().as_ref(), "1234");
        assert_eq!(harness.root_widget().children_ids().len(), 4);

        harness.focus_on(harness.root_tag());
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("123")
                },
                harness.root_id()
            ))
        );
        harness.process_text_event(TextEvent::key_down(Key::Character("5".into())));
        assert_eq!(
            harness.pop_action::<PinInputChanged>(),
            Some((
                PinInputChanged {
                    value: ArcStr::from("1235")
                },
                harness.root_id()
            ))
        );
    }

    #[test]
    fn set_mask_char_updates_accessibility_value() {
        let mut harness = test_support::harness(pin("12", 4).masked(true));
        harness.edit_root_widget(|mut widget| PinInput::set_mask_char(&mut widget, '*'));
        harness.redraw();

        let node = harness
            .access_node(harness.root_tag())
            .expect("pin input should have an access node");
        assert_eq!(node.value().as_deref(), Some("**"));
    }

    #[test]
    fn disabled_state_updates_at_runtime() {
        let mut harness = test_support::harness(pin("", 4));
        harness.edit_root_widget(|mut widget| PinInput::set_disabled(&mut widget, true));
        harness.process_text_event(TextEvent::key_down(Key::Character("1".into())));
        assert!(harness.pop_action_erased().is_none());
        harness.redraw();
        assert!(
            harness
                .access_node(harness.root_tag())
                .expect("pin input should have an access node")
                .is_disabled()
        );
    }
}
