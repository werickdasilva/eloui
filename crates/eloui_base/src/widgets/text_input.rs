//! Low-level themed text input widget.

use masonry::{
    TextAlign,
    accesskit::{Node, Role},
    core::{
        AccessCtx, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
        PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef,
        Property, QueryCtx, RegisterCtx, StyleProperty, Update, UpdateCtx, Widget, WidgetId,
        WidgetMut, WidgetPod,
    },
    imaging::Painter,
    kurbo::{Axis, BezPath, Cap, Point, Rect, Size, Stroke},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::Padding,
    widgets::{TextArea as MasonryTextArea, TextInput as MasonryTextInput},
};

use crate::style::FocusRing;
use crate::widgets::PasswordText;
use crate::widgets::paint_focus_ring_when;
use masonry::dpi::PhysicalPosition;

/// The background and border colors of a [`TextInput`] in one state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputColors {
    /// The fill color inside the border.
    pub background: masonry::peniko::Color,
    /// The border color.
    pub border: masonry::peniko::Color,
}

impl TextInputColors {
    /// Creates background and border colors for one interaction state.
    pub const fn new(background: masonry::peniko::Color, border: masonry::peniko::Color) -> Self {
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

/// An action emitted by a [`TextInput`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputAction {
    /// The trailing clear affordance was activated.
    Clear,
}

/// A transparent wrapper that lets pointer events pass through an icon child.
#[doc(hidden)]
pub struct PointerTransparent {
    inner: WidgetPod<dyn Widget>,
}

impl PointerTransparent {
    fn new(inner: NewWidget<dyn Widget>) -> Self {
        Self {
            inner: inner.to_pod(),
        }
    }

    #[doc(hidden)]
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.inner)
    }
}

impl Widget for PointerTransparent {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.inner);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.inner, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.inner, size);
        ctx.place_child(&mut self.inner, Point::ORIGIN);
        ctx.derive_baselines(&self.inner);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.inner.id()])
    }

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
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

pub(crate) fn wrap_icon(icon: NewWidget<dyn Widget>) -> WidgetPod<dyn Widget> {
    NewWidget::new(PointerTransparent::new(icon))
        .erased()
        .to_pod()
}

/// A read-only single-line text widget used inside [`TextInput`] when it is
/// in read-only mode.
///
/// It wraps Masonry's [`TextArea<false>`](MasonryTextArea), which supports
/// text selection and copying but rejects all edits. Like Masonry's
/// `TextInput`, it clips overflowing text to its bounds.
pub struct ReadOnlyText {
    area: WidgetPod<MasonryTextArea<false>>,
    clip: bool,
    multiline: bool,
}

impl ReadOnlyText {
    /// Creates a read-only text widget with the given text.
    pub fn new(text: &str) -> Self {
        Self::from_text_area(NewWidget::new(MasonryTextArea::new_immutable(text)))
    }

    /// Creates a read-only text widget from a configured text area.
    pub fn from_text_area(area: NewWidget<MasonryTextArea<false>>) -> Self {
        Self {
            area: area.to_pod(),
            clip: false,
            multiline: false,
        }
    }

    /// Sets whether text overflowing the widget's bounds is clipped.
    pub fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }

    /// Sets whether the widget reports a multiline text input role.
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    /// Returns a reference to the inner text area pod.
    pub fn area_pod(&self) -> &WidgetPod<MasonryTextArea<false>> {
        &self.area
    }

    /// Returns a mutable reference to the inner text area.
    pub fn area_mut<'t>(
        this: &'t mut WidgetMut<'_, Self>,
    ) -> WidgetMut<'t, MasonryTextArea<false>> {
        this.ctx.get_mut(&mut this.widget.area)
    }
}

impl Widget for ReadOnlyText {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.area);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        match len_req {
            LenReq::MaxContent | LenReq::MinContent => {
                let auto_length = len_req.into();
                let context_size = LayoutSize::maybe(axis.cross(), cross_length);
                ctx.compute_length(
                    &mut self.area,
                    auto_length,
                    context_size,
                    axis,
                    cross_length,
                )
            }
            LenReq::FitContent(space) => space,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        ctx.run_layout(&mut self.area, size);
        ctx.place_child(&mut self.area, Point::ORIGIN);
        ctx.derive_baselines(&self.area);

        if self.clip {
            ctx.set_clip_path(size.to_rect());
        } else {
            ctx.clear_clip_path();
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.area.id()])
    }

    fn propagates_pointer_interaction(&self) -> bool {
        // The child text area must be hit-testable for selection to work.
        true
    }

    fn accepts_focus(&self) -> bool {
        false
    }

    fn accessibility_role(&self) -> Role {
        if self.multiline {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        }
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_read_only();
    }
}

/// Which concrete widget currently fills the [`TextInput`]'s inner slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InnerKind {
    /// Masonry's editable [`MasonryTextInput`].
    Editable,
    /// [`ReadOnlyText`], selectable but not editable.
    ReadOnly,
    /// [`PasswordText`], which obscures its contents; editable unless the
    /// input is also read-only.
    Password,
}

