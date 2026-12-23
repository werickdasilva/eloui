//! Low-level themed action menu widget.

use std::time::{Duration, Instant};

use xilem::masonry::{
    accesskit::{Action as AccessAction, HasPopup, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, NoAction, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent,
        PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, SubwindowType, TextEvent, Update,
        UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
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
    widgets::paint_focus_ring,
};

/// Stroke width of the dropdown chevron, in pixels.
const CHEVRON_STROKE_WIDTH: f64 = 1.5;

/// A single entry in a [`Menu`].
///
/// Entries are either activatable actions or horizontal separators. Separators
/// are skipped by keyboard navigation and do not consume an action index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuEntry {
    label: Option<ArcStr>,
    disabled: bool,
}

impl MenuEntry {
    /// Creates an activatable action entry with the given label.
    pub fn action(label: impl Into<ArcStr>) -> Self {
        Self {
            label: Some(label.into()),
            disabled: false,
        }
    }

    /// Creates a horizontal separator entry.
    pub const fn separator() -> Self {
        Self {
            label: None,
            disabled: false,
        }
    }

    /// Sets whether this action entry is disabled.
    ///
    /// Disabled entries stay visible but cannot be focused or activated.
    /// Calling this on a separator has no effect.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if self.label.is_some() {
            self.disabled = disabled;
        }
        self
    }

    /// Returns the label of an action entry, or `None` for a separator.
    pub fn label(&self) -> Option<&ArcStr> {
        self.label.as_ref()
    }

    /// Returns `true` for a separator entry.
    pub const fn is_separator(&self) -> bool {
        self.label.is_none()
    }

    /// Returns whether this entry is a disabled action.
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// The action emitted by [`Menu`] when the user activates an action entry.
///
/// The index counts action entries only, skipping separators. The widget is
/// stateless with respect to actions: the parent handles the emitted index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuAction {
    /// The index of the activated action entry.
    pub index: usize,
}

/// The colors of a [`Menu`] trigger button in its interaction states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTriggerColors {
    /// The background color in the default state.
    pub background: Color,
    /// The background color while hovered, pressed or open.
    pub hovered: Color,
    /// The border color.
    pub border: Color,
    /// The trigger label and chevron color.
    pub text: Color,
    /// The trigger label and chevron color while disabled.
    pub disabled_text: Color,
}

impl MenuTriggerColors {
    /// Creates trigger colors.
    pub const fn new(
        background: Color,
        hovered: Color,
        border: Color,
        text: Color,
        disabled_text: Color,
    ) -> Self {
        Self {
            background,
            hovered,
            border,
            text,
            disabled_text,
        }
    }

    /// Derives trigger colors from a color scheme.
    ///
    /// The trigger uses a `surface_container` background, a
    /// `surface_container_high` hover/open state, an `outline_variant` border
    /// and `on_surface`/`on_surface_variant` text colors.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        Self::new(
            scheme.surface_container,
            scheme.surface_container_high,
            scheme.outline_variant,
            scheme.on_surface,
            scheme.on_surface_variant,
        )
    }
}

impl Default for MenuTriggerColors {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

/// The background and text colors of an action item in a [`Menu`] panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuItemColors {
    /// The background color in the default state (usually transparent).
    pub background: Color,
    /// The background color while hovered or keyboard-highlighted.
    pub hovered: Color,
    /// The text color of enabled items.
    pub text: Color,
    /// The text color of disabled items.
    pub disabled_text: Color,
}

impl MenuItemColors {
    /// Creates a set of item colors.
    pub const fn new(background: Color, hovered: Color, text: Color, disabled_text: Color) -> Self {
        Self {
            background,
            hovered,
            text,
            disabled_text,
        }
    }
}

/// The visual style of the dropdown panel opened by a [`Menu`].
///
/// The style is copied into the panel when it opens, so changing it only
/// affects menus opened afterwards.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuStyle {
    /// The panel background color.
    pub background: Color,
    /// The panel border color.
    pub border: Color,
    /// The panel corner radius.
    pub corner_radius: Length,
    /// The panel border width.
    pub border_width: Length,
    /// The padding between the panel border and its entries.
    pub padding: Length,
    /// The height of each action item.
    pub item_height: Length,
    /// The horizontal padding inside each action item.
    pub item_padding_x: Length,
    /// The corner radius of action items.
    pub item_corner_radius: Length,
    /// The typography of action items.
    pub item_text_style: TextStyle,
    /// The colors of action items.
    pub item_colors: MenuItemColors,
    /// The color of separator lines.
    pub separator_color: Color,
    /// The thickness of separator lines.
    pub separator_thickness: Length,
    /// The vertical space above and below each separator.
    pub separator_margin_y: Length,
    /// The maximum height of the panel. Taller panels scroll inside a
    /// [`ScrollArea`]; `None` leaves the height unbounded.
    pub max_height: Option<Length>,
}

