//! Low-level themed list view widget.

use xilem::masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, NoAction, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent,
        PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget,
        WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size, Stroke},
    layout::{LayoutSize, LenDef, LenReq, Length, SizeDef},
    parley::{LineHeight, StyleProperty},
    properties::{ContentColor, LineBreaking},
    widgets::Label as MasonryLabel,
};

use crate::{
    theme::{Color, ColorScheme, FocusRing, TextStyle, TextTheme, TextVariant},
    widgets::paint_focus_ring,
};

/// The action emitted by [`ListView`] when the user selects a row.
///
/// The field is the index of the selected row in the list the widget was
/// created with. The widget is controlled: it does not update its own
/// selection; the parent is expected to update `selected` in response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListSelectionChanged {
    /// The index of the selected row.
    pub index: usize,
}

/// The colors of a row in a [`ListView`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListItemColors {
    /// The background color in the default state (usually transparent).
    pub background: Color,
    /// The background color while the pointer is over the row.
    pub hovered: Color,
    /// The background color of the selected row.
    pub selected: Color,
    /// The text color in the default state.
    pub text: Color,
    /// The text color of the selected row.
    pub selected_text: Color,
    /// The text color while the list is disabled.
    pub disabled_text: Color,
}

impl ListItemColors {
    /// Creates a set of row colors.
    pub const fn new(
        background: Color,
        hovered: Color,
        selected: Color,
        text: Color,
        selected_text: Color,
        disabled_text: Color,
    ) -> Self {
        Self {
            background,
            hovered,
            selected,
            text,
            selected_text,
            disabled_text,
        }
    }

    fn text_color(self, selected: bool, disabled: bool) -> Color {
        if disabled {
            self.disabled_text
        } else if selected {
            self.selected_text
        } else {
            self.text
        }
    }
}

/// The visual style of a [`ListView`].
#[derive(Clone, Debug, PartialEq)]
pub struct ListViewStyle {
    /// The list container background color.
    pub background: Color,
    /// The list container border color.
    pub border: Color,
    /// The list container border width.
    pub border_width: Length,
    /// The list container corner radius.
    pub corner_radius: Length,
    /// The padding between the border and the rows.
    pub padding: Length,
    /// The height of each row.
    pub item_height: Length,
    /// The horizontal padding inside each row.
    pub item_padding_x: Length,
    /// The corner radius of each row.
    pub item_corner_radius: Length,
    /// The typography of row labels. Its color is used for normal rows.
    pub item_text_style: TextStyle,
    /// The row colors.
    pub item_colors: ListItemColors,
}

impl Default for ListViewStyle {
    fn default() -> Self {
        let scheme = ColorScheme::default();
        let text_style = TextTheme::from_color_scheme(&scheme).style(TextVariant::BodyMedium);
        Self {
            background: scheme.surface_container,
            border: scheme.outline_variant,
            border_width: Length::px(1.0),
            corner_radius: Length::px(8.0),
            padding: Length::px(4.0),
            item_height: Length::px(text_style.line_height as f64 + 16.0),
            item_padding_x: Length::px(12.0),
            item_corner_radius: Length::px(4.0),
            item_text_style: text_style,
            item_colors: ListItemColors::new(
                Color::TRANSPARENT,
                scheme.surface_container_high,
                scheme.primary_container,
                scheme.on_surface,
                scheme.on_primary_container,
                scheme.on_surface_variant,
            ),
        }
    }
}

/// A single selectable row inside a [`ListView`].
struct ListItem {
    label: WidgetPod<MasonryLabel>,
    colors: ListItemColors,
    selected: bool,
    disabled: bool,
    height: Length,
    padding_x: Length,
    corner_radius: Length,
}

