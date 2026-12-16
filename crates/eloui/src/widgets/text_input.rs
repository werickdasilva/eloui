//! Low-level themed text input widget.

use xilem::masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, CursorIcon, LayoutCtx, MeasureCtx, MutateCtx, NewWidget, NoAction,
        PaintCtx, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update, UpdateCtx, Widget,
        WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size},
    layout::{LayoutSize, LenReq, Length},
    properties::{Background, BorderColor},
    widgets::TextInput as MasonryTextInput,
};

use crate::theme::FocusRing;
use crate::widgets::paint_focus_ring_when;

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

/// A single-line text input widget with themed colors and a focus ring.
///
/// This is a thin container around Masonry's
/// [`TextInput`](xilem::masonry::widgets::TextInput): the child handles text
/// editing, caret movement, selection and accessibility, while this widget
/// resolves the themed background and border for the current interaction
/// state and paints the focus ring.
///
/// The higher-level [`TextInputView`](crate::view::TextInputView) creates this
/// widget and supplies its initial text, typography and callbacks.
pub struct TextInput {
    input: WidgetPod<MasonryTextInput>,
    colors: TextInputStateColors,
    error: bool,
    disabled: bool,
    focused: bool,
    corner_radius: Length,
    min_height: Length,
    focus_ring: FocusRing,
}

impl TextInput {
    /// Creates a text input wrapping a Masonry [`TextInput`].
    pub fn new(input: NewWidget<MasonryTextInput>, colors: TextInputStateColors) -> Self {
        Self {
            input: input.to_pod(),
            colors,
            error: false,
            disabled: false,
            focused: false,
            corner_radius: Length::px(6.0),
            min_height: Length::px(40.0),
            focus_ring: FocusRing::default(),
        }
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

    /// Sets the corner radius and minimum height of the field.
    pub fn metrics(mut self, corner_radius: Length, min_height: Length) -> Self {
        self.corner_radius = corner_radius;
        self.min_height = min_height;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Returns a mutable reference to the inner Masonry text input.
    pub fn input_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, MasonryTextInput> {
        this.ctx.get_mut(&mut this.widget.input)
    }

    /// Updates the state colors at runtime.
    pub fn set_state_colors(this: &mut WidgetMut<'_, Self>, colors: TextInputStateColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.widget.sync_child_props_mut(&mut this.ctx);
        }
    }

    /// Updates the error state at runtime.
    pub fn set_error(this: &mut WidgetMut<'_, Self>, error: bool) {
        if this.widget.error != error {
            this.widget.error = error;
            this.widget.sync_child_props_mut(&mut this.ctx);
        }
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            this.ctx.set_disabled(disabled);
            this.widget.sync_child_props_mut(&mut this.ctx);
            this.ctx.request_pre_paint();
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

    fn sync_child_props(&mut self, ctx: &mut UpdateCtx<'_>) {
        let colors = self.current_colors(ctx.is_disabled(), ctx.is_hovered());
        ctx.mutate_child_later(&mut self.input, move |mut input| {
            input.insert_prop(Background::Color(colors.background));
            input.insert_prop(BorderColor {
                color: colors.border,
            });
        });
    }

    fn sync_child_props_mut(&mut self, ctx: &mut MutateCtx<'_>) {
        let colors = self.current_colors(ctx.is_disabled(), ctx.is_hovered());
        ctx.mutate_child_later(&mut self.input, move |mut input| {
            input.insert_prop(Background::Color(colors.background));
            input.insert_prop(BorderColor {
                color: colors.border,
            });
        });
    }
}

impl Widget for TextInput {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.input);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                self.sync_child_props(ctx);
            }
            Update::HoveredChanged(_) => {
                self.sync_child_props(ctx);
                ctx.request_pre_paint();
            }
            Update::ChildFocusChanged(focused) => {
                self.focused = *focused;
                self.sync_child_props(ctx);
                ctx.request_pre_paint();
            }
            Update::DisabledChanged(_) => {
                self.sync_child_props(ctx);
                ctx.request_pre_paint();
            }
            _ => {}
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
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        let length = ctx.compute_length(
            &mut self.input,
            len_req.into(),
            context_size,
            axis,
            cross_length,
        );
        if axis == Axis::Vertical {
            length.max(self.min_height)
        } else {
            length
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.input, size);
        ctx.place_child(&mut self.input, Point::ORIGIN);
        ctx.derive_baselines(&self.input);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let enabled = !(self.disabled || ctx.is_disabled());
        paint_focus_ring_when(
            ctx,
            painter,
            ctx.border_box(),
            self.corner_radius.get(),
            &self.focus_ring,
            enabled,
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

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::Text
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.input.id()])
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
