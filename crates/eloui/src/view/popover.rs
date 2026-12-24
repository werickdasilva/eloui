//! Themed popover view.

use std::{marker::PhantomData, sync::Arc};

use crate::view::button::{ButtonSize, ButtonTheme, ButtonVariant};
use eloui_base::widgets::{
    Button, OverlayPlacement, Popover as LowLevelPopover, PopoverOptions, PopoverPanelStyle,
};
use eloui_theme::{
    Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
    ThemeData, focus_ring, resolve_component,
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{
        MessageCtx, MessageProxy, MessageResult, Mut, Resource, View, ViewId, ViewMarker,
        ViewPathTracker,
    },
    masonry::{
        core::{ArcStr, NewWidget, PointerButton, PropertySet, StyleProperty, Widget, WidgetId},
        layout::Length,
        parley::LineHeight,
        properties::{ContentColor, LineBreaking, Padding},
        widgets::{ButtonPress, Label},
    },
};

/// The theme of [`PopoverView`]s.
///
/// A `PopoverTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one popover with [`PopoverView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct PopoverTheme {
    /// Background color of the popover panel.
    pub background: Color,
    /// Title text color.
    ///
    /// This overrides the color stored in [`title_style`](Self::title_style).
    pub title_color: Color,
    /// Body text color.
    ///
    /// This overrides the color stored in [`body_style`](Self::body_style).
    pub body_color: Color,
    /// Border color of the popover panel.
    pub border_color: Color,
    /// Title typography. Size, weight, line height and spacing are used; the
    /// color comes from [`title_color`](Self::title_color).
    pub title_style: TextStyle,
    /// Body typography. Size, weight, line height and spacing are used; the
    /// color comes from [`body_color`](Self::body_color).
    pub body_style: TextStyle,
    /// Padding between the panel border and its content.
    pub padding: Padding,
    /// Corner radius of the popover panel.
    pub corner_radius: Length,
    /// Border width of the popover panel.
    pub border_width: Length,
    /// Gap between the title and body text.
    pub content_gap: Length,
    /// Gap between the anchor content and the panel.
    pub gap: Length,
    /// Maximum outer width of the panel.
    ///
    /// Longer text wraps within this width. `None` leaves it unbounded.
    pub max_width: Option<Length>,
    /// Maximum height of the panel's scrollable content area.
    ///
    /// Taller content scrolls inside the panel instead of overflowing the
    /// window. `None` leaves the height unbounded.
    pub max_height: Option<Length>,
}

impl PopoverTheme {
    /// Derives popover colors, typography and metrics from a color scheme.
    ///
    /// The panel uses `surface_container_high`, `on_surface` for the title and
    /// `on_surface_variant` for the body, with `title_small`/`body_medium`
    /// typography and metrics from the default [`Spacing`] and [`Radius`]
    /// scales.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(scheme);
        let spacing = Spacing::default();
        let radius = Radius::default();

        Self {
            background: scheme.surface_container_high,
            title_color: scheme.on_surface,
            body_color: scheme.on_surface_variant,
            border_color: scheme.outline_variant,
            title_style: text_theme.style(TextVariant::TitleSmall),
            body_style: text_theme.style(TextVariant::BodyMedium),
            padding: Padding::all(Length::px(spacing.md)),
            corner_radius: Length::px(radius.lg),
            border_width: Length::px(1.0),
            content_gap: Length::px(spacing.xs),
            gap: Length::px(spacing.xs),
            max_width: Some(Length::px(320.0)),
            max_height: Some(Length::px(400.0)),
        }
    }

    /// Derives popover colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        theme.title_style = data.text_style(TextVariant::TitleSmall);
        theme.body_style = data.text_style(TextVariant::BodyMedium);
        theme.padding = Padding::all(Length::px(spacing.md));
        theme.corner_radius = Length::px(radius.lg);
        theme.content_gap = Length::px(spacing.xs);
        theme.gap = Length::px(spacing.xs);
        theme
    }
}

impl Default for PopoverTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for PopoverTheme {}

impl ComponentTheme for PopoverTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        PopoverTheme::from_theme_data(data)
    }
}

impl From<&PopoverTheme> for PopoverPanelStyle {
    fn from(theme: &PopoverTheme) -> Self {
        Self {
            background: theme.background,
            title_color: theme.title_color,
            body_color: theme.body_color,
            border_color: theme.border_color,
            border_width: theme.border_width,
            title_style: theme.title_style,
            body_style: theme.body_style,
            padding: theme.padding,
            corner_radius: theme.corner_radius,
            content_gap: theme.content_gap,
        }
    }
}

