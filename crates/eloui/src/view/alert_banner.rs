//! Themed alert banner view.

use std::{any::Any, marker::PhantomData, sync::Arc};

use super::color::mix;
use crate::view::{ButtonSize, icon_button, scroll_area};
use eloui_base::widgets::AlertBanner as LowLevelAlertBanner;
pub use eloui_base::widgets::AlertBannerColors;
use eloui_theme::{
    Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
    ThemeData, resolve_component,
};
use xilem::{
    AnyWidgetView, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        core::{ArcStr, Widget, WidgetMut},
        layout::Length,
        parley::LineHeight,
        properties::{LineBreaking, Padding},
    },
    style::Style,
    view::{AnyFlexChild, CrossAxisAlignment, FlexExt, flex_col, flex_row, label},
};

/// The semantic variant of an [`AlertBannerView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertBannerVariant {
    /// Neutral banner using the surface container roles.
    #[default]
    Default,
    /// Informational banner using the primary container roles.
    Info,
    /// Success banner using the success container roles.
    Success,
    /// Warning banner using the warning container roles.
    Warning,
    /// Error banner using the error container roles.
    Danger,
}

impl AlertBannerVariant {
    fn colors(self, theme: &AlertBannerTheme) -> AlertBannerColors {
        match self {
            Self::Default => theme.default,
            Self::Info => theme.info,
            Self::Success => theme.success,
            Self::Warning => theme.warning,
            Self::Danger => theme.danger,
        }
    }
}

/// The theme of [`AlertBannerView`]s.
///
/// An `AlertBannerTheme` can be provided to a subtree with Xilem's
/// `provides`, or set on one banner with [`AlertBannerView::theme`]. When no
/// theme is provided, it is derived from the active [`ThemeData`], then falls
/// back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct AlertBannerTheme {
    /// Colors of [`AlertBannerVariant::Default`] banners.
    pub default: AlertBannerColors,
    /// Colors of [`AlertBannerVariant::Info`] banners.
    pub info: AlertBannerColors,
    /// Colors of [`AlertBannerVariant::Success`] banners.
    pub success: AlertBannerColors,
    /// Colors of [`AlertBannerVariant::Warning`] banners.
    pub warning: AlertBannerColors,
    /// Colors of [`AlertBannerVariant::Danger`] banners.
    pub danger: AlertBannerColors,
    /// Title typography. The variant title color overrides its color.
    pub title_style: TextStyle,
    /// Message typography. The variant description color overrides its color.
    pub description_style: TextStyle,
    /// Padding between the banner border and its content.
    pub padding: Padding,
    /// Corner radius of the banner.
    pub corner_radius: Length,
    /// Border width of the banner.
    pub border_width: Length,
    /// Gap between the icon and the text column.
    pub gap: Length,
    /// Gap between the title and the message.
    pub content_gap: Length,
    /// Maximum height of the message area.
    ///
    /// When the message is taller than this, it scrolls inside the banner
    /// instead of making the banner grow. `None` disables the limit.
    pub message_max_height: Option<Length>,
}

impl AlertBannerTheme {
    /// Returns the colors of the given variant.
    pub fn for_variant(&self, variant: AlertBannerVariant) -> AlertBannerColors {
        variant.colors(self)
    }

    /// Derives banner colors, typography and metrics from a color scheme.
    ///
    /// Each semantic variant uses its container background, a border mixed
    /// from the container and its accent role, and matching `on_*` title text.
    /// The description is softened toward `on_surface_variant`.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(scheme);
        let spacing = Spacing::default();
        let radius = Radius::default();

        let variant = |container, role, on_container| {
            AlertBannerColors::new(
                container,
                mix(container, role, 0.35),
                on_container,
                mix(on_container, scheme.on_surface_variant, 0.35),
            )
        };

        Self {
            default: AlertBannerColors::new(
                scheme.surface_container,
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
            padding: Padding::from_vh(Length::px(spacing.lg), Length::px(spacing.lg)),
            corner_radius: Length::px(radius.lg),
            border_width: Length::px(1.0),
            gap: Length::px(spacing.md),
            content_gap: Length::px(spacing.xs),
            message_max_height: Some(Length::px(160.0)),
        }
    }