impl MenuStyle {
    /// Derives panel colors, typography and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        Self {
            background: scheme.surface_container,
            border: scheme.outline_variant,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            padding: Length::px(4.0),
            item_height: Length::px(36.0),
            item_padding_x: Length::px(12.0),
            item_corner_radius: Length::px(4.0),
            item_text_style: TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium),
            item_colors: MenuItemColors::new(
                Color::TRANSPARENT,
                scheme.surface_container_high,
                scheme.on_surface,
                scheme.on_surface_variant,
            ),
            separator_color: scheme.outline_variant,
            separator_thickness: Length::px(1.0),
            separator_margin_y: Length::px(4.0),
            max_height: Some(Length::px(320.0)),
        }
    }

    fn separator_height(&self) -> Length {
        self.separator_margin_y
            .saturating_add(self.separator_margin_y)
            .saturating_add(self.separator_thickness)
    }
}

impl Default for MenuStyle {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

/// A single action row inside a [`MenuPanel`].
struct MenuActionItem {
    label: WidgetPod<MasonryLabel>,
    colors: MenuItemColors,
    disabled: bool,
    highlighted: bool,
    height: Length,
    padding_x: Length,
    corner_radius: Length,
}

impl MenuActionItem {
    fn new(text: ArcStr, disabled: bool, highlighted: bool, style: &MenuStyle) -> Self {
        let text_style = style.item_text_style;
        let label = MasonryLabel::new(text)
            .with_style(StyleProperty::FontSize(text_style.font_size))
            .with_style(StyleProperty::FontWeight(text_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                text_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(text_style.letter_spacing));
        let text_color = if disabled {
            style.item_colors.disabled_text
        } else {
            style.item_colors.text
        };
        let label = NewWidget::new(label)
            .with_props(ContentColor::new(text_color))
            .to_pod();
        Self {
            label,
            colors: style.item_colors,
            disabled,
            highlighted,
            height: style.item_height,
            padding_x: style.item_padding_x,
            corner_radius: style.item_corner_radius,
        }
    }

    fn background(&self, hovered: bool) -> Color {
        if self.disabled {
            self.colors.background
        } else if hovered || self.highlighted {
            self.colors.hovered
        } else {
            self.colors.background
        }
    }
}

impl Widget for MenuActionItem {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if self.disabled {
            return;
        }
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
}

/// A horizontal separator inside a [`MenuPanel`].
struct MenuSeparator {
    color: Color,
    thickness: Length,
    margin_y: Length,
}

impl MenuSeparator {
    fn new(style: &MenuStyle) -> Self {
        Self {
            color: style.separator_color,
            thickness: style.separator_thickness,
            margin_y: style.separator_margin_y,
        }
    }

    fn height(&self) -> Length {
        self.margin_y
            .saturating_add(self.margin_y)
            .saturating_add(self.thickness)
    }
}

impl Widget for MenuSeparator {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &PointerEvent,
    ) {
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

    fn update(
        &mut self,
        _ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &Update,
    ) {
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        match axis {
            Axis::Horizontal => Length::ZERO,
            Axis::Vertical => self.height(),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        if self.color.components[3] <= 0.0 {
            return;
        }
        let rect = ctx.border_box();
        let thickness = self.thickness.get().max(0.0);
        let center_y = rect.y0 + rect.height() * 0.5;
        let line = Rect::new(
            rect.x0,
            center_y - thickness * 0.5,
            rect.x1,
            center_y + thickness * 0.5,
        );
        painter.fill(line, self.color).draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::Splitter
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[])
    }
}

enum MenuPanelChild {
    Item {
        pod: WidgetPod<MenuActionItem>,
        action_index: usize,
        disabled: bool,
    },
    Separator(WidgetPod<MenuSeparator>),
}

/// The dropdown panel of a [`Menu`], hosted inside an [`Overlay`] subwindow.
struct MenuPanel {
    creator: WidgetId,
    children: Vec<MenuPanelChild>,
    style: MenuStyle,
    width: Length,
}

impl MenuPanel {
    fn new(creator: WidgetId, style: MenuStyle, width: Length) -> Self {
        Self {
            creator,
            children: Vec::new(),
            style,
            width,
        }
    }

    fn with_action(mut self, action: MenuActionItem, action_index: usize, disabled: bool) -> Self {
        self.children.push(MenuPanelChild::Item {
            pod: WidgetPod::new(action),
            action_index,
            disabled,
        });
        self
    }

