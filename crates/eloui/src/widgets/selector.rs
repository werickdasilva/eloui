//! Low-level themed selector (dropdown select) widget.

use xilem::masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, NoAction, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent,
        PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Subwindow, SubwindowType, TextEvent,
        Update, UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, BezPath, Cap, Join, Point, Rect, Size, Stroke, Vec2},
    layout::{LayoutSize, LenDef, LenReq, Length, SizeDef},
    parley::{LineHeight, StyleProperty},
    properties::{ContentColor, Padding},
    widgets::Label as MasonryLabel,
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
        }
    }
}

/// A single option row inside a [`SelectorMenu`].
struct SelectorItem {
    label: WidgetPod<MasonryLabel>,
    colors: SelectorItemColors,
    selected: bool,
    height: Length,
    padding_x: Length,
    corner_radius: Length,
}

impl SelectorItem {
    fn new(text: ArcStr, selected: bool, style: &SelectorMenuStyle) -> Self {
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
            height: style.item_height,
            padding_x: style.item_padding_x,
            corner_radius: style.item_corner_radius,
        }
    }

    fn background(&self, hovered: bool) -> Color {
        if hovered {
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
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }
}

/// The dropdown menu of a [`Selector`], shown in an attached subwindow.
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

        let self_id = ctx.subwindow_id().unwrap();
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
            if selector
                .ctx
                .get_attached_subwindow::<SelectorMenu>()
                .is_none()
            {
                return;
            }
            selector
                .ctx
                .submit_action::<SelectorChanged>(SelectorChanged { index });
            selector.ctx.remove_subwindow(self_id);
        });
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        match event {
            TextEvent::WindowFocusChange(false) => {
                ctx.remove_subwindow(ctx.subwindow_id().unwrap());
            }
            TextEvent::Keyboard(key_event)
                if key_event.state == KeyState::Up
                    && matches!(key_event.key, Key::Named(NamedKey::Escape)) =>
            {
                ctx.remove_subwindow(ctx.subwindow_id().unwrap());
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

    fn as_subwindow(&mut self) -> Option<&mut dyn Subwindow> {
        Some(self)
    }
}

impl Subwindow for SelectorMenu {
    fn capture_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let remove = match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => !ctx
                .border_box()
                .contains(ctx.local_position(state.position)),
            PointerEvent::Cancel(..) => true,
            _ => false,
        };
        if remove {
            ctx.remove_subwindow(ctx.subwindow_id().unwrap());
        }
    }
}

/// A dropdown selector (single-select combo box) with themed colors and a
/// focus ring.
///
/// The widget paints its field chrome (background, border, focus ring and a
/// chevron) and keeps a [`Label`](MasonryLabel) child showing the selected
/// option or placeholder. Clicking it, or pressing Space/Enter/arrow keys,
/// opens a menu in an attached subwindow; picking an option emits a
/// [`SelectorChanged`] action.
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
        if let Some(menu) = this.ctx.get_attached_subwindow::<SelectorMenu>() {
            this.ctx.remove_subwindow(menu);
        }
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
            if disabled && let Some(menu) = this.ctx.get_attached_subwindow::<SelectorMenu>() {
                this.ctx.remove_subwindow(menu);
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
        if let Some(menu) = ctx.get_attached_subwindow::<SelectorMenu>() {
            ctx.remove_subwindow(menu);
            return;
        }
        if self.options.is_empty() {
            return;
        }

        let border_box = ctx.border_box();
        let mut menu = SelectorMenu::new(
            ctx.widget_id(),
            self.menu_style.clone(),
            Length::px(border_box.size().width),
        );
        for (index, option) in self.options.iter().enumerate() {
            menu = menu.with_item(SelectorItem::new(
                option.clone(),
                Some(index) == self.selected,
                &self.menu_style,
            ));
        }
        ctx.create_attached_subwindow(
            SubwindowType::Other,
            NewWidget::new(menu),
            ctx.to_window(border_box.origin()) + Vec2::new(0.0, border_box.size().height),
        );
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
        if key_event.state == KeyState::Up && matches!(key_event.key, Key::Named(NamedKey::Escape))
        {
            if let Some(menu) = ctx.get_attached_subwindow::<SelectorMenu>() {
                ctx.remove_subwindow(menu);
            }
            return;
        }
        if key_event.state == KeyState::Up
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
