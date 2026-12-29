//! Low-level avatar group widget: a row of children stacked with overlap.

use masonry::{
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, CollectionWidget, LayoutCtx, MeasureCtx, NewWidget, NoAction,
        PaintCtx, PropertiesRef, RegisterCtx, Widget, WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, Point, Size},
    layout::{LayoutSize, LenReq, Length, SizeDef},
};

/// A widget that lays out its children in a horizontal row where each child
/// after the first overlaps the previous one by [`overlap`](Self::overlap).
///
/// Children are painted in order, so later children appear on top of earlier
/// ones — matching the stacking convention of avatar groups. Children are
/// vertically centered within the group's cross axis.
pub struct AvatarGroup {
    children: Vec<WidgetPod<dyn Widget>>,
    overlap: Length,
}

impl AvatarGroup {
    /// Constructs a new empty `AvatarGroup` widget.
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            overlap: Length::px(8.0),
        }
    }

    /// Appends a child widget to the group.
    pub fn with(mut self, child: NewWidget<impl Widget + ?Sized>) -> Self {
        self.children.push(child.erased().to_pod());
        self
    }

    /// Sets how much each child overlaps the previous one.
    pub fn overlap(mut self, overlap: Length) -> Self {
        self.overlap = overlap;
        self
    }

    /// Updates the overlap at runtime.
    pub fn set_overlap(this: &mut WidgetMut<'_, Self>, overlap: Length) {
        if this.widget.overlap == overlap {
            return;
        }
        this.widget.overlap = overlap;
        this.ctx.request_layout();
    }
}

impl Default for AvatarGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl CollectionWidget<()> for AvatarGroup {
    /// Returns the number of children.
    fn len(&self) -> usize {
        self.children.len()
    }

    /// Returns `true` if there are no children.
    fn is_empty(&self) -> bool {
        self.children.is_empty()
    }

    /// Returns a mutable reference to the child widget at the given index.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds.
    fn get_mut<'t>(this: &'t mut WidgetMut<'_, Self>, idx: usize) -> WidgetMut<'t, dyn Widget> {
        let child = &mut this.widget.children[idx];
        this.ctx.get_mut(child)
    }

    /// Appends a child widget to the collection.
    fn add(
        this: &mut WidgetMut<'_, Self>,
        child: NewWidget<impl Widget + ?Sized>,
        _: impl Into<()>,
    ) {
        this.widget.children.push(child.erased().to_pod());
        this.ctx.children_changed();
    }

    /// Inserts a child widget at the given index.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is larger than the number of children.
    fn insert(
        this: &mut WidgetMut<'_, Self>,
        idx: usize,
        child: NewWidget<impl Widget + ?Sized>,
        _: impl Into<()>,
    ) {
        this.widget.children.insert(idx, child.erased().to_pod());
        this.ctx.children_changed();
    }

    /// Replaces the child widget at the given index.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds.
    fn set(
        this: &mut WidgetMut<'_, Self>,
        idx: usize,
        child: NewWidget<impl Widget + ?Sized>,
        _: impl Into<()>,
    ) {
        let new_child = child.erased().to_pod();
        let old_child = std::mem::replace(&mut this.widget.children[idx], new_child);
        this.ctx.remove_child(old_child);
    }

    /// Sets the child params at the given index (a no-op: children carry no
    /// per-child parameters).
    fn set_params(_this: &mut WidgetMut<'_, Self>, _idx: usize, _: impl Into<()>) {}

    /// Swaps the index of two children.
    ///
    /// # Panics
    ///
    /// Panics if `a` or `b` are out of bounds.
    fn swap(this: &mut WidgetMut<'_, Self>, a: usize, b: usize) {
        this.widget.children.swap(a, b);
        this.ctx.children_changed();
    }

    /// Removes the child at the given index.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds.
    fn remove(this: &mut WidgetMut<'_, Self>, idx: usize) {
        let child = this.widget.children.remove(idx);
        this.ctx.remove_child(child);
    }

    /// Removes all children.
    fn clear(this: &mut WidgetMut<'_, Self>) {
        for child in this.widget.children.drain(..) {
            this.ctx.remove_child(child);
        }
    }
}

impl Widget for AvatarGroup {
    type Action = NoAction;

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