/// A single-line text input widget with themed colors and a focus ring.
///
/// This widget wraps Masonry's
/// [`TextInput`](masonry::widgets::TextInput): the child handles text
/// editing, caret movement, selection and accessibility, while this widget
/// paints the themed background, border, optional prefix/suffix icons,
/// optional clear affordance and focus ring.
///
/// The higher-level `eloui::view::TextInputView` creates this
/// widget and supplies its initial text, typography and callbacks.
pub struct TextInput {
    input: WidgetPod<dyn Widget>,
    prefix_icon: Option<WidgetPod<dyn Widget>>,
    suffix_icon: Option<WidgetPod<dyn Widget>>,
    helper: Option<WidgetPod<dyn Widget>>,
    text_area_id: WidgetId,
    read_only: bool,
    password: bool,
    icon_gap: Length,
    clear_zone: Length,
    clear_color: masonry::peniko::Color,
    helper_gap: Length,
    helper_height: f64,
    colors: TextInputStateColors,
    error: bool,
    disabled: bool,
    focused: bool,
    corner_radius: Length,
    border_width: Length,
    min_height: Length,
    focus_ring: FocusRing,
}

impl TextInput {
    /// Creates a text input wrapping a Masonry [`TextInput`].
    pub fn new(input: NewWidget<MasonryTextInput>, colors: TextInputStateColors) -> Self {
        let text_area_id = input.widget.area_pod().id();
        Self::with_inner(input.erased(), colors, text_area_id, false, false)
    }

    /// Creates a read-only text input wrapping a [`ReadOnlyText`].
    pub fn new_read_only(input: NewWidget<ReadOnlyText>, colors: TextInputStateColors) -> Self {
        let text_area_id = input.widget.area_pod().id();
        Self::with_inner(input.erased(), colors, text_area_id, true, false)
    }

    /// Creates a password text input wrapping a [`PasswordText`].
    ///
    /// The inner widget's own id is used as the text area id, since
    /// [`PasswordText`] handles editing and emits [`TextAction`](masonry::widgets::TextAction)
    /// directly rather than through a child text area.
    pub fn new_password(input: NewWidget<PasswordText>, colors: TextInputStateColors) -> Self {
        let text_area_id = input.id();
        Self::with_inner(input.erased(), colors, text_area_id, false, true)
    }

    fn with_inner(
        input: NewWidget<dyn Widget>,
        colors: TextInputStateColors,
        text_area_id: WidgetId,
        read_only: bool,
        password: bool,
    ) -> Self {
        let clear_color = colors.normal.border;
        Self {
            input: input.to_pod(),
            prefix_icon: None,
            suffix_icon: None,
            helper: None,
            text_area_id,
            read_only,
            password,
            icon_gap: Length::ZERO,
            clear_zone: Length::ZERO,
            clear_color,
            helper_gap: Length::ZERO,
            helper_height: 0.0,
            colors,
            error: false,
            disabled: false,
            focused: false,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            min_height: Length::px(40.0),
            focus_ring: FocusRing::default(),
        }
    }

    /// Sets an optional prefix icon child shown before the text.
    pub fn prefix_icon(mut self, icon: NewWidget<dyn Widget>) -> Self {
        self.prefix_icon = Some(wrap_icon(icon));
        self
    }

    /// Sets an optional suffix icon child shown after the text.
    pub fn suffix_icon(mut self, icon: NewWidget<dyn Widget>) -> Self {
        self.suffix_icon = Some(wrap_icon(icon));
        self
    }

    /// Sets the gap between an optional icon and the text.
    pub fn icon_gap(mut self, gap: Length) -> Self {
        self.icon_gap = gap;
        self
    }

    /// Sets the width reserved for the trailing clear affordance.
    ///
    /// A zero width hides the affordance.
    pub fn clear_zone(mut self, clear_zone: Length) -> Self {
        self.clear_zone = clear_zone;
        self
    }

    /// Sets the color used to paint the clear affordance.
    pub fn clear_color(mut self, color: masonry::peniko::Color) -> Self {
        self.clear_color = color;
        self
    }

    /// Sets an optional helper child shown below the field.
    ///
    /// The helper is laid out under the bordered field area and does not
    /// affect the field's own height. Pointer events pass through to the
    /// field, so clicking the helper focuses the text area.
    pub fn helper(mut self, helper: NewWidget<dyn Widget>) -> Self {
        self.helper = Some(wrap_icon(helper));
        self
    }

    /// Sets the gap between the field and the helper child.
    pub fn helper_gap(mut self, gap: Length) -> Self {
        self.helper_gap = gap;
        self
    }

    /// Sets the corner radius and minimum height of the field.
    pub fn metrics(mut self, corner_radius: Length, min_height: Length) -> Self {
        self.corner_radius = corner_radius;
        self.min_height = min_height;
        self
    }