    fn with_separator(mut self, separator: MenuSeparator) -> Self {
        self.children
            .push(MenuPanelChild::Separator(WidgetPod::new(separator)));
        self
    }

    /// Sets the keyboard-highlighted action index, repainting items whose flag
    /// changed. `index` is an action index (separators excluded).
    fn set_highlight(this: &mut WidgetMut<'_, Self>, index: Option<usize>) {
        for child in &mut this.widget.children {
            if let MenuPanelChild::Item {
                pod, action_index, ..
            } = child
            {
                let mut item = this.ctx.get_mut(pod);
                let highlighted = Some(*action_index) == index;
                if item.widget.highlighted != highlighted {
                    item.widget.highlighted = highlighted;
                    item.ctx.request_pre_paint();
                }
            }
        }
    }

    fn target_id(&self, target: WidgetId) -> Option<(usize, bool)> {
        self.children.iter().find_map(|child| match child {
            MenuPanelChild::Item {
                pod,
                action_index,
                disabled,
            } if pod.id() == target => Some((*action_index, *disabled)),
            _ => None,
        })
    }

    fn activate_on_creator(&self, ctx: &mut EventCtx<'_>, index: usize) {
        ctx.mutate_later(self.creator, move |mut menu| {
            let mut menu = menu.downcast::<Menu>();
            if !menu.widget.open_state.get() {
                return;
            }
            menu.ctx.submit_action::<MenuAction>(MenuAction { index });
            Menu::close_menu_mut(&mut menu);
        });
    }
}

impl Widget for MenuPanel {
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

        let Some((index, disabled)) = self.target_id(ctx.target()) else {
            return;
        };
        if disabled {
            return;
        }
        self.activate_on_creator(ctx, index);
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if event.action != AccessAction::Click {
            return;
        }
        let Some((index, disabled)) = self.target_id(ctx.target()) else {
            return;
        };
        if disabled {
            return;
        }
        self.activate_on_creator(ctx, index);
    }

    fn on_text_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &TextEvent,
    ) {
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in &mut self.children {
            match child {
                MenuPanelChild::Item { pod, .. } => ctx.register_child(pod),
                MenuPanelChild::Separator(pod) => ctx.register_child(pod),
            }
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
                    let length = match child {
                        MenuPanelChild::Item { pod, .. } => {
                            ctx.compute_length(pod, auto_length, context_size, axis, cross_length)
                        }
                        MenuPanelChild::Separator(_) => Length::ZERO,
                    };
                    max = max.max(length);
                }
                max.saturating_add(padding).max(self.width)
            }
            Axis::Vertical => {
                let mut total = Length::ZERO;
                for child in &mut self.children {
                    let length = match child {
                        MenuPanelChild::Item { pod, .. } => {
                            ctx.compute_length(pod, auto_length, context_size, axis, cross_length)
                        }
                        MenuPanelChild::Separator(pod) => {
                            ctx.compute_length(pod, auto_length, context_size, axis, cross_length)
                        }
                    };
                    total = total.saturating_add(length);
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
            match child {
                MenuPanelChild::Item { pod, .. } => {
                    let child_size = ctx.compute_size(
                        pod,
                        SizeDef::new(
                            LenDef::Fixed(Length::px(inner_width)),
                            LenDef::Fixed(self.style.item_height),
                        ),
                        size.into(),
                    );
                    ctx.run_layout(pod, child_size);
                    ctx.place_child(pod, Point::new(padding, y));
                    y += child_size.height;
                }
                MenuPanelChild::Separator(pod) => {
                    let height = self.style.separator_height();
                    let child_size = ctx.compute_size(
                        pod,
                        SizeDef::new(
                            LenDef::Fixed(Length::px(inner_width)),
                            LenDef::Fixed(height),
                        ),
                        size.into(),
                    );
                    ctx.run_layout(pod, child_size);
                    ctx.place_child(pod, Point::new(padding, y));
                    y += child_size.height;
                }
            }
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
        self.children
            .iter()
            .map(|child| match child {
                MenuPanelChild::Item { pod, .. } => pod.id(),
                MenuPanelChild::Separator(pod) => pod.id(),
            })
            .collect()
    }
}

/// A dropdown action menu button with themed colors and a focus ring.
///
/// The widget paints its trigger button (background, border, focus ring and a
/// chevron) and keeps a [`Label`](MasonryLabel) child showing the trigger
/// text. Clicking it, or pressing Space/Enter/arrow keys, opens a menu in an
/// [`Overlay`] subwindow anchored to the trigger; the panel flips above the
/// trigger and clamps to the window bounds when there is no room below.
/// Activating an action entry emits a [`MenuAction`] action and closes the
/// menu. Separators and disabled entries are skipped during keyboard
/// navigation and cannot be activated.
///
/// The higher-level [`MenuView`](crate::view::MenuView) creates this widget
/// and maps action indices to application callbacks.
pub struct Menu {
    label: WidgetPod<MasonryLabel>,
    entries: Vec<MenuEntry>,
    colors: MenuTriggerColors,
    corner_radius: Length,
    border_width: Length,
    min_height: Length,
    padding: Padding,
    chevron_space: Length,
    chevron_size: Length,
    focus_ring: FocusRing,
    disabled: bool,
    panel_style: MenuStyle,
    gap: Length,
    anchor_size: Size,
    open_state: SharedOpenState,
    shared_anchor: SharedAnchorGeometry,
    /// The keyboard-highlighted action index (separators excluded).
    highlighted: Option<usize>,
    /// Ids of the widgets inside the overlay subwindow, used to push
    /// highlight and scroll updates into it.
    panel_id: Option<WidgetId>,
    scroll_area_id: Option<WidgetId>,
    /// Buffer for type-to-activate, reset after a pause or when the menu
    /// closes.
    typeahead: String,
    typeahead_at: Option<Instant>,
}

impl Menu {
    /// Creates a closed menu button with a label child and entries.
    pub fn new(label: NewWidget<MasonryLabel>, entries: Vec<MenuEntry>) -> Self {
        Self {
            label: label.to_pod(),
            entries,
            colors: MenuTriggerColors::default(),
            corner_radius: Length::px(8.0),
            border_width: Length::px(1.0),
            min_height: Length::px(40.0),
            padding: Padding::ZERO,
            chevron_space: Length::px(24.0),
            chevron_size: Length::px(10.0),
            focus_ring: FocusRing::default(),
            disabled: false,
            panel_style: MenuStyle::default(),
            gap: Length::ZERO,
            anchor_size: Size::ZERO,
            open_state: SharedOpenState::new(),
            shared_anchor: SharedAnchorGeometry::new(Size::ZERO),
            highlighted: None,
            panel_id: None,
            scroll_area_id: None,
            typeahead: String::new(),
            typeahead_at: None,
        }
    }

