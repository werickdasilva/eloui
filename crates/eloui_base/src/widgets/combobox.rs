//! Low-level themed combobox and multi-select widget.
//!
//! [`Combobox`] extends [`Selector`](crate::widgets::Selector) with optional
//! multiple selection and live substring search inside its dropdown panel.

use std::time::{Duration, Instant};

use masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, Ime, LayoutCtx,
        MeasureCtx, NewWidget, NoAction, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent,
        PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, SubwindowType, TextEvent, Update,
        UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, BezPath, Cap, Circle, Join, Line, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenDef, LenReq, Length, SizeDef},
    parley::{LineHeight, StyleProperty},
    peniko::Color,
    properties::{ContentColor, Padding},
    widgets::Label as MasonryLabel,
};

use super::{
    Overlay, OverlayAlign, OverlayPlacement, ScrollArea, SelectorItemColors, SelectorMenuStyle,
    TextInputColors, TextInputStateColors,
    overlay::{HIDDEN_OVERLAY_POSITION, SharedAnchorGeometry, SharedOpenState},
    paint_focus_ring,
};
use crate::style::{FocusRing, TextStyle, defaults};

/// The minimum width of a [`Combobox`] field, in pixels.
const COMBOBOX_MIN_WIDTH: f64 = 120.0;
/// Stroke width of the dropdown chevron, in pixels.
const CHEVRON_STROKE_WIDTH: f64 = 1.5;
/// Stroke width of checkmarks and clear/search glyphs, in pixels.
const GLYPH_STROKE_WIDTH: f64 = 1.6;
/// Side length of the checkbox indicator shown on multi-select rows, in pixels.
const CHECK_BOX_SIZE: f64 = 16.0;
/// Corner radius of the checkbox indicator, in pixels.
const CHECK_BOX_RADIUS: f64 = 3.0;
/// Gap between the checkbox indicator and the item label, in pixels.
const CHECK_BOX_GAP: f64 = 10.0;
/// Space reserved for the leading search icon inside the search bar, in pixels.
const SEARCH_ICON_SPACE: f64 = 24.0;
/// Space reserved for the trailing clear button inside the search bar, in pixels.
const SEARCH_CLEAR_SPACE: f64 = 24.0;

/// The action emitted by [`Combobox`] when the selection changes.
///
/// The field contains the target selected option indices, sorted in ascending
/// order and deduplicated. In single-select mode it has at most one index.
/// Like [`Selector`](crate::widgets::Selector), the widget is controlled: the
/// parent is expected to update `selected` in response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboboxChanged {
    /// The target selected option indices.
    pub selected: Vec<usize>,
}

/// Visual style and copy for the search bar and empty state of a [`Combobox`].
#[derive(Clone, Debug, PartialEq)]
pub struct ComboboxSearchStyle {
    /// Background color of the search bar.
    pub background: Color,
    /// Color of the thin divider separating the search bar from the option list.
    pub divider: Color,
    /// Color of the search icon and clear button.
    pub icon_color: Color,
    /// Color of the search placeholder text.
    pub placeholder_color: Color,
    /// Color of the empty-results label shown when no option matches.
    pub empty_text_color: Color,
    /// Typography of the search query. Its color is used for query text.
    pub text_style: TextStyle,
    /// Placeholder text shown when the search query is empty.
    pub placeholder_text: ArcStr,
    /// Text shown when the search query matches no options.
    pub empty_text: ArcStr,
    /// Height of the search bar.
    pub height: Length,
    /// Horizontal padding inside the search bar.
    pub padding_x: Length,
}

impl Default for ComboboxSearchStyle {
    fn default() -> Self {
        Self {
            background: Color::TRANSPARENT,
            divider: defaults::OUTLINE_VARIANT,
            icon_color: defaults::ON_SURFACE_VARIANT,
            placeholder_color: defaults::ON_SURFACE_VARIANT,
            empty_text_color: defaults::ON_SURFACE_VARIANT,
            text_style: defaults::BODY_MEDIUM,
            placeholder_text: ArcStr::from("Search..."),
            empty_text: ArcStr::from("No results"),
            height: Length::px(38.0),
            padding_x: Length::px(12.0),
        }
    }
}

/// Helper that creates a styled [`MasonryLabel`] pod.
fn make_label(text: ArcStr, style: TextStyle, color: Color) -> WidgetPod<MasonryLabel> {
    let label = MasonryLabel::new(text)
        .with_style(StyleProperty::FontSize(style.font_size))
        .with_style(StyleProperty::FontWeight(style.font_weight))
        .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
            style.line_height,
        )))
        .with_style(StyleProperty::LetterSpacing(style.letter_spacing));
    NewWidget::new(label)
        .with_props(ContentColor::new(color))
        .to_pod()
}

/// Normalizes selected indices: removes out-of-bounds entries, sorts, and
/// deduplicates. In single-select mode keeps at most the first valid index.
fn normalize_selected(selected: Vec<usize>, options_len: usize, multiple: bool) -> Vec<usize> {
    let mut normalized: Vec<usize> = selected
        .into_iter()
        .filter(|&index| index < options_len)
        .collect();
    normalized.sort_unstable();
    normalized.dedup();
    if !multiple {
        normalized.truncate(1);
    }
    normalized
}

/// Computes the indices of options matching `query` (case-insensitive substring).
fn filter_options(options: &[ArcStr], query: &str) -> Vec<usize> {
    if query.is_empty() {
        return (0..options.len()).collect();
    }
    let needle = query.to_lowercase();
    options
        .iter()
        .enumerate()
        .filter(|(_, option)| option.to_lowercase().contains(&needle))
        .map(|(index, _)| index)
        .collect()
}

/// Draws a small centered `x` clear glyph inside `center`.
fn paint_clear_x(painter: &mut Painter<'_>, center: Point, half: f64, color: Color) {
    if color.components[3] <= 0.0 || half <= 0.0 {
        return;
    }
    let stroke = Stroke {
        width: GLYPH_STROKE_WIDTH,
        start_cap: Cap::Round,
        end_cap: Cap::Round,
        ..Default::default()
    };
    painter
        .stroke(
            Line::new(
                (center.x - half, center.y - half),
                (center.x + half, center.y + half),
            ),
            &stroke,
            color,
        )
        .draw();
    painter
        .stroke(
            Line::new(
                (center.x - half, center.y + half),
                (center.x + half, center.y - half),
            ),
            &stroke,
            color,
        )
        .draw();
}

/// Draws a small checkmark inside `rect`.
fn paint_checkmark(painter: &mut Painter<'_>, rect: Rect, color: Color) {
    if color.components[3] <= 0.0 {
        return;
    }
    let mut path = BezPath::new();
    path.move_to((
        rect.x0 + 0.22 * rect.width(),
        rect.y0 + 0.52 * rect.height(),
    ));
    path.line_to((
        rect.x0 + 0.44 * rect.width(),
        rect.y0 + 0.74 * rect.height(),
    ));
    path.line_to((
        rect.x0 + 0.80 * rect.width(),
        rect.y0 + 0.28 * rect.height(),
    ));
    let stroke = Stroke {
        width: GLYPH_STROKE_WIDTH,
        join: Join::Round,
        start_cap: Cap::Round,
        end_cap: Cap::Round,
        ..Default::default()
    };
    painter.stroke(path, &stroke, color).draw();
}

/// A single option row inside a [`ComboboxList`].
struct ComboboxItem {
    label: WidgetPod<MasonryLabel>,
    colors: SelectorItemColors,
    check_color: Color,
    multiple: bool,
    selected: bool,
    highlighted: bool,
    height: Length,
    padding_x: Length,
    corner_radius: Length,
}

impl ComboboxItem {
    fn new(
        text: ArcStr,
        multiple: bool,
        selected: bool,
        highlighted: bool,
        check_color: Color,
        style: &SelectorMenuStyle,
    ) -> Self {
        let text_style = style.item_text_style;
        Self {
            label: make_label(text, text_style, text_style.color),
            colors: style.item_colors,
            check_color,
            multiple,
            selected,
            highlighted,
            height: style.item_height,
            padding_x: style.item_padding_x,
            corner_radius: style.item_corner_radius,
        }
    }

    fn background(&self, hovered: bool) -> Color {
        if hovered || self.highlighted {
            self.colors.hovered
        } else if self.selected {
            self.colors.selected
        } else {
            self.colors.background
        }
    }

    fn leading_space(&self) -> f64 {
        if self.multiple {
            CHECK_BOX_SIZE + CHECK_BOX_GAP
        } else {
            0.0
        }
    }

    fn trailing_space(&self) -> f64 {
        if self.multiple {
            0.0
        } else {
            CHECK_BOX_SIZE + CHECK_BOX_GAP
        }
    }
}

