//! Low-level themed badge widget.

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Insets, Point, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
};

use masonry::peniko::Color;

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

/// A non-interactive badge that hosts a label with an optional leading icon,
/// or renders a circular dot indicator.
///
/// The higher-level `eloui::view::BadgeView` creates this widget
/// and supplies its label or dot mode, optional icon, colors and metrics. The
/// widget paints the pill or dot surface itself so the shape and its border
/// share the same outline.
pub struct Badge {
    content: Option<WidgetPod<dyn Widget>>,
    icon: Option<WidgetPod<dyn Widget>>,
    icon_gap: Length,
    dot_size: Option<Length>,
    colors: BadgeColors,
    corner_radius: Length,
    border_width: Length,
}

impl Badge {
    /// Creates a badge with the provided label child.
    pub fn new(
        child: NewWidget<impl Widget + ?Sized>,
        colors: BadgeColors,
        corner_radius: Length,
        border_width: Length,
    ) -> Self {
        Self {
            content: Some(child.erased().to_pod()),
            icon: None,
            icon_gap: Length::ZERO,
            dot_size: None,
            colors,
            corner_radius,
            border_width,
        }
    }

    /// Creates a dot badge with no label or icon children.
    pub fn dot(
        colors: BadgeColors,
        corner_radius: Length,
        border_width: Length,
        dot_size: Length,
    ) -> Self {
        Self {
            content: None,
            icon: None,
            icon_gap: Length::ZERO,
            dot_size: Some(dot_size),
            colors,
            corner_radius,
            border_width,
        }
    }

    /// Sets an optional leading icon child shown before the label.
    ///
    /// Ignored in dot mode: a dot badge has no content area for children.
    pub fn icon(mut self, icon: NewWidget<dyn Widget>) -> Self {
        if self.dot_size.is_none() {
            self.icon = Some(icon.to_pod());
        }
        self
    }

    /// Sets the gap between the leading icon and the label.
    pub fn icon_gap(mut self, gap: Length) -> Self {
        self.icon_gap = gap;
        self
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

    /// Updates the dot mode diameter at runtime.
    ///
    /// Entering dot mode removes any label and icon children, since a dot
    /// badge has no content area for them. Passing `None` returns the badge
    /// to labeled mode; use [`set_child`](Self::set_child) to give it a label
    /// again.
    pub fn set_dot_size(this: &mut WidgetMut<'_, Self>, dot_size: Option<Length>) {
        if this.widget.dot_size == dot_size {
            return;
        }
        let entering_dot = this.widget.dot_size.is_none() && dot_size.is_some();
        this.widget.dot_size = dot_size;
        if entering_dot {
            for child in [this.widget.content.take(), this.widget.icon.take()]
                .into_iter()
                .flatten()
            {
                this.ctx.remove_child(child);
            }
            this.ctx.children_changed();
        }
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
    }

    /// Updates the gap between the leading icon and the label at runtime.
    pub fn set_icon_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.icon_gap == gap {
            return;
        }
        this.widget.icon_gap = gap;
        this.ctx.request_layout();
    }

    /// Replaces the leading icon child, or adds one when absent.
    ///
    /// Ignored in dot mode: a dot badge has no content area for children.
    pub fn set_icon(this: &mut WidgetMut<'_, Self>, icon: NewWidget<dyn Widget>) {
        if this.widget.dot_size.is_some() {
            return;
        }
        let icon = icon.to_pod();
        if let Some(old_icon) = this.widget.icon.replace(icon) {
            this.ctx.remove_child(old_icon);
        }
        this.ctx.children_changed();
    }

    /// Removes the leading icon child, if present.
    pub fn remove_icon(this: &mut WidgetMut<'_, Self>) {
        if let Some(icon) = this.widget.icon.take() {
            this.ctx.remove_child(icon);
            this.ctx.children_changed();
        }
    }

    /// Replaces the label child with a new one.
    ///
    /// Ignored in dot mode: a dot badge has no content area for children.
    pub fn set_child(this: &mut WidgetMut<'_, Self>, child: NewWidget<impl Widget + ?Sized>) {
        if this.widget.dot_size.is_some() {
            return;
        }
        let child = child.erased().to_pod();
        if let Some(old_child) = this.widget.content.replace(child) {
            this.ctx.remove_child(old_child);
        }
        this.ctx.children_changed();
    }

    /// Removes the label child, if present.
    pub fn remove_child(this: &mut WidgetMut<'_, Self>) {
        if let Some(child) = this.widget.content.take() {
            this.ctx.remove_child(child);
            this.ctx.children_changed();
        }
    }

    /// Returns a mutable reference to the label child, if present.
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> Option<WidgetMut<'t, dyn Widget>> {
        let child = this.widget.content.as_mut()?;
        Some(this.ctx.get_mut(child))
    }

    /// Returns a mutable reference to the leading icon child, if present.
    pub fn icon_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> Option<WidgetMut<'t, dyn Widget>> {
        let icon = this.widget.icon.as_mut()?;
        Some(this.ctx.get_mut(icon))
    }

    fn sync_child_color(this: &mut WidgetMut<'_, Self>) {
        let foreground = this.widget.colors.foreground;
        let Some(child) = &mut this.widget.content else {
            return;
        };
        this.ctx.mutate_child_later(child, move |mut child| {
            child.insert_prop(ContentColor::new(foreground));
        });
    }
}