/// Wraps `content` so that clicking it toggles a floating panel.
///
/// The popover uses the resolved [`PopoverTheme`], opens on a primary click
/// of the anchor content and closes on a second click, an outside pointer
/// press, Escape or window focus loss. The panel is placed on the bottom side
/// centered on the content by default; use [`PopoverView::placement`] to
/// choose another side, alignment or offset, [`PopoverView::title`] for an
/// optional heading and [`PopoverView::theme`] to override the theme for one
/// instance.
///
/// The panel is attached as a subwindow overlay layer, so it paints above all
/// regular widgets, including later siblings and content clipped by ancestors
/// such as scroll areas.
///
/// This constructor builds the default data-driven title/body panel. For a
/// panel composed from arbitrary widgets and callbacks, use [`popover_with`].
pub fn popover<State: 'static, Action: 'static, V>(
    content: V,
    text: impl Into<ArcStr>,
) -> PopoverView<V, State, Action>
where
    V: WidgetView<State, Action>,
    PopoverView<V, State, Action>: WidgetView<State, Action>,
{
    PopoverView {
        content,
        text: text.into(),
        title: ArcStr::default(),
        placement: OverlayPlacement::bottom(),
        theme: None,
        custom_panel: None,
        open: None,
        on_toggle: None,
        disabled: false,
        close_on_outside_click: true,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// Wraps `content` with a popover whose panel is built from custom widgets.
///
/// `build_panel` receives a [`PopoverPanelBuilder`] and returns an arbitrary
/// low-level Masonry/Eloui widget tree. The builder provides the resolved
/// [`PopoverTheme`], themed title/body labels, themed buttons with press
/// callbacks, dismiss helpers that close the panel on press, and
/// [`PopoverPanelBuilder::on_action`] for wiring other interactive widgets to
/// application actions. [`PopoverPanelBuilder::on_action_with_controls`]
/// additionally lets a handler request that the panel be dismissed. The
/// returned tree is wrapped
/// in the panel background, border, padding and corner radius from the theme.
///
/// The panel widget tree is built once and retained across close/reopen
/// cycles, preserving widget state. It is rebuilt when the resolved
/// [`PopoverTheme`] or [`PopoverView::placement`] changes. Callbacks are
/// rebuilt with the panel and should derive their behavior from the
/// `&mut State` they receive rather than assuming the builder closure runs on
/// every application update. Replaced panel widgets keep their old action
/// source entries in Xilem's widget map because Xilem does not currently
/// expose teardown for sources created outside the regular widget view tree.
/// Each rebuild allocates a fresh action slot id range, so stale sources can
/// never dispatch to a handler of the replacement panel.
///
/// Like [`popover`], the anchor toggles the panel on primary click, and an
/// outside press, Escape or window focus loss dismisses it. The panel is an
/// attached overlay subwindow, so it paints and hit-tests above all regular
/// widgets, including later siblings and clipped ancestors.
pub fn popover_with<State: 'static, Action: 'static, V, F>(
    content: V,
    build_panel: F,
) -> PopoverView<V, State, Action>
where
    V: WidgetView<State, Action>,
    F: for<'a> Fn(&mut PopoverPanelBuilder<'a, State, Action>) -> NewWidget<dyn Widget>
        + Send
        + Sync
        + 'static,
    PopoverView<V, State, Action>: WidgetView<State, Action>,
{
    PopoverView {
        content,
        text: ArcStr::default(),
        title: ArcStr::default(),
        placement: OverlayPlacement::bottom(),
        theme: None,
        custom_panel: Some(Arc::new(build_panel)),
        open: None,
        on_toggle: None,
        disabled: false,
        close_on_outside_click: true,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`popover`] or [`popover_with`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct PopoverView<V, State: 'static, Action: 'static> {
    content: V,
    text: ArcStr,
    title: ArcStr,
    placement: OverlayPlacement,
    theme: Option<PopoverTheme>,
    custom_panel: Option<Arc<PanelBuilderFn<State, Action>>>,
    open: Option<bool>,
    on_toggle: Option<ToggleHandler<State, Action>>,
    disabled: bool,
    close_on_outside_click: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> PopoverView<V, State, Action> {
    /// Sets an optional panel title. An empty title is not shown.
    ///
    /// Titles apply to panels created with [`popover`]. Custom panels should
    /// compose their own title with [`PopoverPanelBuilder::title`].
    pub fn title(mut self, title: impl Into<ArcStr>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the panel placement relative to the anchor content.
    ///
    /// The resolved theme's [`gap`](PopoverTheme::gap) is still applied.
    /// Use [`OverlayPlacement::with_flip`] to let the panel flip to the
    /// opposite side and clamp to the window bounds when it would not fit.
    pub fn placement(mut self, placement: OverlayPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `PopoverTheme` provided in the environment
    /// and over the popover theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: PopoverTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the desired open state of the popover panel.
    ///
    /// When set, the popover is controlled: every rebuild opens or closes the
    /// panel to match `open`. Combined with [`on_toggle`](Self::on_toggle)
    /// this lets the app own the open state, for example to keep a menu open
    /// until an item is chosen or to open a panel from a toolbar button.
    ///
    /// When the popover is first built with `open == true`, the panel opens
    /// automatically once the widget has been laid out.
    ///
    /// Without [`on_toggle`](Self::on_toggle), user-initiated changes are
    /// still applied by the widget immediately and corrected back to `open`
    /// on the next rebuild, so a controlled popover should normally provide
    /// the callback.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Sets a callback invoked whenever the panel's open state changes.
    ///
    /// `open` is the new state. The callback runs for anchor clicks, outside
    /// presses, Escape, window focus loss, and panel actions that request
    /// dismissal through `PanelControls::close`. It returns the application
    /// `Action`, letting the app react — typically by storing the value and
    /// passing it back through [`open`](Self::open).
    ///
    /// In uncontrolled mode (no [`open`](Self::open)) the panel toggles
    /// itself and this callback only observes the transitions.
    pub fn on_toggle<F>(mut self, on_toggle: F) -> Self
    where
        F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    {
        self.on_toggle = Some(Arc::new(on_toggle));
        self
    }

    /// Sets whether the popover is disabled.
    ///
    /// A disabled popover never opens: anchor clicks, the open-on-attach
    /// timer and programmatic [`open`](Self::open) are all ignored, and
    /// disabling an open popover closes its panel. The anchor content keeps
    /// receiving pointer events.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether a pointer press outside the panel dismisses it.
    ///
    /// Defaults to `true`. Pass `false` for panels that require an explicit
    /// dismissal — the anchor toggle, Escape and window focus loss still
    /// close the panel.
    pub fn close_on_outside_click(mut self, close: bool) -> Self {
        self.close_on_outside_click = close;
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> PopoverTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn popover_options(
        theme: &PopoverTheme,
        placement: OverlayPlacement,
        close_on_outside_click: bool,
    ) -> PopoverOptions {
        PopoverOptions {
            placement,
            gap: theme.gap,
            max_overlay_width: theme.max_width,
            max_height: theme.max_height,
            close_on_outside_click,
        }
    }
}

/// View id for the anchor content view.
const CONTENT_VIEW_ID: ViewId = ViewId::new(0x7101_0001);

/// Base view id for the first generation of custom panel action slots.
const PANEL_SLOT_VIEW_ID_BASE: u64 = 0x7101_1000;

/// Number of action slot ids reserved per custom panel build.
///
/// Each time a custom panel is (re)built it receives a fresh slot id range
/// `PANEL_SLOT_STRIDE` ids wide, so action sources left behind by a replaced
/// panel can never resolve to a handler of the new panel.
const PANEL_SLOT_STRIDE: u64 = 0x1_0000;

fn panel_slot_id(base: u64, index: usize) -> ViewId {
    ViewId::new(base.saturating_add(index as u64))
}

/// Decodes a slot view id against the base of the current panel generation.
///
/// Returns `None` for ids from previous generations, ids past the reserved
/// stride, and unrelated view ids such as [`CONTENT_VIEW_ID`].
fn panel_slot_index(id: ViewId, base: u64) -> Option<usize> {
    let offset = id.routing_id().checked_sub(base)?;
    (offset < PANEL_SLOT_STRIDE).then_some(offset as usize)
}

type PanelBuilderFn<State, Action> = dyn for<'a> Fn(&mut PopoverPanelBuilder<'a, State, Action>) -> NewWidget<dyn Widget>
    + Send
    + Sync;

type ToggleHandler<State, Action> = Arc<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

type PanelHandler<State, Action> = Arc<
    dyn Fn(&mut State, &mut MessageCtx, &mut PanelControls) -> MessageResult<Action> + Send + Sync,
>;

/// Controls passed to custom popover panel action handlers.
///
/// A fresh `PanelControls` is created for every handled panel action. Calling
/// [`close`](Self::close) requests that the popover panel be dismissed once
/// the action has been processed, regardless of the returned
/// [`MessageResult`].
#[derive(Debug, Default)]
pub struct PanelControls {
    close_requested: bool,
}

impl PanelControls {
    /// Requests that the popover panel be closed after this action is handled.
    pub fn close(&mut self) {
        self.close_requested = true;
    }

    /// Returns `true` if [`close`](Self::close) was requested.
    pub fn is_close_requested(&self) -> bool {
        self.close_requested
    }
}

/// A builder for widget trees hosted inside a custom popover panel.
///
/// A `PopoverPanelBuilder` is passed to the closure given to [`popover_with`].
/// It exposes the resolved [`PopoverTheme`] and creates themed widgets whose
/// actions route back to the popover view. Widgets may be composed freely
/// with Masonry containers such as `Flex`.
pub struct PopoverPanelBuilder<'a, State: 'static, Action: 'static> {
    ctx: &'a mut ViewCtx,
    theme: &'a PopoverTheme,
    register_actions: bool,
    slot_base: u64,
    handlers: Vec<PanelHandler<State, Action>>,
}

impl<'a, State: 'static, Action: 'static> PopoverPanelBuilder<'a, State, Action> {
    pub(crate) fn new(
        ctx: &'a mut ViewCtx,
        theme: &'a PopoverTheme,
        register_actions: bool,
        slot_base: u64,
    ) -> Self {
        Self {
            ctx,
            theme,
            register_actions,
            slot_base,
            handlers: Vec::new(),
        }
    }

    /// Returns the resolved theme for this popover panel.
    pub fn theme(&self) -> &PopoverTheme {
        self.theme
    }

    /// Creates a low-level label with the given typography and color.
    ///
    /// The label wraps text to the panel's available width.
    pub fn label(
        &self,
        text: impl Into<ArcStr>,
        style: &TextStyle,
        color: Color,
    ) -> NewWidget<Label> {
        let props = PropertySet::new()
            .with(ContentColor::new(color))
            .with(LineBreaking::WordWrap);
        Label::new(text)
            .with_style(StyleProperty::FontSize(style.font_size))
            .with_style(StyleProperty::FontWeight(style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(style.letter_spacing))
            .prepare()
            .with_props(props)
    }

    /// Creates a label styled with the theme's title typography and color.
    pub fn title(&self, text: impl Into<ArcStr>) -> NewWidget<Label> {
        self.label(text, &self.theme.title_style, self.theme.title_color)
    }

    /// Creates a label styled with the theme's body typography and color.
    pub fn body(&self, text: impl Into<ArcStr>) -> NewWidget<Label> {
        self.label(text, &self.theme.body_style, self.theme.body_color)
    }

    /// Creates a themed low-level button with a press callback.
    ///
    /// The callback runs for primary pointer clicks, keyboard activation and
    /// accessibility clicks, and returns the application `Action`. The
    /// button is styled with the ambient [`ButtonTheme`] and this panel's
    /// resolved focus ring. The panel stays open; use
    /// [`dismiss_button_with`](Self::dismiss_button_with) to close it on
    /// press.
    pub fn button<F>(
        &mut self,
        label: impl Into<ArcStr>,
        variant: ButtonVariant,
        size: ButtonSize,
        on_press: F,
    ) -> NewWidget<Button>
    where
        F: Fn(&mut State) -> Action + Send + Sync + 'static,
    {
        let (button, widget_id) = self.prepare_button(label, variant, size);
        self.register_handler(widget_id, button_handler(on_press, false));
        button
    }

    /// Creates a themed button that dismisses the popover panel when pressed.
    ///
    /// The button produces no application `Action`. It activates on primary
    /// pointer clicks, keyboard activation and accessibility clicks, like
    /// [`button`](Self::button).
    pub fn dismiss_button(
        &mut self,
        label: impl Into<ArcStr>,
        variant: ButtonVariant,
        size: ButtonSize,
    ) -> NewWidget<Button> {
        let (button, widget_id) = self.prepare_button(label, variant, size);
        self.register_handler(
            widget_id,
            Arc::new(
                |_state: &mut State, message_ctx: &mut MessageCtx, controls| {
                    let activated = matches!(
                        message_ctx.take_message::<ButtonPress>(),
                        Some(press)
                            if matches!(press.button, None | Some(PointerButton::Primary))
                    );
                    if activated {
                        controls.close();
                    }
                    MessageResult::Nop
                },
            ),
        );
        button
    }

    /// Creates a themed button that runs `on_press` and then dismisses the
    /// popover panel.
    ///
    /// The callback runs for primary pointer clicks, keyboard activation and
    /// accessibility clicks, and returns the application `Action`. The panel
    /// closes only when the button actually activates, not on other pointer
    /// buttons.
    pub fn dismiss_button_with<F>(
        &mut self,
        label: impl Into<ArcStr>,
        variant: ButtonVariant,
        size: ButtonSize,
        on_press: F,
    ) -> NewWidget<Button>
    where
        F: Fn(&mut State) -> Action + Send + Sync + 'static,
    {
        let (button, widget_id) = self.prepare_button(label, variant, size);
        self.register_handler(widget_id, button_handler(on_press, true));
        button
    }

    /// Creates an icon-like themed button with an explicit accessibility
    /// label that runs `on_press` and then dismisses the panel.
    ///
    /// Used by panels such as toasts whose compact close button displays a
    /// glyph while exposing a descriptive name to assistive technologies.
    pub(crate) fn dismiss_icon_button_with<F>(
        &mut self,
        glyph: impl Into<ArcStr>,
        accessibility_label: impl Into<ArcStr>,
        variant: ButtonVariant,
        size: ButtonSize,
        on_press: F,
    ) -> NewWidget<Button>
    where
        F: Fn(&mut State) -> Action + Send + Sync + 'static,
    {
        let (button, widget_id) = self.prepare_button_with_label(
            glyph.into(),
            Some(accessibility_label.into()),
            variant,
            size,
        );
        self.register_handler(widget_id, button_handler(on_press, true));
        button
    }

    fn prepare_button(
        &mut self,
        label: impl Into<ArcStr>,
        variant: ButtonVariant,
        size: ButtonSize,
    ) -> (NewWidget<Button>, WidgetId) {
        self.prepare_button_with_label(label.into(), None, variant, size)
    }

    fn prepare_button_with_label(
        &mut self,
        label: ArcStr,
        accessibility_label: Option<ArcStr>,
        variant: ButtonVariant,
        size: ButtonSize,
    ) -> (NewWidget<Button>, WidgetId) {
        let button_theme: ButtonTheme = resolve_component(self.ctx, None);
        let focus_ring = focus_ring(self.ctx);
        let colors = variant.colors(&button_theme);
        let size_style = size.style(&button_theme);
        let props = PropertySet::new().with(ContentColor::new(colors.normal.foreground));
        let label_widget = Label::new(label)
            .with_style(StyleProperty::FontSize(size_style.text_size))
            .with_style(StyleProperty::FontWeight(
                button_theme.label_style.font_weight,
            ))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                size_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(
                button_theme.label_style.letter_spacing,
            ))
            .prepare()
            .with_props(props)
            .erased();

        let button = Button::new(
            label_widget,
            colors,
            button_theme.corner_radius,
            button_theme.border_width,
        )
        .focus_ring(focus_ring);
        let button = match accessibility_label {
            Some(label) => button.accessibility_label(label),
            None => button,
        };
        let mut prepared = button.prepare();
        prepared.properties.insert(size_style.padding());
        let widget_id = prepared.id();
        (prepared, widget_id)
    }

    /// Routes an arbitrary interactive widget's action to `handler`.
    ///
    /// The widget's emitted action is consumed by `handler`, which doubles as
    /// the [`MessageCtx`] for reading the action payload (for example with
    /// [`MessageCtx::take_message`]). Returns the widget unchanged so it can
    /// be composed into the panel tree.
    pub fn on_action<W, H>(&mut self, widget: NewWidget<W>, handler: H) -> NewWidget<W>
    where
        W: Widget + ?Sized,
        H: Fn(&mut State, &mut MessageCtx) -> MessageResult<Action> + Send + Sync + 'static,
    {
        self.on_action_with_controls(widget, move |state, ctx, _controls| handler(state, ctx))
    }

    /// Routes an arbitrary interactive widget's action to `handler`, additionally
    /// passing [`PanelControls`] so the handler can request that the popover
    /// panel be dismissed.
    ///
    /// The widget's emitted action is consumed by `handler`, which doubles as
    /// the [`MessageCtx`] for reading the action payload (for example with
    /// [`MessageCtx::take_message`]). Returns the widget unchanged so it can
    /// be composed into the panel tree.
    pub fn on_action_with_controls<W, H>(
        &mut self,
        widget: NewWidget<W>,
        handler: H,
    ) -> NewWidget<W>
    where
        W: Widget + ?Sized,
        H: Fn(&mut State, &mut MessageCtx, &mut PanelControls) -> MessageResult<Action>
            + Send
            + Sync
            + 'static,
    {
        let widget_id = widget.id();
        self.register_handler(widget_id, Arc::new(handler));
        widget
    }

    fn register_handler(&mut self, widget_id: WidgetId, handler: PanelHandler<State, Action>) {
        debug_assert!(self.handlers.len() < PANEL_SLOT_STRIDE as usize);
        let slot_id = panel_slot_id(self.slot_base, self.handlers.len());
        if self.register_actions {
            self.ctx
                .with_id(slot_id, |ctx| ctx.record_action_source(widget_id));
        }
        self.handlers.push(handler);
    }

    pub(crate) fn into_handlers(self) -> Vec<PanelHandler<State, Action>> {
        self.handlers
    }
}

/// Builds the shared [`ButtonPress`] handler for panel buttons.
///
/// When `close_on_activate` is set, the panel is dismissed whenever the
/// button produces an application [`Action`].
fn button_handler<State: 'static, Action: 'static, F>(
    on_press: F,
    close_on_activate: bool,
) -> PanelHandler<State, Action>
where
    F: Fn(&mut State) -> Action + Send + Sync + 'static,
{
    Arc::new(
        move |state: &mut State, message_ctx: &mut MessageCtx, controls| {
            let result = match message_ctx.take_message::<ButtonPress>() {
                Some(press) => match press.button {
                    None | Some(PointerButton::Primary) => MessageResult::Action(on_press(state)),
                    _ => MessageResult::Nop,
                },
                None => MessageResult::Nop,
            };
            if close_on_activate && matches!(result, MessageResult::Action(_)) {
                controls.close();
            }
            result
        },
    )
}

fn build_custom_panel<State: 'static, Action: 'static>(
    ctx: &mut ViewCtx,
    builder: &Arc<PanelBuilderFn<State, Action>>,
    theme: &PopoverTheme,
    slot_base: u64,
) -> (NewWidget<dyn Widget>, Vec<PanelHandler<State, Action>>) {
    let mut panel = PopoverPanelBuilder::new(ctx, theme, true, slot_base);
    let widget = builder.as_ref()(&mut panel);
    (widget, panel.into_handlers())
}

/// Internal message reporting a popover panel open-state change.
///
/// Sent through a [`MessageProxy`] so that dismissals initiated inside the
/// overlay subwindow (which cannot emit widget actions routed to this view)
/// are still observed by [`PopoverView::message`].
#[derive(Debug)]
struct PopoverOpenChanged(bool);

/// The resolved state retained by a [`PopoverView`] between rebuilds.
pub struct PopoverViewState<InnerState, State: 'static, Action: 'static> {
    inner: InnerState,
    theme: PopoverTheme,
    placement: OverlayPlacement,
    /// Base view id of the slot range used by the current panel handlers.
    slot_base: u64,
    /// Base view id reserved for the next custom panel rebuild.
    next_slot_base: u64,
    handlers: Vec<PanelHandler<State, Action>>,
    /// Prevents a controlled popover from reopening during the rebuild
    /// triggered by a panel action that just dismissed it, before the
    /// asynchronous open-change notice updates the application state.
    suppress_controlled_open: bool,
}

impl<V, State: 'static, Action: 'static> ViewMarker for PopoverView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for PopoverView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<LowLevelPopover>;
    type ViewState = PopoverViewState<V::ViewState, State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let on_open_change = {
            let proxy = MessageProxy::new(ctx.proxy(), Arc::from(ctx.view_path()));
            move |open: bool| {
                let _ = proxy.message(PopoverOpenChanged(open));
            }
        };
        let open_on_attach = self.open == Some(true);
        let (content_element, content_state) =
            ctx.with_id(CONTENT_VIEW_ID, |ctx| self.content.build(ctx, app_state));

        let slot_base = PANEL_SLOT_VIEW_ID_BASE;
        let (widget, handlers) = if let Some(builder) = &self.custom_panel {
            let (panel, handlers) = build_custom_panel(ctx, builder, &theme, slot_base);
            let widget = LowLevelPopover::with_panel(
                content_element.new_widget.erased(),
                panel,
                PopoverPanelStyle::from(&theme),
            )
            .placement(self.placement)
            .gap(theme.gap)
            .max_overlay_width(theme.max_width)
            .max_height(theme.max_height)
            .close_on_outside_click(self.close_on_outside_click)
            .disabled(self.disabled)
            .on_open_change(on_open_change)
            .open_on_attach(open_on_attach);
            (widget, handlers)
        } else {
            let widget = LowLevelPopover::new(
                content_element.new_widget.erased(),
                self.text.clone(),
                PopoverPanelStyle::from(&theme),
            )
            .title(self.title.clone())
            .placement(self.placement)
            .gap(theme.gap)
            .max_overlay_width(theme.max_width)
            .max_height(theme.max_height)
            .close_on_outside_click(self.close_on_outside_click)
            .disabled(self.disabled)
            .on_open_change(on_open_change)
            .open_on_attach(open_on_attach);
            (widget, Vec::new())
        };

        (
            ctx.create_pod(widget),
            PopoverViewState {
                inner: content_state,
                theme,
                placement: self.placement,
                slot_base,
                next_slot_base: slot_base.saturating_add(PANEL_SLOT_STRIDE),
                handlers,
                suppress_controlled_open: false,
            },
        )
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        if let Some(builder) = &self.custom_panel {
            if theme != view_state.theme
                || self.placement != view_state.placement
                || self.close_on_outside_click != prev.close_on_outside_click
            {
                let slot_base = view_state.next_slot_base;
                view_state.next_slot_base =
                    view_state.next_slot_base.saturating_add(PANEL_SLOT_STRIDE);
                let (panel, handlers) = build_custom_panel(ctx, builder, &theme, slot_base);
                LowLevelPopover::sync_custom_panel(
                    &mut element,
                    panel,
                    PopoverPanelStyle::from(&theme),
                    Self::popover_options(&theme, self.placement, self.close_on_outside_click),
                );
                view_state.slot_base = slot_base;
                view_state.handlers = handlers;
            }
        } else {
            LowLevelPopover::sync_options(
                &mut element,
                self.text.clone(),
                self.title.clone(),
                PopoverPanelStyle::from(&theme),
                Self::popover_options(&theme, self.placement, self.close_on_outside_click),
            );
        }

        if self.disabled != prev.disabled {
            LowLevelPopover::set_disabled(&mut element, self.disabled);
        }

        // Enforce the controlled open state, if any. `open`/`close` are
        // idempotent, so this only acts when the widget drifted from the
        // desired state (for example after a user-initiated toggle the app
        // did not accept).
        if let Some(open) = self.open {
            if !open {
                LowLevelPopover::clear_open_on_attach(&mut element);
            }
            let is_open = LowLevelPopover::is_open(&element);
            if open {
                // A panel action may have just dismissed the popover and
                // queued an asynchronous open-change notice. Reopening here
                // with the stale `open == true` state would bounce against
                // that notice forever, so wait for the notice first.
                if !is_open && !view_state.suppress_controlled_open {
                    LowLevelPopover::open(&mut element);
                }
            } else if is_open {
                LowLevelPopover::close(&mut element);
            }
        }

        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.rebuild(
                &prev.content,
                &mut view_state.inner,
                ctx,
                LowLevelPopover::content_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
        view_state.placement = self.placement;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.teardown(
                &mut view_state.inner,
                ctx,
                LowLevelPopover::content_mut(&mut element).downcast(),
            );
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message_ctx: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message_ctx.take_first() {
            Some(CONTENT_VIEW_ID) => self.content.message(
                &mut view_state.inner,
                message_ctx,
                LowLevelPopover::content_mut(&mut element).downcast(),
                app_state,
            ),
            Some(id) => {
                if let Some(index) = panel_slot_index(id, view_state.slot_base)
                    && let Some(handler) = view_state.handlers.get(index)
                {
                    let mut controls = PanelControls::default();
                    let result = handler(app_state, message_ctx, &mut controls);
                    if controls.is_close_requested() {
                        if LowLevelPopover::is_open(&element) {
                            view_state.suppress_controlled_open = true;
                        }
                        LowLevelPopover::close(&mut element);
                    }
                    return result;
                }
                MessageResult::Nop
            }
            None => {
                if let Some(notice) = message_ctx.take_message::<PopoverOpenChanged>() {
                    view_state.suppress_controlled_open = false;
                    if let Some(on_toggle) = &self.on_toggle {
                        return MessageResult::Action(on_toggle(app_state, notice.0));
                    }
                    if self.open.is_some() {
                        // Controlled without an `on_toggle` handler: reassert
                        // the desired state on the next rebuild.
                        return MessageResult::RequestRebuild;
                    }
                }
                MessageResult::Nop
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::button;
    use eloui_theme::ColorRole;

    #[test]
    fn default_theme_uses_surface_container_and_default_scale() {
        let scheme = ColorScheme::default();
        let spacing = Spacing::default();
        let radius = Radius::default();
        let text_theme = TextTheme::from_color_scheme(&scheme);
        let theme = PopoverTheme::default();
        assert_eq!(theme.background, scheme.surface_container_high);
        assert_eq!(theme.title_color, scheme.on_surface);
        assert_eq!(theme.body_color, scheme.on_surface_variant);
        assert_eq!(theme.border_color, scheme.outline_variant);
        assert_eq!(theme.title_style, text_theme.style(TextVariant::TitleSmall));
        assert_eq!(theme.body_style, text_theme.style(TextVariant::BodyMedium));
        assert_eq!(theme.padding, Padding::all(Length::px(spacing.md)));
        assert_eq!(theme.corner_radius, Length::px(radius.lg));
        assert_eq!(theme.border_width, Length::px(1.0));
        assert_eq!(theme.content_gap, Length::px(spacing.xs));
        assert_eq!(theme.gap, Length::px(spacing.xs));
        assert_eq!(theme.max_width, Some(Length::px(320.0)));
        assert_eq!(theme.max_height, Some(Length::px(400.0)));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let spacing = Spacing {
            xs: 6.0,
            md: 14.0,
            ..Spacing::default()
        };
        let radius = Radius {
            lg: 10.0,
            ..Radius::default()
        };
        let data = ThemeData::dark().with_spacing(spacing).with_radius(radius);
        let theme = PopoverTheme::from_theme_data(&data);
        assert_eq!(
            theme.background,
            data.color(ColorRole::SurfaceContainerHigh)
        );
        assert_eq!(theme.title_color, data.color(ColorRole::OnSurface));
        assert_eq!(theme.body_color, data.color(ColorRole::OnSurfaceVariant));
        assert_eq!(theme.title_style, data.text_style(TextVariant::TitleSmall));
        assert_eq!(theme.body_style, data.text_style(TextVariant::BodyMedium));
        assert_eq!(theme.padding, Padding::all(Length::px(14.0)));
        assert_eq!(theme.corner_radius, Length::px(10.0));
        assert_eq!(theme.content_gap, Length::px(6.0));
        assert_eq!(theme.gap, Length::px(6.0));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<PopoverTheme>();
        assert_eq!(
            theme.background,
            data.color(ColorRole::SurfaceContainerHigh)
        );
        assert_eq!(theme.title_style, data.text_style(TextVariant::TitleSmall));
    }

    #[test]
    fn theme_maps_to_panel_style() {
        let theme = PopoverTheme {
            background: Color::from_rgb8(1, 2, 3),
            title_color: Color::from_rgb8(4, 5, 6),
            body_color: Color::from_rgb8(7, 8, 9),
            border_color: Color::from_rgb8(10, 11, 12),
            title_style: TextStyle {
                font_size: 21.0,
                ..PopoverTheme::default().title_style
            },
            body_style: TextStyle {
                font_size: 15.0,
                ..PopoverTheme::default().body_style
            },
            padding: Padding::all(Length::px(18.0)),
            corner_radius: Length::px(12.0),
            border_width: Length::px(2.0),
            content_gap: Length::px(7.0),
            gap: Length::px(9.0),
            max_width: Some(Length::px(400.0)),
            max_height: Some(Length::px(300.0)),
        };
        let style = PopoverPanelStyle::from(&theme);
        assert_eq!(style.background, theme.background);
        assert_eq!(style.title_color, theme.title_color);
        assert_eq!(style.body_color, theme.body_color);
        assert_eq!(style.border_color, theme.border_color);
        assert_eq!(style.border_width, theme.border_width);
        assert_eq!(style.title_style, theme.title_style);
        assert_eq!(style.body_style, theme.body_style);
        assert_eq!(style.padding, theme.padding);
        assert_eq!(style.corner_radius, theme.corner_radius);
        assert_eq!(style.content_gap, theme.content_gap);
    }

    #[test]
    fn popover_with_starts_with_custom_panel_and_defaults() {
        let view: PopoverView<_, (), ()> = popover_with(button("Open").secondary(), |panel| {
            panel.body("Custom body").erased()
        });
        assert!(view.custom_panel.is_some());
        assert!(view.text.is_empty());
        assert!(view.title.is_empty());
        assert_eq!(view.placement, OverlayPlacement::bottom());
        assert_eq!(view.theme, None);
    }

    #[test]
    fn panel_slot_ids_are_unique_and_decode_to_indices() {
        let base = PANEL_SLOT_VIEW_ID_BASE;
        assert_eq!(panel_slot_id(base, 0), ViewId::new(PANEL_SLOT_VIEW_ID_BASE));
        assert_ne!(panel_slot_id(base, 0), CONTENT_VIEW_ID);
        for index in [0usize, 1, 7, 42, 1024] {
            let id = panel_slot_id(base, index);
            assert_ne!(id, CONTENT_VIEW_ID);
            assert_eq!(panel_slot_index(id, base), Some(index));
        }
        assert_eq!(panel_slot_index(CONTENT_VIEW_ID, base), None);
    }

    #[test]
    fn panel_slot_ids_from_other_generations_do_not_decode() {
        let current = PANEL_SLOT_VIEW_ID_BASE + PANEL_SLOT_STRIDE;
        // A previous generation's slot id never resolves against the new base.
        let stale = panel_slot_id(PANEL_SLOT_VIEW_ID_BASE, 3);
        assert_eq!(panel_slot_index(stale, current), None);
        // A later generation's slot id does not decode against the current base.
        let future = panel_slot_id(current + PANEL_SLOT_STRIDE, 0);
        assert_eq!(panel_slot_index(future, current), None);
        // Ids past the reserved stride do not decode.
        let out_of_range = panel_slot_id(current, PANEL_SLOT_STRIDE as usize);
        assert_eq!(panel_slot_index(out_of_range, current), None);
        // Sanity: the current generation still decodes normally.
        assert_eq!(
            panel_slot_index(panel_slot_id(current, 5), current),
            Some(5)
        );
    }

    #[test]
    fn builder_options_preserve_values() {
        let theme = PopoverTheme {
            background: Color::from_rgb8(1, 2, 3),
            title_color: Color::from_rgb8(4, 5, 6),
            body_color: Color::from_rgb8(7, 8, 9),
            border_color: Color::from_rgb8(10, 11, 12),
            title_style: TextStyle {
                font_size: 14.0,
                ..PopoverTheme::default().title_style
            },
            body_style: TextStyle {
                font_size: 13.0,
                ..PopoverTheme::default().body_style
            },
            padding: Padding::all(Length::px(10.0)),
            corner_radius: Length::px(8.0),
            border_width: Length::px(1.0),
            content_gap: Length::px(3.0),
            gap: Length::px(5.0),
            max_width: Some(Length::px(280.0)),
            max_height: Some(Length::px(220.0)),
        };
        let placement =
            OverlayPlacement::top().with_align(eloui_base::widgets::OverlayAlign::Start);
        let view: PopoverView<_, (), ()> = popover(button("Open").secondary(), "Panel body")
            .title("Panel title")
            .placement(placement)
            .theme(theme.clone())
            .disabled(true)
            .close_on_outside_click(false);
        assert_eq!(view.placement, placement);
        assert_eq!(view.theme, Some(theme.clone()));
        assert_eq!(&*view.text, "Panel body");
        assert_eq!(&*view.title, "Panel title");
        assert!(view.disabled);
        assert!(!view.close_on_outside_click);

        let default_view: PopoverView<_, (), ()> =
            popover(button("Open").secondary(), "Default body");
        assert_eq!(default_view.placement, OverlayPlacement::bottom());
        assert_eq!(default_view.theme, None);
        assert!(default_view.title.is_empty());
        assert!(!default_view.disabled);
        assert!(default_view.close_on_outside_click);
    }
}
