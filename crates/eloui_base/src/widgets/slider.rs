//! Low-level themed slider widget.

use masonry::{
    accesskit::{Action as AccessAction, ActionData, Node, Orientation, Role},
    core::{
        AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
        NewWidget, PaintCtx, PointerButton, PointerButtonEvent, PointerEvent, PointerUpdate,
        PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget,
        WidgetMut, WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
    },
    imaging::Painter,
    kurbo::{Axis, Circle, Point, Rect, Size},
    layout::{LayoutSize, LenReq, Length, SizeDef},
    properties::ContentColor,
};

use crate::style::FocusRing;
use crate::widgets::paint_focus_ring;

/// Smallest width reserved for the track (without the label), in pixels.
const MIN_TRACK_WIDTH: f64 = 100.0;
/// Vertical breathing room above/below the thumb/label, in pixels.
const VERTICAL_PADDING: f64 = 4.0;
/// Divisions above which discrete tick marks are not painted anymore.
const MAX_TICK_DIVISIONS: i64 = 200;

/// The colors of a [`Slider`] in a single interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderStateColors {
    /// The filled portion of the track (from the minimum to the thumb).
    pub active_track: masonry::peniko::Color,
    /// The unfilled portion of the track.
    pub inactive_track: masonry::peniko::Color,
    /// The thumb. Also used as the tick color on the filled portion.
    pub thumb: masonry::peniko::Color,
    /// The tick marks on the unfilled portion, when a step is set.
    pub tick: masonry::peniko::Color,
}

impl SliderStateColors {
    /// Creates a set of colors for one interaction state.
    pub const fn new(
        active_track: masonry::peniko::Color,
        inactive_track: masonry::peniko::Color,
        thumb: masonry::peniko::Color,
        tick: masonry::peniko::Color,
    ) -> Self {
        Self {
            active_track,
            inactive_track,
            thumb,
            tick,
        }
    }
}

/// The colors a [`Slider`] uses for each interaction state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatefulSliderColors {
    /// Colors when the slider is idle.
    pub normal: SliderStateColors,
    /// Colors when the pointer hovers over the slider.
    pub hovered: SliderStateColors,
    /// Colors while the slider is being dragged.
    pub active: SliderStateColors,
    /// Colors when the slider is disabled.
    pub disabled: SliderStateColors,
}

impl StatefulSliderColors {
    /// Creates a set of state colors.
    pub const fn new(
        normal: SliderStateColors,
        hovered: SliderStateColors,
        active: SliderStateColors,
        disabled: SliderStateColors,
    ) -> Self {
        Self {
            normal,
            hovered,
            active,
            disabled,
        }
    }
}

/// The action emitted by [`Slider`] when its value changes.
///
/// The field is the target value, already clamped to the range and snapped
/// to the step (if any). The widget does not change itself: the parent is
/// expected to update `value` in response.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct SliderMoved(pub f64);

/// A slider widget: a track with a draggable thumb and an optional label.
///
/// The widget paints the track and thumb itself (active/inactive portions
/// resolved from the interaction state at paint time) and keeps a single
/// child for the label on the right, whose [`ContentColor`] is synced on
/// state changes. An empty label takes no space and no gap.
///
/// Interaction: press on the track jumps to that position, dragging moves
/// the thumb; keyboard arrows adjust by one step (`Shift` for a big step),
/// `PageUp`/`PageDown` jump a big step, `Home`/`End` go to the extremes.
/// The widget is controlled: it emits [`SliderMoved`] and the parent updates
/// the value via [`Slider::set_value`].
pub struct Slider {
    label: WidgetPod<dyn Widget>,
    min: f64,
    max: f64,
    value: f64,
    step: Option<f64>,
    colors: StatefulSliderColors,
    label_color: masonry::peniko::Color,
    label_disabled_color: masonry::peniko::Color,
    track_height: Length,
    thumb_size: Length,
    gap: Length,
    focus_ring: FocusRing,
    disabled: bool,
    has_label: bool,
    /// Whether tick marks are painted for each step position.
    show_ticks: bool,
    /// Track width assigned by the last layout; used to map pointer positions
    /// to values.
    track_width: f64,
}

