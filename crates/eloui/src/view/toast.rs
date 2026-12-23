//! Themed transient toast view.

use std::{marker::PhantomData, sync::Arc, time::Duration};

use super::color::mix;
pub use crate::widgets::{DEFAULT_TOAST_DURATION, ToastPosition};
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
        ThemeData, resolve_component,
    },
    view::{
        ButtonSize, ButtonVariant, PanelControls, PopoverPanelBuilder, PopoverTheme,
    },
    widgets::{Toast as LowLevelToast, ToastPanelStyle},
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
        properties::{BoxShadow, Padding, types::CrossAxisAlignment},
        widgets::Flex,
    },
};

/// The semantic variant of a [`ToastView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastVariant {
    /// Neutral toast using the elevated surface roles.
    #[default]
    Default,
    /// Informational toast using the primary container roles.
    Info,
    /// Success toast using the success container roles.
    Success,
    /// Warning toast using the warning container roles.
    Warning,
    /// Error toast using the error container roles.
    Danger,
}

impl ToastVariant {
    fn colors(self, theme: &ToastTheme) -> ToastColors {
        match self {
            Self::Default => theme.default,
            Self::Info => theme.info,
            Self::Success => theme.success,
            Self::Warning => theme.warning,
            Self::Danger => theme.danger,
        }
    }
}

/// The colors of a [`ToastView`] in a single variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastColors {
    /// The toast panel background color.
    pub background: Color,
    /// The toast panel border color.
    pub border: Color,
    /// The title text color.
    pub title: Color,
    /// The message text color.
    pub description: Color,
}

impl ToastColors {
    /// Creates a set of toast colors.
    pub const fn new(background: Color, border: Color, title: Color, description: Color) -> Self {
        Self {
            background,
            border,
            title,
            description,
        }
    }
}

/// The theme of [`ToastView`]s.
///
/// A `ToastTheme` can be provided to a subtree with Xilem's `provides`, or set
/// on one toast with [`ToastView::theme`]. When no theme is provided, it is
/// derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct ToastTheme {
    /// Colors of [`ToastVariant::Default`] toasts.
    pub default: ToastColors,
    /// Colors of [`ToastVariant::Info`] toasts.
    pub info: ToastColors,
    /// Colors of [`ToastVariant::Success`] toasts.
    pub success: ToastColors,
    /// Colors of [`ToastVariant::Warning`] toasts.
    pub warning: ToastColors,
    /// Colors of [`ToastVariant::Danger`] toasts.
    pub danger: ToastColors,
    /// Title typography. The variant title color overrides its color.
    pub title_style: TextStyle,
    /// Message typography. The variant description color overrides its color.
    pub description_style: TextStyle,
    /// Padding between the toast panel border and its content.
    pub padding: Padding,
    /// Corner radius of the toast panel.
    pub corner_radius: Length,
    /// Border width of the toast panel.
    pub border_width: Length,
    /// Optional drop shadow painted beneath the toast panel.
    pub shadow: Option<BoxShadow>,
    /// Gap between the text column and the trailing action/dismiss buttons.
    pub gap: Length,
    /// Gap between the title and the message.
    pub content_gap: Length,
    /// Maximum outer width of the toast panel.
    ///
    /// `None` leaves the width bounded only by the window.
    pub max_width: Option<Length>,
    /// Maximum height of the panel's scrollable content area.
    ///
    /// Taller content scrolls inside the panel instead of overflowing the
    /// window. `None` leaves the height unbounded.
    pub max_height: Option<Length>,
    /// Margin between the toast panel and the window edges.
    pub margin: Length,
    /// Where the toast panel is placed inside the window.
    pub position: ToastPosition,
    /// How long the toast stays open before dismissing itself.
    ///
    /// `None` makes toasts persistent until closed by the application or a
    /// dismiss button.
    pub duration: Option<Duration>,
}

impl ToastTheme {
    /// Returns the colors of the given variant.
    pub fn for_variant(&self, variant: ToastVariant) -> ToastColors {
        variant.colors(self)
    }