    /// Sets the border width of the field.
    pub fn border_width(mut self, border_width: Length) -> Self {
        self.border_width = border_width;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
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

    /// Returns a mutable reference to the inner text widget.
    ///
    /// The concrete type depends on the read-only state: it is Masonry's
    /// [`TextInput`](MasonryTextInput) when editable and [`ReadOnlyText`]
    /// when read-only. Use the [`TextInput::text`], [`TextInput::reset_text`]
    /// and [`TextInput::insert_style`] helpers to access the text area in a
    /// mode-agnostic way.
    pub fn input_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.input)
    }

    /// Returns a mutable reference to the prefix icon child, if present.
    #[doc(hidden)]
    pub fn prefix_icon_mut<'t>(
        this: &'t mut WidgetMut<'_, Self>,
    ) -> Option<WidgetMut<'t, dyn Widget>> {
        let icon = this.widget.prefix_icon.as_mut()?;
        Some(this.ctx.get_mut(icon))
    }

    /// Returns a mutable reference to the suffix icon child, if present.
    #[doc(hidden)]
    pub fn suffix_icon_mut<'t>(
        this: &'t mut WidgetMut<'_, Self>,
    ) -> Option<WidgetMut<'t, dyn Widget>> {
        let icon = this.widget.suffix_icon.as_mut()?;
        Some(this.ctx.get_mut(icon))
    }

    /// Replaces the prefix icon child, or adds one when absent.
    pub fn set_prefix_icon(this: &mut WidgetMut<'_, Self>, icon: NewWidget<dyn Widget>) {
        let icon = wrap_icon(icon);
        if let Some(old_icon) = this.widget.prefix_icon.replace(icon) {
            this.ctx.remove_child(old_icon);
        }
        this.ctx.children_changed();
    }

    /// Removes the prefix icon child, if present.
    pub fn remove_prefix_icon(this: &mut WidgetMut<'_, Self>) {
        if let Some(icon) = this.widget.prefix_icon.take() {
            this.ctx.remove_child(icon);
            this.ctx.children_changed();
        }
    }

    /// Replaces the suffix icon child, or adds one when absent.
    pub fn set_suffix_icon(this: &mut WidgetMut<'_, Self>, icon: NewWidget<dyn Widget>) {
        let icon = wrap_icon(icon);
        if let Some(old_icon) = this.widget.suffix_icon.replace(icon) {
            this.ctx.remove_child(old_icon);
        }
        this.ctx.children_changed();
    }

    /// Removes the suffix icon child, if present.
    pub fn remove_suffix_icon(this: &mut WidgetMut<'_, Self>) {
        if let Some(icon) = this.widget.suffix_icon.take() {
            this.ctx.remove_child(icon);
            this.ctx.children_changed();
        }
    }

    /// Replaces the helper child, adds one when absent, or removes it when
    /// `None` is passed.
    pub fn set_helper(this: &mut WidgetMut<'_, Self>, helper: Option<NewWidget<dyn Widget>>) {
        match helper {
            Some(helper) => {
                let helper = wrap_icon(helper);
                if let Some(old) = this.widget.helper.replace(helper) {
                    this.ctx.remove_child(old);
                }
            }
            None => {
                if let Some(old) = this.widget.helper.take() {
                    this.ctx.remove_child(old);
                }
            }
        }
        this.ctx.children_changed();
        this.ctx.request_layout();
    }

    /// Updates the gap between the field and the helper child at runtime.
    pub fn set_helper_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.helper_gap != gap {
            this.widget.helper_gap = gap;
            this.ctx.request_layout();
        }
    }

    /// Updates the state colors at runtime.
    pub fn set_state_colors(this: &mut WidgetMut<'_, Self>, colors: TextInputStateColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the error state at runtime.
    pub fn set_error(this: &mut WidgetMut<'_, Self>, error: bool) {
        if this.widget.error != error {
            this.widget.error = error;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the disabled state at runtime.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            this.ctx.set_disabled(disabled);
            this.ctx.request_pre_paint();
            this.ctx.request_cursor_icon_change();
        }
    }

    /// Which inner widget kind the current flag combination selects.
    fn kind(&self) -> InnerKind {
        if self.password {
            InnerKind::Password
        } else if self.read_only {
            InnerKind::ReadOnly
        } else {
            InnerKind::Editable
        }
    }

    /// Swaps the inner text widget to match `read_only`/`password`,
    /// preserving the text. Returns the [`WidgetId`] of the new inner text
    /// widget, which changes on every swap.
    fn sync_mode(this: &mut WidgetMut<'_, Self>, read_only: bool, password: bool) -> WidgetId {
        if this.widget.read_only == read_only && this.widget.password == password {
            return this.widget.text_area_id;
        }

        // Read the text before flipping the flags: the helpers below pick the
        // inner widget type based on them.
        let text = Self::text(this);
        this.widget.read_only = read_only;
        this.widget.password = password;
        let (input, text_area_id) = match Self::kind_of(read_only, password) {
            InnerKind::ReadOnly => {
                let widget = ReadOnlyText::from_text_area(NewWidget::new(
                    MasonryTextArea::new_immutable(&text).with_text_alignment(TextAlign::Start),
                ))
                .clip(true);
                let id = widget.area_pod().id();
                (NewWidget::new(widget).erased().to_pod(), id)
            }
            InnerKind::Password => {
                let widget = NewWidget::new(
                    PasswordText::new(&text)
                        .editable(!read_only)
                        .with_clip(true)
                        .with_text_alignment(TextAlign::Start),
                );
                let id = widget.id();
                (widget.erased().to_pod(), id)
            }
            InnerKind::Editable => {
                let widget = MasonryTextInput::new(&text)
                    .with_clip(true)
                    .with_text_alignment(TextAlign::Start);
                let id = widget.area_pod().id();
                (NewWidget::new(widget).erased().to_pod(), id)
            }
        };
        this.widget.text_area_id = text_area_id;
        let old = std::mem::replace(&mut this.widget.input, input);
        this.ctx.remove_child(old);
        this.ctx.children_changed();
        this.ctx.request_layout();
        text_area_id
    }

    fn kind_of(read_only: bool, password: bool) -> InnerKind {
        if password {
            InnerKind::Password
        } else if read_only {
            InnerKind::ReadOnly
        } else {
            InnerKind::Editable
        }
    }

    /// Updates the read-only state at runtime.
    ///
    /// Switching modes replaces the inner text widget while preserving its
    /// text, but selection, placeholder and text styles are reset; callers
    /// should re-apply styling after this call. Returns the [`WidgetId`] of
    /// the new inner text area, which changes on every swap.
    pub fn set_read_only(this: &mut WidgetMut<'_, Self>, read_only: bool) -> WidgetId {
        let password = this.widget.password;
        Self::sync_mode(this, read_only, password)
    }

    /// Updates the password state at runtime.
    ///
    /// Switching modes replaces the inner text widget while preserving its
    /// text, but selection, placeholder and text styles are reset; callers
    /// should re-apply styling after this call. Returns the [`WidgetId`] of
    /// the new inner text widget, which changes on every swap.
    pub fn set_password(this: &mut WidgetMut<'_, Self>, password: bool) -> WidgetId {
        let read_only = this.widget.read_only;
        Self::sync_mode(this, read_only, password)
    }

    /// Returns the text currently shown in the inner text area.
    pub fn text(this: &mut WidgetMut<'_, Self>) -> String {
        let kind = this.widget.kind();
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        match kind {
            InnerKind::ReadOnly => {
                let mut area = input.downcast::<ReadOnlyText>();
                let area = ReadOnlyText::area_mut(&mut area);
                area.widget.text().to_string()
            }
            InnerKind::Password => {
                let mut area = input.downcast::<PasswordText>();
                PasswordText::text(&mut area)
            }
            InnerKind::Editable => {
                let mut input = input.downcast::<MasonryTextInput>();
                let area = MasonryTextInput::text_mut(&mut input);
                area.widget.text().to_string()
            }
        }
    }

    /// Replaces the text of the inner text area.
    pub fn reset_text(this: &mut WidgetMut<'_, Self>, text: &str) {
        let kind = this.widget.kind();
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        match kind {
            InnerKind::ReadOnly => {
                let mut area = input.downcast::<ReadOnlyText>();
                let mut area = ReadOnlyText::area_mut(&mut area);
                MasonryTextArea::reset_text(&mut area, text);
            }
            InnerKind::Password => {
                let mut area = input.downcast::<PasswordText>();
                PasswordText::reset_text(&mut area, text);
            }
            InnerKind::Editable => {
                let mut input = input.downcast::<MasonryTextInput>();
                let mut area = MasonryTextInput::text_mut(&mut input);
                MasonryTextArea::reset_text(&mut area, text);
            }
        }
    }

    /// Inserts a parley style on the inner text area.
    pub fn insert_style(
        this: &mut WidgetMut<'_, Self>,
        style: StyleProperty,
    ) -> Option<StyleProperty> {
        let kind = this.widget.kind();
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        match kind {
            InnerKind::ReadOnly => {
                let mut area = input.downcast::<ReadOnlyText>();
                let mut area = ReadOnlyText::area_mut(&mut area);
                MasonryTextArea::insert_style(&mut area, style)
            }
            InnerKind::Password => {
                let mut area = input.downcast::<PasswordText>();
                PasswordText::insert_style(&mut area, style)
            }
            InnerKind::Editable => {
                let mut input = input.downcast::<MasonryTextInput>();
                let mut area = MasonryTextInput::text_mut(&mut input);
                MasonryTextArea::insert_style(&mut area, style)
            }
        }
    }

    /// Inserts a property on the inner text area.
    pub fn insert_area_prop<P: Property>(this: &mut WidgetMut<'_, Self>, prop: P) -> Option<P> {
        let kind = this.widget.kind();
        let mut input = this.ctx.get_mut(&mut this.widget.input);
        match kind {
            InnerKind::ReadOnly => {
                let mut area = input.downcast::<ReadOnlyText>();
                let mut area = ReadOnlyText::area_mut(&mut area);
                area.insert_prop(prop)
            }
            InnerKind::Password => {
                let mut area = input.downcast::<PasswordText>();
                area.insert_prop(prop)
            }
            InnerKind::Editable => {
                let mut input = input.downcast::<MasonryTextInput>();
                let mut area = MasonryTextInput::text_mut(&mut input);
                area.insert_prop(prop)
            }
        }
    }

    /// Returns the [`WidgetId`] of the inner text area.
    pub fn text_area_id(this: &WidgetMut<'_, Self>) -> WidgetId {
        this.widget.text_area_id
    }

    /// The clear affordance width; always zero while read-only.
    fn effective_clear_zone(&self) -> Length {
        if self.read_only {
            Length::ZERO
        } else {
            self.clear_zone
        }
    }

    /// The height reserved at the bottom of the widget for the helper,
    /// including the gap between the field and the helper.
    fn helper_strip(&self) -> f64 {
        if self.helper.is_some() {
            self.helper_gap.get().max(0.0) + self.helper_height
        } else {
            0.0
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

    /// Updates the border width at runtime.
    pub fn set_border_width(this: &mut WidgetMut<'_, Self>, border_width: Length) {
        if this.widget.border_width != border_width {
            this.widget.border_width = border_width;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the gap between an optional icon and the text at runtime.
    pub fn set_icon_gap(this: &mut WidgetMut<'_, Self>, gap: Length) {
        if this.widget.icon_gap != gap {
            this.widget.icon_gap = gap;
            this.ctx.request_layout();
        }
    }

    /// Updates the width reserved for the trailing clear affordance at runtime.
    pub fn set_clear_zone(this: &mut WidgetMut<'_, Self>, clear_zone: Length) {
        if this.widget.clear_zone != clear_zone {
            this.widget.clear_zone = clear_zone;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the color of the clear affordance at runtime.
    pub fn set_clear_color(this: &mut WidgetMut<'_, Self>, color: masonry::peniko::Color) {
        if this.widget.clear_color != color {
            this.widget.clear_color = color;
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

    fn is_over_clear_zone(&self, ctx: &EventCtx<'_>, pos: PhysicalPosition<f64>) -> bool {
        let clear_zone = self.effective_clear_zone().get();
        if clear_zone <= 0.0 {
            return false;
        }
        let local = ctx.local_position(pos);
        let content = ctx.content_box();
        content.contains(local)
            && local.y < content.y1 - self.helper_strip()
            && local.x > content.x1 - clear_zone
    }
}

impl Widget for TextInput {
    type Action = TextInputAction;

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
            PointerEvent::Down(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) => {
                // Clicking the padding or an icon should focus the text area.
                ctx.set_focus(self.text_area_id);
                if !self.read_only && self.is_over_clear_zone(ctx, state.position) {
                    ctx.capture_pointer();
                }
            }
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) if !self.read_only
                && ctx.is_active()
                && ctx.is_hovered()
                && self.is_over_clear_zone(ctx, state.position) =>
            {
                ctx.submit_action::<Self::Action>(TextInputAction::Clear);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::HoveredChanged(_) | Update::DisabledChanged(_) => {
                ctx.request_pre_paint();
            }
            Update::ChildFocusChanged(focused) => {
                self.focused = *focused;
                ctx.request_pre_paint();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.input);
        if let Some(icon) = &mut self.prefix_icon {
            ctx.register_child(icon);
        }
        if let Some(icon) = &mut self.suffix_icon {
            ctx.register_child(icon);
        }
        if let Some(helper) = &mut self.helper {
            ctx.register_child(helper);
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let context_size = LayoutSize::maybe(axis.cross(), cross_length);
        match axis {
            Axis::Horizontal => {
                let gap = self.icon_gap;
                let mut fixed = self.effective_clear_zone();
                if let Some(prefix) = self.prefix_icon.as_mut() {
                    let prefix_length = ctx.compute_length(
                        prefix,
                        LenReq::MaxContent.into(),
                        context_size,
                        axis,
                        cross_length,
                    );
                    fixed = fixed.saturating_add(prefix_length).saturating_add(gap);
                }
                if let Some(suffix) = self.suffix_icon.as_mut() {
                    let suffix_length = ctx.compute_length(
                        suffix,
                        LenReq::MaxContent.into(),
                        context_size,
                        axis,
                        cross_length,
                    );
                    fixed = fixed.saturating_add(suffix_length).saturating_add(gap);
                }
                let input_req = len_req.reduce(fixed);
                let input_length = ctx.compute_length(
                    &mut self.input,
                    input_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                fixed.saturating_add(input_length)
            }
            Axis::Vertical => {
                let padding = *props.get::<Padding>(ctx.property_cache());
                let min_content_height = self
                    .min_height
                    .saturating_sub(padding.top.saturating_add(padding.bottom));
                let auto_length = len_req.into();
                let mut measured = ctx.compute_length(
                    &mut self.input,
                    auto_length,
                    context_size,
                    axis,
                    cross_length,
                );
                if let Some(prefix) = self.prefix_icon.as_mut() {
                    measured = measured.max(ctx.compute_length(
                        prefix,
                        auto_length,
                        context_size,
                        axis,
                        cross_length,
                    ));
                }
                if let Some(suffix) = self.suffix_icon.as_mut() {
                    measured = measured.max(ctx.compute_length(
                        suffix,
                        auto_length,
                        context_size,
                        axis,
                        cross_length,
                    ));
                }
                let field = measured.max(min_content_height);
                match self.helper.as_mut() {
                    Some(helper) => {
                        let helper_height = ctx.compute_length(
                            helper,
                            LenReq::MaxContent.into(),
                            context_size,
                            Axis::Vertical,
                            cross_length,
                        );
                        field
                            .saturating_add(self.helper_gap)
                            .saturating_add(helper_height)
                    }
                    None => field,
                }
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let gap = self.icon_gap.get().max(0.0);
        let clear_zone = self.effective_clear_zone().get().max(0.0);
        let helper_gap = self.helper_gap.get().max(0.0);
        // The bottom border-box inset (padding plus border width) separates
        // the content box from the widget's bottom edge; the helper is
        // placed inside that strip so it starts `helper_gap` below the
        // visible border instead of overlapping it.
        let bottom_inset = ctx.border_box_insets().y1;

        // The helper occupies the bottom strip below the bordered field;
        // the field keeps the remaining height on top.
        let (field_height, helper_height) = match self.helper.as_mut() {
            Some(helper) => {
                let avail = (size.height - helper_gap).max(0.0);
                let max_content = Size::new(size.width, avail);
                let helper_size =
                    ctx.compute_size(helper, SizeDef::fit(max_content), max_content.into());
                let helper_height = helper_size.height.min(avail);
                ctx.run_layout(helper, Size::new(size.width, helper_height));
                ctx.place_child(
                    helper,
                    Point::new(0.0, size.height - helper_height + bottom_inset),
                );
                (
                    (size.height - helper_gap - helper_height).max(0.0),
                    helper_height,
                )
            }
            None => (size.height, 0.0),
        };
        self.helper_height = helper_height;

        let available_width = (size.width - clear_zone).max(0.0);
        let max_content = Size::new(available_width, field_height);
        let prefix_size = self
            .prefix_icon
            .as_mut()
            .map(|icon| ctx.compute_size(icon, SizeDef::fit(max_content), max_content.into()));
        let suffix_size = self
            .suffix_icon
            .as_mut()
            .map(|icon| ctx.compute_size(icon, SizeDef::fit(max_content), max_content.into()));
        let prefix_total = prefix_size.map(|size| size.width + gap).unwrap_or(0.0);
        let suffix_total = suffix_size.map(|size| size.width + gap).unwrap_or(0.0);
        let input_width = (available_width - prefix_total - suffix_total).max(0.0);
        let input_size = Size::new(input_width, field_height);

        ctx.run_layout(&mut self.input, input_size);
        ctx.place_child(&mut self.input, Point::new(prefix_total, 0.0));

        if let Some(prefix) = self.prefix_icon.as_mut() {
            let icon_size = prefix_size.expect("prefix icon size missing");
            ctx.run_layout(prefix, icon_size);
            let y = (field_height - icon_size.height) * 0.5;
            ctx.place_child(prefix, Point::new(0.0, y));
        }
        if let Some(suffix) = self.suffix_icon.as_mut() {
            let icon_size = suffix_size.expect("suffix icon size missing");
            ctx.run_layout(suffix, icon_size);
            let x = prefix_total + input_width + gap;
            let y = (field_height - icon_size.height) * 0.5;
            ctx.place_child(suffix, Point::new(x, y));
        }
        ctx.derive_baselines(&self.input);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // The bordered field occupies the top of the widget; the helper
        // strip below it is outside the border.
        let helper_strip = if self.helper.is_some() {
            self.helper_gap.get().max(0.0) + self.helper_height
        } else {
            0.0
        };
        let widget_box = ctx.border_box();
        let border_box = Rect::new(
            widget_box.x0,
            widget_box.y0,
            widget_box.x1,
            widget_box.y0 + (widget_box.height() - helper_strip).max(0.0),
        );
        let radius = self.corner_radius.get();
        let shape = border_box.to_rounded_rect(radius);
        let colors = self.current_colors(ctx.is_disabled(), ctx.is_hovered());

        if colors.background.components[3] > 0.0 {
            painter.fill(shape, colors.background).draw();
        }

        let border_width = self.border_width.get();
        if border_width > 0.0
            && colors.border.components[3] > 0.0
            && colors.border != colors.background
        {
            let half = border_width * 0.5;
            let border_rect = border_box
                .inset((-half, -half, -half, -half))
                .to_rounded_rect((radius - half).max(0.0));
            let stroke = Stroke {
                width: border_width,
                ..Default::default()
            };
            painter.stroke(border_rect, &stroke, colors.border).draw();
        }

        let clear_zone = self.effective_clear_zone().get();
        if clear_zone > 0.0 {
            let color = if self.disabled || ctx.is_disabled() {
                self.colors.disabled.border
            } else {
                self.clear_color
            };
            if color.components[3] > 0.0 {
                let content_box = ctx.content_box();
                let zone = Rect::new(
                    content_box.x1 - clear_zone,
                    content_box.y0,
                    content_box.x1,
                    content_box.y1 - helper_strip,
                );
                let arm = (clear_zone * 0.25).clamp(3.0, 5.0);
                let cx = zone.center().x;
                let cy = zone.center().y;
                let mut path = BezPath::new();
                path.move_to((cx - arm, cy - arm));
                path.line_to((cx + arm, cy + arm));
                path.move_to((cx + arm, cy - arm));
                path.line_to((cx - arm, cy + arm));
                let stroke = Stroke {
                    width: 1.5,
                    start_cap: Cap::Round,
                    end_cap: Cap::Round,
                    ..Default::default()
                };
                painter.stroke(path, &stroke, color).draw();
            }
        }

        paint_focus_ring_when(
            ctx,
            painter,
            border_box,
            radius,
            &self.focus_ring,
            !(self.disabled || ctx.is_disabled()),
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

    fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        if self.disabled || ctx.is_disabled() {
            return CursorIcon::NotAllowed;
        }
        let clear_zone = self.effective_clear_zone().get();
        if clear_zone > 0.0 {
            let local = ctx.to_local(pos);
            let content = ctx.content_box();
            if content.contains(local)
                && local.y < content.y1 - self.helper_strip()
                && local.x > content.x1 - clear_zone
            {
                return CursorIcon::Pointer;
            }
        }
        CursorIcon::Text
    }

    fn children_ids(&self) -> ChildrenIds {
        let mut ids = ChildrenIds::new();
        ids.push(self.input.id());
        if let Some(icon) = &self.prefix_icon {
            ids.push(icon.id());
        }
        if let Some(icon) = &self.suffix_icon {
            ids.push(icon.id());
        }
        if let Some(helper) = &self.helper {
            ids.push(helper.id());
        }
        ids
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
        // In editable mode the inner Masonry TextInput provides the text
        // input node; in read-only mode this widget is the accessible field.
        // PasswordText always provides its own (masked) node.
        if self.read_only && !self.password {
            Role::TextInput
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
        if self.read_only && !self.password {
            node.set_read_only();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::widgets::Label;

    fn test_colors() -> TextInputStateColors {
        let state = TextInputColors::new(
            masonry::peniko::Color::TRANSPARENT,
            masonry::peniko::Color::TRANSPARENT,
        );
        TextInputStateColors::new(state, state, state, state, state)
    }

    fn test_input() -> TextInput {
        TextInput::new(NewWidget::new(MasonryTextInput::new("")), test_colors())
    }

    fn read_only_input() -> TextInput {
        TextInput::new_read_only(NewWidget::new(ReadOnlyText::new("hello")), test_colors())
    }

    #[test]
    fn accessibility_exposes_inner_text_input_and_disabled_state() {
        let mut harness = crate::widgets::test_support::harness(test_input());
        harness.redraw();
        let root = harness
            .access_node(harness.root_tag())
            .expect("text input should have an access node");
        assert_eq!(root.role(), masonry::accesskit::Role::GenericContainer);
        let descendants = || {
            root.children()
                .flat_map(|child| std::iter::once(child).chain(child.children()))
        };
        assert!(descendants().any(|node| node.role() == masonry::accesskit::Role::TextInput));

        harness.edit_root_widget(|mut input| TextInput::set_disabled(&mut input, true));
        harness.redraw();
        let root = harness
            .access_node(harness.root_tag())
            .expect("text input should have an access node");
        assert!(root.is_disabled());
        assert!(
            root.children()
                .flat_map(|child| std::iter::once(child).chain(child.children()))
                .filter(|node| node.role() == masonry::accesskit::Role::TextInput)
                .all(|node| node.is_disabled())
        );
    }

    #[test]
    fn defaults_to_no_icons_and_no_clear_affordance() {
        let input = test_input();
        assert!(input.prefix_icon.is_none());
        assert!(input.suffix_icon.is_none());
        assert_eq!(input.icon_gap, Length::ZERO);
        assert_eq!(input.clear_zone, Length::ZERO);
        assert_eq!(input.children_ids().len(), 1);
    }

    #[test]
    fn builder_options_preserve_icon_and_clear_configuration() {
        let input = test_input()
            .prefix_icon(Label::new("P").prepare().erased())
            .suffix_icon(Label::new("S").prepare().erased())
            .icon_gap(Length::px(8.0))
            .clear_zone(Length::px(24.0))
            .clear_color(masonry::peniko::Color::BLACK)
            .border_width(Length::px(2.0));
        assert!(input.prefix_icon.is_some());
        assert!(input.suffix_icon.is_some());
        assert_eq!(input.icon_gap, Length::px(8.0));
        assert_eq!(input.clear_zone, Length::px(24.0));
        assert_eq!(input.clear_color, masonry::peniko::Color::BLACK);
        assert_eq!(input.border_width, Length::px(2.0));
        assert_eq!(input.children_ids().len(), 3);
    }

    #[test]
    fn read_only_constructor_uses_read_only_inner() {
        let input = read_only_input();
        assert!(input.read_only);
        assert!(!test_input().read_only);
        assert_eq!(input.children_ids().len(), 1);
    }

    #[test]
    fn helper_builder_and_setter_manage_child() {
        let input = TextInput::new(NewWidget::new(MasonryTextInput::new("")), test_colors())
            .helper(NewWidget::new(Label::new("hint")).erased());
        assert_eq!(input.children_ids().len(), 2);
        assert!(input.helper.is_some());

        let mut harness = crate::widgets::test_support::harness(input);
        harness.edit_root_widget(|mut input| {
            assert_eq!(input.widget.children_ids().len(), 2);
            TextInput::set_helper(&mut input, None);
            assert!(input.widget.helper.is_none());
            assert_eq!(input.widget.children_ids().len(), 1);
            TextInput::set_helper(
                &mut input,
                Some(NewWidget::new(Label::new("other")).erased()),
            );
            assert_eq!(input.widget.children_ids().len(), 2);
        });
    }

    mod interaction {
        use super::*;
        use crate::widgets::PasswordText;
        use crate::widgets::test_support;
        use masonry::{
            core::{
                PointerButton, TextEvent,
                keyboard::{Key, NamedKey},
            },
            widgets::TextAction,
        };

        fn editable_input() -> TextInput {
            TextInput::new(
                NewWidget::new(MasonryTextInput::new("hello")),
                test_colors(),
            )
        }

        #[test]
        fn typing_edits_editable_input() {
            let mut harness = test_support::harness(editable_input());
            let tag = harness.root_tag();

            // The inner text area covers the widget's center, so use the
            // unchecked move: the pointer event reaches the text area either
            // way, which is what focuses it for keyboard input.
            harness.mouse_move_to_unchecked(tag);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.process_text_event(TextEvent::key_down(Key::Character("x".into())));

            assert!(harness.pop_action::<TextAction>().is_some());
        }

        #[test]
        fn read_only_input_ignores_typing_and_deletion() {
            let mut harness = test_support::harness(read_only_input());
            let tag = harness.root_tag();

            harness.mouse_move_to_unchecked(tag);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.process_text_event(TextEvent::key_down(Key::Character("x".into())));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));

            assert!(harness.pop_action_erased().is_none());
            harness.edit_root_widget(|mut input| {
                assert_eq!(TextInput::text(&mut input), "hello");
            });
        }

        fn password_input() -> TextInput {
            TextInput::new_password(NewWidget::new(PasswordText::new("s3cret")), test_colors())
        }

        #[test]
        fn password_input_edits_real_text_behind_mask() {
            let mut harness = test_support::harness(password_input());
            let tag = harness.root_tag();

            harness.mouse_move_to_unchecked(tag);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.process_text_event(TextEvent::key_down(Key::Character("!".into())));

            let (action, _) = harness.pop_action::<TextAction>().expect("changed action");
            assert_eq!(action, TextAction::Changed("s3cret!".into()));
            harness.edit_root_widget(|mut input| {
                assert_eq!(TextInput::text(&mut input), "s3cret!");
            });
        }

        #[test]
        fn set_password_swaps_inner_widget_and_preserves_text() {
            let mut harness = test_support::harness(editable_input());

            harness.edit_root_widget(|mut input| {
                assert_eq!(input.widget.kind(), InnerKind::Editable);
                let editable_id = TextInput::text_area_id(&input);
                let password_id = TextInput::set_password(&mut input, true);
                assert_eq!(input.widget.kind(), InnerKind::Password);
                assert!(input.widget.password);
                assert_ne!(editable_id, password_id);
            });

            harness.edit_root_widget(|mut input| {
                assert_eq!(TextInput::text(&mut input), "hello");
                let password_id = TextInput::text_area_id(&input);
                let restored_id = TextInput::set_password(&mut input, false);
                assert_eq!(input.widget.kind(), InnerKind::Editable);
                assert_ne!(password_id, restored_id);
            });

            harness.edit_root_widget(|mut input| {
                assert_eq!(TextInput::text(&mut input), "hello");
            });
        }

        #[test]
        fn password_read_only_ignores_typing() {
            let mut harness = test_support::harness(password_input());

            harness.edit_root_widget(|mut input| {
                TextInput::set_read_only(&mut input, true);
            });

            let tag = harness.root_tag();
            harness.mouse_move_to_unchecked(tag);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));
            harness.process_text_event(TextEvent::key_down(Key::Character("x".into())));
            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));

            assert!(harness.pop_action_erased().is_none());
            harness.edit_root_widget(|mut input| {
                assert_eq!(TextInput::text(&mut input), "s3cret");
                assert_eq!(input.widget.kind(), InnerKind::Password);
            });
        }

        #[test]
        fn set_read_only_swaps_inner_widget_and_preserves_text() {
            let mut harness = test_support::harness(editable_input());

            // Each edit_root_widget call runs an update pass afterwards, so
            // the replacement child is registered before the next call.
            harness.edit_root_widget(|mut input| {
                assert!(!input.widget.read_only);
                let editable_area_id = TextInput::text_area_id(&input);
                let read_only_area_id = TextInput::set_read_only(&mut input, true);
                assert!(input.widget.read_only);
                assert_ne!(editable_area_id, read_only_area_id);
            });

            harness.edit_root_widget(|mut input| {
                assert_eq!(TextInput::text(&mut input), "hello");
                let read_only_area_id = TextInput::text_area_id(&input);
                let restored_area_id = TextInput::set_read_only(&mut input, false);
                assert_ne!(read_only_area_id, restored_area_id);
            });

            harness.edit_root_widget(|mut input| {
                assert!(!input.widget.read_only);
                assert_eq!(TextInput::text(&mut input), "hello");
            });
        }
    }
}
