//! Themed modal dialog view.

use std::{marker::PhantomData, sync::Arc};

use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
        ThemeData, resolve_component,
    },
    view::{
        PanelControls, PopoverPanelBuilder, PopoverTheme,
        button::{ButtonSize, ButtonVariant},
    },
    widgets::{Dialog as LowLevelDialog, PopoverPanelStyle},
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{
        MessageCtx, MessageProxy, MessageResult, Mut, Resource, View, ViewId, ViewMarker,
        ViewPathTracker,
    },
    masonry::{
        core::{ArcStr, NewWidget, Widget},
        layout::Length,
        properties::Padding,
        widgets::Flex,
    },
};

/// The theme of [`DialogView`]s.
///
/// A `DialogTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one dialog with [`DialogView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct DialogTheme {
    /// Background color of the dialog panel.
    pub background: Color,
    /// Title text color.
    ///
    /// This overrides the color stored in [`title_style`](Self::title_style).
    pub title_color: Color,
    /// Body text color.
    ///
    /// This overrides the color stored in [`body_style`](Self::body_style).
    pub body_color: Color,
    /// Border color of the dialog panel.
    pub border_color: Color,
    /// Title typography. Size, weight, line height and spacing are used; the
    /// color comes from [`title_color`](Self::title_color).
    pub title_style: TextStyle,
    /// Body typography. Size, weight, line height and spacing are used; the
    /// color comes from [`body_color`](Self::body_color).
    pub body_style: TextStyle,
    /// Padding between the panel border and its content.
    pub padding: Padding,
    /// Corner radius of the dialog panel.
    pub corner_radius: Length,
    /// Border width of the dialog panel.
    pub border_width: Length,
    /// Gap between the title and body text.
    pub content_gap: Length,
    /// Maximum outer width of the panel.
    ///
    /// `None` leaves the width bounded only by the window.
    pub max_width: Option<Length>,
    /// Maximum height of the panel's scrollable content area.
    ///
    /// Taller content scrolls inside the panel instead of overflowing the
    /// window. `None` leaves the height unbounded.
    pub max_height: Option<Length>,
    /// Color of the dimming layer painted over the wrapped content.
    pub scrim_color: Color,
}

impl DialogTheme {
    /// Derives dialog colors, typography and metrics from a color scheme.
    ///
    /// The panel uses `surface_container_high`, `on_surface` for the title and
    /// `on_surface_variant` for the body, with `title_small`/`body_medium`
    /// typography and metrics from the default [`Spacing`] and [`Radius`]
    /// scales. The scrim is the scheme's `scrim` color at 40% opacity.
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
            max_width: Some(Length::px(480.0)),
            max_height: Some(Length::px(480.0)),
            scrim_color: scheme.scrim.with_alpha(0.4),
        }
    }

    /// Derives dialog colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        theme.title_style = data.text_style(TextVariant::TitleSmall);
        theme.body_style = data.text_style(TextVariant::BodyMedium);
        theme.padding = Padding::all(Length::px(spacing.md));
        theme.corner_radius = Length::px(radius.lg);
        theme.content_gap = Length::px(spacing.xs);
        theme
    }

    /// Returns the equivalent popover theme used by [`PopoverPanelBuilder`].
    fn popover_theme(&self) -> PopoverTheme {
        PopoverTheme {
            background: self.background,
            title_color: self.title_color,
            body_color: self.body_color,
            border_color: self.border_color,
            title_style: self.title_style,
            body_style: self.body_style,
            padding: self.padding,
            corner_radius: self.corner_radius,
            border_width: self.border_width,
            content_gap: self.content_gap,
            gap: Length::ZERO,
            max_width: self.max_width,
            max_height: self.max_height,
        }
    }

    /// Returns the panel surface style for the low-level dialog widget.
    fn panel_style(&self) -> PopoverPanelStyle {
        PopoverPanelStyle {
            background: self.background,
            title_color: self.title_color,
            body_color: self.body_color,
            border_color: self.border_color,
            border_width: self.border_width,
            title_style: self.title_style,
            body_style: self.body_style,
            padding: self.padding,
            corner_radius: self.corner_radius,
            content_gap: self.content_gap,
        }
    }
}

impl Default for DialogTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for DialogTheme {}

