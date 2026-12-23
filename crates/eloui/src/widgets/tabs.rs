//! Low-level themed tabs widget.

use xilem::masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, NoAction, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent,
        PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget,
        WidgetId, WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Rect, Size},
    layout::{LayoutSize, LenDef, LenReq, Length, SizeDef},
    parley::{LineHeight, StyleProperty},
    properties::{ContentColor, LineBreaking},
    widgets::Label as MasonryLabel,
};

use crate::{
    theme::{Color, ColorScheme, FocusRing, TextStyle, TextTheme, TextVariant},
    widgets::paint_focus_ring,
};

/// The action emitted by [`Tabs`] when the user selects a tab.
///
/// The field is the index of the selected tab. `Tabs` is controlled: it does
/// not update its own selection; the parent is expected to update the selected
/// index in response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabSelectionChanged {
    /// The index of the tab that was selected.
    pub index: usize,
}

/// The colors of a tab header in each interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabColors {
    /// The resting background of an unselected tab.
    pub background: Color,
    /// The background of a hovered unselected tab.
    pub hovered: Color,
    /// The background of the selected tab.
    pub selected: Color,
    /// The text color of an unselected tab.
    pub text: Color,
    /// The text color of the selected tab.
    pub selected_text: Color,
    /// The text color of a disabled tab.
    pub disabled_text: Color,
}

impl TabColors {
    /// Creates a set of tab colors.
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
}

/// The visual style of a [`Tabs`] widget.
#[derive(Clone, Debug, PartialEq)]
pub struct TabsStyle {
    /// The background painted behind the whole tabs widget.
    pub background: Color,
    /// The divider color below the tab headers.
    pub divider: Color,
    /// The thickness of the divider below the tab headers.
    pub divider_width: Length,
    /// The color of the active tab indicator.
    pub indicator: Color,
    /// The thickness of the active tab indicator.
    pub indicator_height: Length,
    /// The colors used by tab headers.
    pub tab_colors: TabColors,
    /// The typography of tab labels.
    pub label_style: TextStyle,
    /// The height of the tab header strip.
    pub tab_height: Length,
    /// The horizontal padding inside each tab header.
    pub tab_padding_x: Length,
    /// The corner radius of tab header backgrounds.
    pub tab_corner_radius: Length,
    /// The vertical gap between the tab strip and the panel content.
    pub panel_gap: Length,
}

impl Default for TabsStyle {
    fn default() -> Self {
        let scheme = ColorScheme::default();
        let label_style = TextTheme::from_color_scheme(&scheme).style(TextVariant::TitleSmall);
        Self {
            background: scheme.surface,
            divider: scheme.outline_variant,
            divider_width: Length::px(1.0),
            indicator: scheme.primary,
            indicator_height: Length::px(2.0),
            tab_colors: TabColors::new(
                Color::TRANSPARENT,
                scheme.surface_container_high,
                scheme.surface_container,
                scheme.on_surface_variant,
                scheme.primary,
                scheme.outline,
            ),
            label_style,
            tab_height: Length::px(44.0),
            tab_padding_x: Length::px(16.0),
            tab_corner_radius: Length::px(8.0),
            panel_gap: Length::px(12.0),
        }
    }
}

/// A themed, controlled tab navigation widget.
///
/// The root widget owns a row of [`TabHeader`] children and one content panel.
/// It handles pointer, keyboard and accessibility actions, emitting
/// [`TabSelectionChanged`] without mutating its own selection.
pub struct Tabs {
    labels: Vec<ArcStr>,
    headers: Vec<WidgetPod<TabHeader>>,
    panel: WidgetPod<TabPanel>,
    selected: Option<usize>,
    style: TabsStyle,
    focus_ring: FocusRing,
    disabled: bool,
    /// The selected header rectangle in content-box coordinates, updated by
    /// layout and used to paint the indicator and focus ring.
    selected_rect: Option<Rect>,
}

