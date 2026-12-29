//! Themed breadcrumb trail composed of links and separators.

use std::{marker::PhantomData, sync::Arc};

use super::link::link;
use super::text::text;
use eloui_theme::{
    Color, ColorRole, ColorScheme, ComponentTheme, Spacing, TextStyle, TextTheme, TextVariant,
    ThemeData, resolve_component,
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{core::ArcStr, layout::Length, properties::Gap, widgets::Flex as MasonryFlex},
    style::Style,
    view::{AnyFlexChild, CrossAxisAlignment, Flex, FlexExt, Prop, flex_row},
};

/// The theme of [`BreadcrumbsView`]s.
///
/// A `BreadcrumbsTheme` can be provided to a subtree with Xilem's `provides`,
/// or set on one trail with [`BreadcrumbsView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct BreadcrumbsTheme {
    /// Typography of the current (last) crumb.
    pub current_style: TextStyle,
    /// Color of the separator shown between crumbs.
    pub separator_color: Color,
    /// Separator text shown between crumbs.
    pub separator: ArcStr,
    /// Gap between crumbs and separators.
    pub gap: Length,
}

impl BreadcrumbsTheme {
    /// Derives breadcrumb typography and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let mut current_style = TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium);
        current_style.color = scheme.on_surface;
        Self {
            current_style,
            separator_color: scheme.on_surface_variant,
            separator: ArcStr::from("/"),
            gap: Length::px(spacing.xs),
        }
    }

    /// Derives breadcrumb typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let mut current_style = data.text_style(TextVariant::BodyMedium);
        current_style.color = data.color(ColorRole::OnSurface);
        Self {
            current_style,
            separator_color: data.color(ColorRole::OnSurfaceVariant),
            separator: ArcStr::from("/"),
            gap: Length::px(spacing.xs),
        }
    }
}

impl Default for BreadcrumbsTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for BreadcrumbsTheme {}

impl ComponentTheme for BreadcrumbsTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        BreadcrumbsTheme::from_theme_data(data)
    }
}

type ClickCallback<State, Action> = Arc<dyn Fn(&mut State) -> Action + Send + Sync>;

/// A single crumb in a [`BreadcrumbsView`].
///
/// Create one with [`breadcrumb`] and attach navigation with
/// [`Breadcrumb::on_click`].
pub struct Breadcrumb<State: 'static, Action: 'static> {
    label: ArcStr,
    on_click: Option<ClickCallback<State, Action>>,
    accessibility_label: Option<ArcStr>,
}

impl<State: 'static, Action: 'static> Breadcrumb<State, Action> {
    /// Sets the callback invoked when this crumb is activated.
    ///
    /// Activation happens via primary pointer click, `Enter`, or the
    /// accessibility `Click` action. Crumbs with a handler are rendered as
    /// themed links (`Role::Link`).
    pub fn on_click(
        mut self,
        on_click: impl Fn(&mut State) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_click = Some(Arc::new(on_click));
        self
    }

    /// Sets an accessible name overriding the visible label on link crumbs.
    ///
    /// This has no effect on a plain-text current crumb.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// Creates a breadcrumb with the given visible label.
///
/// Crumbs with an [`on_click`](Breadcrumb::on_click) handler are rendered as
/// themed links (`Role::Link`). The last crumb without a handler is rendered as
/// plain text representing the current page; earlier crumbs without a handler
/// are rendered as disabled links.
pub fn breadcrumb<State: 'static, Action: 'static>(
    label: impl Into<ArcStr>,
) -> Breadcrumb<State, Action> {
    Breadcrumb {
        label: label.into(),
        on_click: None,
        accessibility_label: None,
    }
}

/// Creates a themed breadcrumb trail.
///
/// Items are laid out horizontally with a separator between each pair. The
/// navigation links use the active [`LinkTheme`](super::link::LinkTheme), so
/// hover, pressed and focus states are consistent with standalone links.
pub fn breadcrumbs<State: 'static, Action: 'static>(
    items: impl IntoIterator<Item = Breadcrumb<State, Action>>,
) -> BreadcrumbsView<State, Action> {
    BreadcrumbsView {
        items: items.into_iter().collect(),
        separator: None,
        theme: None,
        phantom: PhantomData,
    }
}

/// How a crumb is rendered based on its position and click handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CrumbKind {
    /// An enabled link with an activation handler.
    Link,
    /// A disabled link for an earlier crumb without a handler.
    DisabledLink,
    /// Plain text for the current (last) crumb without a handler.
    CurrentText,
}

