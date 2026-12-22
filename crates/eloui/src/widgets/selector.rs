//! Low-level themed selector (dropdown select) widget.

use std::time::{Duration, Instant};

use xilem::masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, NoAction, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent,
        PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, SubwindowType, TextEvent,
        Update, UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, BezPath, Cap, Join, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenDef, LenReq, Length, SizeDef},
    parley::{LineHeight, StyleProperty},
    properties::{ContentColor, Padding},
    widgets::Label as MasonryLabel,
};

use super::{
    Overlay, OverlayAlign, OverlayPlacement, ScrollArea,
    overlay::{HIDDEN_OVERLAY_POSITION, SharedAnchorGeometry, SharedOpenState},
};
use crate::{
    theme::{Color, ColorScheme, FocusRing, TextStyle, TextTheme, TextVariant},
    widgets::{TextInputColors, TextInputStateColors, paint_focus_ring},
};

/// The minimum width of a [`Selector`] field, in pixels.
const SELECTOR_MIN_WIDTH: f64 = 120.0;
/// Stroke width of the dropdown chevron, in pixels.
const CHEVRON_STROKE_WIDTH: f64 = 1.5;

/// The action emitted by [`Selector`] when the user picks an option.
///
/// The field is the index of the picked option in the list the widget was
/// created with. The widget is controlled: it does not update its own
/// selection; the parent is expected to update `selected` in response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectorChanged {
    /// The index of the picked option.
    pub index: usize,
}

/// The background colors of an option row in each interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectorItemColors {
    /// The background color in the default state (usually transparent).
    pub background: Color,
    /// The background color while the pointer is over the item.
    pub hovered: Color,
    /// The background color of the currently selected option.
    pub selected: Color,
}

impl SelectorItemColors {
    /// Creates a set of item colors.
    pub const fn new(background: Color, hovered: Color, selected: Color) -> Self {
        Self {
            background,
            hovered,
            selected,
        }
    }
}

/// The visual style of the dropdown menu opened by a [`Selector`].
///
/// The style is copied into the menu when it opens, so changing it only
/// affects menus opened afterwards.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectorMenuStyle {
    /// The menu background color.
    pub background: Color,
    /// The menu border color.
    pub border: Color,
    /// The menu corner radius.
    pub corner_radius: Length,
    /// The menu border width.
    pub border_width: Length,
    /// The padding between the menu border and its items.
    pub padding: Length,
    /// The height of each menu item.
    pub item_height: Length,
    /// The horizontal padding inside each menu item.
    pub item_padding_x: Length,
    /// The corner radius of menu items.
    pub item_corner_radius: Length,
    /// The typography of menu items. Its color is used for item text.
    pub item_text_style: TextStyle,
    /// The background colors of menu items.
    pub item_colors: SelectorItemColors,
    /// The maximum height of the menu. Taller menus scroll inside a
    /// [`ScrollArea`]; `None` leaves the height unbounded.
    pub max_height: Option<Length>,
}

impl Default for SelectorMenuStyle {
    fn default() -> Self {
        let scheme = ColorScheme::default();
        Self {
            background: scheme.surface_container,
            border: scheme.outline_variant,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            padding: Length::px(4.0),
            item_height: Length::px(36.0),
            item_padding_x: Length::px(12.0),
            item_corner_radius: Length::px(4.0),
            item_text_style: TextTheme::from_color_scheme(&scheme).style(TextVariant::BodyMedium),
            item_colors: SelectorItemColors::new(
                Color::TRANSPARENT,
                scheme.surface_container_high,
                scheme.primary_container,
            ),
            max_height: Some(Length::px(320.0)),
        }
    }
}

/// A single option row inside a [`SelectorMenu`].
struct SelectorItem {
    label: WidgetPod<MasonryLabel>,
    colors: SelectorItemColors,
    selected: bool,
    highlighted: bool,
    height: Length,
    padding_x: Length,
    corner_radius: Length,
}