    /// Derives toast colors, typography and metrics from a color scheme.
    ///
    /// The neutral variant uses `surface_container_high`, `on_surface` for the
    /// title and `on_surface_variant` for the message. Semantic variants use
    /// their container background, a border mixed from the container and its
    /// accent role, and matching `on_*` title text. The description is softened
    /// toward `on_surface_variant`.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(scheme);
        let spacing = Spacing::default();
        let radius = Radius::default();

        let variant = |container, role, on_container| {
            ToastColors::new(
                container,
                mix(container, role, 0.35),
                on_container,
                mix(on_container, scheme.on_surface_variant, 0.35),
            )
        };

        Self {
            default: ToastColors::new(
                scheme.surface_container_high,
                scheme.outline_variant,
                scheme.on_surface,
                scheme.on_surface_variant,
            ),
            info: variant(
                scheme.primary_container,
                scheme.primary,
                scheme.on_primary_container,
            ),
            success: variant(
                scheme.success_container,
                scheme.success,
                scheme.on_success_container,
            ),
            warning: variant(
                scheme.warning_container,
                scheme.warning,
                scheme.on_warning_container,
            ),
            danger: variant(
                scheme.error_container,
                scheme.error,
                scheme.on_error_container,
            ),
            title_style: text_theme.style(TextVariant::TitleSmall),
            description_style: text_theme.style(TextVariant::BodyMedium),
            padding: Padding::from_vh(Length::px(spacing.md), Length::px(spacing.lg)),
            corner_radius: Length::px(radius.lg),
            border_width: Length::px(1.0),
            shadow: Some(
                BoxShadow::new(scheme.shadow.with_alpha(0.18), (0.0, 4.0))
                    .blur(Length::px(radius.xl)),
            ),
            gap: Length::px(spacing.md),
            content_gap: Length::px(spacing.xs),
            max_width: Some(Length::px(360.0)),
            max_height: Some(Length::px(200.0)),
            margin: Length::px(spacing.lg),
            position: ToastPosition::BottomEnd,
            duration: Some(DEFAULT_TOAST_DURATION),
        }
    }

    /// Derives toast colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut toast = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        let shadow_color = data.color_scheme().shadow.with_alpha(0.18);
        toast.title_style = data.text_style(TextVariant::TitleSmall);
        toast.description_style = data.text_style(TextVariant::BodyMedium);
        toast.padding = Padding::from_vh(Length::px(spacing.md), Length::px(spacing.lg));
        toast.corner_radius = Length::px(radius.lg);
        toast.shadow = Some(
            BoxShadow::new(shadow_color, (0.0, 4.0)).blur(Length::px(radius.xl)),
        );
        toast.gap = Length::px(spacing.md);
        toast.content_gap = Length::px(spacing.xs);
        toast.margin = Length::px(spacing.lg);
        toast
    }

    /// Returns the equivalent popover theme used by [`PopoverPanelBuilder`].
    fn popover_theme(&self, colors: ToastColors) -> PopoverTheme {
        PopoverTheme {
            background: colors.background,
            title_color: colors.title,
            body_color: colors.description,
            border_color: colors.border,
            title_style: self.title_style,
            body_style: self.description_style,
            padding: self.padding,
            corner_radius: self.corner_radius,
            border_width: self.border_width,
            content_gap: self.content_gap,
            gap: self.gap,
            max_width: self.max_width,
            max_height: self.max_height,
        }
    }

    /// Returns the panel surface style for the low-level toast widget.
    fn panel_style(&self, colors: ToastColors) -> ToastPanelStyle {
        ToastPanelStyle {
            background: colors.background,
            border_color: colors.border,
            border_width: self.border_width,
            corner_radius: self.corner_radius,
            shadow: self.shadow,
            padding: self.padding,
        }
    }
}

impl Default for ToastTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for ToastTheme {}

impl ComponentTheme for ToastTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        ToastTheme::from_theme_data(data)
    }
}

type DismissCallback<State, Action> = Arc<dyn Fn(&mut State) -> Action + Send + Sync>;

