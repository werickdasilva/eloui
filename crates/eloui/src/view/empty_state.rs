//! Themed empty-state view.

use std::{any::Any, marker::PhantomData, sync::Arc};

use crate::view::alert_banner::{message_inner, rebuild_inner, styled_label, teardown_inner};
use eloui_base::widgets::EmptyState as LowLevelEmptyState;
use eloui_theme::{
    Color, ColorScheme, ComponentTheme, Spacing, TextStyle, TextTheme, TextVariant, ThemeData,
    resolve_component,
};
use xilem::{
    AnyWidgetView, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{core::ArcStr, layout::Length, properties::Padding},
    style::Style,
    view::{AnyFlexChild, CrossAxisAlignment, FlexExt, flex_col},
};

/// The theme of [`EmptyStateView`]s.
///
/// An `EmptyStateTheme` can be provided to a subtree with Xilem's `provides`,
/// or set on one empty state with [`EmptyStateView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct EmptyStateTheme {
    /// Title text color.
    pub title_color: Color,
    /// Description text color.
    pub description_color: Color,
    /// Title typography. Its color is overridden by [`title_color`](Self::title_color).
    pub title_style: TextStyle,
    /// Description typography. Its color is overridden by
    /// [`description_color`](Self::description_color).
    pub description_style: TextStyle,
    /// Gap between the icon, text column and action.
    pub gap: Length,
    /// Gap between the title and the description.
    pub content_gap: Length,
    /// Padding around the centered content.
    pub padding: Padding,
    /// Maximum width of the centered content column.
    ///
    /// `None` lets the content use the full offered width.
    pub max_width: Option<Length>,
}

impl EmptyStateTheme {
    /// Derives empty-state colors, typography and metrics from a color scheme.
    ///
    /// The title uses `on_surface` with `title_medium` typography and the
    /// description uses `on_surface_variant` with `body_medium` typography.
    /// Metrics come from the default [`Spacing`] scale.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(scheme);
        let spacing = Spacing::default();

        Self {
            title_color: scheme.on_surface,
            description_color: scheme.on_surface_variant,
            title_style: text_theme.style(TextVariant::TitleMedium),
            description_style: text_theme.style(TextVariant::BodyMedium),
            gap: Length::px(spacing.lg),
            content_gap: Length::px(spacing.xs),
            padding: Padding::all(Length::px(spacing.xl)),
            max_width: Some(Length::px(400.0)),
        }
    }

    /// Derives empty-state colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        theme.title_style = data.text_style(TextVariant::TitleMedium);
        theme.description_style = data.text_style(TextVariant::BodyMedium);
        theme.gap = Length::px(spacing.lg);
        theme.content_gap = Length::px(spacing.xs);
        theme.padding = Padding::all(Length::px(spacing.xl));
        theme
    }
}

impl Default for EmptyStateTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for EmptyStateTheme {}

impl ComponentTheme for EmptyStateTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        EmptyStateTheme::from_theme_data(data)
    }
}