impl SelectorItem {
    fn new(text: ArcStr, selected: bool, highlighted: bool, style: &SelectorMenuStyle) -> Self {
        let text_style = style.item_text_style;
        let label = MasonryLabel::new(text)
            .with_style(StyleProperty::FontSize(text_style.font_size))
            .with_style(StyleProperty::FontWeight(text_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                text_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(text_style.letter_spacing));
        let label = NewWidget::new(label)
            .with_props(ContentColor::new(text_style.color))
            .to_pod();
        Self {
            label,
            colors: style.item_colors,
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
}

impl Widget for SelectorItem {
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
        match event {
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
        let color = self.background(ctx.is_hovered());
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

    fn accessibility_role(&self) -> Role {
        Role::MenuItem
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.add_action(AccessAction::Click);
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

/// The dropdown menu of a [`Selector`], hosted inside an [`Overlay`]
/// subwindow.
///
/// The menu is a regular widget: positioning, window-bounds flipping and
/// outside-press/Escape/focus-loss dismissal are handled by the enclosing
/// [`Overlay`]. Picking an item reports a [`SelectorChanged`] action on the
/// owning selector and closes the menu.
struct SelectorMenu {
    creator: WidgetId,
    children: Vec<WidgetPod<SelectorItem>>,
    style: SelectorMenuStyle,
    width: Length,
}

impl SelectorMenu {
    fn new(creator: WidgetId, style: SelectorMenuStyle, width: Length) -> Self {
        Self {
            creator,
            children: Vec::new(),
            style,
            width,
        }
    }

    fn with_item(mut self, item: SelectorItem) -> Self {
        self.children.push(WidgetPod::new(item));
        self
    }

    /// Sets the keyboard-highlighted item, repainting the items whose flag
    /// changed. `index` is an item index, `None` clears the highlight.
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
}

impl Widget for SelectorMenu {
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

        ctx.mutate_later(self.creator, move |mut selector| {
            let mut selector = selector.downcast::<Selector>();
            if !selector.widget.open_state.get() {
                return;
            }
            selector
                .ctx
                .submit_action::<SelectorChanged>(SelectorChanged { index });
            Selector::close_menu_mut(&mut selector);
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
                max.saturating_add(padding).max(self.width)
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
            // `Rect::inset` expands on positive values, so negate to shrink.
            let inset = border_width * 0.5;
            let border_rect = rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((corner_radius - inset).max(0.0));
            painter
                .stroke(border_shape, &Stroke::new(border_width), self.style.border)
                .draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Menu
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        self.children.iter().map(|child| child.id()).collect()
    }
}

/// A dropdown selector (single-select combo box) with themed colors and a
/// focus ring.
///
/// The widget paints its field chrome (background, border, focus ring and a
/// chevron) and keeps a [`Label`](MasonryLabel) child showing the selected
/// option or placeholder. Clicking it, or pressing Space/Enter/arrow keys,
/// opens a menu in an [`Overlay`] subwindow anchored to the field; the menu
/// flips above the field and clamps to the window bounds when there is no
/// room below. Picking an option emits a [`SelectorChanged`] action.
///
/// The widget is controlled: `selected` is supplied by the parent and does
/// not change until the parent updates it through [`Selector::set_options`].
///
/// The higher-level [`SelectorView`](crate::view::SelectorView) creates this
/// widget and maps option indices to application values.
pub struct Selector {
    label: WidgetPod<MasonryLabel>,
    options: Vec<ArcStr>,
    selected: Option<usize>,
    placeholder_text: Option<ArcStr>,
    colors: TextInputStateColors,
    text_color: Color,
    disabled_text_color: Color,
    placeholder_color: Color,
    corner_radius: Length,
    border_width: Length,
    min_height: Length,
    padding: Padding,
    chevron_space: Length,
    chevron_size: Length,
    focus_ring: FocusRing,
    disabled: bool,
    menu_style: SelectorMenuStyle,
    anchor_size: Size,
    open_state: SharedOpenState,
    shared_anchor: SharedAnchorGeometry,
    /// The keyboard-highlighted option index while the menu is open.
    highlighted: Option<usize>,
    /// Ids of the widgets inside the overlay subwindow, used to push
    /// highlight and scroll updates into it.
    menu_id: Option<WidgetId>,
    scroll_area_id: Option<WidgetId>,
    /// Buffer for type-to-select, reset after a pause or when the menu
    /// closes.
    typeahead: String,
    typeahead_at: Option<Instant>,
}

impl Selector {
    /// Creates a selector field with a label child.
    ///
    /// `options` are the option labels, `selected` is the initially selected
    /// index (`None` shows the placeholder, if any) and `colors` are the field
    /// colors per interaction state. Out-of-bounds indices are treated as
    /// `None`.
    pub fn new(
        label: NewWidget<MasonryLabel>,
        options: Vec<ArcStr>,
        selected: Option<usize>,
        colors: TextInputStateColors,
    ) -> Self {
        let selected = selected.filter(|index| *index < options.len());
        Self {
            label: label.to_pod(),
            options,
            selected,
            placeholder_text: None,
            colors,
            text_color: Color::BLACK,
            disabled_text_color: Color::BLACK,
            placeholder_color: Color::BLACK,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            min_height: Length::px(40.0),
            padding: Padding::ZERO,
            chevron_space: Length::px(24.0),
            chevron_size: Length::px(10.0),
            focus_ring: FocusRing::default(),
            disabled: false,
            menu_style: SelectorMenuStyle::default(),
            anchor_size: Size::ZERO,
            open_state: SharedOpenState::new(),
            shared_anchor: SharedAnchorGeometry::new(Size::ZERO),
            highlighted: None,
            menu_id: None,
            scroll_area_id: None,
            typeahead: String::new(),
            typeahead_at: None,
        }
    }

    /// Sets the text colors: selected text, disabled selected text and
    /// placeholder text.
    pub fn text_colors(mut self, text: Color, disabled: Color, placeholder: Color) -> Self {
        self.text_color = text;
        self.disabled_text_color = disabled;
        self.placeholder_color = placeholder;
        self
    }

    /// Sets the placeholder shown when no option is selected.
    pub fn placeholder(mut self, text: impl Into<ArcStr>) -> Self {
        self.placeholder_text = Some(text.into());
        self
    }

    /// Sets the field metrics: corner radius, border width, minimum height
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

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the selector is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the dropdown menu style.
    pub fn menu_style(mut self, style: SelectorMenuStyle) -> Self {
        self.menu_style = style;
        self
    }

    // --- MARK: WIDGETMUT

    /// Replaces the list of options and the selected index.
    ///
    /// The label is updated to show the newly selected option (or the
    /// placeholder when `selected` is `None`). An open menu is closed so it
    /// cannot submit an index into the new list.
    pub fn set_options(
        this: &mut WidgetMut<'_, Self>,
        options: Vec<ArcStr>,
        selected: Option<usize>,
    ) {
        let selected = selected.filter(|index| *index < options.len());
        if this.widget.options == options && this.widget.selected == selected {
            return;
        }
        // The parked menu still holds items built from the old options, so
        // the subwindow is dropped and rebuilt on the next open.
        if let Some(overlay) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.remove_subwindow(overlay);
        }
        this.widget.open_state.set(false);
        this.widget.menu_id = None;
        this.widget.scroll_area_id = None;
        this.widget.options = options;
        this.widget.selected = selected;
        Self::sync_label_mut(this);
    }

    /// Sets the placeholder shown when no option is selected.
    pub fn set_placeholder(this: &mut WidgetMut<'_, Self>, text: Option<ArcStr>) {
        if this.widget.placeholder_text != text {
            this.widget.placeholder_text = text;
            if this.widget.selected.is_none() {
                Self::sync_label_mut(this);
            }
        }
    }

    /// Sets whether the selector is disabled.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            if disabled {
                Self::close_menu_mut(this);
            }
            this.ctx.set_disabled(disabled);
            Self::sync_label_mut(this);
            this.ctx.request_pre_paint();
            this.ctx.request_cursor_icon_change();
        }
    }

    /// Sets the field colors for each interaction state.
    pub fn set_state_colors(this: &mut WidgetMut<'_, Self>, colors: TextInputStateColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the text colors: selected text, disabled selected text and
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

    /// Sets the field metrics: corner radius, border width, minimum height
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

    /// Sets the focus ring style.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring != focus_ring {
            this.widget.focus_ring = focus_ring;
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the dropdown menu style used by menus opened afterwards.
    pub fn set_menu_style(this: &mut WidgetMut<'_, Self>, style: SelectorMenuStyle) {
        if this.widget.menu_style != style {
            this.widget.menu_style = style;
            // A parked (closed) menu still carries the previous style, so it
            // is dropped and rebuilt on the next open. An open menu keeps its
            // style until it is closed.
            if !this.widget.open_state.get()
                && let Some(overlay) = this.ctx.get_attached_subwindow::<Overlay>()
            {
                this.ctx.remove_subwindow(overlay);
                this.widget.menu_id = None;
                this.widget.scroll_area_id = None;
            }
        }
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, MasonryLabel> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    /// Returns the index of the currently selected option, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Returns whether the dropdown menu is currently open.
    pub fn is_open(this: &WidgetMut<'_, Self>) -> bool {
        this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some()
    }

    // --- MARK: HELPERS

    fn label_content(&self, is_disabled: bool) -> (ArcStr, Color) {
        match self.selected.and_then(|index| self.options.get(index)) {
            Some(text) => {
                let color = if self.disabled || is_disabled {
                    self.disabled_text_color
                } else {
                    self.text_color
                };
                (text.clone(), color)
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

    fn toggle_menu(&mut self, ctx: &mut EventCtx<'_>) {
        if self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some() {
            self.close_menu(ctx);
            return;
        }
        if self.options.is_empty() {
            return;
        }

        // Opening highlights the selected option (or the first one) and
        // resets the type-to-select buffer.
        self.highlighted = Some(self.selected.unwrap_or(0));
        self.typeahead.clear();
        self.typeahead_at = None;

        // The subwindow is positioned at the field's window-space origin and
        // the Overlay places the menu below it, flipping and clamping inside
        // the window when needed.
        let position = ctx.to_window(ctx.border_box().origin());
        self.shared_anchor.set_origin(position);
        if let Some(overlay) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(overlay, position);
            self.sync_highlight(ctx);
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
        if let Some(overlay) = ctx.get_attached_subwindow::<Overlay>() {
            ctx.reposition_subwindow(overlay, HIDDEN_OVERLAY_POSITION);
        }
        ctx.request_accessibility_update();
    }

    /// Closes the menu from a [`WidgetMut`], e.g. when an item is picked or
    /// the selector is disabled.
    fn close_menu_mut(this: &mut WidgetMut<'_, Self>) {
        this.widget.open_state.set(false);
        if let Some(overlay) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.reposition_subwindow(overlay, HIDDEN_OVERLAY_POSITION);
        }
        this.ctx.request_accessibility_update();
    }

    /// Pushes the current highlight into the menu inside the overlay
    /// subwindow and scrolls it into view.
    fn sync_highlight(&self, ctx: &mut EventCtx<'_>) {
        if let Some(menu_id) = self.menu_id {
            let index = self.highlighted;
            ctx.mutate_later(menu_id, move |mut menu| {
                let mut menu = menu.downcast::<SelectorMenu>();
                SelectorMenu::set_highlight(&mut menu, index);
            });
        }
        if let (Some(scroll_area_id), Some(index)) = (self.scroll_area_id, self.highlighted) {
            // Items are stacked at `item_height` intervals below the menu
            // padding, so the target rect is computed without reaching into
            // the subwindow.
            let item_height = self.menu_style.item_height.get();
            let padding = self.menu_style.padding.get();
            let top = padding + index as f64 * item_height;
            let target = Rect::new(0.0, top, 1.0, item_height);
            ctx.mutate_later(scroll_area_id, move |mut area| {
                let mut area = area.downcast::<ScrollArea>();
                ScrollArea::scroll_to_show(&mut area, target);
            });
        }
    }

    /// Moves the highlight by `offset` items, wrapping around the list. With
    /// no highlight yet, a positive offset selects the first item and a
    /// negative one the last.
    fn highlight_offset(&mut self, offset: isize, ctx: &mut EventCtx<'_>) {
        let len = self.options.len();
        if len == 0 {
            return;
        }
        let next = match self.highlighted {
            Some(index) => (index as isize + offset).rem_euclid(len as isize) as usize,
            None if offset > 0 => 0,
            None => len - 1,
        };
        if self.highlighted != Some(next) {
            self.highlighted = Some(next);
            self.sync_highlight(ctx);
        }
    }

    /// Highlights the first (`last == false`) or last (`last == true`) item.
    fn highlight_edge(&mut self, last: bool, ctx: &mut EventCtx<'_>) {
        let len = self.options.len();
        if len == 0 {
            return;
        }
        let next = if last { len - 1 } else { 0 };
        if self.highlighted != Some(next) {
            self.highlighted = Some(next);
            self.sync_highlight(ctx);
        }
    }

    /// Selects the highlighted option, emitting [`SelectorChanged`] and
    /// closing the menu. With no highlight it just closes the menu.
    fn select_highlighted(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(index) = self.highlighted else {
            self.close_menu(ctx);
            return;
        };
        ctx.submit_action::<SelectorChanged>(SelectorChanged { index });
        self.close_menu(ctx);
    }

    /// Type-to-select: appends `text` to the buffer (reset after a one
    /// second pause) and highlights the first option starting with it,
    /// searching from the item after the current highlight and wrapping.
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

        let len = self.options.len();
        if len == 0 {
            return;
        }
        let needle = self.typeahead.to_lowercase();
        let start = self.highlighted.map_or(0, |index| (index + 1) % len);
        for offset in 0..len {
            let index = (start + offset) % len;
            if self.options[index].to_lowercase().starts_with(&needle) {
                if self.highlighted != Some(index) {
                    self.highlighted = Some(index);
                    self.sync_highlight(ctx);
                }
                return;
            }
        }
    }

    /// Builds the [`Overlay`] subwindow hosting the dropdown menu.
    ///
    /// The menu is placed below the field, aligned to its start edge, with
    /// window-aware flipping so it opens above the field when there is no
    /// room below and never leaves the window bounds. The subwindow stays
    /// attached while closed (parked offscreen) so the menu keeps its state
    /// between opens.
    fn build_overlay(&mut self, creator: WidgetId, anchor_window_origin: Point) -> NewWidget<Overlay> {
        let mut menu = SelectorMenu::new(
            creator,
            self.menu_style.clone(),
            Length::px(self.anchor_size.width),
        );
        for (index, option) in self.options.iter().enumerate() {
            menu = menu.with_item(SelectorItem::new(
                option.clone(),
                Some(index) == self.selected,
                Some(index) == self.highlighted,
                &self.menu_style,
            ));
        }
        let menu = NewWidget::new(menu);
        self.menu_id = Some(menu.id());
        let menu = menu.erased();
        // Long option lists scroll inside the menu instead of overflowing
        // the window. The scrollbar gutter keeps it from overlapping item
        // text.
        let child = match self.menu_style.max_height {
            Some(max_height) => {
                let area = ScrollArea::new(menu)
                    .constrain_horizontal(true)
                    .reserve_scrollbar_gutter(true)
                    .max_height(max_height);
                let area = area.prepare();
                self.scroll_area_id = Some(area.id());
                area.erased()
            }
            None => {
                self.scroll_area_id = None;
                menu
            }
        };
        Overlay::new(child, self.anchor_size)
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

impl Widget for Selector {
    type Action = SelectorChanged;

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
                button: None | Some(PointerButton::Primary),
                ..
            }) if ctx.is_active() && ctx.is_hovered() => {
                self.toggle_menu(ctx);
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
        let TextEvent::Keyboard(key_event) = event else {
            return;
        };
        let is_up = key_event.state == KeyState::Up;
        let is_down = key_event.state == KeyState::Down;

        if is_up && matches!(key_event.key, Key::Named(NamedKey::Escape)) {
            self.close_menu(ctx);
            return;
        }

        let menu_open =
            self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some();

        if menu_open {
            match &key_event.key {
                Key::Named(NamedKey::ArrowDown) if is_down => self.highlight_offset(1, ctx),
                Key::Named(NamedKey::ArrowUp) if is_down => self.highlight_offset(-1, ctx),
                Key::Named(NamedKey::Home) if is_down => self.highlight_edge(false, ctx),
                Key::Named(NamedKey::End) if is_down => self.highlight_edge(true, ctx),
                Key::Named(NamedKey::Enter) if is_up => self.select_highlighted(ctx),
                Key::Character(c) if c == " " => {
                    if is_up {
                        self.select_highlighted(ctx);
                    }
                }
                Key::Character(c) if is_down => self.typeahead_select(c, ctx),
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
        match axis {
            Axis::Horizontal => {
                let label = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| {
                        length.saturating_sub(Length::px(pad_x + self.chevron_space.get()))
                    }),
                );
                label
                    .saturating_add(Length::px(pad_x + self.chevron_space.get()))
                    .max(Length::px(SELECTOR_MIN_WIDTH))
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
        // The overlay anchors to the field's border box, which is the content
        // box plus the border-box insets.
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
        let content = Rect::new(
            pad_l,
            pad_t,
            (size.width - pad_r).max(pad_l),
            (size.height - pad_b).max(pad_t),
        );
        let label_width = (content.width() - self.chevron_space.get()).max(0.0);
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
            // `Rect::inset` expands on positive values, so negate to shrink.
            let inset = border_width * 0.5;
            let border_rect = rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((corner_radius - inset).max(0.0));
            painter
                .stroke(border_shape, &Stroke::new(border_width), colors.border)
                .draw();
        }

        // Chevron at the right edge of the field.
        let chevron_color = if disabled {
            self.disabled_text_color
        } else {
            self.text_color
        };
        let chevron_size = self.chevron_size.get().max(0.0);
        if chevron_size > 0.0 && chevron_color.components[3] > 0.0 {
            let cx = rect.x1 - self.padding.right.get() - self.chevron_space.get() * 0.5;
            let cy = rect.y0 + rect.height() * 0.5;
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
        if let Some(text) = self.selected.and_then(|index| self.options.get(index)) {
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
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use xilem::{Color, masonry::testing::TestHarness};

    fn test_colors() -> TextInputStateColors {
        let state = TextInputColors::new(Color::TRANSPARENT, Color::TRANSPARENT);
        TextInputStateColors::new(state, state, state, state, state)
    }

    fn test_selector() -> Selector {
        Selector::new(
            NewWidget::new(MasonryLabel::new("Select")),
            vec!["One".into(), "Two".into(), "Three".into()],
            None,
            test_colors(),
        )
    }

    #[test]
    fn menu_opens_as_overlay_and_toggles() {
        let mut harness = test_support::harness(test_selector());

        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| {
            assert!(Selector::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_some());
        });

        // Clicking the field again closes the menu; the subwindow stays
        // attached, parked offscreen.
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| {
            assert!(!Selector::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_some());
        });

        // Reopening reuses the parked subwindow.
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(Selector::is_open(&widget)));
    }

    #[test]
    fn expanded_state_reflects_menu_visibility() {
        let mut harness = test_support::harness(test_selector());
        let tag = harness.root_tag();

        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("selector should have an access node");
        assert_eq!(node.data().is_expanded(), Some(false));

        harness.mouse_click_on(tag, None);
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("selector should have an access node");
        assert_eq!(node.data().is_expanded(), Some(true));

        harness.mouse_click_on(tag, None);
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("selector should have an access node");
        assert_eq!(node.data().is_expanded(), Some(false));
    }

    #[test]
    fn escape_closes_open_menu() {
        let mut harness = test_support::harness(test_selector());
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(Selector::is_open(&widget)));

        harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Escape)));
        harness.edit_root_widget(|widget| assert!(!Selector::is_open(&widget)));
    }

    #[test]
    fn set_options_drops_menu_for_rebuild() {
        let mut harness = test_support::harness(test_selector());
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|mut widget| {
            assert!(Selector::is_open(&widget));
            Selector::set_options(
                &mut widget,
                vec!["Alpha".into(), "Beta".into()],
                Some(1),
            );
            assert!(!Selector::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_none());
        });

        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(Selector::is_open(&widget)));
    }

    #[test]
    fn disabling_closes_open_menu() {
        let mut harness = test_support::harness(test_selector());
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|mut widget| {
            assert!(Selector::is_open(&widget));
            Selector::set_disabled(&mut widget, true);
            assert!(!Selector::is_open(&widget));
        });
    }