    /// Derives banner colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut banner = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        banner.title_style = data.text_style(TextVariant::TitleSmall);
        banner.description_style = data.text_style(TextVariant::BodyMedium);
        banner.padding = Padding::from_vh(Length::px(spacing.lg), Length::px(spacing.lg));
        banner.corner_radius = Length::px(radius.lg);
        banner.gap = Length::px(spacing.md);
        banner.content_gap = Length::px(spacing.xs);
        banner
    }
}

impl Default for AlertBannerTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for AlertBannerTheme {}

impl ComponentTheme for AlertBannerTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        AlertBannerTheme::from_theme_data(data)
    }
}

type DismissCallback<State, Action> = Arc<dyn Fn(&mut State) -> Action + Send + Sync>;

/// Creates a themed alert banner with a title and optional message/icon.
///
/// The default variant is [`AlertBannerVariant::Default`]. Use
/// [`AlertBannerView::variant`] for semantic colors,
/// [`AlertBannerView::message`] for supporting text,
/// [`AlertBannerView::icon`] for a leading icon view,
/// [`AlertBannerView::action`] for a trailing action view,
/// [`AlertBannerView::on_dismiss`] for a close button,
/// [`AlertBannerView::max_width`] to cap the banner width, and
/// [`AlertBannerView::theme`] to override the ambient banner theme.
pub fn alert_banner<State: 'static, Action: 'static>(
    title: impl Into<ArcStr>,
) -> AlertBannerView<State, Action> {
    AlertBannerView {
        variant: AlertBannerVariant::default(),
        title: title.into(),
        message: ArcStr::default(),
        icon: None,
        action: None,
        on_dismiss: None,
        dismiss_button: None,
        max_width: None,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`alert_banner`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct AlertBannerView<State: 'static, Action: 'static> {
    variant: AlertBannerVariant,
    title: ArcStr,
    message: ArcStr,
    icon: Option<Arc<AnyWidgetView<State, Action>>>,
    action: Option<Arc<AnyWidgetView<State, Action>>>,
    on_dismiss: Option<DismissCallback<State, Action>>,
    dismiss_button: Option<Arc<AnyWidgetView<State, Action>>>,
    max_width: Option<Length>,
    theme: Option<AlertBannerTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> AlertBannerView<State, Action> {
    /// Sets the semantic color variant.
    pub fn variant(mut self, variant: AlertBannerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the supporting message shown below the title.
    pub fn message(mut self, message: impl Into<ArcStr>) -> Self {
        self.message = message.into();
        self
    }

    /// Sets a leading icon view.
    ///
    /// The icon keeps its own color and size. For a consistent look, style it
    /// to match the banner's variant colors.
    pub fn icon(mut self, icon: impl WidgetView<State, Action>) -> Self {
        self.icon = Some(Arc::from(icon.boxed()));
        self
    }

    /// Sets a trailing action view, shown after the text and before the
    /// dismiss button when both are present.
    ///
    /// Any view works here — typically a [`button`](crate::view::button) or
    /// [`icon_button`](crate::view::icon_button). The view keeps its own
    /// styling and handles its own actions.
    pub fn action(mut self, action: impl WidgetView<State, Action>) -> Self {
        self.action = Some(Arc::from(action.boxed()));
        self
    }

    /// Sets the callback invoked when the banner's close button is activated.
    ///
    /// This shows a default small ghost "×" button at the trailing edge.
    /// Use [`AlertBannerView::dismiss_button`] to replace it with a custom
    /// view; the custom view is then responsible for producing the dismiss
    /// action itself.
    pub fn on_dismiss(
        mut self,
        on_dismiss: impl Fn(&mut State) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_dismiss = Some(Arc::new(on_dismiss));
        self
    }

    /// Sets a custom dismiss button view, replacing the default "×" button.
    ///
    /// The view is shown whenever it is set, even without
    /// [`AlertBannerView::on_dismiss`]; it takes precedence over the default
    /// button and should produce the dismiss action through its own press
    /// handling. When both are set, this view wins and `on_dismiss` is not
    /// wired to it.
    pub fn dismiss_button(mut self, view: impl WidgetView<State, Action>) -> Self {
        self.dismiss_button = Some(Arc::from(view.boxed()));
        self
    }

    /// Sets the maximum outer width of the banner.
    ///
    /// The banner shrinks to fit smaller content but never exceeds this width;
    /// extra parent space stays empty on the right. `None` (the default) means
    /// no limit.
    pub fn max_width(mut self, max_width: impl Into<Option<Length>>) -> Self {
        self.max_width = max_width.into();
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over an `AlertBannerTheme` provided in the
    /// environment and over the banner theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: AlertBannerTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> AlertBannerTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    /// The dismiss button shown at the trailing edge, if any.
    ///
    /// A custom [`AlertBannerView::dismiss_button`] wins as-is; otherwise a
    /// default "×" ghost button is built and wired to `on_dismiss`.
    fn dismiss_child(&self, theme: &AlertBannerTheme) -> Option<AnyFlexChild<State, Action>> {
        if let Some(custom) = &self.dismiss_button {
            return Some(custom.clone().into_any_flex());
        }
        let on_dismiss = self.on_dismiss.as_ref()?;
        let colors = self.variant.colors(theme);
        let button = icon_button(styled_label(
            "×".into(),
            theme.description_style,
            colors.description,
        ))
        .accessibility_label("Dismiss")
        .size(ButtonSize::Small)
        .ghost()
        .on_press({
            let on_dismiss = on_dismiss.clone();
            move |state| on_dismiss(state)
        });
        Some(button.into_any_flex())
    }

    fn content_view(
        &self,
        theme: &AlertBannerTheme,
    ) -> impl WidgetView<State, Action> + use<'_, State, Action> {
        let colors = self.variant.colors(theme);
        let mut texts: Vec<AnyFlexChild<State, Action>> = Vec::with_capacity(2);
        texts.push(
            styled_label::<State, Action>(self.title.clone(), theme.title_style, colors.title)
                .into_any_flex(),
        );

        if !self.message.is_empty() {
            let description = styled_label::<State, Action>(
                self.message.clone(),
                theme.description_style,
                colors.description,
            );
            let description = match theme.message_max_height {
                Some(max_height) => scroll_area(description)
                    .constrain_horizontal(true)
                    .max_height(max_height)
                    .into_any_flex(),
                None => description.into_any_flex(),
            };
            texts.push(description);
        }

        let mut children: Vec<AnyFlexChild<State, Action>> = Vec::with_capacity(4);
        if let Some(icon) = &self.icon {
            children.push(icon.clone().into_any_flex());
        }
        children.push(
            flex_col(texts)
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(theme.content_gap)
                .flex(1.0)
                .into_any_flex(),
        );
        if let Some(action) = &self.action {
            children.push(action.clone().into_any_flex());
        }
        if let Some(dismiss) = self.dismiss_child(theme) {
            children.push(dismiss);
        }

        flex_row(children)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(theme.gap)
    }
}

pub(crate) fn styled_label<State: 'static, Action: 'static>(
    text: ArcStr,
    style: TextStyle,
    color: Color,
) -> impl WidgetView<State, Action> + use<State, Action> {
    label(text)
        .text_size(style.font_size)
        .weight(style.font_weight)
        .line_height(LineHeight::Absolute(style.line_height))
        .letter_spacing(style.letter_spacing)
        .color(color)
        .line_break_mode(LineBreaking::WordWrap)
}

/// The resolved state retained by an [`AlertBannerView`] between rebuilds.
pub struct AlertBannerViewState {
    theme: AlertBannerTheme,
    inner: Box<dyn Any>,
}

impl<State: 'static, Action: 'static> ViewMarker for AlertBannerView<State, Action> {}

pub(crate) fn rebuild_inner<V, State: 'static, Action: 'static>(
    current: &V,
    prev: &V,
    state_any: &mut Box<dyn Any>,
    ctx: &mut ViewCtx,
    mut child: WidgetMut<'_, dyn Widget>,
    app_state: &mut State,
) where
    V: WidgetView<State, Action>,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        current.rebuild(prev, inner_state, ctx, child.downcast(), app_state);
    } else {
        let (_, mut fresh_state) = current.build(ctx, app_state);
        current.rebuild(prev, &mut fresh_state, ctx, child.downcast(), app_state);
        *state_any = Box::new(fresh_state);
    }
}

pub(crate) fn teardown_inner<V, State: 'static, Action: 'static>(
    view: &V,
    state_any: &mut Box<dyn Any>,
    ctx: &mut ViewCtx,
    mut child: WidgetMut<'_, dyn Widget>,
) where
    V: WidgetView<State, Action>,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        view.teardown(inner_state, ctx, child.downcast());
    }
}