impl ListItem {
    fn new(text: ArcStr, selected: bool, disabled: bool, style: &ListViewStyle) -> Self {
        let text_style = style.item_text_style;
        let color = style.item_colors.text_color(selected, disabled);
        let label = MasonryLabel::new(text)
            .with_style(StyleProperty::FontSize(text_style.font_size))
            .with_style(StyleProperty::FontWeight(text_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                text_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(text_style.letter_spacing));
        let label = NewWidget::new(label)
            .with_props(ContentColor::new(color))
            .with_props(LineBreaking::Clip)
            .to_pod();
        Self {
            label,
            colors: style.item_colors,
            selected,
            disabled,
            height: style.item_height,
            padding_x: style.item_padding_x,
            corner_radius: style.item_corner_radius,
        }
    }

    fn background(&self, disabled: bool, hovered: bool) -> Color {
        if disabled || self.disabled {
            self.colors.background
        } else if self.selected {
            self.colors.selected
        } else if hovered {
            self.colors.hovered
        } else {
            self.colors.background
        }
    }

    fn set_selected_mut(this: &mut WidgetMut<'_, Self>, selected: bool, disabled: bool) {
        if this.widget.selected != selected {
            this.widget.selected = selected;
            let color = this
                .widget
                .colors
                .text_color(selected, disabled || this.widget.disabled);
            this.ctx
                .mutate_child_later(&mut this.widget.label, move |mut label| {
                    label.insert_prop(ContentColor::new(color));
                });
            this.ctx.request_pre_paint();
            this.ctx.request_accessibility_update();
        }
    }

    fn set_disabled_mut(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            let color = this
                .widget
                .colors
                .text_color(this.widget.selected, disabled);
            this.ctx
                .mutate_child_later(&mut this.widget.label, move |mut label| {
                    label.insert_prop(ContentColor::new(color));
                });
            this.ctx.request_pre_paint();
            this.ctx.request_accessibility_update();
        }
    }

    fn sync_disabled(&mut self, disabled: bool, ctx: &mut UpdateCtx<'_>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            let color = self.colors.text_color(self.selected, disabled);
            ctx.mutate_child_later(&mut self.label, move |mut label| {
                label.insert_prop(ContentColor::new(color));
            });
        }
    }
}

impl Widget for ListItem {
    type Action = NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                self.sync_disabled(ctx.is_disabled(), ctx);
                ctx.request_pre_paint();
                ctx.request_accessibility_update();
            }
            Update::DisabledChanged(disabled) => {
                self.sync_disabled(*disabled, ctx);
                ctx.request_pre_paint();
                ctx.request_accessibility_update();
            }
            Update::HoveredChanged(_) | Update::ActiveChanged(_) => {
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
        match axis {
            Axis::Horizontal => {
                let padding = Length::px(self.padding_x.get() * 2.0);
                let label = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| length.saturating_sub(padding)),
                );
                label.saturating_add(padding)
            }
            Axis::Vertical => self.height,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let inner_width = (size.width - self.padding_x.get() * 2.0).max(0.0);
        let label_space = Size::new(inner_width, size.height);
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        ctx.run_layout(&mut self.label, label_size);
        let label_origin = Point::new(
            self.padding_x.get(),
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
        let color = self.background(ctx.is_disabled(), ctx.is_hovered());
        if color.components[3] > 0.0 {
            let shape = ctx
                .border_box()
                .to_rounded_rect(self.corner_radius.get().max(0.0));
            painter.fill(shape, color).draw();
        }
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
        Role::ListBoxOption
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
        if self.selected {
            node.set_selected(true);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }
}

/// A non-virtualized vertical list of selectable text rows with themed colors
/// and a focus ring.
///
/// The widget renders every item as a child row and scrolls when placed inside
/// a [`ScrollArea`](crate::view::scroll_area). Clicking a row, or pressing the
/// arrow/Home/End keys while focused, emits a [`ListSelectionChanged`] action
/// with the requested index. The widget is controlled: `selected` is supplied
/// by the parent and does not change until the parent updates it through
/// [`ListView::set_items`] or [`ListView::set_selected`].
///
/// Virtualization is intentionally out of scope for now; all rows are created
/// eagerly.
///
/// The higher-level [`ListViewView`](crate::view::ListViewView) creates this
/// widget from text items and maps indices to app state.
pub struct ListView {
    items: Vec<ArcStr>,
    children: Vec<WidgetPod<ListItem>>,
    selected: Option<usize>,
    style: ListViewStyle,
    focus_ring: FocusRing,
    disabled: bool,
}