impl Slider {
    /// Creates a slider over `min..=max` at `value`.
    ///
    /// `label` is the widget shown to the right of the track (usually a
    /// [`Label`](masonry::widgets::Label)). `value` is clamped to the
    /// range and snapped to the step (see [`Slider::step`]).
    pub fn new(
        label: NewWidget<dyn Widget>,
        min: f64,
        max: f64,
        value: f64,
        colors: StatefulSliderColors,
    ) -> Self {
        let (min, max) = normalize_range(min, max);
        Self {
            label: label.to_pod(),
            min,
            max,
            value: snap_value(value, min, max, None),
            step: None,
            colors,
            label_color: masonry::peniko::Color::BLACK,
            label_disabled_color: masonry::peniko::Color::BLACK,
            track_height: Length::px(4.0),
            thumb_size: Length::px(20.0),
            gap: Length::px(8.0),
            focus_ring: FocusRing::default(),
            disabled: false,
            has_label: true,
            show_ticks: true,
            track_width: MIN_TRACK_WIDTH,
        }
    }

    /// Sets the stepping interval: values snap to `min + k * step`.
    ///
    /// Non-positive steps are ignored (continuous slider), and the current
    /// value is re-snapped.
    pub fn step(mut self, step: f64) -> Self {
        self.step = valid_step(step);
        self.value = snap_value(self.value, self.min, self.max, self.step);
        self
    }

    /// Sets the label text colors for the normal and disabled states.
    pub fn label_colors(
        mut self,
        color: masonry::peniko::Color,
        disabled_color: masonry::peniko::Color,
    ) -> Self {
        self.label_color = color;
        self.label_disabled_color = disabled_color;
        self
    }

    /// Sets the track height.
    pub fn track_height(mut self, height: Length) -> Self {
        self.track_height = height;
        self
    }

    /// Sets the thumb diameter.
    pub fn thumb_size(mut self, size: Length) -> Self {
        self.thumb_size = size;
        self
    }