impl Tabs {
    /// Creates a new tabs widget.
    ///
    /// `selected` is filtered to a valid tab index; out-of-range indices and
    /// selections for an empty tab list are treated as no selection.
    pub fn new(
        labels: Vec<ArcStr>,
        selected: Option<usize>,
        content: NewWidget<dyn Widget>,
        style: TabsStyle,
    ) -> Self {
        let selected = selected.filter(|index| *index < labels.len());
        let headers = labels
            .iter()
            .enumerate()
            .map(|(index, label)| {
                WidgetPod::new(TabHeader::new(
                    label.clone(),
                    selected == Some(index),
                    false,
                    &style,
                ))
            })
            .collect();

        Self {
            labels,
            headers,
            panel: WidgetPod::new(TabPanel::new(content)),
            selected,
            style,
            focus_ring: FocusRing::default(),
            disabled: false,
            selected_rect: None,
        }
    }

    /// Sets the focus ring used when the tabs are focused.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the tabs are disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Returns the selected tab index, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Returns the tab labels.
    pub fn labels(&self) -> &[ArcStr] {
        &self.labels
    }

    /// Replaces the tab labels and selection.
    pub fn set_tabs(this: &mut WidgetMut<'_, Self>, labels: Vec<ArcStr>, selected: Option<usize>) {
        let selected = selected.filter(|index| *index < labels.len());
        if this.widget.labels != labels {
            Self::replace_headers(this, labels, selected);
            return;
        }
        Self::set_selected(this, selected);
    }

    /// Changes the selected tab.
    pub fn set_selected(this: &mut WidgetMut<'_, Self>, selected: Option<usize>) {
        let selected = selected.filter(|index| *index < this.widget.headers.len());
        if this.widget.selected == selected {
            return;
        }
        this.widget.selected = selected;
        let disabled = this.widget.disabled;
        for (index, header) in this.widget.headers.iter_mut().enumerate() {
            let mut header = this.ctx.get_mut(header);
            TabHeader::set_selected_mut(&mut header, selected == Some(index), disabled);
        }
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    /// Replaces the visual style of the tabs.
    pub fn set_style(this: &mut WidgetMut<'_, Self>, style: TabsStyle) {
        if this.widget.style == style {
            return;
        }
        let labels = this.widget.labels.clone();
        let selected = this.widget.selected;
        this.widget.style = style;
        Self::replace_headers(this, labels, selected);
    }

    /// Sets whether the tabs are disabled.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        this.ctx.set_disabled(disabled);
        for header in &mut this.widget.headers {
            let mut header = this.ctx.get_mut(header);
            TabHeader::set_disabled_mut(&mut header, disabled);
        }
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
        this.ctx.request_cursor_icon_change();
        this.ctx.request_accessibility_update();
    }