    /// Sets the trigger colors.
    pub fn colors(mut self, colors: MenuTriggerColors) -> Self {
        self.colors = colors;
        self
    }

    /// Sets the trigger metrics: corner radius, border width, minimum height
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

    /// Sets whether the menu button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the dropdown panel style.
    pub fn panel_style(mut self, style: MenuStyle) -> Self {
        self.panel_style = style;
        self
    }

    /// Sets the gap between the trigger and the dropdown panel.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = gap;
        self
    }

    // --- MARK: WIDGETMUT

    /// Replaces the menu entries.
    ///
    /// An open or parked panel is dropped so it cannot activate an index into
    /// the old entry list; the panel is rebuilt on the next open.
    pub fn set_entries(this: &mut WidgetMut<'_, Self>, entries: Vec<MenuEntry>) {
        if this.widget.entries == entries {
            return;
        }
        Self::drop_panel(this);
        this.widget.entries = entries;
    }

    /// Sets whether the menu button is disabled.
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

    /// Sets the trigger colors.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: MenuTriggerColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            Self::sync_label_mut(this);
            this.ctx.request_pre_paint();
        }
    }

    /// Sets the trigger metrics: corner radius, border width, minimum height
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

    /// Sets the dropdown panel style used by panels opened afterwards.
    pub fn set_panel_style(this: &mut WidgetMut<'_, Self>, style: MenuStyle) {
        if this.widget.panel_style != style {
            this.widget.panel_style = style;
            Self::drop_panel(this);
        }
    }

    /// Sets the gap between the trigger and the dropdown panel.
    pub fn set_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.gap != gap {
            this.widget.gap = gap;
            Self::drop_panel(this);
        }
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, MasonryLabel> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    /// Returns whether the dropdown menu is currently open.
    pub fn is_open(this: &WidgetMut<'_, Self>) -> bool {
        this.widget.open_state.get() && this.ctx.get_attached_subwindow::<Overlay>().is_some()
    }

    // --- MARK: HELPERS

    fn text_color(&self) -> Color {
        if self.disabled {
            self.colors.disabled_text
        } else {
            self.colors.text
        }
    }

    fn sync_label(&mut self, ctx: &mut UpdateCtx<'_>) {
        let color = if self.disabled || ctx.is_disabled() {
            self.colors.disabled_text
        } else {
            self.colors.text
        };
        ctx.mutate_child_later(&mut self.label, move |mut label| {
            label.insert_prop(ContentColor::new(color));
        });
    }

    fn sync_label_mut(this: &mut WidgetMut<'_, Self>) {
        let color = if this.ctx.is_disabled() {
            this.widget.colors.disabled_text
        } else {
            this.widget.text_color()
        };
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                label.insert_prop(ContentColor::new(color));
            });
        this.ctx.request_render();
    }

    fn drop_panel(this: &mut WidgetMut<'_, Self>) {
        if let Some(overlay) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx.remove_subwindow(overlay);
        }
        this.widget.open_state.set(false);
        this.widget.panel_id = None;
        this.widget.scroll_area_id = None;
        this.widget.highlighted = None;
        this.ctx.request_accessibility_update();
    }

    fn enabled_actions(&self) -> Vec<usize> {
        let mut actions = Vec::new();
        let mut action_index = 0;
        for entry in &self.entries {
            if entry.is_separator() {
                continue;
            }
            if !entry.is_disabled() {
                actions.push(action_index);
            }
            action_index += 1;
        }
        actions
    }

    fn first_enabled_action(&self) -> Option<usize> {
        self.enabled_actions().into_iter().next()
    }

    fn last_enabled_action(&self) -> Option<usize> {
        self.enabled_actions().into_iter().next_back()
    }

    fn action_label(&self, wanted: usize) -> Option<&ArcStr> {
        let mut action_index = 0;
        for entry in &self.entries {
            if entry.is_separator() {
                continue;
            }
            if action_index == wanted {
                return entry.label();
            }
            action_index += 1;
        }
        None
    }

    /// Computes the panel-local vertical rect of an action item, accounting
    /// for separators before it.
    fn action_rect(&self, wanted: usize) -> Option<Rect> {
        let mut action_index = 0;
        let mut y = self.panel_style.padding.get();
        for entry in &self.entries {
            if entry.is_separator() {
                y += self.panel_style.separator_height().get();
                continue;
            }
            let height = self.panel_style.item_height.get();
            if action_index == wanted {
                return Some(Rect::new(0.0, y, 1.0, height));
            }
            action_index += 1;
            y += height;
        }
        None
    }

    fn toggle_menu(&mut self, ctx: &mut EventCtx<'_>) {
        if self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some() {
            self.close_menu(ctx);
            return;
        }
        if self.entries.is_empty() {
            return;
        }

        // Opening highlights the first enabled action and resets the
        // type-to-activate buffer.
        self.highlighted = self.first_enabled_action();
        self.typeahead.clear();
        self.typeahead_at = None;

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

    /// Closes the menu from a [`WidgetMut`], e.g. when an item is activated
    /// or the trigger is disabled.
    fn close_menu_mut(this: &mut WidgetMut<'_, Self>) {
        this.widget.open_state.set(false);
        if let Some(overlay) = this.ctx.get_attached_subwindow::<Overlay>() {
            this.ctx
                .reposition_subwindow(overlay, HIDDEN_OVERLAY_POSITION);
        }
        this.ctx.request_accessibility_update();
    }

    /// Pushes the current highlight into the panel inside the overlay
    /// subwindow and scrolls it into view.
    fn sync_highlight(&self, ctx: &mut EventCtx<'_>) {
        if let Some(panel_id) = self.panel_id {
            let index = self.highlighted;
            ctx.mutate_later(panel_id, move |mut panel| {
                let mut panel = panel.downcast::<MenuPanel>();
                MenuPanel::set_highlight(&mut panel, index);
            });
        }
        if let (Some(scroll_area_id), Some(index)) = (self.scroll_area_id, self.highlighted)
            && let Some(target) = self.action_rect(index)
        {
            ctx.mutate_later(scroll_area_id, move |mut area| {
                let mut area = area.downcast::<ScrollArea>();
                ScrollArea::scroll_to_show(&mut area, target);
            });
        }
    }

    /// Moves the highlight by `offset` enabled actions, wrapping around. With
    /// no highlight yet, a positive offset selects the first enabled action
    /// and a negative one the last.
    fn highlight_offset(&mut self, offset: isize, ctx: &mut EventCtx<'_>) {
        let enabled = self.enabled_actions();
        if enabled.is_empty() {
            return;
        }
        let current = self
            .highlighted
            .and_then(|index| enabled.iter().position(|candidate| *candidate == index));
        let next_position = match current {
            Some(position) => {
                (position as isize + offset).rem_euclid(enabled.len() as isize) as usize
            }
            None if offset > 0 => 0,
            None => enabled.len() - 1,
        };
        let next = enabled[next_position];
        if self.highlighted != Some(next) {
            self.highlighted = Some(next);
            self.sync_highlight(ctx);
        }
    }

    /// Highlights the first (`last == false`) or last (`last == true`)
    /// enabled action.
    fn highlight_edge(&mut self, last: bool, ctx: &mut EventCtx<'_>) {
        let next = if last {
            self.last_enabled_action()
        } else {
            self.first_enabled_action()
        };
        if let Some(next) = next
            && self.highlighted != Some(next)
        {
            self.highlighted = Some(next);
            self.sync_highlight(ctx);
        }
    }

    /// Activates the highlighted action, emitting [`MenuAction`] and closing
    /// the menu. With no highlight it just closes the menu.
    fn activate_highlighted(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(index) = self.highlighted else {
            self.close_menu(ctx);
            return;
        };
        if self
            .enabled_actions()
            .iter()
            .any(|candidate| *candidate == index)
        {
            ctx.submit_action::<MenuAction>(MenuAction { index });
        }
        self.close_menu(ctx);
    }

    /// Type-to-activate: appends `text` to the buffer (reset after a one
    /// second pause) and highlights the first enabled action starting with
    /// it, searching from the action after the current highlight and
    /// wrapping.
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

        let enabled = self.enabled_actions();
        if enabled.is_empty() {
            return;
        }
        let needle = self.typeahead.to_lowercase();
        let start = self
            .highlighted
            .and_then(|index| enabled.iter().position(|candidate| *candidate == index))
            .map_or(0, |position| (position + 1) % enabled.len());
        for offset in 0..enabled.len() {
            let action_index = enabled[(start + offset) % enabled.len()];
            let Some(label) = self.action_label(action_index) else {
                continue;
            };
            if label.to_lowercase().starts_with(&needle) {
                if self.highlighted != Some(action_index) {
                    self.highlighted = Some(action_index);
                    self.sync_highlight(ctx);
                }
                return;
            }
        }
    }

    /// Builds the [`Overlay`] subwindow hosting the dropdown panel.
    fn build_overlay(
        &mut self,
        creator: WidgetId,
        anchor_window_origin: Point,
    ) -> NewWidget<Overlay> {
        let mut panel = MenuPanel::new(
            creator,
            self.panel_style.clone(),
            Length::px(self.anchor_size.width),
        );
        let mut action_index = 0;
        for entry in &self.entries {
            if entry.is_separator() {
                panel = panel.with_separator(MenuSeparator::new(&self.panel_style));
                continue;
            }
            let label = entry.label().cloned().unwrap_or_default();
            let disabled = entry.is_disabled();
            panel = panel.with_action(
                MenuActionItem::new(
                    label,
                    disabled,
                    self.highlighted == Some(action_index),
                    &self.panel_style,
                ),
                action_index,
                disabled,
            );
            action_index += 1;
        }
        let panel = NewWidget::new(panel);
        self.panel_id = Some(panel.id());
        let panel = panel.erased();
        let child = match self.panel_style.max_height {
            Some(max_height) => {
                let area = ScrollArea::new(panel)
                    .constrain_horizontal(true)
                    .reserve_scrollbar_gutter(true)
                    .max_height(max_height);
                let area = area.prepare();
                self.scroll_area_id = Some(area.id());
                area.erased()
            }
            None => {
                self.scroll_area_id = None;
                panel
            }
        };
        Overlay::new(child, self.anchor_size)
            .placement(
                OverlayPlacement::bottom()
                    .with_align(OverlayAlign::Start)
                    .with_flip(true),
            )
            .gap(self.gap)
            .anchor_window_origin(anchor_window_origin)
            .shared_anchor(self.shared_anchor.clone())
            .dismiss_on_outside_click(true)
            .dismiss_on_escape(true)
            .persistent_open(self.open_state.clone())
            .prepare()
    }
}