    /// Sets the gap between the track and the label.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = gap;
        self
    }

    /// Sets whether the label contributes to layout and spacing.
    pub fn has_label(mut self, has_label: bool) -> Self {
        self.has_label = has_label;
        self
    }

    /// Sets whether tick marks are painted at each step position.
    ///
    /// Ticks are only drawn when a [`Slider::step`] interval is set and the
    /// number of divisions stays within a paintable range. Enabled by
    /// default.
    pub fn show_ticks(mut self, show_ticks: bool) -> Self {
        self.show_ticks = show_ticks;
        self
    }

    /// Sets the focus ring style.
    pub fn focus_ring(mut self, focus_ring: FocusRing) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Sets whether the slider is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the current value (clamped to the range and snapped to the step).
    pub fn set_value(this: &mut WidgetMut<'_, Self>, value: f64) {
        let new_value = snap_value(value, this.widget.min, this.widget.max, this.widget.step);
        if (new_value - this.widget.value).abs() > f64::EPSILON {
            this.widget.value = new_value;
            this.ctx.request_pre_paint();
            this.ctx.request_accessibility_update();
        }
    }

    /// Sets the range (minimum and maximum), re-clamping and re-snapping the
    /// current value.
    pub fn set_range(this: &mut WidgetMut<'_, Self>, min: f64, max: f64) {
        let (min, max) = normalize_range(min, max);
        if this.widget.min != min || this.widget.max != max {
            this.widget.min = min;
            this.widget.max = max;
            this.widget.value = snap_value(this.widget.value, min, max, this.widget.step);
            this.ctx.request_pre_paint();
            this.ctx.request_accessibility_update();
        }
    }

    /// Sets or removes the stepping interval and re-snaps the current value.
    pub fn set_step(this: &mut WidgetMut<'_, Self>, step: Option<f64>) {
        let step = step.and_then(valid_step);
        if this.widget.step != step {
            this.widget.step = step;
            this.widget.value =
                snap_value(this.widget.value, this.widget.min, this.widget.max, step);
            this.ctx.request_pre_paint();
            this.ctx.request_accessibility_update();
        }
    }

    /// Sets whether the slider is disabled.
    pub fn set_disabled(this: &mut WidgetMut<'_, Self>, disabled: bool) {
        if this.widget.disabled != disabled {
            this.widget.disabled = disabled;
            this.ctx.set_disabled(disabled);
            Self::sync_label_color_mut(this);
            this.ctx.request_pre_paint();
            this.ctx.request_cursor_icon_change();
        }
    }

    /// Updates the colors of the track and thumb for each interaction state.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: StatefulSliderColors) {
        if this.widget.colors != colors {
            this.widget.colors = colors;
            this.ctx.request_pre_paint();
        }
    }

    /// Updates the label colors at runtime.
    pub fn set_label_colors(
        this: &mut WidgetMut<'_, Self>,
        color: masonry::peniko::Color,
        disabled_color: masonry::peniko::Color,
    ) {
        if this.widget.label_color != color || this.widget.label_disabled_color != disabled_color {
            this.widget.label_color = color;
            this.widget.label_disabled_color = disabled_color;
            Self::sync_label_color_mut(this);
        }
    }

    /// Updates the slider metrics at runtime.
    pub fn set_metrics(
        this: &mut WidgetMut<'_, Self>,
        track_height: Length,
        thumb_size: Length,
        gap: Length,
    ) {
        let widget = &mut this.widget;
        if widget.track_height != track_height
            || widget.thumb_size != thumb_size
            || widget.gap != gap
        {
            widget.track_height = track_height;
            widget.thumb_size = thumb_size;
            widget.gap = gap;
            this.ctx.request_layout();
            this.ctx.request_pre_paint();
        }
    }

    /// Updates whether the label contributes to layout.
    pub fn set_has_label(this: &mut WidgetMut<'_, Self>, has_label: bool) {
        if this.widget.has_label != has_label {
            this.widget.has_label = has_label;
            this.ctx.request_layout();
        }
    }

    /// Updates whether tick marks are painted.
    pub fn set_show_ticks(this: &mut WidgetMut<'_, Self>, show_ticks: bool) {
        if this.widget.show_ticks != show_ticks {
            this.widget.show_ticks = show_ticks;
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

    /// Returns a mutable reference to the label child.
    pub fn label_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.label)
    }

    fn state_colors(
        &self,
        is_disabled: bool,
        is_active: bool,
        is_hovered: bool,
    ) -> SliderStateColors {
        if is_disabled {
            self.colors.disabled
        } else if is_active {
            self.colors.active
        } else if is_hovered {
            self.colors.hovered
        } else {
            self.colors.normal
        }
    }

    /// The step used by keyboard/accessibility increments: the configured
    /// step, or 1/100 of the range for a continuous slider.
    fn effective_step(&self) -> f64 {
        match self.step {
            Some(step) => step,
            None => ((self.max - self.min) / 100.0).max(f64::EPSILON),
        }
    }

    /// Submits a [`SliderMoved`] action if `new_value` (after clamping and
    /// snapping) differs from the current value. The widget itself is not
    /// modified: it is controlled by the parent.
    fn submit_value(&self, ctx: &mut EventCtx<'_>, new_value: f64) {
        let new_value = snap_value(new_value, self.min, self.max, self.step);
        if (new_value - self.value).abs() > f64::EPSILON {
            ctx.submit_action::<SliderMoved>(SliderMoved(new_value));
        }
    }

    /// Maps a pointer position (in track-local x coordinates) to a value,
    /// inverting the thumb travel used when painting (the thumb center moves
    /// between `thumb_r` and `track_width - thumb_r`).
    fn value_for_position(&self, track_x0: f64, x: f64) -> f64 {
        let progress = position_progress(x, track_x0, self.track_width, self.thumb_size.get());
        self.min + progress * (self.max - self.min)
    }

    fn label_color(&self, is_disabled: bool) -> masonry::peniko::Color {
        if self.disabled || is_disabled {
            self.label_disabled_color
        } else {
            self.label_color
        }
    }

    fn sync_label_color(&mut self, ctx: &mut UpdateCtx<'_>) {
        let color = self.label_color(ctx.is_disabled());
        ctx.mutate_child_later(&mut self.label, move |mut label| {
            label.insert_prop(ContentColor::new(color));
        });
    }

    fn sync_label_color_mut(this: &mut WidgetMut<'_, Self>) {
        let color = this.widget.label_color(this.ctx.is_disabled());
        this.ctx
            .mutate_child_later(&mut this.widget.label, move |mut label| {
                label.insert_prop(ContentColor::new(color));
            });
    }
}