    /// Sets the focus ring used when the tabs are focused.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring != focus_ring {
            this.widget.focus_ring = focus_ring;
            this.ctx.request_pre_paint();
        }
    }

    /// Replaces the panel content widget.
    pub fn set_content(this: &mut WidgetMut<'_, Self>, content: NewWidget<dyn Widget>) {
        let mut panel = this.ctx.get_mut(&mut this.widget.panel);
        TabPanel::set_child(&mut panel, content);
    }

    /// Runs a callback with mutable access to the internal panel content.
    pub(crate) fn with_content_mut<R>(
        this: &mut WidgetMut<'_, Self>,
        f: impl FnOnce(WidgetMut<'_, dyn Widget>) -> R,
    ) -> R {
        let mut panel = this.ctx.get_mut(&mut this.widget.panel);
        let content = panel.ctx.get_mut(&mut panel.widget.child);
        f(content)
    }

    fn replace_headers(
        this: &mut WidgetMut<'_, Self>,
        labels: Vec<ArcStr>,
        selected: Option<usize>,
    ) {
        let selected = selected.filter(|index| *index < labels.len());
        let style = this.widget.style.clone();
        let disabled = this.widget.disabled;
        let headers = labels
            .iter()
            .enumerate()
            .map(|(index, label)| {
                WidgetPod::new(TabHeader::new(
                    label.clone(),
                    selected == Some(index),
                    disabled,
                    &style,
                ))
            })
            .collect();
        for old in std::mem::take(&mut this.widget.headers) {
            this.ctx.remove_child(old);
        }
        this.widget.labels = labels;
        this.widget.selected = selected;
        this.widget.headers = headers;
        this.widget.selected_rect = None;
        this.ctx.children_changed();
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    fn index_for_target(&self, target: WidgetId) -> Option<usize> {
        self.headers.iter().position(|header| header.id() == target)
    }

    fn request_select(&mut self, index: usize, ctx: &mut EventCtx<'_>) {
        if index >= self.headers.len() || self.selected == Some(index) {
            return;
        }
        ctx.submit_action::<TabSelectionChanged>(TabSelectionChanged { index });
    }

    fn select_relative(&mut self, offset: isize, ctx: &mut EventCtx<'_>) {
        let len = self.headers.len();
        if len == 0 {
            return;
        }
        let next = match self.selected {
            Some(index) => (index as isize + offset).rem_euclid(len as isize) as usize,
            None if offset >= 0 => 0,
            None => len - 1,
        };
        self.request_select(next, ctx);
    }

    fn select_edge(&mut self, last: bool, ctx: &mut EventCtx<'_>) {
        let len = self.headers.len();
        if len == 0 {
            return;
        }
        self.request_select(if last { len - 1 } else { 0 }, ctx);
    }
}

impl Widget for Tabs {
    type Action = TabSelectionChanged;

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
            if let Some(index) = self.index_for_target(ctx.target()) {
                ctx.request_focus();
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
        if self.disabled || ctx.is_disabled() || !ctx.is_focus_target() {
            return;
        }
        let TextEvent::Keyboard(key_event) = event else {
            return;
        };
        if key_event.state != KeyState::Down {
            return;
        }
        match &key_event.key {
            Key::Named(NamedKey::ArrowRight) => self.select_relative(1, ctx),
            Key::Named(NamedKey::ArrowLeft) => self.select_relative(-1, ctx),
            Key::Named(NamedKey::Home) => self.select_edge(false, ctx),
            Key::Named(NamedKey::End) => self.select_edge(true, ctx),
            Key::Named(NamedKey::Enter) => {
                if self.selected.is_none() {
                    self.select_edge(false, ctx);
                }
            }
            Key::Character(character) if character == " " => {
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
        if self.disabled || ctx.is_disabled() || event.action != AccessAction::Click {
            return;
        }
        if let Some(index) = self.index_for_target(ctx.target()) {
            self.request_select(index, ctx);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                let disabled = self.disabled || ctx.is_disabled();
                if disabled {
                    for header in &mut self.headers {
                        ctx.mutate_child_later(header, |mut header| {
                            TabHeader::set_disabled_mut(&mut header, true);
                        });
                    }
                }
                ctx.request_pre_paint();
            }
            Update::DisabledChanged(disabled) => {
                let effective = self.disabled || *disabled;
                for header in &mut self.headers {
                    ctx.mutate_child_later(header, move |mut header| {
                        TabHeader::set_disabled_mut(&mut header, effective);
                    });
                }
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
        for header in &mut self.headers {
            ctx.register_child(header);
        }
        ctx.register_child(&mut self.panel);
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
        let tab_height = self.style.tab_height;
        match axis {
            Axis::Horizontal => {
                let mut headers_width = Length::ZERO;
                for header in &mut self.headers {
                    headers_width = headers_width.saturating_add(ctx.compute_length(
                        header,
                        LenReq::MaxContent.into(),
                        context_size,
                        Axis::Horizontal,
                        cross_length,
                    ));
                }
                let panel_width = ctx.compute_length(
                    &mut self.panel,
                    len_req.into(),
                    context_size,
                    Axis::Horizontal,
                    cross_length,
                );
                headers_width.max(panel_width)
            }
            Axis::Vertical => {
                let panel_height = ctx.compute_length(
                    &mut self.panel,
                    len_req.into(),
                    context_size,
                    Axis::Vertical,
                    cross_length,
                );
                tab_height
                    .saturating_add(self.style.panel_gap)
                    .saturating_add(panel_height)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let available_width = size.width.max(0.0);
        let header_height = self.style.tab_height;

        let mut widths = Vec::with_capacity(self.headers.len());
        for header in &mut self.headers {
            let natural = ctx.compute_size(
                header,
                SizeDef::new(LenDef::MaxContent, LenDef::Fixed(header_height)),
                size.into(),
            );
            widths.push(natural.width.max(0.0));
        }
        let total: f64 = widths.iter().sum();
        if total > available_width && total > 0.0 {
            let scale = available_width / total;
            for width in &mut widths {
                *width *= scale;
            }
        }

        let mut x = 0.0;
        self.selected_rect = None;
        for (index, (header, width)) in self.headers.iter_mut().zip(widths).enumerate() {
            let header_size = Size::new(width, header_height.get());
            ctx.run_layout(header, header_size);
            ctx.place_child(header, Point::new(x, 0.0));
            if self.selected == Some(index) {
                self.selected_rect = Some(Rect::new(x, 0.0, x + width, header_height.get()));
            }
            x += width;
        }

        let panel_top = header_height.saturating_add(self.style.panel_gap).get();
        let panel_height = (size.height - panel_top).max(0.0);
        let panel_size = Size::new(available_width, panel_height);
        ctx.run_layout(&mut self.panel, panel_size);
        ctx.place_child(&mut self.panel, Point::new(0.0, panel_top));
        ctx.derive_baselines(&self.panel);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let border_box = ctx.border_box();
        if self.style.background.components[3] > 0.0 {
            painter.fill(border_box, self.style.background).draw();
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn post_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let content = ctx.content_box();
        let divider_height = self.style.divider_width.get();
        if divider_height > 0.0 && self.style.divider.components[3] > 0.0 {
            let y = content.y0 + self.style.tab_height.get().max(0.0) - divider_height / 2.0;
            let rect = Rect::new(content.x0, y, content.x1, y + divider_height);
            painter.fill(rect, self.style.divider).draw();
        }

        if let Some(selected) = self.selected_rect {
            let indicator_height = self.style.indicator_height.get();
            if indicator_height > 0.0 && self.style.indicator.components[3] > 0.0 {
                let bottom = content.y0 + selected.y1.max(0.0);
                let rect = Rect::new(
                    content.x0 + selected.x0,
                    bottom - indicator_height,
                    content.x0 + selected.x1,
                    bottom,
                );
                painter.fill(rect, self.style.indicator).draw();
            }
        }

        let focus_rect = match self.selected_rect {
            Some(selected) => Rect::new(
                content.x0 + selected.x0,
                content.y0 + selected.y0,
                content.x0 + selected.x1,
                content.y0 + selected.y1,
            ),
            None => Rect::new(
                content.x0,
                content.y0,
                content.x1,
                content.y0 + self.style.tab_height.get().max(0.0),
            ),
        };
        let enabled = !(self.disabled || ctx.is_disabled());
        paint_focus_ring(
            ctx,
            painter,
            focus_rect,
            self.style.tab_corner_radius.get().max(0.0),
            &self.focus_ring,
            enabled,
        );
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        if self.disabled || ctx.is_disabled() {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Default
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::TabList
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.disabled || ctx.is_disabled() {
            node.set_disabled();
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = ChildrenIds::with_capacity(self.headers.len() + 1);
        ids.extend(self.headers.iter().map(WidgetPod::id));
        ids.push(self.panel.id());
        ids
    }
}

struct TabHeader {
    label: WidgetPod<MasonryLabel>,
    selected: bool,
    disabled: bool,
    colors: TabColors,
    height: Length,
    padding_x: Length,
    corner_radius: Length,
}

impl TabHeader {
    fn new(text: ArcStr, selected: bool, disabled: bool, style: &TabsStyle) -> Self {
        let color = style.tab_colors.text_color(selected, disabled);
        let label = MasonryLabel::new(text)
            .with_style(StyleProperty::FontSize(style.label_style.font_size))
            .with_style(StyleProperty::FontWeight(style.label_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.label_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(
                style.label_style.letter_spacing,
            ));
        let label = NewWidget::new(label)
            .with_props(ContentColor::new(color))
            .with_props(LineBreaking::Clip)
            .to_pod();
        Self {
            label,
            selected,
            disabled,
            colors: style.tab_colors,
            height: style.tab_height,
            padding_x: style.tab_padding_x,
            corner_radius: style.tab_corner_radius,
        }
    }

    fn set_selected_mut(this: &mut WidgetMut<'_, Self>, selected: bool, disabled: bool) {
        let disabled = disabled || this.ctx.is_disabled();
        if this.widget.selected == selected {
            return;
        }
        this.widget.selected = selected;
        let color = this.widget.colors.text_color(selected, disabled);
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                label.insert_prop(ContentColor::new(color));
            });
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    fn set_disabled_mut(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        let disabled = disabled || this.ctx.is_disabled();
        if this.widget.disabled == disabled {
            return;
        }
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
        this.ctx.request_cursor_icon_change();
        this.ctx.request_accessibility_update();
    }

    fn set_label_color(&mut self, disabled: bool, ctx: &mut UpdateCtx<'_>) {
        let color = self.colors.text_color(self.selected, disabled);
        let label = &mut self.label;
        ctx.mutate_child_later(label, move |mut label| {
            label.insert_prop(ContentColor::new(color));
        });
    }
}

impl Widget for TabHeader {
    type Action = NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                let disabled = self.disabled || ctx.is_disabled();
                self.set_label_color(disabled, ctx);
                ctx.request_pre_paint();
            }
            Update::DisabledChanged(disabled) => {
                let effective = self.disabled || *disabled;
                self.set_label_color(effective, ctx);
                ctx.request_pre_paint();
                ctx.request_cursor_icon_change();
                ctx.request_accessibility_update();
            }
            Update::HoveredChanged(_) => ctx.request_pre_paint(),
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
                let text = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    Axis::Horizontal,
                    cross_length,
                );
                let padding = Length::px(self.padding_x.get() * 2.0);
                padding.saturating_add(text)
            }
            Axis::Vertical => self.height,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let height = self.height.get();
        let padding_x = self.padding_x.get();
        let available_width = (size.width - 2.0 * padding_x).max(0.0);
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(Size::new(available_width, height)),
            size.into(),
        );
        let label_size = Size::new(
            label_size.width.min(available_width),
            label_size.height.min(height),
        );
        let label_y = (height - label_size.height) / 2.0;
        ctx.run_layout(&mut self.label, label_size);
        ctx.place_child(
            &mut self.label,
            Point::new(
                padding_x + (available_width - label_size.width) / 2.0,
                label_y,
            ),
        );
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let disabled = self.disabled || ctx.is_disabled();
        let background = if disabled {
            self.colors.background
        } else if self.selected {
            self.colors.selected
        } else if ctx.is_hovered() {
            self.colors.hovered
        } else {
            self.colors.background
        };
        if background.components[3] > 0.0 {
            let shape = ctx
                .border_box()
                .to_rounded_rect(self.corner_radius.get().max(0.0));
            painter.fill(shape, background).draw();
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

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn accessibility_role(&self) -> Role {
        Role::Tab
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.selected {
            node.set_selected(true);
        }
        if self.disabled || ctx.is_disabled() {
            node.set_disabled();
        } else {
            node.add_action(AccessAction::Click);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = ChildrenIds::with_capacity(1);
        ids.push(self.label.id());
        ids
    }
}

impl TabColors {
    fn text_color(&self, selected: bool, disabled: bool) -> Color {
        if disabled {
            self.disabled_text
        } else if selected {
            self.selected_text
        } else {
            self.text
        }
    }
}

pub(crate) struct TabPanel {
    child: WidgetPod<dyn Widget>,
}

impl TabPanel {
    fn new(child: NewWidget<dyn Widget>) -> Self {
        Self {
            child: child.to_pod(),
        }
    }

    pub(crate) fn set_child(this: &mut WidgetMut<'_, Self>, child: NewWidget<dyn Widget>) {
        let old = std::mem::replace(&mut this.widget.child, child.to_pod());
        this.ctx.remove_child(old);
        this.ctx.children_changed();
        this.ctx.request_layout();
    }
}

impl Widget for TabPanel {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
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
        ctx.compute_length(
            &mut self.child,
            len_req.into(),
            context_size,
            axis,
            cross_length,
        )
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.child, size);
        ctx.place_child(&mut self.child, Point::ZERO);
        ctx.derive_baselines(&self.child);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        Role::TabPanel
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = ChildrenIds::with_capacity(1);
        ids.push(self.child.id());
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use xilem::masonry::testing::TestHarness;

    fn test_style() -> TabsStyle {
        TabsStyle::default()
    }

    fn test_tabs(selected: Option<usize>) -> Tabs {
        Tabs::new(
            vec!["One".into(), "Two".into(), "Three".into()],
            selected,
            test_support::label("Panel content"),
            test_style(),
        )
    }

    fn header_ids(harness: &mut TestHarness<Tabs>) -> Vec<WidgetId> {
        let mut ids = Vec::new();
        harness.edit_root_widget(|tabs| {
            ids = tabs.widget.headers.iter().map(WidgetPod::id).collect();
        });
        ids
    }

    fn click_header(harness: &mut TestHarness<Tabs>, index: usize) {
        let id = {
            let mut id = None;
            harness.edit_root_widget(|tabs| id = Some(tabs.widget.headers[index].id()));
            id.expect("header id")
        };
        let tag = harness.make_tag_for_widget::<TabHeader>(id);
        harness.mouse_click_on(tag, None);
    }

    fn selected_action(harness: &mut TestHarness<Tabs>) -> Option<usize> {
        harness
            .pop_action::<TabSelectionChanged>()
            .map(|(action, _)| action.index)
    }

    #[test]
    fn new_creates_headers_panel_and_roles() {
        let tabs = test_tabs(Some(1));
        assert_eq!(tabs.labels(), &["One".into(), "Two".into(), "Three".into()]);
        assert_eq!(tabs.selected(), Some(1));
        assert_eq!(tabs.headers.len(), 3);
        assert_eq!(tabs.children_ids().len(), 4);
        assert_eq!(tabs.accessibility_role(), Role::TabList);
    }

    #[test]
    fn out_of_bounds_selection_is_normalized() {
        assert_eq!(test_tabs(Some(99)).selected(), None);

        let mut harness = test_support::harness(test_tabs(Some(1)));
        harness.edit_root_widget(|mut tabs| {
            Tabs::set_selected(&mut tabs, Some(99));
            assert_eq!(tabs.widget.selected(), None);
        });
    }

    #[test]
    fn style_and_disabled_builders_are_preserved() {
        let style = TabsStyle {
            tab_height: Length::px(52.0),
            ..test_style()
        };
        let tabs = Tabs::new(
            vec!["One".into()],
            Some(0),
            test_support::label("Content"),
            style.clone(),
        )
        .focus_ring(FocusRing::default())
        .disabled(true);
        assert_eq!(tabs.style, style);
        assert!(tabs.disabled);
        assert_eq!(tabs.headers.len(), 1);

        let mut harness = test_support::harness(tabs);
        let mut first_id = None;
        harness.edit_root_widget(|tabs| first_id = Some(tabs.widget.headers[0].id()));
        let first = harness
            .get_widget_with_id(first_id.unwrap())
            .downcast::<TabHeader>()
            .expect("child should be a tab header");
        assert_eq!(first.height, Length::px(52.0));
        assert!(first.selected);
        assert!(first.disabled);
    }

    #[test]
    fn set_tabs_rebuilds_headers_and_clamps_selection() {
        let mut harness = test_support::harness(test_tabs(Some(1)));
        harness.edit_root_widget(|mut tabs| {
            Tabs::set_tabs(&mut tabs, vec!["Alpha".into(), "Beta".into()], Some(10));
            assert_eq!(tabs.widget.labels().len(), 2);
            assert_eq!(tabs.widget.selected(), None);
            assert_eq!(tabs.widget.headers.len(), 2);
        });
        let ids = header_ids(&mut harness);
        for id in ids {
            let header = harness
                .get_widget_with_id(id)
                .downcast::<TabHeader>()
                .expect("child should be a tab header");
            assert!(!header.selected);
        }
    }

    #[test]
    fn set_selected_marks_matching_header() {
        let mut harness = test_support::harness(test_tabs(None));
        harness.edit_root_widget(|mut tabs| {
            Tabs::set_selected(&mut tabs, Some(2));
            assert_eq!(tabs.widget.selected(), Some(2));
        });
        let selected: Vec<bool> = header_ids(&mut harness)
            .into_iter()
            .map(|id| {
                harness
                    .get_widget_with_id(id)
                    .downcast::<TabHeader>()
                    .expect("child should be a tab header")
                    .selected
            })
            .collect();
        assert_eq!(selected, vec![false, false, true]);
    }

    #[test]
    fn style_setter_rebuilds_headers_with_new_style() {
        let mut harness = test_support::harness(test_tabs(Some(1)));
        let next = TabsStyle {
            tab_height: Length::px(50.0),
            ..test_style()
        };
        harness.edit_root_widget(|mut tabs| {
            Tabs::set_style(&mut tabs, next.clone());
            assert_eq!(tabs.widget.style, next);
            assert_eq!(tabs.widget.selected(), Some(1));
        });
        let ids = header_ids(&mut harness);
        let second = harness
            .get_widget_with_id(ids[1])
            .downcast::<TabHeader>()
            .expect("child should be a tab header");
        assert_eq!(second.height, Length::px(50.0));
        assert!(second.selected);
    }

    #[test]
    fn set_disabled_updates_headers() {
        let mut harness = test_support::harness(test_tabs(Some(0)));
        harness.edit_root_widget(|mut tabs| {
            Tabs::set_disabled(&mut tabs, true);
            assert!(tabs.widget.disabled);
        });
        for id in header_ids(&mut harness) {
            let header = harness
                .get_widget_with_id(id)
                .downcast::<TabHeader>()
                .expect("child should be a tab header");
            assert!(header.disabled);
        }
    }

    #[test]
    fn set_content_replaces_panel_child() {
        let mut harness = test_support::harness(test_tabs(Some(0)));
        let old_id = {
            let mut id = None;
            harness.edit_root_widget(|mut tabs| {
                id = Some(Tabs::with_content_mut(&mut tabs, |content| content.id()));
            });
            id
        };
        harness.edit_root_widget(|mut tabs| {
            Tabs::set_content(&mut tabs, test_support::label("Replacement"));
        });
        let new_id = {
            let mut id = None;
            harness.edit_root_widget(|mut tabs| {
                id = Some(Tabs::with_content_mut(&mut tabs, |content| content.id()));
            });
            id
        };
        assert_ne!(old_id, new_id);
    }

    #[test]
    fn panel_exposes_panel_role() {
        let mut harness = test_support::harness(test_tabs(Some(0)));
        let mut panel_id = None;
        harness.edit_root_widget(|tabs| panel_id = Some(tabs.widget.panel.id()));
        harness.redraw();
        let panel_tag = harness.make_tag_for_widget::<TabPanel>(panel_id.unwrap());
        let panel = harness.access_node(panel_tag).expect("panel node");
        assert_eq!(panel.role(), Role::TabPanel);
    }

    mod interaction {
        use super::*;

        #[test]
        fn clicking_a_header_emits_selection() {
            let mut harness = test_support::harness(test_tabs(None));
            click_header(&mut harness, 1);
            assert_eq!(selected_action(&mut harness), Some(1));
        }

        #[test]
        fn clicking_the_selected_header_does_not_emit() {
            let mut harness = test_support::harness(test_tabs(Some(1)));
            click_header(&mut harness, 1);
            assert_eq!(selected_action(&mut harness), None);
        }

        #[test]
        fn disabled_tabs_ignore_clicks_and_keys() {
            let mut harness = test_support::harness(test_tabs(None).disabled(true));
            click_header(&mut harness, 0);
            harness.focus_on(harness.root_tag());
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowRight)));
            assert_eq!(selected_action(&mut harness), None);
        }

        #[test]
        fn keyboard_moves_selection_and_wraps() {
            let mut harness = test_support::harness(test_tabs(Some(1)));
            harness.focus_on(harness.root_tag());

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowRight)));
            assert_eq!(selected_action(&mut harness), Some(2));

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowLeft)));
            assert_eq!(selected_action(&mut harness), Some(0));

            harness.edit_root_widget(|mut tabs| Tabs::set_selected(&mut tabs, Some(0)));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowLeft)));
            assert_eq!(selected_action(&mut harness), Some(2));

            harness.edit_root_widget(|mut tabs| Tabs::set_selected(&mut tabs, Some(2)));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowRight)));
            assert_eq!(selected_action(&mut harness), Some(0));

            harness.edit_root_widget(|mut tabs| Tabs::set_selected(&mut tabs, Some(1)));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Home)));
            assert_eq!(selected_action(&mut harness), Some(0));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::End)));
            assert_eq!(selected_action(&mut harness), Some(2));
        }

        #[test]
        fn keyboard_with_no_selection_selects_first() {
            let mut harness = test_support::harness(test_tabs(None));
            harness.focus_on(harness.root_tag());

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Enter)));
            assert_eq!(selected_action(&mut harness), Some(0));

            harness.process_text_event(TextEvent::key_down(Key::Character(" ".into())));
            assert_eq!(selected_action(&mut harness), Some(0));
        }

        #[test]
        fn access_click_selects_tab() {
            use xilem::masonry::accesskit::{ActionRequest, NodeId, TreeId};

            let mut harness = test_support::harness(test_tabs(Some(0)));
            let mut id = None;
            harness.edit_root_widget(|tabs| id = Some(tabs.widget.headers[2].id()));
            harness.process_access_event(ActionRequest {
                action: AccessAction::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId::from(id.unwrap()),
                data: None,
            });
            assert_eq!(selected_action(&mut harness), Some(2));
        }

        #[test]
        fn selected_header_exposes_selected_access_state() {
            let mut harness = test_support::harness(test_tabs(Some(1)));
            let ids = header_ids(&mut harness);
            harness.redraw();
            let first_tag = harness.make_tag_for_widget::<TabHeader>(ids[0]);
            let second_tag = harness.make_tag_for_widget::<TabHeader>(ids[1]);
            let first = harness.access_node(first_tag).expect("first tab node");
            let second = harness.access_node(second_tag).expect("second tab node");
            assert_eq!(first.role(), Role::Tab);
            assert_eq!(first.is_selected(), None);
            assert_eq!(second.role(), Role::Tab);
            assert_eq!(second.is_selected(), Some(true));
        }
    }
}