impl ComponentTheme for DialogTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        DialogTheme::from_theme_data(data)
    }
}

/// A builder for widget trees hosted inside a dialog panel.
///
/// This is an alias of [`PopoverPanelBuilder`]: dialogs reuse the same
/// themed title/body labels, buttons and action routing as popover panels.
/// The [`PanelControls::close`](crate::view::PanelControls::close) helper
/// dismisses the dialog.
pub type DialogPanelBuilder<'a, State, Action> = PopoverPanelBuilder<'a, State, Action>;

/// Wraps `content` in a modal dialog that shows a title/body panel.
///
/// The dialog wraps the whole subtree it should modal over: while open, a
/// dimming scrim painted over `content` blocks all pointer interaction, and
/// the panel is centered in the window as an overlay subwindow. Keyboard
/// events from any focused descendant bubble through the dialog, so the
/// first key event after opening moves focus into the panel and Escape
/// dismisses it. A primary click on the scrim outside the panel also
/// dismisses the dialog.
///
/// The panel is built from a title label, a body label and a themed "Close"
/// button that dismisses the dialog. For a panel composed from arbitrary
/// widgets, use [`dialog_with`].
///
/// The dialog is controlled through [`DialogView::open`]: pass the desired
/// state every rebuild and handle [`DialogView::on_open_change`] to observe
/// user dismissals (scrim click, Escape, window focus loss, panel actions).
/// [`DialogView::open_on_attach`] opens the dialog once on first layout for
/// uncontrolled usage.
pub fn dialog<State: 'static, Action: 'static, V>(
    content: V,
    title: impl Into<ArcStr>,
    text: impl Into<ArcStr>,
) -> DialogView<V, State, Action>
where
    V: WidgetView<State, Action>,
    DialogView<V, State, Action>: WidgetView<State, Action>,
{
    DialogView {
        content,
        title: title.into(),
        text: text.into(),
        theme: None,
        custom_panel: None,
        open: None,
        open_on_attach: false,
        on_open_change: None,
        disabled: false,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// Wraps `content` in a modal dialog whose panel is built from custom widgets.
///
/// `build_panel` receives a [`DialogPanelBuilder`] and returns an arbitrary
/// low-level Masonry/Eloui widget tree, composed like a
/// [`popover_with`](crate::view::popover_with) panel: themed title/body
/// labels, buttons with press callbacks routed to the application `Action`,
/// and [`PanelControls`](crate::view::PanelControls) for handlers that
/// should dismiss the dialog. The returned tree is wrapped in the panel
/// background, border, padding and corner radius from the resolved
/// [`DialogTheme`].
///
/// The panel widget tree is built once and retained across close/reopen
/// cycles, preserving widget state. It is rebuilt when the resolved
/// [`DialogTheme`] changes. The same action-slot caveat as
/// [`popover_with`](crate::view::popover_with) applies to replaced panels.
///
/// Open/close behavior is identical to [`dialog`]: scrim click, Escape and
/// window focus loss dismiss the dialog, and focus moves into the panel on
/// the first key event after opening.
pub fn dialog_with<State: 'static, Action: 'static, V, F>(
    content: V,
    build_panel: F,
) -> DialogView<V, State, Action>
where
    V: WidgetView<State, Action>,
    F: for<'a> Fn(&mut DialogPanelBuilder<'a, State, Action>) -> NewWidget<dyn Widget>
        + Send
        + Sync
        + 'static,
    DialogView<V, State, Action>: WidgetView<State, Action>,
{
    DialogView {
        content,
        title: ArcStr::default(),
        text: ArcStr::default(),
        theme: None,
        custom_panel: Some(Arc::new(build_panel)),
        open: None,
        open_on_attach: false,
        on_open_change: None,
        disabled: false,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`dialog`] or [`dialog_with`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct DialogView<V, State: 'static, Action: 'static> {
    content: V,
    title: ArcStr,
    text: ArcStr,
    theme: Option<DialogTheme>,
    custom_panel: Option<Arc<PanelBuilderFn<State, Action>>>,
    open: Option<bool>,
    open_on_attach: bool,
    on_open_change: Option<OpenChangeHandler<State, Action>>,
    disabled: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> DialogView<V, State, Action> {
    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `DialogTheme` provided in the environment
    /// and over the dialog theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: DialogTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the desired open state of the dialog.
    ///
    /// When set, the dialog is controlled: every rebuild opens or closes the
    /// panel to match `open`. Combined with
    /// [`on_open_change`](Self::on_open_change) this lets the app own the
    /// open state.
    ///
    /// When the dialog is first built with `open == true`, the panel opens
    /// automatically once the widget has been laid out.
    ///
    /// Without [`on_open_change`](Self::on_open_change), user-initiated
    /// changes are still applied by the widget immediately and corrected
    /// back to `open` on the next rebuild, so a controlled dialog should
    /// normally provide the callback.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Opens the dialog as soon as it is attached and laid out.
    ///
    /// This is the uncontrolled counterpart of [`open`](Self::open): the
    /// dialog opens once on first layout, then user dismissals (scrim click,
    /// Escape) close it without needing application state. For controlled
    /// dialogs prefer [`open`](Self::open) with
    /// [`on_open_change`](Self::on_open_change).
    pub fn open_on_attach(mut self) -> Self {
        self.open_on_attach = true;
        self
    }

    /// Sets a callback invoked whenever the dialog's open state changes.
    ///
    /// `open` is the new state. The callback runs for scrim clicks, Escape,
    /// window focus loss, and panel actions that request dismissal through
    /// `PanelControls::close`. It returns the application `Action`, letting
    /// the app react — typically by storing the value and passing it back
    /// through [`open`](Self::open).
    ///
    /// Without [`open`](Self::open) the dialog still closes itself on user
    /// dismissals and this callback only observes the transitions.
    pub fn on_open_change<F>(mut self, on_open_change: F) -> Self
    where
        F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    {
        self.on_open_change = Some(Arc::new(on_open_change));
        self
    }

    /// Sets whether the dialog is disabled.
    ///
    /// A disabled dialog never opens: programmatic [`open`](Self::open) and
    /// [`open_on_attach`](Self::open_on_attach) are ignored, and disabling
    /// an open dialog closes it. The wrapped content keeps receiving pointer
    /// and keyboard events.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> DialogTheme {
        resolve_component(ctx, self.theme.as_ref())
    }
}

/// View id for the wrapped content view.
const CONTENT_VIEW_ID: ViewId = ViewId::new(0x7201_0001);

/// Base view id for the first generation of custom panel action slots.
const PANEL_SLOT_VIEW_ID_BASE: u64 = 0x7201_1000;

/// Number of action slot ids reserved per custom panel build.
///
/// Each time a custom panel is (re)built it receives a fresh slot id range
/// `PANEL_SLOT_STRIDE` ids wide, so action sources left behind by a replaced
/// panel can never resolve to a handler of the new panel.
const PANEL_SLOT_STRIDE: u64 = 0x1_0000;

/// Decodes a slot view id against the base of the current panel generation.
fn panel_slot_index(id: ViewId, base: u64) -> Option<usize> {
    let offset = id.routing_id().checked_sub(base)?;
    (offset < PANEL_SLOT_STRIDE).then_some(offset as usize)
}

type PanelBuilderFn<State, Action> = dyn for<'a> Fn(&mut DialogPanelBuilder<'a, State, Action>) -> NewWidget<dyn Widget>
    + Send
    + Sync;

type OpenChangeHandler<State, Action> = Arc<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

type PanelHandler<State, Action> = Arc<
    dyn Fn(&mut State, &mut MessageCtx, &mut PanelControls) -> MessageResult<Action> + Send + Sync,
>;

/// Internal message reporting a dialog open-state change.
///
/// Sent through a [`MessageProxy`] so that dismissals initiated inside the
/// overlay subwindow (which cannot emit widget actions routed to this view)
/// are still observed by [`DialogView::message`].
#[derive(Debug)]
struct DialogOpenChanged(bool);

/// The resolved state retained by a [`DialogView`] between rebuilds.
pub struct DialogViewState<InnerState, State: 'static, Action: 'static> {
    inner: InnerState,
    theme: DialogTheme,
    /// Base view id of the slot range used by the current panel handlers.
    slot_base: u64,
    /// Base view id reserved for the next custom panel rebuild.
    next_slot_base: u64,
    handlers: Vec<PanelHandler<State, Action>>,
    /// Prevents a controlled dialog from reopening during the rebuild
    /// triggered by a panel action that just dismissed it, before the
    /// asynchronous open-change notice updates the application state.
    suppress_controlled_open: bool,
}

fn build_default_panel<State: 'static, Action: 'static>(
    ctx: &mut ViewCtx,
    title: &ArcStr,
    text: &ArcStr,
    theme: &DialogTheme,
    slot_base: u64,
) -> (NewWidget<dyn Widget>, Vec<PanelHandler<State, Action>>) {
    let popover_theme = theme.popover_theme();
    let mut panel = PopoverPanelBuilder::new(ctx, &popover_theme, true, slot_base);
    let mut flex = Flex::column();
    if !title.is_empty() {
        flex = flex
            .with_fixed(panel.title(title.clone()))
            .with_fixed_spacer(Length::px(theme.content_gap.get()));
    }
    let widget = flex
        .with_fixed(panel.body(text.clone()))
        .with_fixed_spacer(Length::px(theme.content_gap.get() * 2.0))
        .with_fixed(panel.dismiss_button("Close", ButtonVariant::Primary, ButtonSize::Medium))
        .prepare()
        .erased();
    (widget, panel.into_handlers())
}

fn build_custom_panel<State: 'static, Action: 'static>(
    ctx: &mut ViewCtx,
    builder: &Arc<PanelBuilderFn<State, Action>>,
    theme: &DialogTheme,
    slot_base: u64,
) -> (NewWidget<dyn Widget>, Vec<PanelHandler<State, Action>>) {
    let popover_theme = theme.popover_theme();
    let mut panel = PopoverPanelBuilder::new(ctx, &popover_theme, true, slot_base);
    let widget = builder.as_ref()(&mut panel);
    (widget, panel.into_handlers())
}

impl<V, State: 'static, Action: 'static> ViewMarker for DialogView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for DialogView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<LowLevelDialog>;
    type ViewState = DialogViewState<V::ViewState, State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let on_open_change = {
            let proxy = MessageProxy::new(ctx.proxy(), Arc::from(ctx.view_path()));
            move |open: bool| {
                let _ = proxy.message(DialogOpenChanged(open));
            }
        };
        let (content_element, content_state) =
            ctx.with_id(CONTENT_VIEW_ID, |ctx| self.content.build(ctx, app_state));

        let slot_base = PANEL_SLOT_VIEW_ID_BASE;
        let (panel, handlers) = if let Some(builder) = &self.custom_panel {
            build_custom_panel(ctx, builder, &theme, slot_base)
        } else {
            build_default_panel(ctx, &self.title, &self.text, &theme, slot_base)
        };

        let mut widget = LowLevelDialog::new(
            content_element.new_widget.erased(),
            panel,
            theme.panel_style(),
            theme.scrim_color,
        )
        .max_width(theme.max_width)
        .max_height(theme.max_height)
        .disabled(self.disabled)
        .on_open_change(on_open_change);
        if self.open == Some(true) || self.open_on_attach {
            widget = widget.open_on_attach(true);
        }

        (
            ctx.create_pod(widget),
            DialogViewState {
                inner: content_state,
                theme,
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
        // The default panel embeds the title and body text, so rebuild it
        // when either changes as well as when the resolved theme changes.
        // Custom panels are only rebuilt on theme changes; like popovers,
        // their builder captures application state through `&mut State`.
        let default_panel_changed =
            self.custom_panel.is_none() && (self.title != prev.title || self.text != prev.text);
        if theme != view_state.theme || default_panel_changed {
            let slot_base = view_state.next_slot_base;
            view_state.next_slot_base = view_state.next_slot_base.saturating_add(PANEL_SLOT_STRIDE);
            let (panel, handlers) = if let Some(builder) = &self.custom_panel {
                build_custom_panel(ctx, builder, &theme, slot_base)
            } else {
                build_default_panel(ctx, &self.title, &self.text, &theme, slot_base)
            };
            LowLevelDialog::sync_panel(
                &mut element,
                panel,
                theme.panel_style(),
                theme.scrim_color,
                theme.max_width,
                theme.max_height,
            );
            view_state.slot_base = slot_base;
            view_state.handlers = handlers;
        }

        if self.disabled != prev.disabled {
            LowLevelDialog::set_disabled(&mut element, self.disabled);
        }

        // Enforce the controlled open state, if any. `open`/`close` are
        // idempotent, so this only acts when the widget drifted from the
        // desired state.
        if let Some(open) = self.open {
            if !open {
                LowLevelDialog::clear_open_on_attach(&mut element);
            }
            let is_open = LowLevelDialog::is_open(&element);
            if open {
                // A panel action may have just dismissed the dialog and
                // queued an asynchronous open-change notice. Reopening here
                // with the stale `open == true` state would bounce against
                // that notice forever, so wait for the notice first.
                if !is_open && !view_state.suppress_controlled_open {
                    LowLevelDialog::open(&mut element);
                }
            } else if is_open {
                LowLevelDialog::close(&mut element);
            }
        }

        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.rebuild(
                &prev.content,
                &mut view_state.inner,
                ctx,
                LowLevelDialog::content_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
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
                LowLevelDialog::content_mut(&mut element).downcast(),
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
                LowLevelDialog::content_mut(&mut element).downcast(),
                app_state,
            ),
            Some(id) => {
                if let Some(index) = panel_slot_index(id, view_state.slot_base)
                    && let Some(handler) = view_state.handlers.get(index)
                {
                    let mut controls = PanelControls::default();
                    let result = handler(app_state, message_ctx, &mut controls);
                    if controls.is_close_requested() {
                        if LowLevelDialog::is_open(&element) {
                            view_state.suppress_controlled_open = true;
                        }
                        LowLevelDialog::close(&mut element);
                    }
                    return result;
                }
                MessageResult::Nop
            }
            None => {
                if let Some(notice) = message_ctx.take_message::<DialogOpenChanged>() {
                    view_state.suppress_controlled_open = false;
                    if let Some(on_open_change) = &self.on_open_change {
                        return MessageResult::Action(on_open_change(app_state, notice.0));
                    }
                    if self.open.is_some() {
                        // Controlled without an `on_open_change` handler:
                        // reassert the desired state on the next rebuild.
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
    use crate::{theme::ColorRole, view::text};

    #[test]
    fn default_theme_uses_surface_container_and_default_scale() {
        let scheme = ColorScheme::default();
        let spacing = Spacing::default();
        let radius = Radius::default();
        let text_theme = TextTheme::from_color_scheme(&scheme);
        let theme = DialogTheme::default();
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
        assert_eq!(theme.max_width, Some(Length::px(480.0)));
        assert_eq!(theme.max_height, Some(Length::px(480.0)));
        assert_eq!(theme.scrim_color, scheme.scrim.with_alpha(0.4));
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
        let theme = DialogTheme::from_theme_data(&data);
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
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<DialogTheme>();
        assert_eq!(
            theme.background,
            data.color(ColorRole::SurfaceContainerHigh)
        );
        assert_eq!(
            theme.scrim_color,
            data.color(ColorRole::Scrim).with_alpha(0.4)
        );
    }

    #[test]
    fn panel_style_maps_theme_fields() {
        let theme = DialogTheme {
            background: Color::from_rgb8(1, 2, 3),
            title_color: Color::from_rgb8(4, 5, 6),
            body_color: Color::from_rgb8(7, 8, 9),
            border_color: Color::from_rgb8(10, 11, 12),
            title_style: TextStyle {
                font_size: 21.0,
                ..DialogTheme::default().title_style
            },
            body_style: TextStyle {
                font_size: 15.0,
                ..DialogTheme::default().body_style
            },
            padding: Padding::all(Length::px(20.0)),
            corner_radius: Length::px(8.0),
            border_width: Length::px(2.0),
            content_gap: Length::px(4.0),
            max_width: Some(Length::px(300.0)),
            max_height: Some(Length::px(200.0)),
            scrim_color: Color::from_rgb8(13, 14, 15),
        };
        let style = theme.panel_style();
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
    fn dialog_builder_preserves_options() {
        let view: DialogView<_, (), ()> = dialog(text("content"), "Title", "Body")
            .theme(DialogTheme {
                scrim_color: Color::from_rgb8(1, 1, 1),
                ..DialogTheme::default()
            })
            .open(true)
            .disabled(true);
        assert_eq!(
            view.theme.as_ref().unwrap().scrim_color,
            Color::from_rgb8(1, 1, 1)
        );
        assert_eq!(view.open, Some(true));
        assert!(view.disabled);
    }
}