impl Widget for ComboboxItem {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if let PointerEvent::Down(PointerButtonEvent {
            button: None | Some(PointerButton::Primary),
            ..
        }) = event
        {
            ctx.capture_pointer();
            ctx.request_pre_paint();
        }
    }

    fn on_text_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &TextEvent,
    ) {
    }

    fn on_access_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &AccessEvent,
    ) {
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::HoveredChanged(_) | Update::ActiveChanged(_)) {
            ctx.request_pre_paint();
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
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        match axis {
            Axis::Horizontal => {
                let extra = Length::px(
                    self.padding_x.get() * 2.0 + self.leading_space() + self.trailing_space(),
                );
                let label = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| length.saturating_sub(extra)),
                );
                label.saturating_add(extra)
            }
            Axis::Vertical => self.height,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let pad_x = self.padding_x.get();
        let leading = self.leading_space();
        let trailing = self.trailing_space();
        let inner_width = (size.width - pad_x * 2.0 - leading - trailing).max(0.0);
        let label_space = Size::new(inner_width, size.height);
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        ctx.run_layout(&mut self.label, label_size);
        let label_origin = Point::new(
            pad_x + leading,
            ((size.height - label_size.height) * 0.5).max(0.0),
        );
        ctx.place_child(&mut self.label, label_origin);
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        let color = self.background(ctx.is_hovered());
        if color.components[3] > 0.0 {
            let shape = rect.to_rounded_rect(self.corner_radius.get().max(0.0));
            painter.fill(shape, color).draw();
        }

        let pad_x = self.padding_x.get();
        let cy = rect.y0 + rect.height() * 0.5;
        if self.multiple {
            let box_rect = Rect::new(
                rect.x0 + pad_x,
                cy - CHECK_BOX_SIZE * 0.5,
                rect.x0 + pad_x + CHECK_BOX_SIZE,
                cy + CHECK_BOX_SIZE * 0.5,
            );
            let inset = 0.75;
            let border_rect = box_rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((CHECK_BOX_RADIUS - inset).max(0.0));
            let border_color = if self.selected {
                self.check_color
            } else {
                defaults::OUTLINE
            };
            if border_color.components[3] > 0.0 {
                painter
                    .stroke(border_shape, &Stroke::new(1.5), border_color)
                    .draw();
            }
            if self.selected {
                paint_checkmark(painter, box_rect, self.check_color);
            }
        } else if self.selected {
            let check_rect = Rect::new(
                rect.x1 - pad_x - CHECK_BOX_SIZE,
                cy - CHECK_BOX_SIZE * 0.5,
                rect.x1 - pad_x,
                cy + CHECK_BOX_SIZE * 0.5,
            );
            paint_checkmark(painter, check_rect, self.check_color);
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
        Role::ListBoxOption
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.add_action(AccessAction::Click);
        node.set_selected(self.selected);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }
}

/// The search input row hosted at the top of a searchable [`ComboboxPanel`].
///
/// It forwards typing, paste, backspace, and navigation keys back to the owning
/// [`Combobox`] via `mutate_later`, so the overlay subwindow never emits
/// stray `TextAction`s into the Xilem view tree.
struct ComboboxSearchBar {
    creator: WidgetId,
    label: WidgetPod<MasonryLabel>,
    query: String,
    label_size: Size,
    style: ComboboxSearchStyle,
}

impl ComboboxSearchBar {
    fn new(creator: WidgetId, query: String, style: ComboboxSearchStyle) -> Self {
        let (text, color) = if query.is_empty() {
            (style.placeholder_text.clone(), style.placeholder_color)
        } else {
            (ArcStr::from(query.as_str()), style.text_style.color)
        };
        Self {
            creator,
            label: make_label(text, style.text_style, color),
            query,
            label_size: Size::ZERO,
            style,
        }
    }

    fn set_query(this: &mut WidgetMut<'_, Self>, query: String) {
        if this.widget.query == query {
            return;
        }
        this.widget.query = query;
        let (text, color) = if this.widget.query.is_empty() {
            (
                this.widget.style.placeholder_text.clone(),
                this.widget.style.placeholder_color,
            )
        } else {
            (
                ArcStr::from(this.widget.query.as_str()),
                this.widget.style.text_style.color,
            )
        };
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                MasonryLabel::set_text(&mut label, text);
                label.insert_prop(ContentColor::new(color));
            });
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    fn clear_zone_rect(&self, border_box: Rect) -> Rect {
        let right = (border_box.x1 - self.style.padding_x.get()).max(border_box.x0);
        let left = (right - SEARCH_CLEAR_SPACE).max(border_box.x0);
        Rect::new(left, border_box.y0, border_box.x1, border_box.y1)
    }
}

impl Widget for ComboboxSearchBar {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let PointerEvent::Down(PointerButtonEvent {
            button: None | Some(PointerButton::Primary),
            state,
            ..
        }) = event
        else {
            return;
        };