type CrumbRow<State, Action> =
    Prop<Gap, Flex<Vec<AnyFlexChild<State, Action>>, State, Action>, State, Action>;

/// The [`View`] created by [`breadcrumbs`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct BreadcrumbsView<State: 'static, Action: 'static> {
    items: Vec<Breadcrumb<State, Action>>,
    separator: Option<ArcStr>,
    theme: Option<BreadcrumbsTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> BreadcrumbsView<State, Action> {
    /// Overrides the separator text from the active theme.
    pub fn separator(mut self, separator: impl Into<ArcStr>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `BreadcrumbsTheme` provided in the
    /// environment and over the breadcrumbs theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: BreadcrumbsTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> BreadcrumbsTheme {
        let mut theme = resolve_component(ctx, self.theme.as_ref());
        if let Some(separator) = &self.separator {
            theme.separator = separator.clone();
        }
        theme
    }

    fn resolved_separator(&self, theme: &BreadcrumbsTheme) -> ArcStr {
        self.separator
            .clone()
            .unwrap_or_else(|| theme.separator.clone())
    }

    /// How the crumb at `index` is rendered.
    fn crumb_kind(&self, index: usize) -> CrumbKind {
        let crumb = &self.items[index];
        let is_last = index + 1 == self.items.len();
        if is_last && crumb.on_click.is_none() {
            CrumbKind::CurrentText
        } else if crumb.on_click.is_some() {
            CrumbKind::Link
        } else {
            CrumbKind::DisabledLink
        }
    }

    /// The child view for one crumb at `index`.
    fn crumb_view(
        &self,
        crumb: &Breadcrumb<State, Action>,
        index: usize,
        theme: &BreadcrumbsTheme,
    ) -> AnyFlexChild<State, Action> {
        if self.crumb_kind(index) == CrumbKind::CurrentText {
            return text(crumb.label.clone())
                .theme(theme.current_style)
                .into_any_flex();
        }

        let mut view = link::<State, Action>(crumb.label.clone());
        if let Some(on_click) = &crumb.on_click {
            let on_click = on_click.clone();
            view = view.on_click(move |state| on_click(state));
        } else {
            view = view.disabled(true);
        }
        if let Some(label) = &crumb.accessibility_label {
            view = view.accessibility_label(label.clone());
        }
        view.into_any_flex()
    }

    fn layout(&self, theme: &BreadcrumbsTheme) -> CrumbRow<State, Action> {
        let mut children = Vec::with_capacity(self.items.len().saturating_mul(2));
        let separator = self.resolved_separator(theme);
        for (index, crumb) in self.items.iter().enumerate() {
            if index > 0 {
                children.push(
                    text(separator.clone())
                        .color(theme.separator_color)
                        .into_any_flex(),
                );
            }
            children.push(self.crumb_view(crumb, index, theme));
        }

        flex_row(children)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(theme.gap)
    }
}

type CrumbRowState<State, Action> =
    <CrumbRow<State, Action> as View<State, Action, ViewCtx>>::ViewState;

/// The resolved state retained by a [`BreadcrumbsView`] between rebuilds.
pub struct BreadcrumbsViewState<State: 'static, Action: 'static> {
    inner: CrumbRowState<State, Action>,
    theme: BreadcrumbsTheme,
}

