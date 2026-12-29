//! Low-level themed alert banner widget.

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Insets, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::Padding,
};

use masonry::peniko::Color;

/// The colors of an [`AlertBanner`] in a single variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlertBannerColors {
    /// The banner background color.
    pub background: Color,
    /// The banner border color.
    pub border: Color,
    /// The title text color.
    pub title: Color,
    /// The message text color.
    pub description: Color,
}

impl AlertBannerColors {
    /// Creates a set of alert banner colors.
    pub const fn new(background: Color, border: Color, title: Color, description: Color) -> Self {
        Self {
            background,
            border,
            title,
            description,
        }
    }
}

fn content_width_limit(max_width: Option<Length>, padding: Padding) -> Option<Length> {
    max_width.map(|max_width| max_width.saturating_sub(padding.length(Axis::Horizontal)))
}

/// A non-interactive rounded banner that hosts a single content child.
///
/// The higher-level `eloui::view::AlertBannerView` creates
/// this widget and supplies its composed title, message and icon content,
/// colors and metrics. The widget paints the banner background and border
/// itself so the surface and its max-width constraint share one border box.
///
/// The padding is applied through the usual [`Padding`] property, which keeps
/// the content inside the painted surface. When a max width is configured,
/// the banner is left-aligned within any extra space offered by its parent.
pub struct AlertBanner {
    child: WidgetPod<dyn Widget>,
    colors: AlertBannerColors,
    corner_radius: Length,
    border_width: Length,
    max_width: Option<Length>,
}

impl AlertBanner {
    /// Creates a banner with the provided content child, colors and metrics.
    pub fn new(
        child: NewWidget<dyn Widget>,
        colors: AlertBannerColors,
        corner_radius: Length,
        border_width: Length,
    ) -> Self {
        Self {
            child: child.to_pod(),
            colors,
            corner_radius,
            border_width,
            max_width: None,
        }
    }

    /// Sets the maximum outer width of the banner.
    ///
    /// The banner shrinks to fit smaller content but never exceeds this width.
    /// `None` (the default) removes the limit.
    pub fn max_width(mut self, max_width: Option<Length>) -> Self {
        self.max_width = max_width;
        self
    }

    /// Updates the banner colors at runtime.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: AlertBannerColors) {
        if this.widget.colors == colors {
            return;
        }
        this.widget.colors = colors;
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

    /// Updates the maximum outer width at runtime.
    pub fn set_max_width(this: &mut WidgetMut<'_, Self>, max_width: Option<Length>) {
        if this.widget.max_width == max_width {
            return;
        }
        this.widget.max_width = max_width;
        this.ctx.request_layout();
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

impl Widget for AlertBanner {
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
        props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let max_content_width =
            content_width_limit(self.max_width, *props.get(ctx.property_cache()));

        let cross_length = if axis.cross() == Axis::Horizontal {
            cross_length.map(|length| match max_content_width {
                Some(max_width) => length.min(max_width),
                None => length,
            })
        } else {
            cross_length
        };

        let auto_length = len_req.into();
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        let length = ctx.compute_length(
            &mut self.child,
            auto_length,
            context_size,
            axis,
            cross_length,
        );

        if axis == Axis::Horizontal
            && let Some(max_content_width) = max_content_width
        {
            length.min(max_content_width)
        } else {
            length
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, props: &PropertiesRef<'_>, size: Size) {
        let max_content_width =
            content_width_limit(self.max_width, *props.get(ctx.property_cache()));
        let available = match max_content_width {
            Some(max_width) => Size::new(size.width.min(max_width.get()), size.height),
            None => size,
        };

        let child_size =
            ctx.compute_size(&mut self.child, SizeDef::fit(available), available.into());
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
        let border_box = ctx.border_box();
        let rect = match self.max_width {
            Some(max_width) => Rect::new(
                border_box.x0,
                border_box.y0,
                border_box.x0 + border_box.width().min(max_width.get()),
                border_box.y1,
            ),
            None => border_box,
        };
        let radius = self.corner_radius.get();
        let shape = rect.to_rounded_rect(radius);

        if self.colors.background.components[3] > 0.0 {
            painter.fill(shape, self.colors.background).draw();
        }

        let border_width = self.border_width.get();
        let border_visible = self.colors.border.components[3] > 0.0;
        // When both colors match, the fill already paints the complete outer
        // shape. Skipping the stroke avoids anti-aliasing seams along the
        // inner edge that appear when they are painted separately.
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
        Role::Status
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
    use crate::widgets::test_support::{harness, label};

    #[test]
    fn accessibility_exposes_status_role() {
        let colors = AlertBannerColors::new(Color::WHITE, Color::BLACK, Color::BLACK, Color::BLACK);
        let mut harness = harness(AlertBanner::new(
            label("Notice"),
            colors,
            Length::ZERO,
            Length::ZERO,
        ));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("alert banner should have an access node");
        assert_eq!(node.role(), Role::Status);
    }

    #[test]
    fn content_width_limit_subtracts_horizontal_padding() {
        let padding = Padding::from_vh(Length::px(10.0), Length::px(16.0));
        assert_eq!(
            content_width_limit(Some(Length::px(240.0)), padding),
            Some(Length::px(208.0))
        );
        assert_eq!(content_width_limit(None, padding), None);
    }

    #[test]
    fn content_width_limit_clamps_to_zero() {
        let padding = Padding::from_vh(Length::px(4.0), Length::px(32.0));
        assert_eq!(
            content_width_limit(Some(Length::px(24.0)), padding),
            Some(Length::ZERO)
        );
    }

    #[test]
    fn colors_constructor_preserves_roles() {
        let background = Color::from_rgb8(1, 2, 3);
        let border = Color::from_rgb8(4, 5, 6);
        let title = Color::from_rgb8(7, 8, 9);
        let description = Color::from_rgb8(10, 11, 12);
        let colors = AlertBannerColors::new(background, border, title, description);
        assert_eq!(colors.background, background);
        assert_eq!(colors.border, border);
        assert_eq!(colors.title, title);
        assert_eq!(colors.description, description);
    }
}