struct ToastAction<State, Action> {
    label: ArcStr,
    on_press: Arc<dyn Fn(&mut State) -> Action + Send + Sync>,
}

/// Wraps `content` in a transient toast overlay that shows a title/message
/// panel.
///
/// The toast layer covers the whole window without dimming it or blocking
/// pointer interaction outside the panel, so the wrapped content stays usable
/// while the notification is visible. The panel is placed according to
/// [`ToastTheme::position`] (bottom-end by default) and does not steal focus
/// or dismiss on outside clicks or Escape.
///
/// The panel is built from the title label, an optional message and optional
/// action and dismiss buttons. Use [`ToastView::action`] for a trailing action
/// button and [`ToastView::on_dismiss`] for the callback fired by both the
/// default "×" dismiss button and the auto-dismiss timer.
///
/// Toast open state is normally controlled through [`ToastView::open`]: pass
/// the desired state every rebuild and handle [`ToastView::on_dismiss`] to
/// clear it when the timer expires or the user dismisses the toast. Use
/// [`ToastView::open_on_attach`] for uncontrolled usage.
pub fn toast<State: 'static, Action: 'static, V>(
    content: V,
    title: impl Into<ArcStr>,
) -> ToastView<V, State, Action>
where
    V: WidgetView<State, Action>,
    ToastView<V, State, Action>: WidgetView<State, Action>,
{
    ToastView {
        content,
        title: title.into(),
        message: ArcStr::default(),
        variant: ToastVariant::default(),
        open: None,
        open_on_attach: false,
        on_dismiss: None,
        action: None,
        duration: None,
        theme: None,
        disabled: false,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`toast`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ToastView<V, State: 'static, Action: 'static> {
    content: V,
    title: ArcStr,
    message: ArcStr,
    variant: ToastVariant,
    open: Option<bool>,
    open_on_attach: bool,
    on_dismiss: Option<DismissCallback<State, Action>>,
    action: Option<ToastAction<State, Action>>,
    duration: Option<Option<Duration>>,
    theme: Option<ToastTheme>,
    disabled: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> ToastView<V, State, Action> {
    /// Sets the semantic color variant.
    pub fn variant(mut self, variant: ToastVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the supporting message shown below the title.
    pub fn message(mut self, message: impl Into<ArcStr>) -> Self {
        self.message = message.into();
        self
    }

    /// Sets a trailing action button that runs `on_press` and then dismisses
    /// the toast.
    ///
    /// The button is styled as a small primary button and emits the
    /// application `Action` returned by the callback. In controlled mode the
    /// callback should normally also clear the state passed to
    /// [`ToastView::open`].
    pub fn action<F>(mut self, label: impl Into<ArcStr>, on_press: F) -> Self
    where
        F: Fn(&mut State) -> Action + Send + Sync + 'static,
    {
        self.action = Some(ToastAction {
            label: label.into(),
            on_press: Arc::new(on_press),
        });
        self
    }

    /// Sets the callback invoked when the toast is dismissed.
    ///
    /// This shows a default small ghost "×" dismiss button (with the
    /// accessibility label "Dismiss") and is also invoked when the
    /// auto-dismiss timer expires. The callback returns the application
    /// `Action`, typically clearing the state passed back through
    /// [`ToastView::open`].
    pub fn on_dismiss<F>(mut self, on_dismiss: F) -> Self
    where
        F: Fn(&mut State) -> Action + Send + Sync + 'static,
    {
        self.on_dismiss = Some(Arc::new(on_dismiss));
        self
    }

    /// Sets how long the toast stays open before dismissing itself.
    ///
    /// Overrides [`ToastTheme::duration`]. Pass `None` to make the toast
    /// persistent until closed by the application or its dismiss button.
    pub fn duration(mut self, duration: impl Into<Option<Duration>>) -> Self {
        self.duration = Some(duration.into());
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `ToastTheme` provided in the environment
    /// and over the toast theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: ToastTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the desired open state of the toast.
    ///
    /// When set, the toast is controlled: every rebuild opens or closes the
    /// panel to match `open`. Combined with [`on_dismiss`](Self::on_dismiss)
    /// this lets the app own the open state and react to auto-dismissal.
    ///
    /// When the toast is first built with `open == true`, the panel opens
    /// automatically once the widget has been laid out.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Opens the toast as soon as it is attached and laid out.
    ///
    /// This is the uncontrolled counterpart of [`open`](Self::open): the
    /// toast opens once on first layout, then auto-dismissal or the dismiss
    /// button closes it without needing application state. For controlled
    /// toasts prefer [`open`](Self::open) with [`on_dismiss`](Self::on_dismiss).
    pub fn open_on_attach(mut self) -> Self {
        self.open_on_attach = true;
        self
    }

    /// Sets whether the toast is disabled.
    ///
    /// A disabled toast never opens: programmatic [`open`](Self::open) and
    /// [`open_on_attach`](Self::open_on_attach) are ignored, and disabling an
    /// open toast closes it. The wrapped content keeps receiving pointer and
    /// keyboard events.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ToastTheme {
        resolve_component(ctx, self.theme.as_ref())
    }
}

/// View id for the wrapped content view.
const CONTENT_VIEW_ID: ViewId = ViewId::new(0x7501_0001);

/// Base view id for the first generation of panel action slots.
const PANEL_SLOT_VIEW_ID_BASE: u64 = 0x7501_1000;
const PANEL_SLOT_STRIDE: u64 = 0x1_0000;

fn panel_slot_index(id: ViewId, base: u64) -> Option<usize> {
    let offset = id.routing_id().checked_sub(base)?;
    (offset < PANEL_SLOT_STRIDE).then_some(offset as usize)
}

type PanelHandler<State, Action> = Arc<
    dyn Fn(&mut State, &mut MessageCtx, &mut PanelControls) -> MessageResult<Action> + Send + Sync,
>;

/// Internal message reporting a toast open-state change.
///
/// Sent through a [`MessageProxy`] so that auto-dismissal and dismiss-button
/// closures initiated by the widget are observed by [`ToastView::message`].
#[derive(Debug)]
struct ToastOpenChanged(bool);

/// The resolved state retained by a [`ToastView`] between rebuilds.
pub struct ToastViewState<InnerState, State: 'static, Action: 'static> {
    inner: InnerState,
    theme: ToastTheme,
    duration: Option<Duration>,
    slot_base: u64,
    next_slot_base: u64,
    handlers: Vec<PanelHandler<State, Action>>,
    /// Prevents a controlled toast from reopening during the rebuild
    /// triggered by a panel action that just dismissed it, before the
    /// asynchronous open-change notice updates the application state.
    suppress_controlled_open: bool,
    /// Suppresses the dismiss callback for close transitions requested
    /// directly by the view (controlled `open == false`, disabling, or a
    /// panel button whose callback already produced the dismissal action).
    suppress_dismiss_notice: bool,
}

#[allow(clippy::too_many_arguments)]
fn build_default_panel<State: 'static, Action: 'static>(
    ctx: &mut ViewCtx,
    title: &ArcStr,
    message: &ArcStr,
    variant: ToastVariant,
    theme: &ToastTheme,
    action: Option<&ToastAction<State, Action>>,
    on_dismiss: Option<&DismissCallback<State, Action>>,
    slot_base: u64,
) -> (NewWidget<dyn Widget>, Vec<PanelHandler<State, Action>>) {
    let colors = variant.colors(theme);
    let popover_theme = theme.popover_theme(colors);
    let mut panel = PopoverPanelBuilder::new(ctx, &popover_theme, true, slot_base);

    let mut texts = Flex::column().cross_axis_alignment(CrossAxisAlignment::Start);
    if !title.is_empty() {
        texts = texts.with_fixed(panel.title(title.clone()));
        if !message.is_empty() {
            texts = texts.with_fixed_spacer(theme.content_gap);
        }
    }
    if !message.is_empty() {
        texts = texts.with_fixed(panel.body(message.clone()));
    }

    let has_action = action.is_some();
    let has_dismiss = on_dismiss.is_some();
    let mut row = Flex::row().cross_axis_alignment(CrossAxisAlignment::Start);
    row = row.with(texts.prepare().erased(), 1.0);
    if has_action || has_dismiss {
        row = row.with_fixed_spacer(theme.gap);
    }
    if let Some(action) = action {
        let on_press = action.on_press.clone();
        row = row.with_fixed(panel.dismiss_button_with(
            action.label.clone(),
            ButtonVariant::Primary,
            ButtonSize::Small,
            move |state| on_press(state),
        ));
    }
    if let Some(on_dismiss) = on_dismiss {
        if has_action {
            row = row.with_fixed_spacer(theme.gap);
        }
        let on_dismiss = on_dismiss.clone();
        row = row.with_fixed(panel.dismiss_icon_button_with(
            "×",
            "Dismiss",
            ButtonVariant::Ghost,
            ButtonSize::Small,
            move |state| on_dismiss(state),
        ));
    }

    let widget = row.prepare().erased();
    (widget, panel.into_handlers())
}

impl<V, State: 'static, Action: 'static> ViewMarker for ToastView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for ToastView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<LowLevelToast>;
    type ViewState = ToastViewState<V::ViewState, State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let colors = self.variant.colors(&theme);
        let duration = self.duration.unwrap_or(theme.duration);
        let on_open_change = {
            let proxy = MessageProxy::new(ctx.proxy(), Arc::from(ctx.view_path()));
            move |open: bool| {
                let _ = proxy.message(ToastOpenChanged(open));
            }
        };
        let (content_element, content_state) =
            ctx.with_id(CONTENT_VIEW_ID, |ctx| self.content.build(ctx, app_state));

        let slot_base = PANEL_SLOT_VIEW_ID_BASE;
        let (panel, handlers) = build_default_panel(
            ctx,
            &self.title,
            &self.message,
            self.variant,
            &theme,
            self.action.as_ref(),
            self.on_dismiss.as_ref(),
            slot_base,
        );

        let widget = LowLevelToast::new(
            content_element.new_widget.erased(),
            panel,
            theme.panel_style(colors),
        )
        .position(theme.position)
        .margin(theme.margin)
        .max_width(theme.max_width)
        .max_height(theme.max_height)
        .duration(duration)
        .disabled(self.disabled)
        .on_open_change(on_open_change)
        .open_on_attach(self.open == Some(true) || self.open_on_attach);

        (
            ctx.create_pod(widget),
            ToastViewState {
                inner: content_state,
                theme,
                duration,
                slot_base,
                next_slot_base: slot_base.saturating_add(PANEL_SLOT_STRIDE),
                handlers,
                suppress_controlled_open: false,
                suppress_dismiss_notice: false,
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
        let colors = self.variant.colors(&theme);
        let duration = self.duration.unwrap_or(theme.duration);
        let action_label_changed =
            self.action.as_ref().map(|action| &action.label)
                != prev.action.as_ref().map(|action| &action.label);
        let panel_key_changed = self.title != prev.title
            || self.message != prev.message
            || self.variant != prev.variant
            || action_label_changed
            || self.on_dismiss.is_some() != prev.on_dismiss.is_some();
        let panel_rebuilt = theme != view_state.theme || panel_key_changed;

        if panel_rebuilt {
            let slot_base = view_state.next_slot_base;
            view_state.next_slot_base = view_state.next_slot_base.saturating_add(PANEL_SLOT_STRIDE);
            let (panel, handlers) = build_default_panel(
                ctx,
                &self.title,
                &self.message,
                self.variant,
                &theme,
                self.action.as_ref(),
                self.on_dismiss.as_ref(),
                slot_base,
            );
            LowLevelToast::sync_panel(
                &mut element,
                panel,
                theme.panel_style(colors),
                theme.position,
                theme.margin,
                theme.max_width,
                theme.max_height,
                duration,
            );
            view_state.slot_base = slot_base;
            view_state.handlers = handlers;
        } else if duration != view_state.duration {
            LowLevelToast::set_duration(&mut element, duration);
        }

        if self.disabled != prev.disabled {
            if self.disabled && LowLevelToast::is_open(&element) {
                view_state.suppress_dismiss_notice = true;
            }
            LowLevelToast::set_disabled(&mut element, self.disabled);
        }

        if let Some(open) = self.open {
            if !open {
                LowLevelToast::clear_open_on_attach(&mut element);
            }
            let is_open = LowLevelToast::is_open(&element);
            if open {
                if !is_open && !view_state.suppress_controlled_open {
                    LowLevelToast::open(&mut element);
                }
            } else if is_open {
                view_state.suppress_dismiss_notice = true;
                LowLevelToast::close(&mut element);
            }
        }

        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.rebuild(
                &prev.content,
                &mut view_state.inner,
                ctx,
                LowLevelToast::content_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
        view_state.duration = duration;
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
                LowLevelToast::content_mut(&mut element).downcast(),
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
                LowLevelToast::content_mut(&mut element).downcast(),
                app_state,
            ),
            Some(id) => {
                if let Some(index) = panel_slot_index(id, view_state.slot_base)
                    && let Some(handler) = view_state.handlers.get(index)
                {
                    let mut controls = PanelControls::default();
                    let result = handler(app_state, message_ctx, &mut controls);
                    if controls.is_close_requested() && LowLevelToast::is_open(&element) {
                        view_state.suppress_dismiss_notice = true;
                        if self.open == Some(true) {
                            view_state.suppress_controlled_open = true;
                        }
                        LowLevelToast::close(&mut element);
                    }
                    return result;
                }
                MessageResult::Nop
            }
            None => {
                if let Some(notice) = message_ctx.take_message::<ToastOpenChanged>() {
                    view_state.suppress_controlled_open = false;
                    if notice.0 {
                        return MessageResult::Nop;
                    }
                    if view_state.suppress_dismiss_notice {
                        view_state.suppress_dismiss_notice = false;
                        if self.open.is_some() {
                            return MessageResult::RequestRebuild;
                        }
                        return MessageResult::Nop;
                    }
                    if let Some(on_dismiss) = &self.on_dismiss {
                        return MessageResult::Action(on_dismiss(app_state));
                    }
                    if self.open.is_some() {
                        // Controlled without an `on_dismiss` handler: reassert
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
    use crate::{theme::ColorRole, view::text};

    #[test]
    fn default_theme_uses_elevated_surface_colors_and_default_scale() {
        let scheme = ColorScheme::default();
        let spacing = Spacing::default();
        let radius = Radius::default();
        let text_theme = TextTheme::from_color_scheme(&scheme);
        let theme = ToastTheme::default();
        assert_eq!(
            theme.default,
            ToastColors::new(
                scheme.surface_container_high,
                scheme.outline_variant,
                scheme.on_surface,
                scheme.on_surface_variant,
            )
        );
        assert_eq!(theme.info.background, scheme.primary_container);
        assert_eq!(
            theme.info.border,
            mix(scheme.primary_container, scheme.primary, 0.35)
        );
        assert_eq!(theme.info.title, scheme.on_primary_container);
        assert_eq!(
            theme.info.description,
            mix(scheme.on_primary_container, scheme.on_surface_variant, 0.35)
        );
        assert_eq!(theme.success.background, scheme.success_container);
        assert_eq!(theme.warning.background, scheme.warning_container);
        assert_eq!(theme.danger.background, scheme.error_container);
        assert_eq!(theme.title_style, text_theme.style(TextVariant::TitleSmall));
        assert_eq!(
            theme.description_style,
            text_theme.style(TextVariant::BodyMedium)
        );
        assert_eq!(
            theme.padding,
            Padding::from_vh(Length::px(spacing.md), Length::px(spacing.lg))
        );
        assert_eq!(theme.corner_radius, Length::px(radius.lg));
        assert_eq!(theme.border_width, Length::px(1.0));
        assert_eq!(
            theme.shadow.unwrap().blur_radius,
            Length::px(radius.xl)
        );
        assert_eq!(theme.gap, Length::px(spacing.md));
        assert_eq!(theme.content_gap, Length::px(spacing.xs));
        assert_eq!(theme.max_width, Some(Length::px(360.0)));
        assert_eq!(theme.max_height, Some(Length::px(200.0)));
        assert_eq!(theme.margin, Length::px(spacing.lg));
        assert_eq!(theme.position, ToastPosition::BottomEnd);
        assert_eq!(theme.duration, Some(DEFAULT_TOAST_DURATION));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let spacing = Spacing {
            xs: 6.0,
            md: 14.0,
            lg: 22.0,
            ..Spacing::default()
        };
        let radius = Radius {
            lg: 10.0,
            xl: 18.0,
            ..Radius::default()
        };
        let data = ThemeData::dark().with_spacing(spacing).with_radius(radius);
        let theme = ToastTheme::from_theme_data(&data);
        assert_eq!(
            theme.default.background,
            data.color(ColorRole::SurfaceContainerHigh)
        );
        assert_eq!(theme.default.border, data.color(ColorRole::OutlineVariant));
        assert_eq!(
            theme.info.background,
            data.color(ColorRole::PrimaryContainer)
        );
        assert_eq!(
            theme.danger.background,
            data.color(ColorRole::ErrorContainer)
        );
        assert_eq!(theme.title_style, data.text_style(TextVariant::TitleSmall));
        assert_eq!(
            theme.description_style,
            data.text_style(TextVariant::BodyMedium)
        );
        assert_eq!(
            theme.padding,
            Padding::from_vh(Length::px(14.0), Length::px(22.0))
        );
        assert_eq!(theme.corner_radius, Length::px(10.0));
        assert_eq!(theme.gap, Length::px(14.0));
        assert_eq!(theme.content_gap, Length::px(6.0));
        assert_eq!(theme.margin, Length::px(22.0));
        assert_eq!(theme.shadow.unwrap().blur_radius, Length::px(18.0));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<ToastTheme>();
        assert_eq!(
            theme.default.background,
            data.color(ColorRole::SurfaceContainerHigh)
        );
        assert_eq!(
            theme.duration,
            ThemeData::light().component::<ToastTheme>().duration
        );
    }

    #[test]
    fn panel_style_maps_variant_colors_and_metrics() {
        let theme = ToastTheme {
            default: ToastColors::new(
                Color::from_rgb8(1, 2, 3),
                Color::from_rgb8(4, 5, 6),
                Color::from_rgb8(7, 8, 9),
                Color::from_rgb8(10, 11, 12),
            ),
            padding: Padding::all(Length::px(20.0)),
            corner_radius: Length::px(8.0),
            border_width: Length::px(2.0),
            ..ToastTheme::default()
        };
        let style = theme.panel_style(theme.for_variant(ToastVariant::Default));
        assert_eq!(style.background, Color::from_rgb8(1, 2, 3));
        assert_eq!(style.border_color, Color::from_rgb8(4, 5, 6));
        assert_eq!(style.border_width, theme.border_width);
        assert_eq!(style.corner_radius, theme.corner_radius);
        assert_eq!(style.shadow, theme.shadow);
        assert_eq!(style.padding, theme.padding);
    }

    #[test]
    fn toast_builder_preserves_options() {
        let view: ToastView<_, (), ()> = toast(text("content"), "Title")
            .message("Saved")
            .variant(ToastVariant::Success)
            .theme(ToastTheme {
                position: ToastPosition::TopStart,
                ..ToastTheme::default()
            })
            .open(true)
            .duration(None)
            .on_dismiss(|_| ())
            .action("Undo", |_| ())
            .disabled(true);
        assert_eq!(view.title.as_ref(), "Title");
        assert_eq!(view.message.as_ref(), "Saved");
        assert_eq!(view.variant, ToastVariant::Success);
        assert_eq!(
            view.theme.as_ref().unwrap().position,
            ToastPosition::TopStart
        );
        assert_eq!(view.open, Some(true));
        assert_eq!(view.duration, Some(None));
        assert!(view.on_dismiss.is_some());
        assert_eq!(view.action.as_ref().unwrap().label.as_ref(), "Undo");
        assert!(view.disabled);
    }
}