pub(crate) fn message_inner<V, State: 'static, Action: 'static>(
    view: &V,
    state_any: &mut Box<dyn Any>,
    message_ctx: &mut MessageCtx,
    mut child: WidgetMut<'_, dyn Widget>,
    app_state: &mut State,
) -> MessageResult<Action>
where
    V: WidgetView<State, Action>,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        view.message(inner_state, message_ctx, child.downcast(), app_state)
    } else {
        MessageResult::Nop
    }
}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for AlertBannerView<State, Action>
{
    type Element = Pod<LowLevelAlertBanner>;
    type ViewState = AlertBannerViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let colors = self.variant.colors(&theme);
        let content_view = self.content_view(&theme);
        let (content_element, content_state) = content_view.build(ctx, app_state);

        let widget = LowLevelAlertBanner::new(
            content_element.new_widget.erased(),
            colors,
            theme.corner_radius,
            theme.border_width,
        )
        .max_width(self.max_width);
        let mut pod = ctx.create_pod(widget);
        pod.new_widget.properties.insert(theme.padding);
        (
            pod,
            AlertBannerViewState {
                theme,
                inner: Box::new(content_state),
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
        let previous_theme = view_state.theme.clone();
        let theme_changed = theme != previous_theme;
        let variant_changed = self.variant != prev.variant;
        let colors = self.variant.colors(&theme);

        if theme_changed || variant_changed {
            LowLevelAlertBanner::set_colors(&mut element, colors);
        }
        if theme_changed {
            LowLevelAlertBanner::set_corner_radius(&mut element, theme.corner_radius);
            LowLevelAlertBanner::set_border_width(&mut element, theme.border_width);
            if theme.padding != previous_theme.padding {
                element.insert_prop(theme.padding);
            }
        }
        if self.max_width != prev.max_width {
            LowLevelAlertBanner::set_max_width(&mut element, self.max_width);
        }

        let current_view = self.content_view(&theme);
        let prev_view = prev.content_view(&previous_theme);
        let child = LowLevelAlertBanner::child_mut(&mut element);
        rebuild_inner(
            &current_view,
            &prev_view,
            &mut view_state.inner,
            ctx,
            child,
            app_state,
        );

        view_state.theme = theme;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let view = self.content_view(&view_state.theme);
        let child = LowLevelAlertBanner::child_mut(&mut element);
        teardown_inner(&view, &mut view_state.inner, ctx, child);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message_ctx: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let view = self.content_view(&view_state.theme);
        let child = LowLevelAlertBanner::child_mut(&mut element);
        message_inner(&view, &mut view_state.inner, message_ctx, child, app_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::button;
    use eloui_theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = AlertBannerTheme::default();
        assert_eq!(
            theme.default,
            AlertBannerColors::new(
                scheme.surface_container,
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
        assert_eq!(
            theme.danger.border,
            mix(scheme.error_container, scheme.error, 0.35)
        );
        assert_eq!(theme.danger.title, scheme.on_error_container);
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = AlertBannerTheme::from_theme_data(&data);
        assert_eq!(theme.title_style, data.text_style(TextVariant::TitleSmall));
        assert_eq!(
            theme.description_style,
            data.text_style(TextVariant::BodyMedium)
        );
        assert_eq!(
            theme.default.background,
            data.color(ColorRole::SurfaceContainer)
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
        assert_eq!(
            theme.padding,
            Padding::from_vh(Length::px(data.spacing().lg), Length::px(data.spacing().lg))
        );
        assert_eq!(theme.corner_radius, Length::px(data.radius().lg));
        assert_eq!(theme.gap, Length::px(data.spacing().md));
        assert_eq!(theme.content_gap, Length::px(data.spacing().xs));
        assert_eq!(theme.message_max_height, Some(Length::px(160.0)));
    }

    #[test]
    fn variants_map_to_theme_colors() {
        let theme = AlertBannerTheme::default();
        assert_eq!(AlertBannerVariant::Default.colors(&theme), theme.default);
        assert_eq!(AlertBannerVariant::Info.colors(&theme), theme.info);
        assert_eq!(AlertBannerVariant::Success.colors(&theme), theme.success);
        assert_eq!(AlertBannerVariant::Warning.colors(&theme), theme.warning);
        assert_eq!(AlertBannerVariant::Danger.colors(&theme), theme.danger);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<AlertBannerTheme>();
        assert_eq!(
            theme.info.background,
            data.color(ColorRole::PrimaryContainer)
        );
        assert_eq!(theme.title_style, data.text_style(TextVariant::TitleSmall));
    }

    #[test]
    fn builder_options_preserve_values() {
        let theme = AlertBannerTheme::default();
        let view: AlertBannerView<(), ()> = alert_banner("Heads up")
            .variant(AlertBannerVariant::Warning)
            .message("Read this before continuing.")
            .max_width(Length::px(420.0))
            .theme(theme.clone());
        assert_eq!(view.variant, AlertBannerVariant::Warning);
        assert_eq!(&*view.title, "Heads up");
        assert_eq!(&*view.message, "Read this before continuing.");
        assert_eq!(view.max_width, Some(Length::px(420.0)));
        assert_eq!(view.theme, Some(theme));

        let unconstrained: AlertBannerView<(), ()> = alert_banner("Title")
            .max_width(None)
            .max_width(Length::px(320.0));
        assert_eq!(unconstrained.max_width, Some(Length::px(320.0)));
        let unlimited: AlertBannerView<(), ()> = alert_banner("Title").max_width(None);
        assert_eq!(unlimited.max_width, None);
    }

    #[test]
    fn dismiss_and_action_builders_preserve_values() {
        let plain: AlertBannerView<(), ()> = alert_banner("Title");
        assert!(plain.action.is_none());
        assert!(plain.on_dismiss.is_none());
        assert!(plain.dismiss_button.is_none());

        let view: AlertBannerView<(), ()> = alert_banner("Title")
            .action(button("Retry"))
            .on_dismiss(|_| ())
            .dismiss_button(button("Close"));
        assert!(view.action.is_some());
        assert!(view.on_dismiss.is_some());
        assert!(view.dismiss_button.is_some());
    }

    #[test]
    fn dismiss_child_prefers_custom_button_then_on_dismiss() {
        let theme = AlertBannerTheme::default();

        let plain: AlertBannerView<(), ()> = alert_banner("Title");
        assert!(plain.dismiss_child(&theme).is_none());

        let with_callback: AlertBannerView<(), ()> = alert_banner("Title").on_dismiss(|_| ());
        assert!(with_callback.dismiss_child(&theme).is_some());

        let with_custom: AlertBannerView<(), ()> =
            alert_banner("Title").dismiss_button(button("×"));
        assert!(with_custom.dismiss_child(&theme).is_some());

        let both: AlertBannerView<(), ()> = alert_banner("Title")
            .on_dismiss(|_| ())
            .dismiss_button(button("×"));
        assert!(both.dismiss_child(&theme).is_some());
    }
}