impl Widget for Badge {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        if let Some(content) = &mut self.content {
            ctx.register_child(content);
        }
        if let Some(icon) = &mut self.icon {
            ctx.register_child(icon);
        }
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
        if let Some(dot_size) = self.dot_size {
            return dot_size;
        }

        let Some(content) = self.content.as_mut() else {
            return Length::ZERO;
        };
        let auto_length = len_req.into();
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);

        let Some(icon) = self.icon.as_mut() else {
            return ctx.compute_length(content, auto_length, context_size, axis, cross_length);
        };

        match axis {
            Axis::Horizontal => {
                let icon_length = ctx.compute_length(
                    icon,
                    LenReq::MaxContent.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                let gap = self.icon_gap;
                let content_req = len_req.reduce(icon_length.saturating_add(gap));
                let content_length = ctx.compute_length(
                    content,
                    content_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                content_length
                    .saturating_add(icon_length)
                    .saturating_add(gap)
            }
            Axis::Vertical => {
                let content_length =
                    ctx.compute_length(content, auto_length, context_size, axis, cross_length);
                let icon_length =
                    ctx.compute_length(icon, auto_length, context_size, axis, cross_length);
                content_length.max(icon_length)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        if self.dot_size.is_some() {
            return;
        }

        let Some(content) = self.content.as_mut() else {
            return;
        };
        let Some(icon) = self.icon.as_mut() else {
            let content_size = ctx.compute_size(content, SizeDef::fit(size), size.into());
            ctx.run_layout(content, content_size);

            let content_origin = ((size - content_size).to_vec2() * 0.5).to_point();
            ctx.place_child(content, content_origin);

            ctx.derive_baselines(content);
            return;
        };

        let gap = self.icon_gap.get().max(0.0);
        let icon_size = ctx.compute_size(icon, SizeDef::fit(size), size.into());
        let content_space = Size::new((size.width - icon_size.width - gap).max(0.0), size.height);
        let content_size =
            ctx.compute_size(content, SizeDef::fit(content_space), content_space.into());
        ctx.run_layout(content, content_size);
        ctx.run_layout(icon, icon_size);

        let group_width = icon_size.width + gap + content_size.width;
        let start_x = (size.width - group_width) * 0.5;
        let icon_x = start_x;
        let content_x = start_x + icon_size.width + gap;
        let content_y = (size.height - content_size.height) * 0.5;
        let icon_y = (size.height - icon_size.height) * 0.5;
        ctx.place_child(icon, Point::new(icon_x, icon_y));
        ctx.place_child(content, Point::new(content_x, content_y));

        ctx.derive_baselines(content);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = ctx.border_box();
        let radius = if self.dot_size.is_some() {
            rect.width().min(rect.height()) * 0.5
        } else {
            self.corner_radius.get()
        };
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
        match (&self.content, &self.icon) {
            (Some(content), Some(icon)) => ChildrenIds::from_slice(&[content.id(), icon.id()]),
            (Some(content), None) => ChildrenIds::from_slice(&[content.id()]),
            (None, Some(icon)) => ChildrenIds::from_slice(&[icon.id()]),
            (None, None) => ChildrenIds::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::widgets::Label;

    fn test_colors() -> BadgeColors {
        BadgeColors::new(
            masonry::peniko::Color::TRANSPARENT,
            masonry::peniko::Color::BLACK,
            masonry::peniko::Color::TRANSPARENT,
        )
    }

    #[test]
    fn accessibility_exposes_generic_container_and_label() {
        let mut harness = crate::widgets::test_support::harness(Badge::new(
            crate::widgets::test_support::label("New"),
            test_colors(),
            Length::ZERO,
            Length::ZERO,
        ));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("badge should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
        assert!(
            node.children()
                .flat_map(|child| std::iter::once(child).chain(child.children()))
                .any(|child| child.value().as_deref() == Some("New"))
        );
    }

    #[test]
    fn defaults_to_labeled_mode_without_icon() {
        let badge = Badge::new(
            Label::new("Badge").prepare().erased(),
            test_colors(),
            Length::px(9999.0),
            Length::px(1.0),
        );
        assert!(badge.content.is_some());
        assert!(badge.icon.is_none());
        assert_eq!(badge.dot_size, None);
        assert_eq!(badge.icon_gap, Length::ZERO);
    }

    #[test]
    fn dot_constructor_has_no_children() {
        let badge = Badge::dot(
            test_colors(),
            Length::px(9999.0),
            Length::px(1.0),
            Length::px(8.0),
        );
        assert!(badge.content.is_none());
        assert!(badge.icon.is_none());
        assert_eq!(badge.dot_size, Some(Length::px(8.0)));
        assert_eq!(badge.children_ids().len(), 0);
    }

    #[test]
    fn dot_badge_ignores_icon_child() {
        let badge = Badge::dot(
            test_colors(),
            Length::px(9999.0),
            Length::px(1.0),
            Length::px(8.0),
        )
        .icon(Label::new("Icon").prepare().erased());
        assert!(badge.icon.is_none());
        assert_eq!(badge.children_ids().len(), 0);
    }

    #[test]
    fn builder_options_preserve_icon_configuration() {
        let badge = Badge::new(
            Label::new("Badge").prepare().erased(),
            test_colors(),
            Length::px(9999.0),
            Length::px(1.0),
        )
        .icon(Label::new("Icon").prepare().erased())
        .icon_gap(Length::px(4.0));
        assert!(badge.icon.is_some());
        assert_eq!(badge.icon_gap, Length::px(4.0));
        assert_eq!(badge.children_ids().len(), 2);
    }
}
