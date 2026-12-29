//! Low-level generic surface container widget.

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Affine, Axis, Insets, Point, Size, Stroke},
    layout::{LenReq, Length, SizeDef},
    properties::BoxShadow,
};

use masonry::peniko::Color;

/// Visual style of a [`Surface`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceStyle {
    /// Fill color of the surface.
    pub background: Color,
    /// Color of the surface border.
    pub border_color: Color,
    /// Width of the surface border.
    pub border_width: Length,
    /// Corner radius of the surface.
    pub corner_radius: Length,
    /// Optional drop shadow painted beneath the surface.
    pub shadow: Option<BoxShadow>,
}

impl SurfaceStyle {
    /// Creates a flat surface with the given background and no border or shadow.
    pub const fn new(background: Color) -> Self {
        Self {
            background,
            border_color: Color::TRANSPARENT,
            border_width: Length::ZERO,
            corner_radius: Length::ZERO,
            shadow: None,
        }
    }

    /// Sets the surface border color and width.
    pub const fn border(mut self, color: Color, width: Length) -> Self {
        self.border_color = color;
        self.border_width = width;
        self
    }

    /// Sets the surface corner radius.
    pub const fn corner_radius(mut self, radius: Length) -> Self {
        self.corner_radius = radius;
        self
    }

    /// Sets the surface drop shadow.
    pub const fn shadow(mut self, shadow: BoxShadow) -> Self {
        self.shadow = Some(shadow);
        self
    }
}

/// A generic container that paints a background, border and optional shadow
/// behind a single content child.
///
/// The surface delegates measurement, layout and interaction to its child.
/// Padding is applied through the usual `Padding` widget property, keeping the
/// content inside the painted box. When a shadow is configured, the widget
/// reports the shadow's paint insets so ancestors do not clip it.
pub struct Surface {
    child: WidgetPod<dyn Widget>,
    style: SurfaceStyle,
}

impl Surface {
    /// Creates a surface with the given style and content child.
    pub fn new(child: NewWidget<dyn Widget>, style: SurfaceStyle) -> Self {
        Self {
            child: child.to_pod(),
            style,
        }
    }

    /// Returns the current surface style.
    pub fn style(&self) -> SurfaceStyle {
        self.style
    }

    /// Updates the surface style at runtime.
    pub fn set_style(this: &mut WidgetMut<'_, Self>, style: SurfaceStyle) {
        if this.widget.style == style {
            return;
        }
        this.widget.style = style;
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
    }

    /// Replaces the content child with a new one.
    pub fn set_child(this: &mut WidgetMut<'_, Self>, child: NewWidget<dyn Widget>) {
        this.ctx
            .remove_child(std::mem::replace(&mut this.widget.child, child.to_pod()));
    }

    /// Returns a mutable reference to the content child.
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for Surface {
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
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.child, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        if let Some(shadow) = self.style.shadow {
            let shadow_insets = shadow.get_insets();
            let border_insets = ctx.border_box_insets();
            ctx.set_paint_insets(Insets::new(
                border_insets.x0 + shadow_insets.x0,
                border_insets.y0 + shadow_insets.y0,
                border_insets.x1 + shadow_insets.x1,
                border_insets.y1 + shadow_insets.y1,
            ));
        }

        let child_size = ctx.compute_size(&mut self.child, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.child, child_size);
        ctx.place_child(&mut self.child, Point::ORIGIN);
        ctx.derive_baselines(&self.child);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        let radius = self.style.corner_radius.get().max(0.0);
        let shape = rect.to_rounded_rect(radius);

        if let Some(shadow) = self.style.shadow {
            shadow.paint(painter, Affine::IDENTITY, shape);
        }

        if self.style.background.components[3] > 0.0 {
            painter.fill(shape, self.style.background).draw();
        }

        let border_width = self.style.border_width.get().max(0.0);
        let border_visible = self.style.border_color.components[3] > 0.0;
        // When both colors match, the fill already paints the complete outer
        // shape. Skipping the stroke avoids anti-aliasing seams along the
        // inner edge that appear when they are painted separately.
        if border_width > 0.0 && border_visible && self.style.border_color != self.style.background
        {
            let half = border_width * 0.5;
            let border_rect = rect
                .inset(Insets::uniform(-half))
                .to_rounded_rect((radius - half).max(0.0));
            let stroke = Stroke {
                width: border_width,
                ..Default::default()
            };
            painter
                .stroke(border_rect, &stroke, self.style.border_color)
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
        Role::Group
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use masonry::widgets::Label;

    fn style() -> SurfaceStyle {
        SurfaceStyle::new(Color::from_rgb8(10, 20, 30))
            .border(Color::from_rgb8(40, 50, 60), Length::px(2.0))
            .corner_radius(Length::px(8.0))
    }

    #[test]
    fn accessibility_exposes_group_role() {
        let mut harness = test_support::harness(Surface::new(
            Label::new("content").prepare().erased(),
            style(),
        ));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("surface should have an access node");
        assert_eq!(node.role(), Role::Group);
    }

    #[test]
    fn style_builders_preserve_values() {
        let shadow = BoxShadow::new(Color::BLACK.with_alpha(0.2), (0.0, 2.0)).blur(Length::px(6.0));
        let style = style().shadow(shadow);
        assert_eq!(style.background, Color::from_rgb8(10, 20, 30));
        assert_eq!(style.border_color, Color::from_rgb8(40, 50, 60));
        assert_eq!(style.border_width, Length::px(2.0));
        assert_eq!(style.corner_radius, Length::px(8.0));
        assert_eq!(style.shadow, Some(shadow));
    }

    #[test]
    fn new_style_is_flat_and_transparent_bordered() {
        let style = SurfaceStyle::new(Color::WHITE);
        assert_eq!(style.background, Color::WHITE);
        assert_eq!(style.border_color, Color::TRANSPARENT);
        assert_eq!(style.border_width, Length::ZERO);
        assert_eq!(style.corner_radius, Length::ZERO);
        assert_eq!(style.shadow, None);
    }

    #[test]
    fn surface_has_one_child_and_group_role() {
        let widget = Surface::new(test_support::label("Content"), style());
        assert_eq!(widget.children_ids().len(), 1);
        assert_eq!(widget.accessibility_role(), Role::Group);
        assert_eq!(widget.style(), style());
    }

    #[test]
    fn set_style_updates_the_surface_style() {
        let mut harness =
            test_support::harness(Surface::new(test_support::label("Content"), style()));
        let next = SurfaceStyle::new(Color::from_rgb8(70, 80, 90));
        harness.edit_root_widget(|mut widget| Surface::set_style(&mut widget, next));
        harness.edit_root_widget(|widget| assert_eq!(widget.widget.style(), next));
    }

    #[test]
    fn set_child_replaces_content() {
        let mut harness = test_support::harness(Surface::new(test_support::label("Old"), style()));
        harness.edit_root_widget(|mut widget| {
            Surface::set_child(&mut widget, test_support::label("New"));
        });
        harness.edit_root_widget(|mut widget| {
            let child = Surface::child_mut(&mut widget);
            assert_eq!(child.widget.children_ids().len(), 0);
        });
        // Forces a layout pass over the replaced child.
        harness.render();
    }

    #[test]
    fn widget_accepts_label_child_for_layout() {
        let mut harness = test_support::harness(Surface::new(
            Label::new("Surface content").prepare().erased(),
            style(),
        ));
        harness.render();
    }
}