    fn open_menu(harness: &mut TestHarness<Selector>) {
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(Selector::is_open(&widget)));
    }

    fn key(harness: &mut TestHarness<Selector>, key: Key, up: bool) {
        let event = if up {
            TextEvent::key_up(key)
        } else {
            TextEvent::key_down(key)
        };
        harness.process_text_event(event);
    }

    fn selected_index(
        harness: &mut TestHarness<Selector>,
    ) -> Option<usize> {
        harness.pop_action::<SelectorChanged>().map(|(action, _)| action.index)
    }

    #[test]
    fn arrow_keys_move_highlight_and_enter_selects() {
        let mut harness = test_support::harness(test_selector());
        open_menu(&mut harness);

        // Opens with the first option highlighted (no selection).
        key(&mut harness, Key::Named(NamedKey::ArrowDown), false);
        key(&mut harness, Key::Named(NamedKey::ArrowDown), false);
        harness.edit_root_widget(|widget| assert!(Selector::is_open(&widget)));

        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(selected_index(&mut harness), Some(2));
        harness.edit_root_widget(|widget| assert!(!Selector::is_open(&widget)));
    }

    #[test]
    fn arrow_up_wraps_to_last_item() {
        let mut harness = test_support::harness(test_selector());
        open_menu(&mut harness);

        key(&mut harness, Key::Named(NamedKey::ArrowUp), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(selected_index(&mut harness), Some(2));
    }

    #[test]
    fn home_and_end_jump_to_edges() {
        let mut harness = test_support::harness(test_selector());
        open_menu(&mut harness);

        key(&mut harness, Key::Named(NamedKey::End), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(selected_index(&mut harness), Some(2));

        open_menu(&mut harness);
        key(&mut harness, Key::Named(NamedKey::Home), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(selected_index(&mut harness), Some(0));
    }

    #[test]
    fn typeahead_selects_first_match_after_highlight() {
        let mut harness = test_support::harness(test_selector());
        open_menu(&mut harness);

        // "t" matches "Two" and "Three"; the search starts after the
        // highlighted first item, so "Two" wins.
        key(&mut harness, Key::Character("t".into()), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(selected_index(&mut harness), Some(1));
    }

    #[test]
    fn menu_style_caps_height_by_default() {
        assert_eq!(
            SelectorMenuStyle::default().max_height,
            Some(Length::px(320.0))
        );
    }

    #[test]
    fn empty_options_never_open() {
        let selector = Selector::new(
            NewWidget::new(MasonryLabel::new("Select")),
            Vec::new(),
            None,
            test_colors(),
        );
        let mut harness = test_support::harness(selector);
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| {
            assert!(!Selector::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_none());
        });
    }
}