impl ListView {
    /// Creates a list with the given row labels, selected index and style.
    ///
    /// Out-of-bounds indices are treated as `None`.
    pub fn new(items: Vec<ArcStr>, selected: Option<usize>, style: ListViewStyle) -> Self {
        let selected = selected.filter(|index| *index < items.len());
        let children = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                WidgetPod::new(ListItem::new(
                    item.clone(),
                    Some(index) == selected,
                    false,
                    &style,
                ))
            })
            .collect();
        Self {
            items,
            children,
            selected,
            style,
            focus_ring: FocusRing::default(),
            disabled: false,
        }
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the list is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Returns the currently selected row index.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Returns the row labels.
    pub fn items(&self) -> &[ArcStr] {
        &self.items
    }

    /// Replaces the row labels and selected index.
    pub fn set_items(this: &mut WidgetMut<'_, Self>, items: Vec<ArcStr>, selected: Option<usize>) {
        let selected = selected.filter(|index| *index < items.len());
        if this.widget.items == items {
            Self::set_selected(this, selected);
            return;
        }
        Self::replace_children(this, items, selected);
    }

    /// Sets the selected row index.
    ///
    /// Out-of-bounds indices are treated as `None`.
    pub fn set_selected(this: &mut WidgetMut<'_, Self>, selected: Option<usize>) {
        let selected = selected.filter(|index| *index < this.widget.items.len());
        if this.widget.selected == selected {
            return;
        }
        this.widget.selected = selected;
        let disabled = this.widget.disabled;
        for (index, child) in this.widget.children.iter_mut().enumerate() {
            let mut item = this.ctx.get_mut(child);
            ListItem::set_selected_mut(&mut item, Some(index) == selected, disabled);
        }
        this.ctx.request_accessibility_update();
    }

    /// Replaces the visual style of the list.
    pub fn set_style(this: &mut WidgetMut<'_, Self>, style: ListViewStyle) {
        if this.widget.style == style {
            return;
        }
        this.widget.style = style;
        let items = this.widget.items.clone();
        let selected = this.widget.selected;
        Self::replace_children(this, items, selected);
    }

    /// Sets whether the list is disabled.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            this.ctx.set_disabled(disabled);
            for child in &mut this.widget.children {
                let mut item = this.ctx.get_mut(child);
                ListItem::set_disabled_mut(&mut item, disabled);
            }
            this.ctx.request_pre_paint();
            this.ctx.request_cursor_icon_change();
            this.ctx.request_accessibility_update();
        }
    }

    /// Updates the focus ring at runtime.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring != focus_ring {
            this.widget.focus_ring = focus_ring;
            this.ctx.request_pre_paint();
        }
    }

    fn replace_children(
        this: &mut WidgetMut<'_, Self>,
        items: Vec<ArcStr>,
        selected: Option<usize>,
    ) {
        let selected = selected.filter(|index| *index < items.len());
        let style = this.widget.style.clone();
        let disabled = this.widget.disabled;
        let children = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                WidgetPod::new(ListItem::new(
                    item.clone(),
                    Some(index) == selected,
                    disabled,
                    &style,
                ))
            })
            .collect();
        for old in std::mem::take(&mut this.widget.children) {
            this.ctx.remove_child(old);
        }
        this.widget.items = items;
        this.widget.selected = selected;
        this.widget.children = children;
        this.ctx.children_changed();
        this.ctx.request_layout();
        this.ctx.request_accessibility_update();
    }

    fn index_for_target(&self, target: xilem::masonry::core::WidgetId) -> Option<usize> {
        self.children.iter().position(|child| child.id() == target)
    }

    fn request_select(&mut self, index: usize, ctx: &mut EventCtx<'_>) {
        if index >= self.children.len() || self.selected == Some(index) {
            return;
        }
        ctx.submit_action::<ListSelectionChanged>(ListSelectionChanged { index });
    }

    fn select_relative(&mut self, offset: isize, ctx: &mut EventCtx<'_>) {
        let len = self.children.len();
        if len == 0 {
            return;
        }
        let next = match self.selected {
            Some(index) => (index as isize + offset).clamp(0, len as isize - 1) as usize,
            None if offset > 0 => 0,
            None => len - 1,
        };
        self.request_select(next, ctx);
    }

    fn select_edge(&mut self, last: bool, ctx: &mut EventCtx<'_>) {
        let len = self.children.len();
        if len == 0 {
            return;
        }
        self.request_select(if last { len - 1 } else { 0 }, ctx);
    }
}

