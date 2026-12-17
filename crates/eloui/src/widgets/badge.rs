//! Low-level themed badge widget.

use xilem::masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Insets, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
};

use crate::theme::Color;

/// The colors of a [`Badge`] in a single variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeColors {
    /// The pill background color.
    pub background: Color,
    /// The badge text color.
    pub foreground: Color,
    /// The pill border color.
    pub border: Color,
}

impl BadgeColors {
    /// Creates a set of badge colors.
    pub const fn new(background: Color, foreground: Color, border: Color) -> Self {
        Self {
            background,
            foreground,
            border,
        }
    }
}

/// A non-interactive pill widget that hosts a single child.
///
/// The higher-level [`BadgeView`](crate::view::BadgeView) creates this widget
/// and supplies its label, colors and metrics. The widget paints the pill
/// background and border itself so both share the same rounded outline.
pub struct Badge {
    child: WidgetPod<dyn Widget>,
    colors: BadgeColors,
    corner_radius: Length,
    border_width: Length,
}

impl Badge {
    /// Creates a badge with the provided child.
    pub fn new(
        child: NewWidget<impl Widget + ?Sized>,
        colors: BadgeColors,
        corner_radius: Length,
        border_width: Length,
    ) -> Self {
        Self {
            child: child.erased().to_pod(),
            colors,
            corner_radius,
            border_width,
        }
    }

    /// Updates the badge colors at runtime.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: BadgeColors) {
        if this.widget.colors == colors {
            return;
        }
        this.widget.colors = colors;
        Self::sync_child_color(this);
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

    /// Replaces the child widget with a new one.
    pub fn set_child(this: &mut WidgetMut<'_, Self>, child: NewWidget<impl Widget + ?Sized>) {
        this.ctx.remove_child(std::mem::replace(
            &mut this.widget.child,
            child.erased().to_pod(),
        ));
    }

    /// Returns a mutable reference to the child.
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    fn sync_child_color(this: &mut WidgetMut<'_, Self>) {
        let foreground = this.widget.colors.foreground;
        this.ctx
            .mutate_child_later(&mut this.widget.child, move |mut child| {
                child.insert_prop(ContentColor::new(foreground));
            });
    }
}

impl Widget for Badge {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn update(
        &mut self,
        _ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &Update,
    ) {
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
            &mut self.child,
            auto_length,
            context_size,
            axis,
            cross_length,
        )
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.child, child_size);

        let child_origin = ((size - child_size).to_vec2() * 0.5).to_point();
        ctx.place_child(&mut self.child, child_origin);

        ctx.derive_baselines(&self.child);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        let radius = self.corner_radius.get();
        let shape = rect.to_rounded_rect(radius);

        if self.colors.background.components[3] > 0.0 {
            painter.fill(shape, self.colors.background).draw();
        }

        let border_width = self.border_width.get();
        let border_visible = self.colors.border.components[3] > 0.0;
        // When both colors match, the fill already paints the complete outer
        // shape. Skipping the stroke avoids anti-aliasing seams along the
        // inner edge that used to appear when background and border were
        // painted as separate shapes.
        if border_width > 0.0 && border_visible && self.colors.border != self.colors.background {
            let half = border_width * 0.5;
            let border_rect = rect
                .inset(Insets::uniform(-half))
                .to_rounded_rect((radius - half).max(0.0));
            let stroke = Stroke {
                width: border_width,
                ..Default::default()
            };
            painter
                .stroke(border_rect, &stroke, self.colors.border)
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
        ChildrenIds::from_slice(&[self.child.id()])
    }
}