        let local_pos = ctx.local_position(state.position);
        if !self.query.is_empty() && self.clear_zone_rect(ctx.border_box()).contains(local_pos) {
            ctx.mutate_later(self.creator, |mut combobox| {
                let mut combobox = combobox.downcast::<Combobox>();
                Combobox::set_query_mut(&mut combobox, String::new());
            });
        }
        ctx.request_focus();
        ctx.request_pre_paint();
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        match event {
            TextEvent::Keyboard(key_event) => {
                let is_down = key_event.state == KeyState::Down;
                let is_up = key_event.state == KeyState::Up;
                let action_mod = key_event.modifiers.ctrl() || key_event.modifiers.meta();

                match &key_event.key {
                    // Let Escape bubble to Overlay so it dismisses the dropdown.
                    Key::Named(NamedKey::Escape) => return,
                    Key::Named(NamedKey::ArrowDown) if is_down => {
                        ctx.mutate_later(self.creator, |mut combobox| {
                            let mut combobox = combobox.downcast::<Combobox>();
                            Combobox::highlight_offset_mut(&mut combobox, 1);
                        });
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::ArrowUp) if is_down => {
                        ctx.mutate_later(self.creator, |mut combobox| {
                            let mut combobox = combobox.downcast::<Combobox>();
                            Combobox::highlight_offset_mut(&mut combobox, -1);
                        });
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::Home) if is_down => {
                        ctx.mutate_later(self.creator, |mut combobox| {
                            let mut combobox = combobox.downcast::<Combobox>();
                            Combobox::highlight_edge_mut(&mut combobox, false);
                        });
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::End) if is_down => {
                        ctx.mutate_later(self.creator, |mut combobox| {
                            let mut combobox = combobox.downcast::<Combobox>();
                            Combobox::highlight_edge_mut(&mut combobox, true);
                        });
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::Enter) if is_up => {
                        ctx.mutate_later(self.creator, |mut combobox| {
                            let mut combobox = combobox.downcast::<Combobox>();
                            Combobox::activate_highlighted_mut(&mut combobox);
                        });
                        ctx.set_handled();
                    }
                    Key::Named(NamedKey::Backspace) if is_down => {
                        ctx.mutate_later(self.creator, |mut combobox| {
                            let mut combobox = combobox.downcast::<Combobox>();
                            let mut next = combobox.widget.query.clone();
                            next.pop();
                            Combobox::set_query_mut(&mut combobox, next);
                        });
                        ctx.set_handled();
                    }
                    Key::Character(text) if is_down && !action_mod => {
                        let text = text.to_string();
                        ctx.mutate_later(self.creator, move |mut combobox| {
                            let mut combobox = combobox.downcast::<Combobox>();
                            let mut next = combobox.widget.query.clone();
                            next.push_str(&text);
                            Combobox::set_query_mut(&mut combobox, next);
                        });
                        ctx.set_handled();
                    }
                    _ => {}
                }
            }
            TextEvent::Ime(Ime::Commit(text)) => {
                let text = text.clone();
                ctx.mutate_later(self.creator, move |mut combobox| {
                    let mut combobox = combobox.downcast::<Combobox>();
                    let mut next = combobox.widget.query.clone();
                    next.push_str(&text);
                    Combobox::set_query_mut(&mut combobox, next);
                });
                ctx.set_handled();
            }
            TextEvent::ClipboardPaste(text) => {
                let text = text.replace(['\n', '\r'], "");
                if !text.is_empty() {
                    ctx.mutate_later(self.creator, move |mut combobox| {
                        let mut combobox = combobox.downcast::<Combobox>();
                        let mut next = combobox.widget.query.clone();
                        next.push_str(&text);
                        Combobox::set_query_mut(&mut combobox, next);
                    });
                    ctx.set_handled();
                }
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
        if matches!(event, Update::FocusChanged(_) | Update::HoveredChanged(_)) {
            ctx.request_pre_paint();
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
        match axis {
            Axis::Horizontal => {
                let extra = Length::px(
                    self.style.padding_x.get() * 2.0 + SEARCH_ICON_SPACE + SEARCH_CLEAR_SPACE,
                );
                let context_size = LayoutSize::maybe(axis.cross(), cross_length);
                let label = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| length.saturating_sub(extra)),
                );
                label.saturating_add(extra)
            }
            Axis::Vertical => self.style.height,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let pad_x = self.style.padding_x.get();
        let clear_space = if self.query.is_empty() {
            0.0
        } else {
            SEARCH_CLEAR_SPACE
        };
        let label_width = (size.width - pad_x * 2.0 - SEARCH_ICON_SPACE - clear_space).max(0.0);
        let label_space = Size::new(label_width, size.height);
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        self.label_size = label_size;
        ctx.run_layout(&mut self.label, label_size);
        let label_origin = Point::new(
            pad_x + SEARCH_ICON_SPACE,
            ((size.height - label_size.height) * 0.5).max(0.0),
        );
        ctx.place_child(&mut self.label, label_origin);
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        if self.style.background.components[3] > 0.0 {
            painter.fill(rect, self.style.background).draw();
        }

        // Magnifying glass search icon.
        let pad_x = self.style.padding_x.get();
        let cy = rect.y0 + rect.height() * 0.5;
        let icon_color = self.style.icon_color;
        if icon_color.components[3] > 0.0 {
            let cx = rect.x0 + pad_x + 7.0;
            let r = 5.0;
            let stroke = Stroke {
                width: GLYPH_STROKE_WIDTH,
                start_cap: Cap::Round,
                end_cap: Cap::Round,
                ..Default::default()
            };
            painter
                .stroke(Circle::new((cx, cy - 1.0), r), &stroke, icon_color)
                .draw();
            painter
                .stroke(
                    Line::new((cx + 3.6, cy + 2.6), (cx + 7.0, cy + 6.0)),
                    &stroke,
                    icon_color,
                )
                .draw();
        }

        // Caret when the search bar itself holds focus.
        if ctx.is_focus_target() && self.style.text_style.color.components[3] > 0.0 {
            let caret_x = if self.query.is_empty() {
                rect.x0 + pad_x + SEARCH_ICON_SPACE
            } else {
                (rect.x0 + pad_x + SEARCH_ICON_SPACE + self.label_size.width + 1.0)
                    .min(rect.x1 - pad_x - SEARCH_CLEAR_SPACE)
            };
            let caret_half = (self.style.text_style.font_size as f64 * 0.55).max(6.0);
            painter
                .stroke(
                    Line::new((caret_x, cy - caret_half), (caret_x, cy + caret_half)),
                    &Stroke::new(1.5),
                    self.style.text_style.color,
                )
                .draw();
        }

        // Trailing clear button when query is non-empty.
        if !self.query.is_empty() {
            let center = Point::new(rect.x1 - pad_x - SEARCH_CLEAR_SPACE * 0.5, cy);
            paint_clear_x(painter, center, 4.0, icon_color);
        }

        // Bottom divider separating search bar from options list.
        if self.style.divider.components[3] > 0.0 {
            let y = rect.y1 - 0.5;
            painter
                .stroke(
                    Line::new((rect.x0, y), (rect.x1, y)),
                    &Stroke::new(1.0),
                    self.style.divider,
                )
                .draw();
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        let local = ctx.to_local(pos);
        if !self.query.is_empty() && self.clear_zone_rect(ctx.border_box()).contains(local) {
            CursorIcon::Pointer
        } else {
            CursorIcon::Text
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::SearchInput
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_value(self.query.clone());
        node.set_placeholder(self.style.placeholder_text.to_string());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accepts_text_input(&self) -> bool {
        true
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }
}

/// The filterable list of option rows inside a [`ComboboxPanel`].
struct ComboboxList {
    creator: WidgetId,
    children: Vec<WidgetPod<ComboboxItem>>,
    visible: Vec<bool>,
    empty_label: WidgetPod<MasonryLabel>,
    style: SelectorMenuStyle,
    multiple: bool,
}

impl ComboboxList {
    fn new(
        creator: WidgetId,
        style: SelectorMenuStyle,
        search_style: &ComboboxSearchStyle,
        multiple: bool,
    ) -> Self {
        let empty_label = make_label(
            search_style.empty_text.clone(),
            style.item_text_style,
            search_style.empty_text_color,
        );
        Self {
            creator,
            children: Vec::new(),
            visible: Vec::new(),
            empty_label,
            style,
            multiple,
        }
    }

    fn with_item(mut self, item: ComboboxItem, visible: bool) -> Self {
        self.children.push(WidgetPod::new(item));
        self.visible.push(visible);
        self
    }

    fn has_visible(&self) -> bool {
        self.visible.iter().any(|&v| v)
    }

    fn set_highlight(this: &mut WidgetMut<'_, Self>, index: Option<usize>) {
        for (i, child) in this.widget.children.iter_mut().enumerate() {
            let mut item = this.ctx.get_mut(child);
            let highlighted = Some(i) == index;
            if item.widget.highlighted != highlighted {
                item.widget.highlighted = highlighted;
                item.ctx.request_pre_paint();
            }
        }
    }

    fn set_selected(this: &mut WidgetMut<'_, Self>, selected: Vec<usize>) {
        for (i, child) in this.widget.children.iter_mut().enumerate() {
            let mut item = this.ctx.get_mut(child);
            let is_selected = selected.binary_search(&i).is_ok();
            if item.widget.selected != is_selected {
                item.widget.selected = is_selected;
                item.ctx.request_pre_paint();
                item.ctx.request_accessibility_update();
            }
        }
    }

    fn set_visible(this: &mut WidgetMut<'_, Self>, visible: Vec<bool>) {
        if this.widget.visible == visible {
            return;
        }
        this.widget.visible = visible;
        this.ctx.request_layout();
        this.ctx.request_render();
        this.ctx.request_accessibility_update();
    }
}

impl Widget for ComboboxList {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if !matches!(
            event,
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                ..
            })
        ) {
            return;
        }

        let clicked_id = ctx.target();
        let Some(index) = self
            .children
            .iter()
            .position(|child| child.id() == clicked_id)
        else {
            return;
        };
        if !self.visible.get(index).copied().unwrap_or(false) {
            return;
        }

        ctx.mutate_later(self.creator, move |mut combobox| {
            let mut combobox = combobox.downcast::<Combobox>();
            if !combobox.widget.open_state.get() {
                return;
            }
            Combobox::pick_index_mut(&mut combobox, index);
        });
    }

    fn on_access_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &AccessEvent,
    ) {
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in &mut self.children {
            ctx.register_child(child);
        }
        ctx.register_child(&mut self.empty_label);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let padding = Length::px(self.style.padding.get() * 2.0);
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        let auto_length = len_req.into();
        let has_visible = self.has_visible();

        match axis {
            Axis::Horizontal => {
                if !has_visible {
                    let empty = ctx.compute_length(
                        &mut self.empty_label,
                        auto_length,
                        context_size,
                        axis,
                        cross_length,
                    );
                    return empty
                        .saturating_add(padding)
                        .saturating_add(Length::px(self.style.item_padding_x.get() * 2.0));
                }
                let mut max = Length::ZERO;
                for (i, child) in self.children.iter_mut().enumerate() {
                    if !self.visible.get(i).copied().unwrap_or(false) {
                        continue;
                    }
                    let length =
                        ctx.compute_length(child, auto_length, context_size, axis, cross_length);
                    max = max.max(length);
                }
                max.saturating_add(padding)
            }
            Axis::Vertical => {
                if !has_visible {
                    return self.style.item_height.saturating_add(padding);
                }
                let mut total = Length::ZERO;
                for (i, child) in self.children.iter_mut().enumerate() {
                    if !self.visible.get(i).copied().unwrap_or(false) {
                        continue;
                    }
                    total = total.saturating_add(ctx.compute_length(
                        child,
                        auto_length,
                        context_size,
                        axis,
                        cross_length,
                    ));
                }
                total.saturating_add(padding)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let padding = self.style.padding.get();
        let inner_width = (size.width - padding * 2.0).max(0.0);
        let has_visible = self.has_visible();
        let mut y = padding;

        for (i, child) in self.children.iter_mut().enumerate() {
            let visible = self.visible.get(i).copied().unwrap_or(false);
            ctx.set_stashed(child, !visible);
            if !visible {
                continue;
            }
            let child_size = ctx.compute_size(
                child,
                SizeDef::new(
                    LenDef::Fixed(Length::px(inner_width)),
                    LenDef::Fixed(self.style.item_height),
                ),
                size.into(),
            );
            ctx.run_layout(child, child_size);
            ctx.place_child(child, Point::new(padding, y));
            y += child_size.height;
        }

        ctx.set_stashed(&mut self.empty_label, has_visible);
        if !has_visible {
            let pad_x = self.style.item_padding_x.get();
            let space = Size::new(
                (inner_width - pad_x * 2.0).max(0.0),
                self.style.item_height.get(),
            );
            let label_size =
                ctx.compute_size(&mut self.empty_label, SizeDef::fit(space), space.into());
            ctx.run_layout(&mut self.empty_label, label_size);
            let label_y =
                padding + ((self.style.item_height.get() - label_size.height) * 0.5).max(0.0);
            ctx.place_child(&mut self.empty_label, Point::new(padding + pad_x, label_y));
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
        Role::ListBox
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.multiple {
            node.set_multiselectable();
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids: ChildrenIds = self.children.iter().map(|child| child.id()).collect();
        ids.push(self.empty_label.id());
        ids
    }
}

/// The floating panel hosted inside the [`Overlay`] subwindow.
///
/// Paints the menu background and border, and stacks the optional search bar
/// above the scrollable option list.
struct ComboboxPanel {
    search: Option<WidgetPod<ComboboxSearchBar>>,
    list_area: WidgetPod<dyn Widget>,
    style: SelectorMenuStyle,
    search_height: Length,
    width: Length,
}

impl ComboboxPanel {
    fn new(
        search: Option<NewWidget<ComboboxSearchBar>>,
        list_area: NewWidget<dyn Widget>,
        style: SelectorMenuStyle,
        search_height: Length,
        width: Length,
    ) -> Self {
        Self {
            search: search.map(NewWidget::to_pod),
            list_area: list_area.to_pod(),
            style,
            search_height,
            width,
        }
    }
}

impl Widget for ComboboxPanel {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        if let Some(search) = &mut self.search {
            ctx.register_child(search);
        }
        ctx.register_child(&mut self.list_area);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        let auto_length = len_req.into();
        match axis {
            Axis::Horizontal => {
                let mut max = self.width;
                if let Some(search) = &mut self.search {
                    max = max.max(ctx.compute_length(
                        search,
                        auto_length,
                        context_size,
                        axis,
                        cross_length,
                    ));
                }
                let list = ctx.compute_length(
                    &mut self.list_area,
                    auto_length,
                    context_size,
                    axis,
                    cross_length,
                );
                max.max(list)
            }
            Axis::Vertical => {
                let search_h = if self.search.is_some() {
                    self.search_height
                } else {
                    Length::ZERO
                };
                let list_h = ctx.compute_length(
                    &mut self.list_area,
                    auto_length,
                    context_size,
                    axis,
                    cross_length,
                );
                search_h.saturating_add(list_h)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let mut y = 0.0;
        if let Some(search) = &mut self.search {
            let search_size = Size::new(size.width, self.search_height.get().min(size.height));
            ctx.run_layout(search, search_size);
            ctx.place_child(search, Point::ORIGIN);
            y = search_size.height;
        }
        let list_size = Size::new(size.width, (size.height - y).max(0.0));
        ctx.run_layout(&mut self.list_area, list_size);
        ctx.place_child(&mut self.list_area, Point::new(0.0, y));
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        let corner_radius = self.style.corner_radius.get().max(0.0);
        let shape = rect.to_rounded_rect(corner_radius);
        if self.style.background.components[3] > 0.0 {
            painter.fill(shape, self.style.background).draw();
        }
        let border_width = self.style.border_width.get();
        if border_width > 0.0 && self.style.border.components[3] > 0.0 {
            let inset = border_width * 0.5;
            let border_rect = rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((corner_radius - inset).max(0.0));
            painter
                .stroke(border_shape, &Stroke::new(border_width), self.style.border)
                .draw();
        }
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

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = ChildrenIds::new();
        if let Some(search) = &self.search {
            ids.push(search.id());
        }
        ids.push(self.list_area.id());
        ids
    }
}

/// A dropdown combobox supporting single or multiple selection and live search.
///
/// The widget paints the same trigger chrome as [`Selector`](crate::widgets::Selector)
/// (background, border, focus ring, chevron, and optional clear button) and
/// opens a panel inside an [`Overlay`] subwindow. In `multiple` mode, picking
/// an option toggles it and keeps the panel open; in single-select mode,
/// picking an option selects it and closes the panel.
///
/// When `searchable` is enabled (the default), a search bar appears at the top
/// of the panel and filters options by case-insensitive substring match.
///
/// The widget is controlled: `selected` is supplied by the parent and does not
/// change until the parent updates it through [`Combobox::set_selected`] or
/// [`Combobox::set_options`].
pub struct Combobox {
    label: WidgetPod<MasonryLabel>,
    options: Vec<ArcStr>,
    selected: Vec<usize>,
    multiple: bool,
    searchable: bool,
    clearable: bool,
    placeholder_text: Option<ArcStr>,
    colors: TextInputStateColors,
    text_color: Color,
    disabled_text_color: Color,
    placeholder_color: Color,
    check_color: Color,
    corner_radius: Length,
    border_width: Length,
    min_height: Length,
    padding: Padding,
    chevron_space: Length,
    chevron_size: Length,
    clear_zone: Length,
    focus_ring: FocusRing,
    disabled: bool,
    menu_style: SelectorMenuStyle,
    search_style: ComboboxSearchStyle,
    anchor_size: Size,
    open_state: SharedOpenState,
    shared_anchor: SharedAnchorGeometry,
    /// Current search query while the panel is open.
    query: String,
    /// Original option indices matching `query`.
    filtered: Vec<usize>,
    /// Keyboard-highlighted original option index while the panel is open.
    highlighted: Option<usize>,
    /// Ids of widgets inside the overlay subwindow, used to push updates.
    list_id: Option<WidgetId>,
    search_bar_id: Option<WidgetId>,
    scroll_area_id: Option<WidgetId>,
    /// Buffer for type-to-select when `searchable` is disabled.
    typeahead: String,
    typeahead_at: Option<Instant>,
}

impl Combobox {
    /// Creates a combobox field with a label child.
    pub fn new(
        label: NewWidget<MasonryLabel>,
        options: Vec<ArcStr>,
        selected: Vec<usize>,
        colors: TextInputStateColors,
    ) -> Self {
        let filtered = (0..options.len()).collect();
        let selected = normalize_selected(selected, options.len(), false);
        Self {
            label: label.to_pod(),
            options,
            selected,
            multiple: false,
            searchable: true,
            clearable: false,
            placeholder_text: None,
            colors,
            text_color: defaults::ON_SURFACE,
            disabled_text_color: defaults::ON_SURFACE_VARIANT,
            placeholder_color: defaults::ON_SURFACE_VARIANT,
            check_color: defaults::PRIMARY,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            min_height: Length::px(40.0),
            padding: Padding::ZERO,
            chevron_space: Length::px(24.0),
            chevron_size: Length::px(10.0),
            clear_zone: Length::px(24.0),
            focus_ring: FocusRing::default(),
            disabled: false,
            menu_style: SelectorMenuStyle::default(),
            search_style: ComboboxSearchStyle::default(),
            anchor_size: Size::ZERO,
            open_state: SharedOpenState::new(),
            shared_anchor: SharedAnchorGeometry::new(Size::ZERO),
            query: String::new(),
            filtered,
            highlighted: None,
            list_id: None,
            search_bar_id: None,
            scroll_area_id: None,
            typeahead: String::new(),
            typeahead_at: None,
        }
    }

    /// Enables or disables multiple selection.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        if !multiple {
            self.selected.truncate(1);
        }
        self
    }

    /// Enables or disables the search bar inside the dropdown panel.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// Shows a trailing clear button in the trigger field when non-empty.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Sets the placeholder shown when no option is selected.
    pub fn placeholder(mut self, text: impl Into<ArcStr>) -> Self {
        self.placeholder_text = Some(text.into());
        self
    }

    /// Sets the text colors: selected text, disabled selected text, and
    /// placeholder text.
    pub fn text_colors(mut self, text: Color, disabled: Color, placeholder: Color) -> Self {
        self.text_color = text;
        self.disabled_text_color = disabled;
        self.placeholder_color = placeholder;
        self
    }

    /// Sets the checkmark color used for selected rows in the dropdown list.
    pub fn check_color(mut self, color: Color) -> Self {
        self.check_color = color;
        self
    }

    /// Sets the field metrics: corner radius, border width, minimum height,
    /// and inner padding.
    pub fn metrics(
        mut self,
        corner_radius: Length,
        border_width: Length,
        min_height: Length,
        padding: Padding,
    ) -> Self {
        self.corner_radius = corner_radius;
        self.border_width = border_width;
        self.min_height = min_height;
        self.padding = padding;
        self
    }

    /// Sets the space reserved for the chevron and its size.
    pub fn chevron(mut self, space: Length, size: Length) -> Self {
        self.chevron_space = space;
        self.chevron_size = size;
        self
    }

    /// Sets the width reserved for the optional trailing clear button.
    pub fn clear_zone(mut self, zone: Length) -> Self {
        self.clear_zone = zone;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the combobox is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the dropdown menu style.
    pub fn menu_style(mut self, style: SelectorMenuStyle) -> Self {
        self.menu_style = style;
        self
    }

    /// Sets the search bar and empty-state style.
    pub fn search_style(mut self, style: ComboboxSearchStyle) -> Self {
        self.search_style = style;
        self
    }

    // --- MARK: WIDGETMUT

    /// Replaces the option list and selected indices.
    ///
    /// If `options` is unchanged, the open panel and search query are
    /// preserved and only the selected indicators are updated (so toggling
    /// options in multi-select mode never closes the menu). If `options`
    /// changed, any attached overlay subwindow is dropped and rebuilt on next
    /// open.
    pub fn set_options(this: &mut WidgetMut<'_, Self>, options: Vec<ArcStr>, selected: Vec<usize>) {
        if this.widget.options == options {
            Self::set_selected(this, selected);
            return;
        }
        Self::drop_overlay(this);
        this.widget.query.clear();
        this.widget.filtered = (0..options.len()).collect();
        this.widget.highlighted = None;
        this.widget.selected = normalize_selected(selected, options.len(), this.widget.multiple);
        this.widget.options = options;
        Self::sync_label_mut(this);
        this.ctx.request_layout();
        this.ctx.request_accessibility_update();
    }

    /// Updates the selected indices without closing an open menu.
    pub fn set_selected(this: &mut WidgetMut<'_, Self>, selected: Vec<usize>) {
        let normalized =
            normalize_selected(selected, this.widget.options.len(), this.widget.multiple);
        if this.widget.selected == normalized {
            return;
        }
        this.widget.selected = normalized.clone();
        if let Some(list_id) = this.widget.list_id {
            this.ctx.mutate_later(list_id, move |mut list| {
                let mut list = list.downcast::<ComboboxList>();
                ComboboxList::set_selected(&mut list, normalized);
            });
        }
        Self::sync_label_mut(this);
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    /// Sets whether multiple selection is enabled.
    pub fn set_multiple(this: &mut WidgetMut<'_, Self>, multiple: bool) {
        if this.widget.multiple == multiple {
            return;
        }
        this.widget.multiple = multiple;
        if !multiple {
            this.widget.selected.truncate(1);
        }
        Self::drop_overlay(this);
        Self::sync_label_mut(this);
        this.ctx.request_accessibility_update();
    }

    /// Sets whether the search bar is shown inside the dropdown panel.
    pub fn set_searchable(this: &mut WidgetMut<'_, Self>, searchable: bool) {
        if this.widget.searchable == searchable {
            return;
        }
        this.widget.searchable = searchable;
        this.widget.query.clear();
        this.widget.filtered = (0..this.widget.options.len()).collect();
        Self::drop_overlay(this);
    }

    /// Sets whether the trailing clear button is shown when non-empty.
    pub fn set_clearable(this: &mut WidgetMut<'_, Self>, clearable: bool) {
        if this.widget.clearable != clearable {
            this.widget.clearable = clearable;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the placeholder shown when no option is selected.
    pub fn set_placeholder(this: &mut WidgetMut<'_, Self>, text: Option<ArcStr>) {
        if this.widget.placeholder_text != text {
            this.widget.placeholder_text = text;
            if this.widget.selected.is_empty() {
                Self::sync_label_mut(this);
            }
            this.ctx.request_accessibility_update();
        }
    }

    /// Sets whether the combobox is disabled.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            if disabled {
                Self::close_menu_mut(this);
            }
            this.ctx.set_disabled(disabled);
            Self::sync_label_mut(this);
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
            this.ctx.request_cursor_icon_change();
            this.ctx.request_accessibility_update();
        }
    }

    /// Sets the field colors for each interaction state.
    pub fn set_state_colors(this: &mut WidgetMut<'_, Self>, colors: TextInputStateColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the text colors: selected text, disabled selected text, and
    /// placeholder text.
    pub fn set_text_colors(
        this: &mut WidgetMut<'_, Self>,
        text: Color,
        disabled: Color,
        placeholder: Color,
    ) {
        let widget = &mut this.widget;
        if widget.text_color != text
            || widget.disabled_text_color != disabled
            || widget.placeholder_color != placeholder
        {
            widget.text_color = text;
            widget.disabled_text_color = disabled;
            widget.placeholder_color = placeholder;
            Self::sync_label_mut(this);
        }
    }

    /// Sets the checkmark color used for selected rows.
    pub fn set_check_color(this: &mut WidgetMut<'_, Self>, color: Color) {
        if this.widget.check_color != color {
            this.widget.check_color = color;
            if !this.widget.open_state.get() {
                Self::drop_overlay(this);
            }
        }
    }

    /// Sets the field metrics: corner radius, border width, minimum height,
    /// and inner padding.
    pub fn set_metrics(
        this: &mut WidgetMut<'_, Self>,
        corner_radius: Length,
        border_width: Length,
        min_height: Length,
        padding: Padding,
    ) {
        let widget = &mut this.widget;
        if widget.corner_radius != corner_radius
            || widget.border_width != border_width
            || widget.min_height != min_height
            || widget.padding != padding
        {
            widget.corner_radius = corner_radius;
            widget.border_width = border_width;
            widget.min_height = min_height;
            widget.padding = padding;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the space reserved for the chevron and its size.
    pub fn set_chevron(this: &mut WidgetMut<'_, Self>, space: Length, size: Length) {
        let widget = &mut this.widget;
        if widget.chevron_space != space || widget.chevron_size != size {
            widget.chevron_space = space;
            widget.chevron_size = size;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the width reserved for the optional trailing clear button.
    pub fn set_clear_zone(this: &mut WidgetMut<'_, Self>, zone: Length) {
        if this.widget.clear_zone != zone {
            this.widget.clear_zone = zone;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the focus ring style.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring != focus_ring {
            this.widget.focus_ring = focus_ring;
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the dropdown menu style used by panels opened afterwards.
    pub fn set_menu_style(this: &mut WidgetMut<'_, Self>, style: SelectorMenuStyle) {
        if this.widget.menu_style != style {
            this.widget.menu_style = style;
            if !this.widget.open_state.get() {
                Self::drop_overlay(this);
            }
        }
    }

    /// Sets the search bar and empty-state style used by panels opened afterwards.
    pub fn set_search_style(this: &mut WidgetMut<'_, Self>, style: ComboboxSearchStyle) {
        if this.widget.search_style != style {
            this.widget.search_style = style;
            if !this.widget.open_state.get() {
                Self::drop_overlay(this);
            }
        }
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, MasonryLabel> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    /// Returns the currently selected option indices.
    pub fn selected(&self) -> &[usize] {
        &self.selected
    }

    /// Returns the current search query.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Returns the original option indices matching the current search query.
    pub fn filtered_indices(&self) -> &[usize] {
        &self.filtered
    }

    /// Returns whether the dropdown panel is currently open.
    pub fn is_open(this: &WidgetMut<'_, Self>) -> bool {
        this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some()
    }

    // --- MARK: INTERNAL HELPERS

    fn drop_overlay(this: &mut WidgetMut<'_, Self>) {
        if let Some(overlay) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.remove_subwindow(overlay);
        }
        this.widget.open_state.set(false);
        this.widget.list_id = None;
        this.widget.search_bar_id = None;
        this.widget.scroll_area_id = None;
    }

    fn shows_clear_button(&self, is_disabled: bool) -> bool {
        self.clearable
            && !self.selected.is_empty()
            && !self.disabled
            && !is_disabled
            && self.clear_zone.get() > 0.0
    }

    fn clear_button_rect(&self, border_box: Rect) -> Rect {
        let right = (border_box.x1 - self.padding.right.get() - self.chevron_space.get())
            .max(border_box.x0);
        let left = (right - self.clear_zone.get()).max(border_box.x0);
        Rect::new(left, border_box.y0, right, border_box.y1)
    }

    fn display_text(&self) -> Option<ArcStr> {
        if self.selected.is_empty() {
            return None;
        }
        if self.selected.len() == 1 {
            return self.options.get(self.selected[0]).cloned();
        }
        let joined: Vec<&str> = self
            .selected
            .iter()
            .filter_map(|&index| self.options.get(index).map(AsRef::as_ref))
            .collect();
        if joined.is_empty() {
            None
        } else {
            Some(ArcStr::from(joined.join(", ")))
        }
    }

    fn label_content(&self, is_disabled: bool) -> (ArcStr, Color) {
        match self.display_text() {
            Some(text) => {
                let color = if self.disabled || is_disabled {
                    self.disabled_text_color
                } else {
                    self.text_color
                };
                (text, color)
            }
            None => (
                self.placeholder_text.clone().unwrap_or_default(),
                self.placeholder_color,
            ),
        }
    }

    fn sync_label(&mut self, ctx: &mut UpdateCtx<'_>) {
        let (text, color) = self.label_content(ctx.is_disabled());
        ctx.mutate_child_later(&mut self.label, move |mut label| {
            MasonryLabel::set_text(&mut label, text);
            label.insert_prop(ContentColor::new(color));
        });
    }

    fn sync_label_mut(this: &mut WidgetMut<'_, Self>) {
        let (text, color) = this.widget.label_content(this.ctx.is_disabled());
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                MasonryLabel::set_text(&mut label, text);
                label.insert_prop(ContentColor::new(color));
            });
        this.ctx.request_render();
    }

    fn colors(&self, disabled: bool, focused: bool, hovered: bool) -> TextInputColors {
        if disabled {
            self.colors.disabled
        } else if focused {
            self.colors.focused
        } else if hovered {
            self.colors.hovered
        } else {
            self.colors.normal
        }
    }

    fn visible_flags(&self) -> Vec<bool> {
        let mut flags = vec![false; self.options.len()];
        for &index in &self.filtered {
            if let Some(slot) = flags.get_mut(index) {
                *slot = true;
            }
        }
        flags
    }

    fn scroll_target_for(&self, index: usize) -> Option<Rect> {
        let pos = self.filtered.iter().position(|&item| item == index)?;
        let item_height = self.menu_style.item_height.get();
        let padding = self.menu_style.padding.get();
        let top = padding + pos as f64 * item_height;
        Some(Rect::new(0.0, top, 1.0, item_height))
    }

    fn sync_panel_from_event(&self, ctx: &mut EventCtx<'_>) {
        if let Some(search_bar_id) = self.search_bar_id {
            let query = self.query.clone();
            ctx.mutate_later(search_bar_id, move |mut bar| {
                let mut bar = bar.downcast::<ComboboxSearchBar>();
                ComboboxSearchBar::set_query(&mut bar, query);
            });
        }
        if let Some(list_id) = self.list_id {
            let visible = self.visible_flags();
            let highlighted = self.highlighted;
            ctx.mutate_later(list_id, move |mut list| {
                let mut list = list.downcast::<ComboboxList>();
                ComboboxList::set_visible(&mut list, visible);
                ComboboxList::set_highlight(&mut list, highlighted);
            });
        }
        if let (Some(scroll_area_id), Some(target)) = (
            self.scroll_area_id,
            self.highlighted.and_then(|i| self.scroll_target_for(i)),
        ) {
            ctx.mutate_later(scroll_area_id, move |mut area| {
                let mut area = area.downcast::<ScrollArea>();
                ScrollArea::scroll_to_show(&mut area, target);
            });
        }
    }

    fn sync_panel_from_mut(this: &mut WidgetMut<'_, Self>) {
        if let Some(search_bar_id) = this.widget.search_bar_id {
            let query = this.widget.query.clone();
            this.ctx.mutate_later(search_bar_id, move |mut bar| {
                let mut bar = bar.downcast::<ComboboxSearchBar>();
                ComboboxSearchBar::set_query(&mut bar, query);
            });
        }
        if let Some(list_id) = this.widget.list_id {
            let visible = this.widget.visible_flags();
            let highlighted = this.widget.highlighted;
            this.ctx.mutate_later(list_id, move |mut list| {
                let mut list = list.downcast::<ComboboxList>();
                ComboboxList::set_visible(&mut list, visible);
                ComboboxList::set_highlight(&mut list, highlighted);
            });
        }
        if let (Some(scroll_area_id), Some(target)) = (
            this.widget.scroll_area_id,
            this.widget
                .highlighted
                .and_then(|i| this.widget.scroll_target_for(i)),
        ) {
            this.ctx.mutate_later(scroll_area_id, move |mut area| {
                let mut area = area.downcast::<ScrollArea>();
                ScrollArea::scroll_to_show(&mut area, target);
            });
        }
    }

    fn toggle_menu(&mut self, ctx: &mut EventCtx<'_>) {
        if self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some() {
            self.close_menu(ctx);
            return;
        }
        if self.options.is_empty() {
            return;
        }

        self.query.clear();
        self.filtered = (0..self.options.len()).collect();
        self.highlighted = self
            .selected
            .first()
            .copied()
            .or_else(|| self.filtered.first().copied());
        self.typeahead.clear();
        self.typeahead_at = None;

        let position = ctx.to_window(ctx.border_box().origin());
        self.shared_anchor.set_origin(position);
        if let Some(overlay) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(overlay, position);
            self.sync_panel_from_event(ctx);
        } else {
            let overlay = self.build_overlay(ctx.widget_id(), position);
            ctx.create_attached_subwindow(SubwindowType::Other, overlay, position);
        }
        self.open_state.set(true);
        ctx.request_accessibility_update();
    }

    fn close_menu(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.open_state.get() {
            return;
        }
        self.open_state.set(false);
        self.query.clear();
        self.filtered = (0..self.options.len()).collect();
        if let Some(overlay) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(overlay, HIDDEN_OVERLAY_POSITION);
        }
        ctx.request_accessibility_update();
    }

    fn close_menu_mut(this: &mut WidgetMut<'_, Self>) {
        this.widget.open_state.set(false);
        this.widget.query.clear();
        this.widget.filtered = (0..this.widget.options.len()).collect();
        if let Some(overlay) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx
                .reposition_subwindow(overlay, HIDDEN_OVERLAY_POSITION);
        }
        this.ctx.request_accessibility_update();
    }

    fn next_selection_for(&self, index: usize) -> Vec<usize> {
        if !self.multiple {
            return vec![index];
        }
        let mut next = self.selected.clone();
        match next.binary_search(&index) {
            Ok(pos) => {
                next.remove(pos);
            }
            Err(pos) => {
                next.insert(pos, index);
            }
        }
        next
    }

    fn pick_index(&mut self, index: usize, ctx: &mut EventCtx<'_>) {
        if index >= self.options.len() {
            return;
        }
        let next = self.next_selection_for(index);
        ctx.submit_action::<ComboboxChanged>(ComboboxChanged { selected: next });
        if !self.multiple {
            self.close_menu(ctx);
        }
    }

    fn pick_index_mut(this: &mut WidgetMut<'_, Self>, index: usize) {
        if index >= this.widget.options.len() {
            return;
        }
        let next = this.widget.next_selection_for(index);
        this.ctx
            .submit_action::<ComboboxChanged>(ComboboxChanged { selected: next });
        if !this.widget.multiple {
            Self::close_menu_mut(this);
        }
    }

    fn set_query(&mut self, query: String, ctx: &mut EventCtx<'_>) {
        if self.query == query {
            return;
        }
        self.query = query;
        self.filtered = filter_options(&self.options, &self.query);
        self.highlighted = self.filtered.first().copied();
        self.sync_panel_from_event(ctx);
    }

    fn set_query_mut(this: &mut WidgetMut<'_, Self>, query: String) {
        if this.widget.query == query {
            return;
        }
        this.widget.query = query;
        this.widget.filtered = filter_options(&this.widget.options, &this.widget.query);
        this.widget.highlighted = this.widget.filtered.first().copied();
        Self::sync_panel_from_mut(this);
    }

    fn next_highlight_offset(&self, offset: isize) -> Option<usize> {
        let len = self.filtered.len();
        if len == 0 {
            return None;
        }
        let current_pos = self
            .highlighted
            .and_then(|idx| self.filtered.iter().position(|&item| item == idx));
        let next_pos = match current_pos {
            Some(pos) => (pos as isize + offset).rem_euclid(len as isize) as usize,
            None if offset > 0 => 0,
            None => len - 1,
        };
        Some(self.filtered[next_pos])
    }

    fn highlight_offset(&mut self, offset: isize, ctx: &mut EventCtx<'_>) {
        let next = self.next_highlight_offset(offset);
        if self.highlighted != next {
            self.highlighted = next;
            self.sync_panel_from_event(ctx);
        }
    }

    fn highlight_offset_mut(this: &mut WidgetMut<'_, Self>, offset: isize) {
        let next = this.widget.next_highlight_offset(offset);
        if this.widget.highlighted != next {
            this.widget.highlighted = next;
            Self::sync_panel_from_mut(this);
        }
    }

    fn highlight_edge(&mut self, last: bool, ctx: &mut EventCtx<'_>) {
        let next = if last {
            self.filtered.last().copied()
        } else {
            self.filtered.first().copied()
        };
        if self.highlighted != next {
            self.highlighted = next;
            self.sync_panel_from_event(ctx);
        }
    }

    fn highlight_edge_mut(this: &mut WidgetMut<'_, Self>, last: bool) {
        let next = if last {
            this.widget.filtered.last().copied()
        } else {
            this.widget.filtered.first().copied()
        };
        if this.widget.highlighted != next {
            this.widget.highlighted = next;
            Self::sync_panel_from_mut(this);
        }
    }

    fn activate_highlighted(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(index) = self.highlighted else {
            if !self.multiple {
                self.close_menu(ctx);
            }
            return;
        };
        if !self.filtered.contains(&index) {
            return;
        }
        self.pick_index(index, ctx);
    }

    fn activate_highlighted_mut(this: &mut WidgetMut<'_, Self>) {
        let Some(index) = this.widget.highlighted else {
            if !this.widget.multiple {
                Self::close_menu_mut(this);
            }
            return;
        };
        if !this.widget.filtered.contains(&index) {
            return;
        }
        Self::pick_index_mut(this, index);
    }

    fn typeahead_select(&mut self, text: &str, ctx: &mut EventCtx<'_>) {
        const TIMEOUT: Duration = Duration::from_secs(1);
        if self
            .typeahead_at
            .is_none_or(|at| ctx.now().saturating_duration_since(at) > TIMEOUT)
        {
            self.typeahead.clear();
        }
        self.typeahead.push_str(text);
        self.typeahead_at = Some(ctx.now());

        let len = self.filtered.len();
        if len == 0 {
            return;
        }
        let needle = self.typeahead.to_lowercase();
        let current_pos = self
            .highlighted
            .and_then(|idx| self.filtered.iter().position(|&item| item == idx));
        let start = current_pos.map_or(0, |pos| (pos + 1) % len);
        for offset in 0..len {
            let index = self.filtered[(start + offset) % len];
            if self.options[index].to_lowercase().starts_with(&needle) {
                if self.highlighted != Some(index) {
                    self.highlighted = Some(index);
                    self.sync_panel_from_event(ctx);
                }
                return;
            }
        }
    }

    fn build_overlay(
        &mut self,
        creator: WidgetId,
        anchor_window_origin: Point,
    ) -> NewWidget<Overlay> {
        let search = if self.searchable {
            let bar = NewWidget::new(ComboboxSearchBar::new(
                creator,
                self.query.clone(),
                self.search_style.clone(),
            ));
            self.search_bar_id = Some(bar.id());
            Some(bar)
        } else {
            self.search_bar_id = None;
            None
        };

        let visible = self.visible_flags();
        let mut list = ComboboxList::new(
            creator,
            self.menu_style.clone(),
            &self.search_style,
            self.multiple,
        );
        for (index, option) in self.options.iter().enumerate() {
            let selected = self.selected.binary_search(&index).is_ok();
            let is_visible = visible.get(index).copied().unwrap_or(true);
            list = list.with_item(
                ComboboxItem::new(
                    option.clone(),
                    self.multiple,
                    selected,
                    Some(index) == self.highlighted,
                    self.check_color,
                    &self.menu_style,
                ),
                is_visible,
            );
        }
        let list = NewWidget::new(list);
        self.list_id = Some(list.id());
        let list_erased = list.erased();

        let list_area = match self.menu_style.max_height {
            Some(max_height) => {
                let area = ScrollArea::new(list_erased)
                    .constrain_horizontal(true)
                    .reserve_scrollbar_gutter(true)
                    .max_height(max_height)
                    .prepare();
                self.scroll_area_id = Some(area.id());
                area.erased()
            }
            None => {
                self.scroll_area_id = None;
                list_erased
            }
        };

        let panel = ComboboxPanel::new(
            search,
            list_area,
            self.menu_style.clone(),
            self.search_style.height,
            Length::px(self.anchor_size.width),
        );

        Overlay::new(NewWidget::new(panel).erased(), self.anchor_size)
            .placement(
                OverlayPlacement::bottom()
                    .with_align(OverlayAlign::Start)
                    .with_flip(true),
            )
            .gap(Length::ZERO)
            .anchor_window_origin(anchor_window_origin)
            .shared_anchor(self.shared_anchor.clone())
            .dismiss_on_outside_click(true)
            .dismiss_on_escape(true)
            .persistent_open(self.open_state.clone())
            .prepare()
    }
}

impl Widget for Combobox {
    type Action = ComboboxChanged;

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
                ctx.request_focus();
                ctx.capture_pointer();
                let pos = ctx.local_position(state.position);
                if self.shows_clear_button(ctx.is_disabled())
                    && self.clear_button_rect(ctx.border_box()).contains(pos)
                {
                    return;
                }
                ctx.request_pre_paint();
            }
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) if ctx.is_active() && ctx.is_hovered() => {
                let pos = ctx.local_position(state.position);
                if self.shows_clear_button(ctx.is_disabled())
                    && self.clear_button_rect(ctx.border_box()).contains(pos)
                {
                    ctx.submit_action::<ComboboxChanged>(ComboboxChanged {
                        selected: Vec::new(),
                    });
                    self.close_menu(ctx);
                } else {
                    self.toggle_menu(ctx);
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

        let menu_open = self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some();

        match event {
            TextEvent::Ime(Ime::Commit(text)) if menu_open && self.searchable => {
                let mut next = self.query.clone();
                next.push_str(text);
                self.set_query(next, ctx);
                ctx.set_handled();
                return;
            }
            TextEvent::ClipboardPaste(text) if menu_open && self.searchable => {
                let cleaned = text.replace(['\n', '\r'], "");
                if !cleaned.is_empty() {
                    let mut next = self.query.clone();
                    next.push_str(&cleaned);
                    self.set_query(next, ctx);
                    ctx.set_handled();
                }
                return;
            }
            _ => {}
        }

        let TextEvent::Keyboard(key_event) = event else {
            return;
        };
        let is_up = key_event.state == KeyState::Up;
        let is_down = key_event.state == KeyState::Down;
        let action_mod = key_event.modifiers.ctrl() || key_event.modifiers.meta();

        if is_up && matches!(key_event.key, Key::Named(NamedKey::Escape)) {
            self.close_menu(ctx);
            return;
        }

        if menu_open {
            match &key_event.key {
                Key::Named(NamedKey::ArrowDown) if is_down => self.highlight_offset(1, ctx),
                Key::Named(NamedKey::ArrowUp) if is_down => self.highlight_offset(-1, ctx),
                Key::Named(NamedKey::Home) if is_down => self.highlight_edge(false, ctx),
                Key::Named(NamedKey::End) if is_down => self.highlight_edge(true, ctx),
                Key::Named(NamedKey::Enter) if is_up => self.activate_highlighted(ctx),
                Key::Named(NamedKey::Backspace) if is_down && self.searchable => {
                    let mut next = self.query.clone();
                    next.pop();
                    self.set_query(next, ctx);
                }
                Key::Character(c) if c == " " && !self.searchable => {
                    if is_up {
                        self.activate_highlighted(ctx);
                    }
                }
                Key::Character(c) if is_down && self.searchable && !action_mod => {
                    let mut next = self.query.clone();
                    next.push_str(c);
                    self.set_query(next, ctx);
                }
                Key::Character(c) if is_down && !self.searchable => {
                    self.typeahead_select(c, ctx);
                }
                _ => {}
            }
            return;
        }

        if is_up
            && (matches!(&key_event.key, Key::Character(c) if c == " ")
                || matches!(
                    key_event.key,
                    Key::Named(NamedKey::Enter | NamedKey::ArrowDown | NamedKey::ArrowUp)
                ))
        {
            self.toggle_menu(ctx);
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
            self.toggle_menu(ctx);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                self.sync_label(ctx);
            }
            Update::DisabledChanged(_) => {
                self.sync_label(ctx);
                ctx.request_layout();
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
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        let pad_x = self.padding.left.get() + self.padding.right.get();
        let pad_y = self.padding.top.get() + self.padding.bottom.get();
        let clear_w = if self.shows_clear_button(ctx.is_disabled()) {
            self.clear_zone.get()
        } else {
            0.0
        };
        let trailing = self.chevron_space.get() + clear_w;
        match axis {
            Axis::Horizontal => {
                let label = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| length.saturating_sub(Length::px(pad_x + trailing))),
                );
                label
                    .saturating_add(Length::px(pad_x + trailing))
                    .max(Length::px(COMBOBOX_MIN_WIDTH))
            }
            Axis::Vertical => {
                let label = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                self.min_height.max(label.saturating_add(Length::px(pad_y)))
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let insets = ctx.border_box_insets();
        self.anchor_size = Size::new(
            size.width + insets.x0 + insets.x1,
            size.height + insets.y0 + insets.y1,
        );
        self.shared_anchor.set_size(self.anchor_size);

        let pad_l = self.padding.left.get();
        let pad_r = self.padding.right.get();
        let pad_t = self.padding.top.get();
        let pad_b = self.padding.bottom.get();
        let clear_w = if self.shows_clear_button(ctx.is_disabled()) {
            self.clear_zone.get()
        } else {
            0.0
        };
        let content = Rect::new(
            pad_l,
            pad_t,
            (size.width - pad_r).max(pad_l),
            (size.height - pad_b).max(pad_t),
        );
        let label_width = (content.width() - self.chevron_space.get() - clear_w).max(0.0);
        let label_space = Size::new(label_width, content.height());
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        ctx.run_layout(&mut self.label, label_size);
        let label_origin = Point::new(
            content.x0,
            content.y0 + ((content.height() - label_size.height) * 0.5).max(0.0),
        );
        ctx.place_child(&mut self.label, label_origin);
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let disabled = self.disabled || ctx.is_disabled();
        let focused = ctx.is_focus_target();
        let colors = self.colors(disabled, focused, ctx.is_hovered());

        let rect = ctx.border_box();
        let corner_radius = self.corner_radius.get().max(0.0);
        let shape = rect.to_rounded_rect(corner_radius);
        if colors.background.components[3] > 0.0 {
            painter.fill(shape, colors.background).draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0 && colors.border.components[3] > 0.0 {
            let inset = border_width * 0.5;
            let border_rect = rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((corner_radius - inset).max(0.0));
            painter
                .stroke(border_shape, &Stroke::new(border_width), colors.border)
                .draw();
        }

        let cy = rect.y0 + rect.height() * 0.5;

        // Optional clear button left of the chevron.
        if self.shows_clear_button(ctx.is_disabled()) {
            let clear_rect = self.clear_button_rect(rect);
            paint_clear_x(
                painter,
                Point::new(clear_rect.center().x, cy),
                4.0,
                self.placeholder_color,
            );
        }

        // Dropdown chevron.
        let chevron_color = if disabled {
            self.disabled_text_color
        } else {
            self.text_color
        };
        let chevron_size = self.chevron_size.get().max(0.0);
        if chevron_size > 0.0 && chevron_color.components[3] > 0.0 {
            let cx = rect.x1 - self.padding.right.get() - self.chevron_space.get() * 0.5;
            let mut path = BezPath::new();
            path.move_to((cx - chevron_size * 0.5, cy - chevron_size * 0.2));
            path.line_to((cx, cy + chevron_size * 0.3));
            path.line_to((cx + chevron_size * 0.5, cy - chevron_size * 0.2));
            let stroke = Stroke {
                width: CHEVRON_STROKE_WIDTH,
                join: Join::Round,
                start_cap: Cap::Round,
                end_cap: Cap::Round,
                ..Default::default()
            };
            painter.stroke(path, &stroke, chevron_color).draw();
        }

        paint_focus_ring(
            ctx,
            painter,
            rect,
            corner_radius,
            &self.focus_ring,
            !disabled,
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
        Role::ComboBox
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if let Some(text) = self.display_text() {
            node.set_value(text.to_string());
        } else if let Some(placeholder) = &self.placeholder_text {
            node.set_value(placeholder.to_string());
        }
        node.set_expanded(self.open_state.get());
        if self.disabled {
            node.set_disabled();
        } else {
            node.add_action(AccessAction::Click);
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

    fn accepts_text_input(&self) -> bool {
        self.searchable
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use masonry::testing::TestHarness;

    fn test_colors() -> TextInputStateColors {
        let state = TextInputColors::new(Color::TRANSPARENT, Color::TRANSPARENT);
        TextInputStateColors::new(state, state, state, state, state)
    }

    fn options() -> Vec<ArcStr> {
        vec![
            "Apple".into(),
            "Apricot".into(),
            "Banana".into(),
            "Blueberry".into(),
            "Cherry".into(),
        ]
    }

    fn single_combobox() -> Combobox {
        Combobox::new(
            NewWidget::new(MasonryLabel::new("Pick")),
            options(),
            Vec::new(),
            test_colors(),
        )
    }

    fn multi_combobox() -> Combobox {
        Combobox::new(
            NewWidget::new(MasonryLabel::new("Pick")),
            options(),
            Vec::new(),
            test_colors(),
        )
        .multiple(true)
        .clearable(true)
    }

    fn open(harness: &mut TestHarness<Combobox>) {
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|w| assert!(Combobox::is_open(&w)));
    }

    fn key(harness: &mut TestHarness<Combobox>, key: Key, up: bool) {
        let event = if up {
            TextEvent::key_up(key)
        } else {
            TextEvent::key_down(key)
        };
        harness.process_text_event(event);
    }

    fn pop_selected(harness: &mut TestHarness<Combobox>) -> Option<Vec<usize>> {
        harness
            .pop_action::<ComboboxChanged>()
            .map(|(action, _)| action.selected)
    }

    #[test]
    fn menu_opens_as_overlay_and_toggles() {
        use masonry::core::WidgetTag;
        use masonry::widgets::Flex;

        let tag = WidgetTag::named("combobox");
        let root = Flex::column().with_fixed(NewWidget::new(single_combobox()).with_tag(tag));
        let mut harness = test_support::harness(root);

        harness.mouse_click_on(tag, None);
        harness.edit_widget(tag, |w| {
            assert!(Combobox::is_open(&w));
            assert!(w.ctx.get_attached_subwindow::<Overlay>().is_some());
        });

        // Clicking the field again closes the menu; the subwindow stays
        // attached, parked offscreen.
        harness.mouse_click_on(tag, None);
        harness.edit_widget(tag, |w| {
            assert!(!Combobox::is_open(&w));
            assert!(w.ctx.get_attached_subwindow::<Overlay>().is_some());
        });

        // Reopening reuses the parked subwindow.
        harness.mouse_click_on(tag, None);
        harness.edit_widget(tag, |w| assert!(Combobox::is_open(&w)));
    }

    #[test]
    fn search_bar_pointer_focus_and_typing_filters() {
        use masonry::core::WidgetTag;
        use masonry::widgets::Flex;

        let tag = WidgetTag::named("combobox");
        let root = Flex::column().with_fixed(NewWidget::new(single_combobox()).with_tag(tag));
        let mut harness = test_support::harness(root);

        harness.mouse_click_on(tag, None);
        harness.edit_widget(tag, |w| assert!(Combobox::is_open(&w)));

        // The trigger is 40px tall centered horizontally at the top; the search
        // bar opens directly below it.
        harness.mouse_move((200.0, 58.0));
        harness.mouse_button_press(None);
        harness.mouse_button_release(None);
        harness.edit_widget(tag, |w| assert!(Combobox::is_open(&w)));

        harness.process_text_event(TextEvent::key_down(Key::Character("c".into())));
        harness.process_text_event(TextEvent::key_down(Key::Character("h".into())));
        harness.edit_widget(tag, |w| {
            assert_eq!(w.widget.query(), "ch");
            assert_eq!(w.widget.filtered_indices(), &[4]);
        });
    }

    #[test]
    fn expanded_and_value_accessibility_update() {
        let mut harness = test_support::harness(multi_combobox().placeholder("Fruits"));
        let tag = harness.root_tag();

        harness.redraw();
        let node = harness.access_node(tag).expect("access node");
        assert_eq!(node.data().is_expanded(), Some(false));
        assert_eq!(node.data().value(), Some("Fruits"));

        harness.mouse_click_on(tag, None);
        harness.redraw();
        let node = harness.access_node(tag).expect("access node");
        assert_eq!(node.data().is_expanded(), Some(true));

        harness.edit_root_widget(|mut w| Combobox::set_selected(&mut w, vec![2, 0]));
        harness.redraw();
        let node = harness.access_node(tag).expect("access node");
        assert_eq!(node.data().value(), Some("Apple, Banana"));
    }

    #[test]
    fn search_filters_options_and_enter_selects_first_match() {
        let mut harness = test_support::harness(single_combobox());
        open(&mut harness);

        key(&mut harness, Key::Character("b".into()), false);
        key(&mut harness, Key::Character("l".into()), false);
        harness.edit_root_widget(|w| {
            assert_eq!(w.widget.query(), "bl");
            assert_eq!(w.widget.filtered_indices(), &[3]);
        });

        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![3]));
        harness.edit_root_widget(|w| {
            assert!(!Combobox::is_open(&w));
            assert_eq!(w.widget.query(), "");
        });
    }

    #[test]
    fn backspace_expands_filtered_results() {
        let mut harness = test_support::harness(single_combobox());
        open(&mut harness);

        key(&mut harness, Key::Character("a".into()), false);
        key(&mut harness, Key::Character("p".into()), false);
        key(&mut harness, Key::Character("r".into()), false);
        harness.edit_root_widget(|w| assert_eq!(w.widget.filtered_indices(), &[1]));

        key(&mut harness, Key::Named(NamedKey::Backspace), false);
        harness.edit_root_widget(|w| assert_eq!(w.widget.filtered_indices(), &[0, 1]));
    }

    #[test]
    fn multi_select_toggles_items_and_stays_open() {
        let mut harness = test_support::harness(multi_combobox());
        open(&mut harness);

        // Select "Apple" (0).
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![0]));
        harness.edit_root_widget(|mut w| {
            assert!(Combobox::is_open(&w));
            Combobox::set_selected(&mut w, vec![0]);
            assert!(Combobox::is_open(&w));
        });

        // Move to "Banana" (2) and toggle it on.
        key(&mut harness, Key::Named(NamedKey::ArrowDown), false);
        key(&mut harness, Key::Named(NamedKey::ArrowDown), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![0, 2]));
        harness.edit_root_widget(|mut w| {
            Combobox::set_selected(&mut w, vec![0, 2]);
            assert!(Combobox::is_open(&w));
        });

        // Pressing Enter again removes "Banana" (2).
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![0]));
    }

    #[test]
    fn arrow_navigation_wraps_within_filtered_items() {
        let mut harness = test_support::harness(single_combobox());
        open(&mut harness);

        // "a" matches Apple (0), Apricot (1), Banana (2).
        key(&mut harness, Key::Character("a".into()), false);
        key(&mut harness, Key::Named(NamedKey::ArrowUp), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![2]));
    }

    #[test]
    fn home_and_end_jump_within_filtered_items() {
        let mut harness = test_support::harness(single_combobox());
        open(&mut harness);

        key(&mut harness, Key::Character("a".into()), false);
        key(&mut harness, Key::Named(NamedKey::End), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![2]));

        open(&mut harness);
        key(&mut harness, Key::Character("a".into()), false);
        key(&mut harness, Key::Named(NamedKey::End), false);
        key(&mut harness, Key::Named(NamedKey::Home), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![0]));
    }

    #[test]
    fn empty_filter_enter_does_not_emit_in_multi_mode() {
        let mut harness = test_support::harness(multi_combobox());
        open(&mut harness);

        key(&mut harness, Key::Character("z".into()), false);
        harness.edit_root_widget(|w| assert!(w.widget.filtered_indices().is_empty()));

        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(pop_selected(&mut harness), None);
        harness.edit_root_widget(|w| assert!(Combobox::is_open(&w)));
    }

    #[test]
    fn set_options_same_list_preserves_open_menu_and_query() {
        let mut harness = test_support::harness(multi_combobox());
        open(&mut harness);

        key(&mut harness, Key::Character("a".into()), false);
        harness.edit_root_widget(|mut w| {
            Combobox::set_options(&mut w, options(), vec![1]);
            assert!(Combobox::is_open(&w));
            assert_eq!(w.widget.query(), "a");
            assert_eq!(w.widget.selected(), &[1]);
        });
    }

    #[test]
    fn set_options_different_list_drops_overlay_and_clears_query() {
        let mut harness = test_support::harness(multi_combobox());
        open(&mut harness);

        key(&mut harness, Key::Character("a".into()), false);
        harness.edit_root_widget(|mut w| {
            Combobox::set_options(&mut w, vec!["X".into(), "Y".into()], vec![1]);
            assert!(!Combobox::is_open(&w));
            assert!(w.ctx.get_attached_subwindow::<Overlay>().is_none());
            assert_eq!(w.widget.query(), "");
            assert_eq!(w.widget.selected(), &[1]);
        });
    }

    #[test]
    fn escape_and_disable_close_open_menu() {
        let mut harness = test_support::harness(single_combobox());
        open(&mut harness);
        key(&mut harness, Key::Named(NamedKey::Escape), true);
        harness.edit_root_widget(|w| assert!(!Combobox::is_open(&w)));

        open(&mut harness);
        harness.edit_root_widget(|mut w| {
            Combobox::set_disabled(&mut w, true);
            assert!(!Combobox::is_open(&w));
        });
    }

    #[test]
    fn non_searchable_supports_typeahead_and_space_select() {
        let mut harness = test_support::harness(single_combobox().searchable(false));
        open(&mut harness);

        key(&mut harness, Key::Character("c".into()), false);
        key(&mut harness, Key::Character(" ".into()), true);
        assert_eq!(pop_selected(&mut harness), Some(vec![4]));
    }

    #[test]
    fn paste_filters_options_stripping_newlines() {
        let mut harness = test_support::harness(single_combobox());
        open(&mut harness);

        harness.process_text_event(TextEvent::ClipboardPaste("cher\n".into()));
        harness.edit_root_widget(|w| {
            assert_eq!(w.widget.query(), "cher");
            assert_eq!(w.widget.filtered_indices(), &[4]);
        });
    }

    #[test]
    fn empty_options_never_open() {
        let widget = Combobox::new(
            NewWidget::new(MasonryLabel::new("Pick")),
            Vec::new(),
            Vec::new(),
            test_colors(),
        );
        let mut harness = test_support::harness(widget);
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|w| {
            assert!(!Combobox::is_open(&w));
            assert!(w.ctx.get_attached_subwindow::<Overlay>().is_none());
        });
    }

    #[test]
    fn normalize_selected_sorts_dedups_and_bounds_checks() {
        assert_eq!(
            normalize_selected(vec![3, 1, 9, 1, 0], 4, true),
            vec![0, 1, 3]
        );
        assert_eq!(normalize_selected(vec![3, 1, 9], 4, false), vec![1]);
    }
}