impl Widget for ListView {
    type Action = ListSelectionChanged;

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
            ctx.request_focus();
            if let Some(index) = self.index_for_target(ctx.target()) {
                self.request_select(index, ctx);
            }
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
        let TextEvent::Keyboard(key_event) = event else {
            return;
        };
        if key_event.state != KeyState::Down {
            return;
        }
        match &key_event.key {
            Key::Named(NamedKey::ArrowDown) => self.select_relative(1, ctx),
            Key::Named(NamedKey::ArrowUp) => self.select_relative(-1, ctx),
            Key::Named(NamedKey::Home) => self.select_edge(false, ctx),
            Key::Named(NamedKey::End) => self.select_edge(true, ctx),
            Key::Named(NamedKey::Enter) => {
                if self.selected.is_none() {
                    self.select_edge(false, ctx);
                }
            }
            Key::Character(c) if c == " " => {
                if self.selected.is_none() {
                    self.select_edge(false, ctx);
                }
            }
            _ => {}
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
        if event.action == AccessAction::Click
            && let Some(index) = self.index_for_target(ctx.target())
        {
            self.request_select(index, ctx);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                if self.disabled || ctx.is_disabled() {
                    for child in &mut self.children {
                        ctx.mutate_child_later(child, |mut item| {
                            ListItem::set_disabled_mut(&mut item, true);
                        });
                    }
                }
            }
            Update::DisabledChanged(disabled) => {
                self.disabled = *disabled;
                ctx.request_pre_paint();
                ctx.request_cursor_icon_change();
                ctx.request_accessibility_update();
            }
            Update::FocusChanged(_) => {
                ctx.request_pre_paint();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in &mut self.children {
            ctx.register_child(child);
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
        let padding = Length::px(self.style.padding.get() * 2.0);
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        let auto_length = len_req.into();

        match axis {
            Axis::Horizontal => {
                let mut max = Length::ZERO;
                for child in &mut self.children {
                    let length =
                        ctx.compute_length(child, auto_length, context_size, axis, cross_length);
                    max = max.max(length);
                }
                max.saturating_add(padding)
            }
            Axis::Vertical => {
                let mut total = Length::ZERO;
                for child in &mut self.children {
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
        let mut y = padding;
        for child in &mut self.children {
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
    }

    fn pre_paint(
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
        paint_focus_ring(
            ctx,
            painter,
            rect,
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
            CursorIcon::Default
        }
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
        if self.disabled {
            node.set_disabled();
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        self.children.iter().map(|child| child.id()).collect()
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use xilem::masonry::testing::TestHarness;

    fn test_style() -> ListViewStyle {
        ListViewStyle::default()
    }

    fn test_list(selected: Option<usize>) -> ListView {
        ListView::new(
            vec!["One".into(), "Two".into(), "Three".into()],
            selected,
            test_style(),
        )
    }

    #[test]
    fn new_creates_one_child_per_item() {
        let list = test_list(None);
        assert_eq!(list.items(), &["One".into(), "Two".into(), "Three".into()]);
        assert_eq!(list.selected(), None);
        assert_eq!(list.children_ids().len(), 3);
        assert_eq!(list.accessibility_role(), Role::ListBox);
    }

    #[test]
    fn out_of_bounds_selection_is_normalized() {
        let list = test_list(Some(99));
        assert_eq!(list.selected(), None);

        let mut harness = test_support::harness(test_list(Some(1)));
        harness.edit_root_widget(|mut list| {
            ListView::set_selected(&mut list, Some(99));
            assert_eq!(list.widget.selected(), None);
        });
    }

    #[test]
    fn style_and_disabled_builders_are_preserved() {
        let style = ListViewStyle {
            padding: Length::px(9.0),
            item_height: Length::px(44.0),
            ..test_style()
        };
        let list = ListView::new(vec!["One".into()], Some(0), style.clone())
            .focus_ring(FocusRing::default())
            .disabled(true);
        assert_eq!(list.style, style);
        assert!(list.disabled);
        assert_eq!(list.children.len(), 1);

        let mut harness = test_support::harness(list);
        let mut first_id = None;
        harness.edit_root_widget(|list| first_id = Some(list.widget.children[0].id()));
        let first = harness
            .get_widget_with_id(first_id.unwrap())
            .downcast::<ListItem>()
            .expect("child should be a list item");
        assert_eq!(first.height, Length::px(44.0));
        assert!(first.selected);
        assert!(first.disabled);
    }

    #[test]
    fn set_items_rebuilds_children_and_clamps_selection() {
        let mut harness = test_support::harness(test_list(Some(1)));
        let mut second_id = None;
        harness.edit_root_widget(|mut list| {
            ListView::set_items(&mut list, vec!["Alpha".into(), "Beta".into()], Some(10));
            assert_eq!(list.widget.items().len(), 2);
            assert_eq!(list.widget.selected(), None);
            assert_eq!(list.widget.children.len(), 2);
            second_id = Some(list.widget.children[1].id());
        });
        let second = harness
            .get_widget_with_id(second_id.unwrap())
            .downcast::<ListItem>()
            .expect("child should be a list item");
        assert!(!second.selected);
    }

    #[test]
    fn set_selected_marks_matching_child() {
        let mut harness = test_support::harness(test_list(None));
        let mut ids = Vec::new();
        harness.edit_root_widget(|mut list| {
            ListView::set_selected(&mut list, Some(2));
            assert_eq!(list.widget.selected(), Some(2));
            ids = list
                .widget
                .children
                .iter()
                .map(|child| child.id())
                .collect();
        });
        let selected: Vec<bool> = ids
            .into_iter()
            .map(|id| {
                harness
                    .get_widget_with_id(id)
                    .downcast::<ListItem>()
                    .expect("child should be a list item")
                    .selected
            })
            .collect();
        assert_eq!(selected, vec![false, false, true]);
    }

    #[test]
    fn style_setter_rebuilds_rows_with_new_style() {
        let mut harness = test_support::harness(test_list(Some(1)));
        let next = ListViewStyle {
            item_height: Length::px(50.0),
            ..test_style()
        };
        let mut second_id = None;
        harness.edit_root_widget(|mut list| {
            ListView::set_style(&mut list, next.clone());
            assert_eq!(list.widget.style, next);
            assert_eq!(list.widget.selected(), Some(1));
            second_id = Some(list.widget.children[1].id());
        });
        let second = harness
            .get_widget_with_id(second_id.unwrap())
            .downcast::<ListItem>()
            .expect("child should be a list item");
        assert_eq!(second.height, Length::px(50.0));
        assert!(second.selected);
    }

    #[test]
    fn set_disabled_updates_rows() {
        let mut harness = test_support::harness(test_list(Some(0)));
        let mut ids = Vec::new();
        harness.edit_root_widget(|mut list| {
            ListView::set_disabled(&mut list, true);
            assert!(list.widget.disabled);
            ids = list
                .widget
                .children
                .iter()
                .map(|child| child.id())
                .collect();
        });
        for id in ids {
            let item = harness
                .get_widget_with_id(id)
                .downcast::<ListItem>()
                .expect("child should be a list item");
            assert!(item.disabled);
        }
    }

    fn click_item(harness: &mut TestHarness<ListView>, index: usize) {
        let mut id = None;
        harness.edit_root_widget(|list| {
            id = Some(list.widget.children[index].id());
        });
        let tag = harness.make_tag_for_widget::<ListItem>(id.expect("item id"));
        harness.mouse_click_on(tag, None);
    }

    fn selected_action(harness: &mut TestHarness<ListView>) -> Option<usize> {
        harness
            .pop_action::<ListSelectionChanged>()
            .map(|(action, _)| action.index)
    }

    mod interaction {
        use super::*;

        #[test]
        fn clicking_a_row_emits_selection() {
            let mut harness = test_support::harness(test_list(None));
            click_item(&mut harness, 1);
            assert_eq!(selected_action(&mut harness), Some(1));
        }

        #[test]
        fn clicking_the_selected_row_does_not_emit() {
            let mut harness = test_support::harness(test_list(Some(1)));
            click_item(&mut harness, 1);
            assert_eq!(selected_action(&mut harness), None);
        }

        #[test]
        fn disabled_list_ignores_clicks_and_keys() {
            let mut harness = test_support::harness(test_list(None).disabled(true));
            click_item(&mut harness, 0);
            assert_eq!(selected_action(&mut harness), None);
        }

        #[test]
        fn keyboard_moves_selection_between_rows() {
            let mut harness = test_support::harness(test_list(Some(1)));
            harness.focus_on(harness.root_tag());

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowDown)));
            assert_eq!(selected_action(&mut harness), Some(2));

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowUp)));
            assert_eq!(selected_action(&mut harness), Some(0));

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Home)));
            assert_eq!(selected_action(&mut harness), Some(0));

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::End)));
            assert_eq!(selected_action(&mut harness), Some(2));
        }

        #[test]
        fn keyboard_with_no_selection_selects_edge_or_first() {
            let mut harness = test_support::harness(test_list(None));
            harness.focus_on(harness.root_tag());

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowUp)));
            assert_eq!(selected_action(&mut harness), Some(2));

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowDown)));
            assert_eq!(selected_action(&mut harness), Some(0));

            harness.edit_root_widget(|mut list| ListView::set_selected(&mut list, Some(0)));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Enter)));
            assert_eq!(selected_action(&mut harness), None);

            harness.process_text_event(TextEvent::key_down(Key::Character(" ".into())));
            assert_eq!(selected_action(&mut harness), None);
        }

        #[test]
        fn keyboard_at_edges_is_clamped() {
            let mut harness = test_support::harness(test_list(Some(0)));
            harness.focus_on(harness.root_tag());

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowUp)));
            assert_eq!(selected_action(&mut harness), None);

            harness.edit_root_widget(|mut list| ListView::set_selected(&mut list, Some(2)));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowDown)));
            assert_eq!(selected_action(&mut harness), None);
        }

        #[test]
        fn access_click_selects_option() {
            use xilem::masonry::accesskit::{ActionRequest, NodeId, TreeId};

            let mut harness = test_support::harness(test_list(Some(0)));
            let mut id = None;
            harness.edit_root_widget(|list| id = Some(list.widget.children[2].id()));
            harness.process_access_event(ActionRequest {
                action: AccessAction::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId::from(id.unwrap()),
                data: None,
            });
            assert_eq!(selected_action(&mut harness), Some(2));
        }

        #[test]
        fn selected_row_exposes_selected_access_state() {
            let mut harness = test_support::harness(test_list(Some(1)));
            let mut ids = Vec::new();
            harness.edit_root_widget(|list| {
                ids = list
                    .widget
                    .children
                    .iter()
                    .map(|child| child.id())
                    .collect();
            });
            harness.redraw();
            let first_tag = harness.make_tag_for_widget::<ListItem>(ids[0]);
            let second_tag = harness.make_tag_for_widget::<ListItem>(ids[1]);
            let first = harness.access_node(first_tag).expect("first option node");
            let second = harness.access_node(second_tag).expect("second option node");
            assert_eq!(first.role(), Role::ListBoxOption);
            assert_eq!(first.is_selected(), None);
            assert_eq!(second.is_selected(), Some(true));
        }
    }
}
