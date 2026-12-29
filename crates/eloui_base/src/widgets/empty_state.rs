//! Low-level empty-state container widget.
//!
//! [`EmptyState`] fills the space offered to it and centers a single content
//! child horizontally and vertically, capping the child's width at
//! [`max_width`](EmptyState::max_width). It paints nothing itself; visual
//! styling (padding, surface, typography) is composed by the view layer or
//! by wrapping the widget in a [`Surface`](super::Surface).

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
        PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size},
    layout::{LenReq, Length, SizeDef},
};

/// A container that centers its content in the available space.
pub struct EmptyState {
    child: WidgetPod<dyn Widget>,
    max_width: Option<Length>,
}

impl EmptyState {
    /// Creates an empty-state container hosting `child`.
    pub fn new(child: NewWidget<dyn Widget>) -> Self {
        Self {
            child: child.to_pod(),
            max_width: None,
        }
    }

    /// Sets the maximum width of the centered content column.
    ///
    /// `None` lets the content use the full offered width.
    pub fn max_width(mut self, max_width: impl Into<Option<Length>>) -> Self {
        self.max_width = max_width.into();
        self
    }

    /// Updates the content width cap at runtime.
    pub fn set_max_width(this: &mut WidgetMut<'_, Self>, max_width: Option<Length>) {
        if this.widget.max_width == max_width {
            return;
        }
        this.widget.max_width = max_width;
        this.ctx.request_layout();
    }

    /// Replaces the content child.
    pub fn set_child(this: &mut WidgetMut<'_, Self>, child: NewWidget<dyn Widget>) {
        this.ctx
            .remove_child(std::mem::replace(&mut this.widget.child, child.to_pod()));
    }

    /// Returns a mutable handle to the content child.
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }

    fn content_width(&self, offered: f64) -> f64 {
        match self.max_width {
            Some(max_width) => offered.min(max_width.get().max(0.0)),
            None => offered,
        }
    }
}

impl Widget for EmptyState {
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
        _cross_length: Option<Length>,
    ) -> Length {
        // The container expands to fill the offered space so its content can
        // be centered in the whole area.
        ctx.context_size()
            .length(axis)
            .unwrap_or(Length::ZERO)
            .max(Length::ZERO)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let content_width = self.content_width(size.width);
        let available = Size::new(content_width, size.height);
        let child_size =
            ctx.compute_size(&mut self.child, SizeDef::fit(available), available.into());
        ctx.run_layout(&mut self.child, child_size);
        let origin = Point::new(
            ((size.width - child_size.width) / 2.0).max(0.0),
            ((size.height - child_size.height) / 2.0).max(0.0),
        );
        ctx.place_child(&mut self.child, origin);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use masonry::widgets::Label;

    #[test]
    fn accessibility_exposes_generic_container_role() {
        let mut harness = test_support::harness(EmptyState::new(
            Label::new("Nothing here").prepare().erased(),
        ));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("empty state should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
    }

    #[test]
    fn max_width_builder_and_setter_update_value() {
        let widget =
            EmptyState::new(Label::new("empty").prepare().erased()).max_width(Length::px(320.0));
        assert_eq!(widget.max_width, Some(Length::px(320.0)));

        let mut harness = test_support::harness(widget);
        harness.edit_root_widget(|mut widget| {
            EmptyState::set_max_width(&mut widget, Some(Length::px(200.0)));
            assert_eq!(widget.widget.max_width, Some(Length::px(200.0)));
        });
    }

    #[test]
    fn set_child_replaces_content() {
        let mut harness =
            test_support::harness(EmptyState::new(Label::new("first").prepare().erased()));
        harness.edit_root_widget(|mut widget| {
            EmptyState::set_child(&mut widget, Label::new("second").prepare().erased());
        });
        harness.render();
    }

    #[test]
    fn container_fills_offered_space_and_keeps_child() {
        let mut harness =
            test_support::harness(EmptyState::new(Label::new("centered").prepare().erased()));
        harness.render();
        harness.edit_root_widget(|widget| {
            let size = widget.ctx.border_box().size();
            assert!(size.width > 0.0 && size.height > 0.0);
            assert_eq!(widget.widget.children_ids().len(), 1);
        });
        let root = harness.root_widget();
        assert_eq!(root.children().len(), 1);
    }
}
