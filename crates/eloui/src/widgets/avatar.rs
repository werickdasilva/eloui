//! Low-level themed avatar widget.

use xilem::{
    ImageBrush,
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ArcStr, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
            PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut,
            WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Insets, Size, Stroke},
        layout::{LenReq, Length, SizeDef},
        properties::{ContentColor, ObjectFit},
    },
};

use crate::theme::Color;

/// The colors of an [`Avatar`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarColors {
    /// The background behind the image or initials.
    pub background: Color,
    /// The initials color.
    pub foreground: Color,
    /// The outline color around the avatar.
    pub border: Color,
}

impl AvatarColors {
    /// Creates a set of avatar colors.
    pub const fn new(background: Color, foreground: Color, border: Color) -> Self {
        Self {
            background,
            foreground,
            border,
        }
    }
}

/// A non-interactive circular avatar that hosts initials or an image.
///
/// The higher-level [`AvatarView`](crate::view::AvatarView) creates this widget
/// and supplies its label fallback, optional image, colors and metrics. The
/// widget paints the circular background, clipped image and border itself.
pub struct Avatar {
    label: WidgetPod<dyn Widget>,
    colors: AvatarColors,
    diameter: Length,
    corner_radius: Length,
    border_width: Length,
    image: Option<ImageBrush>,
    alt_text: Option<ArcStr>,
}

impl Avatar {
    /// Creates a new avatar with the provided initials label child.
    pub fn new(
        label: NewWidget<dyn Widget>,
        colors: AvatarColors,
        diameter: Length,
        corner_radius: Length,
        border_width: Length,
    ) -> Self {
        Self {
            label: label.to_pod(),
            colors,
            diameter,
            corner_radius,
            border_width,
            image: None,
            alt_text: None,
        }
    }

    /// Sets the image shown instead of the initials label.
    pub fn image(mut self, image: Option<ImageBrush>) -> Self {
        self.image = image;
        self
    }

    /// Sets the accessible description used when an image is shown.
    pub fn alt_text(mut self, alt_text: Option<ArcStr>) -> Self {
        self.alt_text = alt_text;
        self
    }

    /// Updates the avatar colors at runtime.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: AvatarColors) {
        if this.widget.colors == colors {
            return;
        }
        this.widget.colors = colors;
        Self::sync_label_color(this);
        this.ctx.request_pre_paint();
    }

    /// Updates the fixed diameter at runtime.
    pub fn set_diameter(this: &mut WidgetMut<'_, Self>, diameter: Length) {
        if this.widget.diameter == diameter {
            return;
        }
        this.widget.diameter = diameter;
        this.ctx.request_layout();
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

    /// Replaces or removes the image at runtime.
    pub fn set_image(this: &mut WidgetMut<'_, Self>, image: Option<ImageBrush>) {
        if this.widget.image == image {
            return;
        }
        this.widget.image = image;
        this.ctx.request_pre_paint();
        this.ctx.request_accessibility_update();
    }

    /// Updates the accessible description used with an image.
    pub fn set_alt_text(this: &mut WidgetMut<'_, Self>, alt_text: Option<ArcStr>) {
        if this.widget.alt_text == alt_text {
            return;
        }
        this.widget.alt_text = alt_text;
        this.ctx.request_accessibility_update();
    }

    /// Returns a mutable reference to the initials label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    fn sync_label_color(this: &mut WidgetMut<'_, Self>) {
        let foreground = this.widget.colors.foreground;
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                label.insert_prop(ContentColor::new(foreground));
            });
    }
}

impl Widget for Avatar {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.label);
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
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        self.diameter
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
        let rect = ctx.border_box();
        let radius = self.corner_radius.get();

        if self.colors.background.components[3] > 0.0 {
            painter
                .fill(rect.to_rounded_rect(radius), self.colors.background)
                .draw();
        }

        if let Some(image) = &self.image {
            let image_size = Size::new(image.image.width as f64, image.image.height as f64);
            if image_size.width > 0.0 && image_size.height > 0.0 {
                let transform = ObjectFit::Cover.affine(rect, image_size.to_rect());
                painter.with_fill_clip(rect.to_rounded_rect(radius), |painter| {
                    painter.draw_image(image, transform);
                });
            }
        }

        let border_width = self.border_width.get();
        let border_visible = self.colors.border.components[3] > 0.0;
        // Match the badge painting: when both colors match, the fill already
        // paints the complete outer shape, so skip the redundant inner stroke.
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
        if self.image.is_some() {
            Role::Image
        } else {
            Role::GenericContainer
        }
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.image.is_some()
            && let Some(alt_text) = &self.alt_text
        {
            node.set_description(&**alt_text);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
    }
}