/// Creates a centered empty-state placeholder with a title.
///
/// The empty state fills the area offered to it and centers a column with
/// the title, an optional description set with
/// [`EmptyStateView::description`], an optional leading icon view set with
/// [`EmptyStateView::icon`], and an optional trailing action view set with
/// [`EmptyStateView::action`]. It is intended for empty lists, empty search
/// results and similar "nothing here yet" states; wrap it in
/// [`card`](crate::view::card) for a contained look.
///
/// The icon and action keep their own styling and actions. For a loading
/// placeholder use [`skeleton`](crate::view::skeleton) instead.
pub fn empty_state<State: 'static, Action: 'static>(
    title: impl Into<ArcStr>,
) -> EmptyStateView<State, Action> {
    EmptyStateView {
        title: title.into(),
        description: None,
        icon: None,
        action: None,
        theme: None,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`empty_state`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct EmptyStateView<State: 'static, Action: 'static> {
    title: ArcStr,
    description: Option<ArcStr>,
    icon: Option<Arc<AnyWidgetView<State, Action>>>,
    action: Option<Arc<AnyWidgetView<State, Action>>>,
    theme: Option<EmptyStateTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> EmptyStateView<State, Action> {
    /// Sets the supporting description shown below the title.
    pub fn description(mut self, description: impl Into<ArcStr>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets a leading icon view, shown above the title.
    ///
    /// The view keeps its own size and color; for a consistent look, style
    /// it with the theme's description color and a larger text size.
    pub fn icon(mut self, icon: impl WidgetView<State, Action>) -> Self {
        self.icon = Some(Arc::from(icon.boxed()));
        self
    }

    /// Sets a trailing action view, shown below the text.
    ///
    /// Any view works here — typically a [`button`](crate::view::button).
    /// The view keeps its own styling and handles its own actions.
    pub fn action(mut self, action: impl WidgetView<State, Action>) -> Self {
        self.action = Some(Arc::from(action.boxed()));
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over an `EmptyStateTheme` provided in the
    /// environment and over the theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: EmptyStateTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> EmptyStateTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn content_view(
        &self,
        theme: &EmptyStateTheme,
    ) -> impl WidgetView<State, Action> + use<'_, State, Action> {
        let mut texts: Vec<AnyFlexChild<State, Action>> = Vec::with_capacity(2);
        texts.push(
            styled_label::<State, Action>(self.title.clone(), theme.title_style, theme.title_color)
                .into_any_flex(),
        );
        if let Some(description) = &self.description {
            texts.push(
                styled_label::<State, Action>(
                    description.clone(),
                    theme.description_style,
                    theme.description_color,
                )
                .into_any_flex(),
            );
        }
        let text_column = flex_col(texts)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(theme.content_gap);

        let mut children: Vec<AnyFlexChild<State, Action>> = Vec::with_capacity(3);
        if let Some(icon) = &self.icon {
            children.push(icon.clone().into_any_flex());
        }
        children.push(text_column.into_any_flex());
        if let Some(action) = &self.action {
            children.push(action.clone().into_any_flex());
        }

        flex_col(children)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(theme.gap)
    }
}

/// The resolved state retained by an [`EmptyStateView`] between rebuilds.
pub struct EmptyStateViewState {
    theme: EmptyStateTheme,
    inner: Box<dyn Any>,
}

impl<State: 'static, Action: 'static> ViewMarker for EmptyStateView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for EmptyStateView<State, Action>
{
    type Element = Pod<LowLevelEmptyState>;
    type ViewState = EmptyStateViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let content_view = self.content_view(&theme);
        let (content_element, content_state) = content_view.build(ctx, app_state);

        let widget =
            LowLevelEmptyState::new(content_element.new_widget.erased()).max_width(theme.max_width);
        let mut pod = ctx.create_pod(widget);
        pod.new_widget.properties.insert(theme.padding);
        (
            pod,
            EmptyStateViewState {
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
        if theme.max_width != view_state.theme.max_width {
            LowLevelEmptyState::set_max_width(&mut element, theme.max_width);
        }
        if theme.padding != view_state.theme.padding {
            element.insert_prop(theme.padding);
        }

        let current_view = self.content_view(&theme);
        let prev_view = prev.content_view(&view_state.theme);
        let child = LowLevelEmptyState::child_mut(&mut element);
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
        let child = LowLevelEmptyState::child_mut(&mut element);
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
        let child = LowLevelEmptyState::child_mut(&mut element);
        message_inner(&view, &mut view_state.inner, message_ctx, child, app_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::text;
    use eloui_theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors_and_scale() {
        let scheme = ColorScheme::default();
        let spacing = Spacing::default();
        let text_theme = TextTheme::from_color_scheme(&scheme);
        let theme = EmptyStateTheme::default();
        assert_eq!(theme.title_color, scheme.on_surface);
        assert_eq!(theme.description_color, scheme.on_surface_variant);
        assert_eq!(
            theme.title_style,
            text_theme.style(TextVariant::TitleMedium)
        );
        assert_eq!(
            theme.description_style,
            text_theme.style(TextVariant::BodyMedium)
        );
        assert_eq!(theme.gap, Length::px(spacing.lg));
        assert_eq!(theme.content_gap, Length::px(spacing.xs));
        assert_eq!(theme.padding, Padding::all(Length::px(spacing.xl)));
        assert_eq!(theme.max_width, Some(Length::px(400.0)));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let spacing = Spacing {
            xs: 6.0,
            lg: 20.0,
            xl: 32.0,
            ..Spacing::default()
        };
        let data = ThemeData::dark().with_spacing(spacing);
        let theme = EmptyStateTheme::from_theme_data(&data);
        assert_eq!(theme.title_color, data.color(ColorRole::OnSurface));
        assert_eq!(
            theme.description_color,
            data.color(ColorRole::OnSurfaceVariant)
        );
        assert_eq!(theme.title_style, data.text_style(TextVariant::TitleMedium));
        assert_eq!(
            theme.description_style,
            data.text_style(TextVariant::BodyMedium)
        );
        assert_eq!(theme.gap, Length::px(20.0));
        assert_eq!(theme.content_gap, Length::px(6.0));
        assert_eq!(theme.padding, Padding::all(Length::px(32.0)));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<EmptyStateTheme>();
        assert_eq!(theme.title_color, data.color(ColorRole::OnSurface));
        assert_eq!(theme.max_width, Some(Length::px(400.0)));
    }

    #[test]
    fn empty_state_builder_preserves_options() {
        let view = empty_state::<(), ()>("No results")
            .description("Try a different search term.")
            .icon(text("◌"))
            .action(text("Clear filters"))
            .theme(EmptyStateTheme {
                max_width: Some(Length::px(280.0)),
                ..EmptyStateTheme::default()
            });
        assert_eq!(view.title.as_ref(), "No results");
        assert_eq!(
            view.description.as_deref(),
            Some("Try a different search term.")
        );
        assert!(view.icon.is_some());
        assert!(view.action.is_some());
        assert_eq!(
            view.theme.as_ref().unwrap().max_width,
            Some(Length::px(280.0))
        );
    }
}
