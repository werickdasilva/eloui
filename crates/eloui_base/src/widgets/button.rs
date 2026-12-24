//! Low-level themed button widget.

use std::time::Duration;

use masonry::{
    accesskit::{Action as AccessAction, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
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

use crate::style::FocusRing;
use crate::widgets::{Spinner, SpinnerColors, paint_focus_ring};

/// The rotation period of the loading spinner.
const LOADING_SPINNER_DURATION: Duration = Duration::from_millis(1000);

/// The colors of a [`Button`] in a single interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonStateColors {
    /// The background color.
    pub background: masonry::peniko::Color,
    /// The border color.
    pub border: masonry::peniko::Color,
    /// The text color.
    pub foreground: masonry::peniko::Color,
}

impl ButtonStateColors {
    /// Creates a set of colors for one interaction state.
    pub const fn new(
        background: masonry::peniko::Color,
        border: masonry::peniko::Color,
        foreground: masonry::peniko::Color,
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

/// The horizontal placement of a [`Button`]'s icon relative to its label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonIconPosition {
    /// Place the icon before the label, on the left.
    #[default]
    Left,
    /// Place the icon after the label, on the right.
    Right,
}

/// A button widget with themed state colors, a border, and a focus ring.
///
/// The higher-level `eloui::view::ButtonView` creates this
/// widget and supplies its label, optional icon, and [`StatefulButtonColors`].
pub struct Button {
    label: WidgetPod<dyn Widget>,
    icon: Option<WidgetPod<dyn Widget>>,
    icon_position: ButtonIconPosition,
    icon_gap: Length,
    colors: StatefulButtonColors,
    corner_radius: Length,
    border_width: Length,
    focus_ring: FocusRing,
    disabled: bool,
    loading: bool,
    loading_size: Length,
    spinner: WidgetPod<Spinner>,
    accessibility_label: Option<ArcStr>,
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
            icon: None,
            icon_position: ButtonIconPosition::Left,
            icon_gap: Length::ZERO,
            colors,
            corner_radius,
            border_width,
            focus_ring: FocusRing::default(),
            disabled: false,
            loading: false,
            loading_size: Length::px(20.0),
            spinner: NewWidget::new(
                Spinner::new(SpinnerColors::new(
                    masonry::peniko::Color::TRANSPARENT,
                    masonry::peniko::Color::BLACK,
                ))
                .duration(Duration::ZERO),
            )
            .to_pod(),
            accessibility_label: None,
        }
    }

    /// Sets an optional icon child shown next to the label.
    pub fn icon(mut self, icon: NewWidget<dyn Widget>) -> Self {
        self.icon = Some(icon.to_pod());
        self
    }

    /// Sets the horizontal placement of the icon relative to the label.
    pub fn icon_position(mut self, position: ButtonIconPosition) -> Self {
        self.icon_position = position;
        self
    }

    /// Sets the gap between the icon and the label.
    pub fn icon_gap(mut self, gap: Length) -> Self {
        self.icon_gap = gap;
        self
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

    /// Sets whether the button is in a loading state.
    ///
    /// While loading, the button ignores pointer, keyboard and accessibility
    /// activation and shows an animated spinner in place of its content.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Sets the box size of the loading spinner.
    pub fn loading_size(mut self, size: Length) -> Self {
        self.loading_size = size;
        self
    }

    /// Sets the accessible name announced for the button.
    ///
    /// This is only needed when the visible label does not describe the
    /// button, e.g. for icon-only buttons.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Replaces the icon child, or adds one when the button has no icon.
    pub fn set_icon(this: &mut WidgetMut<'_, Self>, icon: NewWidget<dyn Widget>) {
        let icon = icon.to_pod();
        if let Some(old_icon) = this.widget.icon.replace(icon) {
            this.ctx.remove_child(old_icon);
        }
        this.ctx.children_changed();
    }

    /// Removes the icon child, if present.
    pub fn remove_icon(this: &mut WidgetMut<'_, Self>) {
        if let Some(icon) = this.widget.icon.take() {
            this.ctx.remove_child(icon);
            this.ctx.children_changed();
        }
    }

    /// Updates the horizontal icon placement at runtime.
    pub fn set_icon_position(this: &mut WidgetMut<'_, Self>, position: ButtonIconPosition) {
        if this.widget.icon_position == position {
            return;
        }
        this.widget.icon_position = position;
        this.ctx.request_layout();
    }

    /// Updates the gap between the icon and label at runtime.
    pub fn set_icon_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.icon_gap == gap {
            return;
        }
        this.widget.icon_gap = gap;
        this.ctx.request_layout();
    }

    /// Updates the state colors at runtime.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: StatefulButtonColors) {
        if this.widget.colors == colors {
            return;
        }
        this.widget.colors = colors;
        Self::sync_label_color(this);
        Self::sync_spinner(this);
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
        Self::sync_spinner(this);
        this.ctx.request_pre_paint();
        this.ctx.request_cursor_icon_change();
        this.ctx.request_accessibility_update();
    }

    /// Updates the loading state at runtime.
    pub fn set_loading(this: &mut WidgetMut<'_, Self>, loading: bool) {
        if this.widget.loading == loading {
            return;
        }
        this.widget.loading = loading;
        Self::sync_spinner(this);
        this.ctx.request_layout();
        this.ctx.request_pre_paint();
        this.ctx.request_cursor_icon_change();
    }

    /// Updates the loading spinner's box size at runtime.
    pub fn set_loading_size(this: &mut WidgetMut<'_, Self>, size: Length) {
        if this.widget.loading_size == size {
            return;
        }
        this.widget.loading_size = size;
        this.ctx.request_layout();
    }

    /// Updates the accessible name at runtime.
    pub fn set_accessibility_label(this: &mut WidgetMut<'_, Self>, label: Option<ArcStr>) {
        if this.widget.accessibility_label == label {
            return;
        }
        this.widget.accessibility_label = label;
        this.ctx.request_accessibility_update();
    }

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    /// Returns a mutable reference to the icon child, if present.
    pub fn icon_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> Option<WidgetMut<'t, dyn Widget>> {
        let icon = this.widget.icon.as_mut()?;
        Some(this.ctx.get_mut(icon))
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

    /// The spinner colors and rotation period matching the current state.
    fn spinner_feedback(
        is_disabled: bool,
        is_active: bool,
        is_hovered: bool,
        colors: StatefulButtonColors,
        loading: bool,
    ) -> (SpinnerColors, Duration) {
        let foreground = Self::state_colors(is_disabled, is_active, is_hovered, colors).foreground;
        (
            SpinnerColors::new(foreground.with_alpha(0.3), foreground),
            if loading {
                LOADING_SPINNER_DURATION
            } else {
                Duration::ZERO
            },
        )
    }

    /// Pushes the current spinner colors and animation state to the child.
    fn sync_spinner(this: &mut WidgetMut<'_, Self>) {
        let (colors, duration) = Self::spinner_feedback(
            this.widget.disabled || this.ctx.is_disabled(),
            this.ctx.is_active(),
            this.ctx.is_hovered(),
            this.widget.colors,
            this.widget.loading,
        );
        this.ctx
            .mutate_child_later(&mut this.widget.spinner, move |mut spinner| {
                Spinner::set_colors(&mut spinner, colors);
                Spinner::set_duration(&mut spinner, duration);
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
        if self.disabled || self.loading || ctx.is_disabled() {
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
        if self.disabled || self.loading || ctx.is_disabled() {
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
        if self.disabled || self.loading || ctx.is_disabled() {
            return;
        }
        if event.action == AccessAction::Click {
            ctx.submit_action::<Self::Action>(ButtonPress { button: None });
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                let (colors, duration) = Self::spinner_feedback(
                    self.disabled || ctx.is_disabled(),
                    ctx.is_active(),
                    ctx.is_hovered(),
                    self.colors,
                    self.loading,
                );
                ctx.mutate_child_later(&mut self.spinner, move |mut spinner| {
                    Spinner::set_colors(&mut spinner, colors);
                    Spinner::set_duration(&mut spinner, duration);
                });
            }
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
                let (colors, _) = Self::spinner_feedback(
                    self.disabled || ctx.is_disabled(),
                    ctx.is_active(),
                    ctx.is_hovered(),
                    self.colors,
                    self.loading,
                );
                ctx.mutate_child_later(&mut self.spinner, move |mut spinner| {
                    Spinner::set_colors(&mut spinner, colors);
                });
                ctx.request_pre_paint();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.label);
        if let Some(icon) = &mut self.icon {
            ctx.register_child(icon);
        }
        ctx.register_child(&mut self.spinner);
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
        let Some(icon) = self.icon.as_mut() else {
            return ctx.compute_length(
                &mut self.label,
                auto_length,
                context_size,
                axis,
                cross_length,
            );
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
                let label_req = len_req.reduce(icon_length.saturating_add(gap));
                let label_length = ctx.compute_length(
                    &mut self.label,
                    label_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                label_length.saturating_add(icon_length).saturating_add(gap)
            }
            Axis::Vertical => {
                let label_length = ctx.compute_length(
                    &mut self.label,
                    auto_length,
                    context_size,
                    axis,
                    cross_length,
                );
                let icon_length =
                    ctx.compute_length(icon, auto_length, context_size, axis, cross_length);
                label_length.max(icon_length)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        // While loading the content children are stashed and only the spinner
        // is laid out, centered in the button's box.
        ctx.set_stashed(&mut self.label, self.loading);
        if let Some(icon) = &mut self.icon {
            ctx.set_stashed(icon, self.loading);
        }
        ctx.set_stashed(&mut self.spinner, !self.loading);

        if self.loading {
            let side = self
                .loading_size
                .get()
                .min(size.width)
                .min(size.height)
                .max(0.0);
            ctx.run_layout(&mut self.spinner, Size::new(side, side));
            let origin = Point::new((size.width - side) * 0.5, (size.height - side) * 0.5);
            ctx.place_child(&mut self.spinner, origin);
            ctx.clear_baselines();
            return;
        }

        let Some(icon) = self.icon.as_mut() else {
            let label_size = ctx.compute_size(&mut self.label, SizeDef::fit(size), size.into());
            ctx.run_layout(&mut self.label, label_size);

            let label_origin = ((size - label_size).to_vec2() * 0.5).to_point();
            ctx.place_child(&mut self.label, label_origin);
            ctx.derive_baselines(&self.label);
            return;
        };

        let gap = self.icon_gap.get().max(0.0);
        let icon_size = ctx.compute_size(icon, SizeDef::fit(size), size.into());
        let label_space = Size::new((size.width - icon_size.width - gap).max(0.0), size.height);
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        ctx.run_layout(&mut self.label, label_size);
        ctx.run_layout(icon, icon_size);

        let content_width = label_size.width + gap + icon_size.width;
        let start_x = (size.width - content_width) * 0.5;
        let (label_x, icon_x) = match self.icon_position {
            ButtonIconPosition::Left => (start_x + icon_size.width + gap, start_x),
            ButtonIconPosition::Right => (start_x, start_x + label_size.width + gap),
        };
        let label_y = (size.height - label_size.height) * 0.5;
        let icon_y = (size.height - icon_size.height) * 0.5;
        ctx.place_child(&mut self.label, Point::new(label_x, label_y));
        ctx.place_child(icon, Point::new(icon_x, icon_y));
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
        if self.disabled || self.loading || ctx.is_disabled() {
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
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.disabled || ctx.is_disabled() {
            node.set_disabled();
        } else {
            node.add_action(AccessAction::Click);
        }
        if let Some(label) = &self.accessibility_label {
            node.set_label(label.to_string());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = match &self.icon {
            Some(icon) => ChildrenIds::from_slice(&[self.label.id(), icon.id()]),
            None => ChildrenIds::from_slice(&[self.label.id()]),
        };
        ids.push(self.spinner.id());
        ids
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::widgets::Label;

    fn test_colors() -> StatefulButtonColors {
        let state = ButtonStateColors::new(
            masonry::peniko::Color::TRANSPARENT,
            masonry::peniko::Color::TRANSPARENT,
            masonry::peniko::Color::BLACK,
        );
        StatefulButtonColors::new(state, state, state, state)
    }

    #[test]
    fn defaults_to_no_icon_and_left_position() {
        let button = Button::new(
            Label::new("Label").prepare().erased(),
            test_colors(),
            Length::px(8.0),
            Length::px(1.0),
        );
        assert!(button.icon.is_none());
        assert_eq!(button.icon_position, ButtonIconPosition::Left);
        assert_eq!(button.icon_gap, Length::ZERO);
    }

    #[test]
    fn builder_options_preserve_icon_configuration() {
        let button = Button::new(
            Label::new("Label").prepare().erased(),
            test_colors(),
            Length::px(8.0),
            Length::px(1.0),
        )
        .icon(Label::new("Icon").prepare().erased())
        .icon_position(ButtonIconPosition::Right)
        .icon_gap(Length::px(6.0));
        assert!(button.icon.is_some());
        assert_eq!(button.icon_position, ButtonIconPosition::Right);
        assert_eq!(button.icon_gap, Length::px(6.0));
        // Label, icon and the (stashed) loading spinner.
        assert_eq!(button.children_ids().len(), 3);
    }

    #[test]
    fn loading_options_preserve_values() {
        let button = Button::new(
            Label::new("Label").prepare().erased(),
            test_colors(),
            Length::px(8.0),
            Length::px(1.0),
        )
        .loading(true)
        .loading_size(Length::px(24.0));
        assert!(button.loading);
        assert_eq!(button.loading_size, Length::px(24.0));
    }

    #[test]
    fn accessibility_label_builder_preserves_value() {
        let button = Button::new(
            Label::new("").prepare().erased(),
            test_colors(),
            Length::px(8.0),
            Length::px(1.0),
        )
        .accessibility_label("Delete");
        assert_eq!(button.accessibility_label.as_deref(), Some("Delete"));
    }

    mod interaction {
        use super::*;
        use crate::widgets::test_support;
        use masonry::core::{
            PointerButton, TextEvent,
            keyboard::{Key, NamedKey},
        };

        fn button(disabled: bool) -> Button {
            Button::new(
                test_support::label("Label"),
                test_colors(),
                Length::px(8.0),
                Length::px(1.0),
            )
            .disabled(disabled)
        }

        #[test]
        fn click_emits_button_press_with_pointer_button() {
            let mut harness = test_support::harness(button(false));
            let tag = harness.root_tag();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            let (action, _) = harness
                .pop_action::<ButtonPress>()
                .expect("click should emit ButtonPress");
            assert_eq!(action.button, Some(PointerButton::Primary));
        }

        #[test]
        fn space_and_enter_keys_emit_button_press() {
            let mut harness = test_support::harness(button(false));
            let tag = harness.root_tag();
            harness.focus_on(tag);

            harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
            let (action, _) = harness
                .pop_action::<ButtonPress>()
                .expect("space should emit ButtonPress");
            assert_eq!(action.button, None);

            harness.process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            assert!(harness.pop_action::<ButtonPress>().is_some());
        }

        #[test]
        fn loading_button_ignores_pointer_and_keyboard() {
            let mut harness = test_support::harness(button(false).loading(true));
            let tag = harness.root_tag();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert!(harness.pop_action_erased().is_none());

            harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
            assert!(harness.pop_action_erased().is_none());
        }

        #[test]
        fn loading_stashes_content_and_unstashes_spinner() {
            let harness = test_support::harness(button(false).loading(true));
            let children = harness.root_widget().children();

            let spinner = children
                .iter()
                .find_map(|child| child.downcast::<Spinner>())
                .expect("loading button should have a spinner child");
            assert!(!spinner.ctx().is_stashed());

            let content_stashed = children
                .iter()
                .filter(|child| child.downcast::<Spinner>().is_none())
                .all(|child| child.ctx().is_stashed());
            assert!(content_stashed, "label should be stashed while loading");
        }

        #[test]
        fn accessibility_label_is_exposed_in_access_tree() {
            let mut harness =
                test_support::harness(button(false).accessibility_label("Save document"));
            harness.redraw();
            let tag = harness.root_tag();

            let node = harness
                .access_node(tag)
                .expect("button should have an access node");
            assert_eq!(node.label().as_deref(), Some("Save document"));
        }

        #[test]
        fn disabled_button_is_disabled_in_access_tree() {
            let mut harness = test_support::harness(button(true));
            harness.redraw();
            let tag = harness.root_tag();

            let node = harness
                .access_node(tag)
                .expect("button should have an access node");
            assert!(node.is_disabled());
        }

        #[test]
        fn disabled_button_ignores_pointer_and_keyboard() {
            let mut harness = test_support::harness(button(true));
            let tag = harness.root_tag();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert!(harness.pop_action_erased().is_none());

            harness.process_text_event(TextEvent::key_up(Key::Character(" ".into())));
            assert!(harness.pop_action_erased().is_none());
        }
    }
}
