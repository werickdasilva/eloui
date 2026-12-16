//! Low-level themed button widget.

use xilem::masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef,
        QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
        keyboard::{Key, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
    widgets::ButtonPress,
};

use crate::theme::FocusRing;
use crate::widgets::paint_focus_ring;

/// The colors of a [`Button`] in a single interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonStateColors {
    /// The background color.
    pub background: xilem::Color,
    /// The border color.
    pub border: xilem::Color,
    /// The text color.
    pub foreground: xilem::Color,
}

impl ButtonStateColors {
    /// Creates a set of colors for one interaction state.
    pub const fn new(
        background: xilem::Color,
        border: xilem::Color,
        foreground: xilem::Color,
    ) -> Self {
        Self {
            background,
            border,
            foreground,
        }
    }
}

/// The colors a [`Button`] uses for each interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatefulButtonColors {
    /// Colors when the button is idle.
    pub normal: ButtonStateColors,
    /// Colors when the pointer hovers over the button.
    pub hovered: ButtonStateColors,
    /// Colors while the button is being pressed.
    pub active: ButtonStateColors,
    /// Colors when the button is disabled.
    pub disabled: ButtonStateColors,
}

impl StatefulButtonColors {
    /// Creates a set of state colors.
    pub const fn new(
        normal: ButtonStateColors,
        hovered: ButtonStateColors,
        active: ButtonStateColors,
        disabled: ButtonStateColors,
    ) -> Self {
        Self {
            normal,
            hovered,
            active,
            disabled,
        }
    }
}

/// A button widget with themed state colors, a border, and a focus ring.
///
/// The higher-level [`ButtonView`](crate::view::ButtonView) creates this
/// widget and supplies its label and [`StatefulButtonColors`].
pub struct Button {
    label: WidgetPod<dyn Widget>,
    colors: StatefulButtonColors,
    corner_radius: Length,
    border_width: Length,
    focus_ring: FocusRing,
    disabled: bool,
}

impl Button {
    /// Creates a button with a label child.
    pub fn new(
        label: NewWidget<dyn Widget>,
        colors: StatefulButtonColors,
        corner_radius: Length,
        border_width: Length,
    ) -> Self {
        Self {
            label: label.to_pod(),
            colors,
            corner_radius,
            border_width,
            focus_ring: FocusRing::default(),
            disabled: false,
        }
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Updates the state colors at runtime.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: StatefulButtonColors) {
        if this.widget.colors == colors {
            return;
        }
        this.widget.colors = colors;
        Self::sync_label_color(this);
        this.ctx.request_pre_paint();
    }

    /// Updates the corner radius at runtime.
    pub fn set_corner_radius(this: &mut WidgetMut<'_, Self>, corner_radius: Length) {
        if this.widget.corner_radius == corner_radius {
            return;
        }
        this.widget.corner_radius = corner_radius;
        this.ctx.request_pre_paint();
    }

    /// Updates the border width at runtime.
    pub fn set_border_width(this: &mut WidgetMut<'_, Self>, border_width: Length) {
        if this.widget.border_width == border_width {
            return;
        }
        this.widget.border_width = border_width;
        this.ctx.request_pre_paint();
    }

    /// Updates the focus ring at runtime.
    pub fn set_focus_ring(this: &mut WidgetMut<'_, Self>, focus_ring: FocusRing) {
        if this.widget.focus_ring == focus_ring {
            return;
        }
        this.widget.focus_ring = focus_ring;
        this.ctx.request_pre_paint();
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled == disabled {
            return;
        }
        this.widget.disabled = disabled;
        Self::sync_label_color(this);
        this.ctx.request_pre_paint();
        this.ctx.request_cursor_icon_change();
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    pub(crate) fn state_colors(
        is_disabled: bool,
        is_active: bool,
        is_hovered: bool,
        colors: StatefulButtonColors,
    ) -> ButtonStateColors {
        if is_disabled {
            colors.disabled
        } else if is_active {
            colors.active
        } else if is_hovered {
            colors.hovered
        } else {
            colors.normal
        }
    }

    fn sync_label_color(this: &mut WidgetMut<'_, Self>) {
        let foreground = Self::state_colors(
            this.widget.disabled || this.ctx.is_disabled(),
            this.ctx.is_active(),
            this.ctx.is_hovered(),
            this.widget.colors,
        )
        .foreground;

        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                label.insert_prop(ContentColor::new(foreground));
            });
    }
}

impl Widget for Button {
    type Action = ButtonPress;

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
            PointerEvent::Down(..) => {
                ctx.request_focus();
                ctx.capture_pointer();
                ctx.request_pre_paint();
            }
            PointerEvent::Up(PointerButtonEvent { button, .. }) => {
                if ctx.is_active() && ctx.is_hovered() {
                    ctx.submit_action::<Self::Action>(ButtonPress { button: *button });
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

        match event {
            TextEvent::Keyboard(event)
                if event.state.is_up()
                    && (matches!(&event.key, Key::Character(c) if c == " ")
                        || event.key == Key::Named(NamedKey::Enter)) =>
            {
                ctx.submit_action::<Self::Action>(ButtonPress { button: None });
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
        if event.action == AccessAction::Click {
            ctx.submit_action::<Self::Action>(ButtonPress { button: None });
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::HoveredChanged(_)
            | Update::ActiveChanged(_)
            | Update::DisabledChanged(_)
            | Update::FocusChanged(_) => {
                let foreground = Self::state_colors(
                    self.disabled || ctx.is_disabled(),
                    ctx.is_active(),
                    ctx.is_hovered(),
                    self.colors,
                )
                .foreground;
                ctx.mutate_child_later(&mut self.label, move |mut label| {
                    label.insert_prop(ContentColor::new(foreground));
                });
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
        let auto_length = len_req.into();
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        ctx.compute_length(
            &mut self.label,
            auto_length,
            context_size,
            axis,
            cross_length,
        )
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let label_size = ctx.compute_size(&mut self.label, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.label, label_size);

        let label_origin = ((size - label_size).to_vec2() * 0.5).to_point();
        ctx.place_child(&mut self.label, label_origin);
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let colors = Self::state_colors(
            self.disabled || ctx.is_disabled(),
            ctx.is_active(),
            ctx.is_hovered(),
            self.colors,
        );
        let shape = ctx.border_box().to_rounded_rect(self.corner_radius.get());

        if colors.background.components[3] > 0.0 {
            painter.fill(shape, colors.background).draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0 && colors.border.components[3] > 0.0 {
            let stroke = Stroke {
                width: border_width,
                ..Default::default()
            };
            painter.stroke(shape, &stroke, colors.border).draw();
        }

        paint_focus_ring(
            ctx,
            painter,
            ctx.border_box(),
            self.corner_radius.get(),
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

    fn accepts_focus(&self) -> bool {
        true
    }
}