        if self.children.is_empty() {
            return Length::ZERO;
        }

        match axis {
            Axis::Horizontal => {
                // The group reports its intrinsic stacked width: the sum of
                // child widths minus the overlap between each pair.
                let mut total = 0.0f64;
                for (i, child) in self.children.iter_mut().enumerate() {
                    let child_length =
                        ctx.compute_length(child, auto_length, context_size, axis, cross_length);
                    total += child_length.get();
                    if i > 0 {
                        total -= self.overlap.get();
                    }
                }
                Length::px(total.max(0.0))
            }
            Axis::Vertical => {
                let mut height = Length::ZERO;
                for child in &mut self.children {
                    let child_length =
                        ctx.compute_length(child, auto_length, context_size, axis, cross_length);
                    height = height.max(child_length);
                }
                height
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let context_size = size.into();
        let auto_size = SizeDef::fit(size);
        let mut x = 0.0f64;
        let mut min_baseline = f64::INFINITY;
        let mut max_baseline = f64::NEG_INFINITY;

        for child in &mut self.children {
            let child_size = ctx.compute_size(child, auto_size, context_size);
            ctx.run_layout(child, child_size);

            let y = ((size.height - child_size.height) * 0.5).max(0.0);
            ctx.place_child(child, Point::new(x, y));

            let child_origin = ctx.child_origin(child);
            let (first_baseline, last_baseline) = ctx.child_aligned_baselines(child);
            min_baseline = min_baseline.min(child_origin.y + first_baseline);
            max_baseline = max_baseline.max(child_origin.y + last_baseline);

            x += (child_size.width - self.overlap.get()).max(0.0);
        }

        if !self.children.is_empty() {
            ctx.set_baselines(min_baseline, max_baseline);
        } else {
            ctx.clear_baselines();
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in self.children.iter_mut() {
            ctx.register_child(child);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        self.children.iter().map(|child| child.id()).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::{testing::TestHarness, theme::default_property_set, widgets::Label};

    #[test]
    fn accessibility_exposes_generic_container_role() {
        let widget = AvatarGroup::new()
            .with(Label::new("one").prepare())
            .prepare();
        let mut harness = TestHarness::create(default_property_set(), widget);
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("avatar group should have an access node");
        assert_eq!(node.role(), Role::GenericContainer);
    }

    #[test]
    fn group_lays_out_children_without_panicking() {
        let widget = AvatarGroup::new()
            .overlap(Length::px(10.0))
            .with(Label::new("one").prepare())
            .with(Label::new("two").prepare())
            .prepare();

        let mut harness = TestHarness::create(default_property_set(), widget);
        harness.render();
    }

    #[test]
    fn overlap_builder_and_setter_update_value() {
        let widget = AvatarGroup::new()
            .overlap(Length::px(10.0))
            .with(Label::new("one").prepare())
            .prepare();

        let mut harness = TestHarness::create(default_property_set(), widget);
        harness.edit_root_widget(|mut widget| {
            assert_eq!(widget.widget.overlap, Length::px(10.0));
            AvatarGroup::set_overlap(&mut widget, Length::px(20.0));
            assert_eq!(widget.widget.overlap, Length::px(20.0));
            AvatarGroup::set_overlap(&mut widget, Length::px(20.0));
        });
        harness.render();
    }

    #[test]
    fn collection_operations_insert_and_remove_children() {
        let widget = AvatarGroup::new()
            .with(Label::new("one").prepare())
            .prepare();

        let mut harness = TestHarness::create(default_property_set(), widget);
        harness.render();

        harness.edit_root_widget(|mut widget| {
            AvatarGroup::insert(&mut widget, 1, Label::new("two").prepare(), ());
            AvatarGroup::insert(&mut widget, 0, Label::new("zero").prepare(), ());
        });
        harness.render();

        harness.edit_root_widget(|mut widget| {
            AvatarGroup::remove(&mut widget, 1);
        });
        harness.render();
    }
}