impl Widget for Slider {
    type Action = SliderMoved;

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
                ctx.request_focus();
                ctx.capture_pointer();
                let x = ctx.local_position(state.position).x;
                let x0 = ctx.content_box().x0;
                let new_value = self.value_for_position(x0, x);
                self.submit_value(ctx, new_value);
                ctx.request_pre_paint();
            }
            PointerEvent::Move(PointerUpdate { current, .. }) if ctx.is_active() => {
                let x = ctx.local_position(current.position).x;
                let x0 = ctx.content_box().x0;
                let new_value = self.value_for_position(x0, x);
                self.submit_value(ctx, new_value);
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
        if self.disabled || ctx.is_disabled() || !ctx.is_focus_target() {
            return;
        }

        let TextEvent::Keyboard(key_event) = event else {
            return;
        };
        if key_event.state == KeyState::Up {
            return;
        }

        let step = self.effective_step();
        let big_step = step * 10.0;
        let new_value = match &key_event.key {
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => {
                self.value
                    - if key_event.modifiers.shift() {
                        big_step
                    } else {
                        step
                    }
            }
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => {
                self.value
                    + if key_event.modifiers.shift() {
                        big_step
                    } else {
                        step
                    }
            }
            Key::Named(NamedKey::PageDown) => self.value - big_step,
            Key::Named(NamedKey::PageUp) => self.value + big_step,
            Key::Named(NamedKey::Home) => self.min,
            Key::Named(NamedKey::End) => self.max,
            _ => return,
        };
        self.submit_value(ctx, new_value);
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if self.disabled || ctx.is_disabled() {
            return;
        }

        let step = self.effective_step();
        let new_value = match event.action {
            AccessAction::Increment => self.value + step,
            AccessAction::Decrement => self.value - step,
            AccessAction::SetValue => match &event.data {
                Some(ActionData::NumericValue(value)) => *value,
                Some(ActionData::Value(value)) => match value.parse() {
                    Ok(value) => value,
                    Err(_) => return,
                },
                _ => return,
            },
            _ => return,
        };
        self.submit_value(ctx, new_value);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                self.sync_label_color(ctx);
            }
            Update::DisabledChanged(_) => {
                self.sync_label_color(ctx);
                ctx.request_pre_paint();
            }
            Update::HoveredChanged(_) | Update::ActiveChanged(_) | Update::FocusChanged(_) => {
                ctx.request_pre_paint();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.label);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let vertical_height = self
            .track_height
            .max(self.thumb_size)
            .saturating_add(Length::px(2.0 * VERTICAL_PADDING));

        if !self.has_label {
            return match axis {
                Axis::Horizontal => match len_req {
                    LenReq::MinContent | LenReq::MaxContent => Length::px(MIN_TRACK_WIDTH),
                    LenReq::FitContent(space) => space.max(Length::px(MIN_TRACK_WIDTH)),
                },
                Axis::Vertical => vertical_height,
            };
        }

        let context_size = LayoutSize::maybe(axis.cross(), cross_length);

        match axis {
            Axis::Horizontal => {
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length.map(|length| {
                        length.saturating_sub(Length::px(MIN_TRACK_WIDTH + self.gap.get()))
                    }),
                );
                let extra = if label_len.get() > 0.0 {
                    self.gap
                } else {
                    Length::ZERO
                };
                let track = match len_req {
                    LenReq::FitContent(space) => {
                        (space.get() - label_len.get() - extra.get()).max(MIN_TRACK_WIDTH)
                    }
                    LenReq::MinContent | LenReq::MaxContent => MIN_TRACK_WIDTH,
                };
                Length::px(label_len.get() + extra.get() + track)
            }
            Axis::Vertical => {
                let label_len = ctx.compute_length(
                    &mut self.label,
                    len_req.into(),
                    context_size,
                    axis,
                    cross_length,
                );
                self.track_height
                    .max(self.thumb_size)
                    .max(label_len)
                    .saturating_add(Length::px(2.0 * VERTICAL_PADDING))
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let label_space = Size::new(
            if self.has_label {
                (size.width - MIN_TRACK_WIDTH - self.gap.get()).max(0.0)
            } else {
                0.0
            },
            size.height,
        );
        let label_size = ctx.compute_size(
            &mut self.label,
            SizeDef::fit(label_space),
            label_space.into(),
        );
        ctx.run_layout(&mut self.label, label_size);

        let extra = if self.has_label && label_size.width > 0.0 {
            self.gap.get()
        } else {
            0.0
        };
        self.track_width = (size.width - label_size.width - extra).max(0.0);

        let label_x = self.track_width + extra;
        let label_y = ((size.height - label_size.height) * 0.5).max(0.0);
        ctx.place_child(&mut self.label, Point::new(label_x, label_y));
        ctx.derive_baselines(&self.label);
    }

    fn pre_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let content = ctx.content_box();
        let center_y = content.y0 + content.height() * 0.5;
        let track_width = if self.track_width > 0.0 {
            self.track_width
        } else {
            content.width()
        };
        let x0 = content.x0;
        let x1 = x0 + track_width;
        let track_height = self.track_height.get().max(0.0);
        let track_radius = track_height * 0.5;
        let thumb_size = self.thumb_size.get().max(0.0);
        let thumb_radius = thumb_size * 0.5;
        let progress = progress_of(self.value, self.min, self.max);
        let travel = (track_width - thumb_size).max(0.0);
        let thumb_cx = x0 + thumb_radius + progress * travel;

        let is_disabled = self.disabled || ctx.is_disabled();
        let colors = self.state_colors(is_disabled, ctx.is_active(), ctx.is_hovered());

        // Inactive track (full width).
        if track_height > 0.0 && colors.inactive_track.components[3] > 0.0 {
            let track_rect = Rect::new(x0, center_y - track_radius, x1, center_y + track_radius);
            painter
                .fill(
                    track_rect.to_rounded_rect(track_radius),
                    colors.inactive_track,
                )
                .draw();
        }

        // Active track (up to the thumb center; the thumb covers the cap).
        if track_height > 0.0 && thumb_cx > x0 && colors.active_track.components[3] > 0.0 {
            let active_rect = Rect::new(
                x0,
                center_y - track_radius,
                thumb_cx,
                center_y + track_radius,
            );
            painter
                .fill(
                    active_rect.to_rounded_rect(track_radius),
                    colors.active_track,
                )
                .draw();
        }

        // Tick marks for discrete sliders.
        if self.show_ticks
            && let Some(step) = self.step
            && let Some(divisions) = tick_divisions(self.min, self.max, step)
        {
            let tick_radius = (track_height * 0.5).min(2.0);
            if tick_radius > 0.0 {
                for i in 0..=divisions {
                    let p = i as f64 / divisions as f64;
                    let cx = x0 + thumb_radius + p * travel;
                    let color = if cx <= thumb_cx + f64::EPSILON {
                        colors.thumb
                    } else {
                        colors.tick
                    };
                    if color.components[3] > 0.0 {
                        let tick = Circle::new(Point::new(cx, center_y), tick_radius);
                        painter.fill(tick, color).draw();
                    }
                }
            }
        }

        // State layer behind the thumb on hover/drag.
        if !is_disabled && (ctx.is_hovered() || ctx.is_active()) {
            let alpha = if ctx.is_active() { 0.16 } else { 0.10 };
            let layer = Circle::new(Point::new(thumb_cx, center_y), thumb_radius + 4.0);
            painter.fill(layer, colors.thumb.with_alpha(alpha)).draw();
        }

        // Thumb.
        if colors.thumb.components[3] > 0.0 && thumb_radius > 0.0 {
            let thumb = Circle::new(Point::new(thumb_cx, center_y), thumb_radius);
            painter.fill(thumb, colors.thumb).draw();
        }

        let thumb_rect = Rect::new(
            thumb_cx - thumb_radius,
            center_y - thumb_radius,
            thumb_cx + thumb_radius,
            center_y + thumb_radius,
        );
        paint_focus_ring(
            ctx,
            painter,
            thumb_rect,
            thumb_radius,
            &self.focus_ring,
            !is_disabled,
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
        if self.disabled || ctx.is_disabled() {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Slider
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_orientation(Orientation::Horizontal);
        node.set_value(format_value(self.value));
        node.set_numeric_value(self.value);
        node.set_min_numeric_value(self.min);
        node.set_max_numeric_value(self.max);
        if let Some(step) = self.step {
            node.set_numeric_value_step(step);
        }
        if self.disabled {
            node.set_disabled();
        } else {
            node.add_action(AccessAction::SetValue);
            node.add_action(AccessAction::Increment);
            node.add_action(AccessAction::Decrement);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.label.id()])
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

/// Returns `(min, max)` with `min <= max` (swapped when inverted).
fn normalize_range(min: f64, max: f64) -> (f64, f64) {
    if max < min { (max, min) } else { (min, max) }
}

/// Returns `step` when it is a usable (positive, finite) interval.
fn valid_step(step: f64) -> Option<f64> {
    if step > 0.0 && step.is_finite() {
        Some(step)
    } else {
        None
    }
}

/// Rounds away binary floating-point noise from snapping (e.g.
/// `3 * 0.1 = 0.30000000000000004` becomes `0.3`).
fn clean(value: f64) -> f64 {
    if value.is_finite() {
        (value * 1e10).round() / 1e10
    } else {
        value
    }
}

/// Clamps `value` to `min..=max` and, when a step is set, snaps it to
/// `min + k * step` (then clamps again, for ranges not divisible by the step).
fn snap_value(value: f64, min: f64, max: f64, step: Option<f64>) -> f64 {
    let (min, max) = normalize_range(min, max);
    let clamped = value.clamp(min, max);
    match step.and_then(valid_step) {
        Some(step) => clean(((clamped - min) / step).round() * step + min).clamp(min, max),
        None => clamped,
    }
}

/// Progress (`0.0..=1.0`) for a pointer at `x`, given the track starts at
/// `track_x0` and the thumb center travels a range of
/// `track_width - thumb_size` (matching the painted thumb position).
fn position_progress(x: f64, track_x0: f64, track_width: f64, thumb_size: f64) -> f64 {
    let travel = (track_width - thumb_size).max(0.0);
    if travel <= 0.0 {
        0.0
    } else {
        ((x - track_x0 - thumb_size * 0.5) / travel).clamp(0.0, 1.0)
    }
}

/// Position of `value` in `min..=max`, in `0.0..=1.0` (0 for a degenerate range).
fn progress_of(value: f64, min: f64, max: f64) -> f64 {
    let range = max - min;
    if range > 0.0 {
        ((value - min) / range).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Number of intervals between min and max at `step`, when it is a whole
/// count within a paintable range.
fn tick_divisions(min: f64, max: f64, step: f64) -> Option<i64> {
    let divisions = ((max - min) / step).round();
    if divisions >= 1.0 && divisions <= MAX_TICK_DIVISIONS as f64 {
        Some(divisions as i64)
    } else {
        None
    }
}

/// Formats a value for display: integers without a decimal part, everything
/// else cleaned of float noise.
#[doc(hidden)]
pub fn format_value(value: f64) -> String {
    let value = clean(value);
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;

    #[test]
    fn snap_clamps_and_snaps_relative_to_min() {
        // Snapping is anchored at min, not at zero.
        assert_eq!(snap_value(7.0, 5.0, 95.0, Some(10.0)), 5.0);
        assert_eq!(snap_value(12.0, 5.0, 95.0, Some(10.0)), 15.0);
        assert_eq!(snap_value(90.0, 5.0, 95.0, Some(10.0)), 95.0);
        // Out of range clamps first, then snaps, then clamps again.
        assert_eq!(snap_value(1000.0, 0.0, 95.0, Some(10.0)), 95.0);
        assert_eq!(snap_value(-1000.0, 0.0, 95.0, Some(10.0)), 0.0);
        // Continuous values are only clamped.
        assert_eq!(snap_value(12.3, 0.0, 100.0, None), 12.3);
        // Invalid steps behave as continuous.
        assert_eq!(snap_value(12.3, 0.0, 100.0, Some(0.0)), 12.3);
        assert_eq!(snap_value(12.3, 0.0, 100.0, Some(-1.0)), 12.3);
    }

    #[test]
    fn snap_cleans_float_noise() {
        assert_eq!(snap_value(0.30000000000000004, 0.0, 1.0, Some(0.1)), 0.3);
        assert_eq!(snap_value(0.29, 0.0, 1.0, Some(0.1)), 0.3);
    }

    #[test]
    fn progress_handles_degenerate_ranges() {
        assert_eq!(progress_of(50.0, 0.0, 100.0), 0.5);
        assert_eq!(progress_of(0.0, 0.0, 0.0), 0.0);
        assert_eq!(progress_of(150.0, 0.0, 100.0), 1.0);
    }

    #[test]
    fn position_progress_inverts_thumb_travel() {
        // Track 200px wide, 20px thumb: the thumb center travels 10..=190.
        // Clicking exactly on the thumb must not jump the value.
        let (x0, width, thumb) = (0.0, 200.0, 20.0);
        for progress in [0.0, 0.25, 0.7, 1.0] {
            let thumb_cx = x0 + thumb * 0.5 + progress * (width - thumb);
            let mapped = position_progress(thumb_cx, x0, width, thumb);
            assert!((mapped - progress).abs() < 1e-9, "{progress} -> {mapped}");
        }
        // Ends of the track clamp to the extremes.
        assert_eq!(position_progress(-50.0, x0, width, thumb), 0.0);
        assert_eq!(position_progress(500.0, x0, width, thumb), 1.0);
    }

    #[test]
    fn tick_divisions_are_bounded() {
        assert_eq!(tick_divisions(0.0, 100.0, 10.0), Some(10));
        // A step larger than the range rounds to a single interval.
        assert_eq!(tick_divisions(0.0, 100.0, 200.0), Some(1));
        assert_eq!(tick_divisions(0.0, 100.0, 0.1), None);
    }

    #[test]
    fn format_value_drops_decimal_for_integers() {
        assert_eq!(format_value(42.0), "42");
        assert_eq!(format_value(0.30000000000000004), "0.3");
        assert_eq!(format_value(-2.5), "-2.5");
    }

    #[test]
    fn show_ticks_defaults_on_and_updates_at_runtime() {
        let mut harness = test_support::harness(
            Slider::new(
                test_support::label("Value"),
                0.0,
                100.0,
                50.0,
                test_support::slider_colors(),
            )
            .has_label(false)
            .step(10.0),
        );
        harness.edit_root_widget(|widget| assert!(widget.widget.show_ticks));

        harness.edit_root_widget(|mut widget| Slider::set_show_ticks(&mut widget, false));
        harness.edit_root_widget(|widget| assert!(!widget.widget.show_ticks));

        harness.edit_root_widget(|mut widget| {
            Slider::set_show_ticks(&mut widget, true);
        });
        harness.edit_root_widget(|widget| assert!(widget.widget.show_ticks));
    }

    #[test]
    fn value_is_exposed_in_access_tree() {
        let mut harness = test_support::harness(
            Slider::new(
                test_support::label("Value"),
                0.0,
                100.0,
                50.0,
                test_support::slider_colors(),
            )
            .has_label(false),
        );
        harness.redraw();

        let tag = harness.root_tag();
        let node = harness
            .access_node(tag)
            .expect("slider should have an access node");
        assert_eq!(node.numeric_value(), Some(50.0));

        harness.edit_root_widget(|mut widget| Slider::set_value(&mut widget, 80.0));
        harness.redraw();
        let node = harness
            .access_node(tag)
            .expect("slider should have an access node");
        assert_eq!(node.numeric_value(), Some(80.0));
    }

    mod interaction {
        use super::*;
        use crate::widgets::test_support;
        use masonry::{
            core::{
                PointerButton, TextEvent,
                keyboard::{Key, NamedKey},
            },
            kurbo::Point,
        };

        fn slider(disabled: bool) -> Slider {
            Slider::new(
                test_support::label("Value"),
                0.0,
                100.0,
                50.0,
                test_support::slider_colors(),
            )
            .has_label(false)
            .step(10.0)
            .disabled(disabled)
        }

        /// A point inside the widget's border box, in window coordinates.
        fn point_in_widget(
            harness: &masonry::testing::TestHarness<Slider>,
            x_offset: f64,
        ) -> Point {
            let widget = harness.root_widget();
            let rect = widget.ctx().border_box();
            let transform = widget.ctx().window_transform();
            transform * Point::new(rect.x0 + x_offset, rect.center().y)
        }

        #[test]
        fn press_on_track_jumps_to_position() {
            let mut harness = test_support::harness(slider(false));

            // Press near the left edge: the value snaps to the minimum.
            let pos = point_in_widget(&harness, 4.0);
            harness.mouse_move(pos);
            harness.mouse_button_press(Some(PointerButton::Primary));
            harness.mouse_button_release(Some(PointerButton::Primary));

            let (action, _) = harness
                .pop_action::<SliderMoved>()
                .expect("press should emit SliderMoved");
            assert_eq!(action.0, 0.0);
        }

        #[test]
        fn drag_moves_value_continuously() {
            let mut harness = test_support::harness(slider(false));

            let start = point_in_widget(&harness, 4.0);
            harness.mouse_move(start);
            harness.mouse_button_press(Some(PointerButton::Primary));
            assert!(harness.pop_action::<SliderMoved>().is_some());

            // Dragging to the right edge while pressed emits updated values.
            let widget = harness.root_widget();
            let rect = widget.ctx().border_box();
            let transform = widget.ctx().window_transform();
            let end = transform * Point::new(rect.x1 - 4.0, rect.center().y);
            harness.mouse_move(end);
            harness.mouse_button_release(Some(PointerButton::Primary));

            let (action, _) = harness
                .pop_action::<SliderMoved>()
                .expect("drag should emit SliderMoved");
            assert!(action.0 > 80.0, "expected value near max, got {}", action.0);
        }

        #[test]
        fn arrow_keys_step_focused_slider() {
            let mut harness = test_support::harness(slider(false));
            let tag = harness.root_tag();
            harness.focus_on(tag);

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowRight)));
            assert_eq!(
                harness
                    .pop_action::<SliderMoved>()
                    .map(|(action, _)| action),
                Some(SliderMoved(60.0))
            );

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::End)));
            assert_eq!(
                harness
                    .pop_action::<SliderMoved>()
                    .map(|(action, _)| action),
                Some(SliderMoved(100.0))
            );
        }

        #[test]
        fn disabled_slider_ignores_pointer_and_keyboard() {
            let mut harness = test_support::harness(slider(true));
            let tag = harness.root_tag();

            harness.mouse_click_on(tag, Some(PointerButton::Primary));
            assert!(harness.pop_action_erased().is_none());

            harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowRight)));
            assert!(harness.pop_action_erased().is_none());
        }
    }
}