impl Widget for Menu {
    type Action = MenuAction;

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

        let menu_open = self.open_state.get() && ctx.get_attached_subwindow::<Overlay>().is_some();

        if menu_open {
            match &key_event.key {
                Key::Named(NamedKey::ArrowDown) if is_down => self.highlight_offset(1, ctx),
                Key::Named(NamedKey::ArrowUp) if is_down => self.highlight_offset(-1, ctx),
                Key::Named(NamedKey::Home) if is_down => self.highlight_edge(false, ctx),
                Key::Named(NamedKey::End) if is_down => self.highlight_edge(true, ctx),
                Key::Named(NamedKey::Enter) if is_up => self.activate_highlighted(ctx),
                Key::Character(c) if c == " " => {
                    if is_up {
                        self.activate_highlighted(ctx);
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
                label.saturating_add(Length::px(pad_x + self.chevron_space.get()))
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
        // The overlay anchors to the trigger's border box, which is the
        // content box plus the border-box insets.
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
        let opened = self.open_state.get();
        let background = if disabled {
            self.colors.background
        } else if ctx.is_hovered() || ctx.is_active() || opened {
            self.colors.hovered
        } else {
            self.colors.background
        };

        let rect = ctx.border_box();
        let corner_radius = self.corner_radius.get().max(0.0);
        let shape = rect.to_rounded_rect(corner_radius);
        if background.components[3] > 0.0 {
            painter.fill(shape, background).draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0 && self.colors.border.components[3] > 0.0 {
            // `Rect::inset` expands on positive values, so negate to shrink.
            let inset = border_width * 0.5;
            let border_rect = rect.inset((-inset, -inset, -inset, -inset));
            let border_shape = border_rect.to_rounded_rect((corner_radius - inset).max(0.0));
            painter
                .stroke(border_shape, &Stroke::new(border_width), self.colors.border)
                .draw();
        }

        // Chevron at the right edge of the trigger.
        let foreground = if disabled {
            self.colors.disabled_text
        } else {
            self.colors.text
        };
        let chevron_size = self.chevron_size.get().max(0.0);
        if chevron_size > 0.0 && foreground.components[3] > 0.0 {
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
            painter.stroke(path, &stroke, foreground).draw();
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
        Role::Button
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_has_popup(HasPopup::Menu);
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
    use xilem::masonry::testing::TestHarness;

    fn test_menu(entries: Vec<MenuEntry>) -> Menu {
        Menu::new(NewWidget::new(MasonryLabel::new("Actions")), entries)
    }

    fn sample_entries() -> Vec<MenuEntry> {
        vec![
            MenuEntry::action("Open"),
            MenuEntry::action("Delete").disabled(true),
            MenuEntry::separator(),
            MenuEntry::action("Duplicate"),
            MenuEntry::action("Close"),
        ]
    }

    fn open_menu(harness: &mut TestHarness<Menu>) {
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(Menu::is_open(&widget)));
    }

    fn key(harness: &mut TestHarness<Menu>, key: Key, up: bool) {
        let event = if up {
            TextEvent::key_up(key)
        } else {
            TextEvent::key_down(key)
        };
        harness.process_text_event(event);
    }

    fn action_index(harness: &mut TestHarness<Menu>) -> Option<usize> {
        harness
            .pop_action::<MenuAction>()
            .map(|(action, _)| action.index)
    }

    #[test]
    fn menu_opens_as_overlay_and_toggles() {
        let mut harness = test_support::harness(test_menu(sample_entries()));

        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| {
            assert!(Menu::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_some());
        });

        // Clicking the trigger again closes the menu; the subwindow stays
        // attached, parked offscreen.
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| {
            assert!(!Menu::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_some());
        });

        // Reopening reuses the parked subwindow.
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(Menu::is_open(&widget)));
    }

    #[test]
    fn expanded_state_and_popup_reflect_menu_visibility() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        let tag = harness.root_tag();

        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("menu trigger should have an access node");
        assert_eq!(node.data().is_expanded(), Some(false));
        assert_eq!(node.data().has_popup(), Some(HasPopup::Menu));

        harness.mouse_click_on(tag, None);
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("menu trigger should have an access node");
        assert_eq!(node.data().is_expanded(), Some(true));
        assert_eq!(node.role(), Role::Button);

        harness.mouse_click_on(tag, None);
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("menu trigger should have an access node");
        assert_eq!(node.data().is_expanded(), Some(false));
    }

    #[test]
    fn escape_closes_open_menu() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        open_menu(&mut harness);

        harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Escape)));
        harness.edit_root_widget(|widget| assert!(!Menu::is_open(&widget)));
    }

    #[test]
    fn set_entries_drops_menu_for_rebuild() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        open_menu(&mut harness);
        harness.edit_root_widget(|mut widget| {
            assert!(Menu::is_open(&widget));
            Menu::set_entries(
                &mut widget,
                vec![MenuEntry::action("Alpha"), MenuEntry::action("Beta")],
            );
            assert!(!Menu::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_none());
        });

        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(Menu::is_open(&widget)));
    }

    #[test]
    fn disabling_closes_open_menu() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        open_menu(&mut harness);
        harness.edit_root_widget(|mut widget| {
            assert!(Menu::is_open(&widget));
            Menu::set_disabled(&mut widget, true);
            assert!(!Menu::is_open(&widget));
        });

        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| assert!(!Menu::is_open(&widget)));
    }

    #[test]
    fn arrow_keys_skip_separators_and_disabled_items() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        open_menu(&mut harness);

        // Opens with the first enabled action highlighted (index 0). Arrow
        // down skips the disabled entry (index 1) and separator to index 2.
        key(&mut harness, Key::Named(NamedKey::ArrowDown), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(action_index(&mut harness), Some(2));
        harness.edit_root_widget(|widget| assert!(!Menu::is_open(&widget)));
    }

    #[test]
    fn arrow_up_and_edges_land_on_enabled_actions() {
        let mut harness = test_support::harness(test_menu(sample_entries()));

        open_menu(&mut harness);
        key(&mut harness, Key::Named(NamedKey::ArrowUp), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(action_index(&mut harness), Some(3));

        open_menu(&mut harness);
        key(&mut harness, Key::Named(NamedKey::End), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(action_index(&mut harness), Some(3));

        open_menu(&mut harness);
        key(&mut harness, Key::Named(NamedKey::Home), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(action_index(&mut harness), Some(0));
    }

    #[test]
    fn opening_skips_disabled_leading_entry() {
        let entries = vec![
            MenuEntry::action("Disabled").disabled(true),
            MenuEntry::separator(),
            MenuEntry::action("Enabled"),
        ];
        let mut harness = test_support::harness(test_menu(entries));
        open_menu(&mut harness);

        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(action_index(&mut harness), Some(1));
    }

    #[test]
    fn typeahead_skips_disabled_entries() {
        let entries = vec![
            MenuEntry::action("Open"),
            MenuEntry::action("Delete").disabled(true),
            MenuEntry::action("Details"),
        ];
        let mut harness = test_support::harness(test_menu(entries));
        open_menu(&mut harness);

        // "d" would match the disabled "Delete", so "Details" wins.
        key(&mut harness, Key::Character("d".into()), false);
        key(&mut harness, Key::Named(NamedKey::Enter), true);
        assert_eq!(action_index(&mut harness), Some(2));
    }

    #[test]
    fn space_activates_highlighted_action() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        open_menu(&mut harness);

        key(&mut harness, Key::Character(" ".into()), true);
        assert_eq!(action_index(&mut harness), Some(0));
        harness.edit_root_widget(|widget| assert!(!Menu::is_open(&widget)));
    }

    fn panel_action_ids(harness: &mut TestHarness<Menu>) -> Vec<(WidgetId, bool)> {
        let mut panel_id = None;
        harness.edit_root_widget(|widget| panel_id = widget.widget.panel_id);
        let panel = harness
            .get_widget_with_id(panel_id.expect("panel id"))
            .downcast::<MenuPanel>()
            .expect("attached panel should be a MenuPanel");
        panel
            .children
            .iter()
            .filter_map(|child| match child {
                MenuPanelChild::Item { pod, disabled, .. } => Some((pod.id(), *disabled)),
                MenuPanelChild::Separator(_) => None,
            })
            .collect()
    }

    fn access_click_panel_item(harness: &mut TestHarness<Menu>, item_index: usize) {
        use xilem::masonry::accesskit::{ActionRequest, NodeId, TreeId};

        let ids = panel_action_ids(harness);
        let (id, _) = ids[item_index];
        harness.process_access_event(ActionRequest {
            action: AccessAction::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId::from(id),
            data: None,
        });
    }

    #[test]
    fn access_click_activates_enabled_item_and_closes() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        open_menu(&mut harness);

        // Action index 2 is "Duplicate" (index 1 is disabled).
        access_click_panel_item(&mut harness, 2);
        assert_eq!(action_index(&mut harness), Some(2));
        harness.edit_root_widget(|widget| assert!(!Menu::is_open(&widget)));
    }

    #[test]
    fn access_click_ignores_disabled_item() {
        let mut harness = test_support::harness(test_menu(sample_entries()));
        open_menu(&mut harness);

        access_click_panel_item(&mut harness, 1);
        assert_eq!(action_index(&mut harness), None);
        harness.edit_root_widget(|widget| assert!(Menu::is_open(&widget)));
    }

    #[test]
    fn access_click_toggles_menu_trigger() {
        use xilem::masonry::accesskit::{ActionRequest, NodeId, TreeId};

        let mut harness = test_support::harness(test_menu(sample_entries()));
        let mut id = None;
        harness.edit_root_widget(|widget| id = Some(widget.ctx.widget_id()));
        let node = NodeId::from(id.expect("root id"));
        harness.process_access_event(ActionRequest {
            action: AccessAction::Click,
            target_tree: TreeId::ROOT,
            target_node: node,
            data: None,
        });
        harness.edit_root_widget(|widget| assert!(Menu::is_open(&widget)));
    }

    #[test]
    fn empty_entries_never_open() {
        let mut harness = test_support::harness(test_menu(Vec::new()));
        harness.mouse_click_on(harness.root_tag(), None);
        harness.edit_root_widget(|widget| {
            assert!(!Menu::is_open(&widget));
            assert!(widget.ctx.get_attached_subwindow::<Overlay>().is_none());
        });
    }
}