impl<State: 'static, Action: 'static> ViewMarker for BreadcrumbsView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for BreadcrumbsView<State, Action>
{
    type Element = Pod<MasonryFlex>;
    type ViewState = BreadcrumbsViewState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let (element, inner) = self.layout(&theme).build(ctx, app_state);
        (
            element,
            BreadcrumbsViewState {
                inner,
                theme: theme.clone(),
            },
        )
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        self.layout(&theme).rebuild(
            &prev.layout(&view_state.theme),
            &mut view_state.inner,
            ctx,
            element,
            app_state,
        );
        view_state.theme = theme;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.layout(&view_state.theme)
            .teardown(&mut view_state.inner, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.layout(&view_state.theme)
            .message(&mut view_state.inner, message, element, app_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eloui_theme::FontWeight;

    fn trail() -> BreadcrumbsView<(), ()> {
        breadcrumbs([
            breadcrumb("Home").on_click(|_| ()),
            breadcrumb("Documents").on_click(|_| ()),
            breadcrumb("Report"),
        ])
    }

    #[test]
    fn default_theme_uses_scheme_and_default_metrics() {
        let scheme = ColorScheme::default();
        let text_theme = TextTheme::from_color_scheme(&scheme);
        let theme = BreadcrumbsTheme::default();

        assert_eq!(
            theme.current_style,
            TextStyle {
                color: scheme.on_surface,
                ..text_theme.style(TextVariant::BodyMedium)
            }
        );
        assert_eq!(theme.separator_color, scheme.on_surface_variant);
        assert_eq!(theme.separator.as_ref(), "/");
        assert_eq!(theme.gap, Length::px(Spacing::default().xs));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_metrics() {
        let data = ThemeData::dark().with_spacing(Spacing {
            xs: 7.0,
            ..Spacing::default()
        });
        let theme = BreadcrumbsTheme::from_theme_data(&data);
        assert_eq!(
            theme.current_style,
            TextStyle {
                color: data.color(ColorRole::OnSurface),
                ..data.text_style(TextVariant::BodyMedium)
            }
        );
        assert_eq!(
            theme.separator_color,
            data.color(ColorRole::OnSurfaceVariant)
        );
        assert_eq!(theme.gap, Length::px(7.0));
        assert_eq!(data.component::<BreadcrumbsTheme>(), theme);
    }

    #[test]
    fn separator_override_takes_precedence_over_theme() {
        let theme = BreadcrumbsTheme::default();
        let view = trail().separator(">");
        assert_eq!(view.resolved_separator(&theme).as_ref(), ">");
        assert_eq!(trail().resolved_separator(&theme).as_ref(), "/");
    }

    #[test]
    fn current_style_uses_theme_color_on_top_of_typography() {
        let theme = BreadcrumbsTheme {
            current_style: TextStyle {
                color: Color::from_rgb8(3, 2, 1),
                font_weight: FontWeight::BOLD,
                ..BreadcrumbsTheme::default().current_style
            },
            ..BreadcrumbsTheme::default()
        };
        assert_eq!(theme.current_style.color, Color::from_rgb8(3, 2, 1));
        assert_eq!(theme.current_style.font_weight, FontWeight::BOLD);
    }

    #[test]
    fn crumb_kinds_distinguish_links_disabled_links_and_current_text() {
        let view = breadcrumbs([
            breadcrumb::<(), ()>("Home").on_click(|_| ()),
            breadcrumb("Locked"),
            breadcrumb("Current"),
        ]);
        assert_eq!(view.crumb_kind(0), CrumbKind::Link);
        assert_eq!(view.crumb_kind(1), CrumbKind::DisabledLink);
        assert_eq!(view.crumb_kind(2), CrumbKind::CurrentText);
    }

    #[test]
    fn last_crumb_with_handler_is_an_enabled_link() {
        let view = breadcrumbs([
            breadcrumb::<(), ()>("Home"),
            breadcrumb("Report").on_click(|_| ()),
        ]);
        assert_eq!(view.crumb_kind(0), CrumbKind::DisabledLink);
        assert_eq!(view.crumb_kind(1), CrumbKind::Link);
    }

    #[test]
    fn single_crumb_without_handler_is_current_text() {
        let view = breadcrumbs([breadcrumb::<(), ()>("Home")]);
        assert_eq!(view.crumb_kind(0), CrumbKind::CurrentText);
    }

    #[test]
    fn empty_trail_has_no_crumbs() {
        let view = breadcrumbs::<(), ()>([]);
        assert!(view.items.is_empty());
    }

    #[test]
    fn crumb_configuration_is_stored() {
        let view = trail().separator("›").theme(BreadcrumbsTheme {
            gap: Length::px(5.0),
            ..BreadcrumbsTheme::default()
        });
        assert_eq!(view.separator.as_deref(), Some("›"));
        assert_eq!(view.theme.as_ref().unwrap().gap, Length::px(5.0));
        assert_eq!(view.items.len(), 3);
        assert!(view.items[0].on_click.is_some());
        assert!(view.items[1].on_click.is_some());
        assert!(view.items[2].on_click.is_none());
        assert_eq!(view.items[0].label.as_ref(), "Home");
    }

    #[test]
    fn accessibility_label_and_click_handlers_are_stored() {
        let view = breadcrumbs([
            breadcrumb::<(), ()>("Home")
                .on_click(|_| ())
                .accessibility_label("Go to home"),
            breadcrumb("Current").accessibility_label("Ignored on plain text"),
        ]);
        assert_eq!(
            view.items[0].accessibility_label.as_deref(),
            Some("Go to home")
        );
        assert_eq!(
            view.items[1].accessibility_label.as_deref(),
            Some("Ignored on plain text")
        );
    }
}
