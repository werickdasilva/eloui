//! Themed divider view.

use crate::theme::{Color, ColorScheme, ComponentTheme, ThemeData, resolve_component};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::properties::ContentColor,
    view::Divider as XilemDivider,
};

/// The theme of [`DividerView`]s.
///
/// A `DividerTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one divider with [`DividerView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct DividerTheme {
    /// Color of the dividing line (M3 `outline_variant` by default).
    pub color: Color,
}

impl DividerTheme {
    /// Derives the divider color from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        Self {
            color: scheme.outline_variant,
        }
    }

    /// Derives the divider color from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        Self::from_color_scheme(data.color_scheme())
    }
}

impl Default for DividerTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for DividerTheme {}

impl ComponentTheme for DividerTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        DividerTheme::from_theme_data(data)
    }
}

/// Creates a horizontal themed divider.
///
/// The line color comes from the ambient [`DividerTheme`] (`outline_variant`
/// by default). Override it per instance with [`DividerView::theme`] or
/// [`DividerView::color`].
pub fn divider<State: 'static, Action: 'static>() -> DividerView<State, Action> {
    DividerView {
        inner: xilem::view::divider_h(),
        theme: None,
        color: None,
    }
}

/// Creates a vertical themed divider, for separating columns in a `flex_row`.
pub fn divider_vertical<State: 'static, Action: 'static>() -> DividerView<State, Action> {
    DividerView {
        inner: xilem::view::divider_v(),
        theme: None,
        color: None,
    }
}

/// A themed divider view created by [`divider`] or [`divider_vertical`].
///
/// This wraps Xilem's divider and injects the themed [`ContentColor`] used
/// by the Masonry divider widget for its line.
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct DividerView<State: 'static, Action: 'static> {
    inner: XilemDivider<State, Action>,
    theme: Option<DividerTheme>,
    color: Option<Color>,
}

impl<State: 'static, Action: 'static> DividerView<State, Action> {
    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `DividerTheme` provided in the environment
    /// and over the divider theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: DividerTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Overrides the line color, taking precedence over the theme.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> DividerTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn line_color(&self, theme: &DividerTheme) -> Color {
        self.color.unwrap_or(theme.color)
    }
}

/// The resolved state retained by a [`DividerView`] between rebuilds.
pub struct DividerViewState<State: 'static, Action: 'static> {
    inner: <XilemDivider<State, Action> as View<State, Action, ViewCtx>>::ViewState,
    color: Color,
}

impl<State: 'static, Action: 'static> ViewMarker for DividerView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for DividerView<State, Action> {
    type Element = Pod<xilem::masonry::widgets::Divider>;
    type ViewState = DividerViewState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let color = self.line_color(&theme);
        let (mut pod, inner) = self.inner.build(ctx, app_state);
        pod.new_widget.properties.insert(ContentColor::new(color));
        (pod, DividerViewState { inner, color })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        self.inner.rebuild(
            &prev.inner,
            &mut view_state.inner,
            ctx,
            element.reborrow_mut(),
            app_state,
        );

        let theme = self.resolve_theme(ctx);
        let color = self.line_color(&theme);
        if color != view_state.color {
            element.insert_prop(ContentColor::new(color));
            view_state.color = color;
        }
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.inner.teardown(&mut view_state.inner, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.inner
            .message(&mut view_state.inner, message, element, app_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ColorRole;

    #[test]
    fn default_theme_uses_outline_variant() {
        let scheme = ColorScheme::default();
        let theme = DividerTheme::default();
        assert_eq!(theme.color, scheme.outline_variant);
    }

    #[test]
    fn from_theme_data_uses_active_scheme() {
        let data = ThemeData::dark();
        let theme = DividerTheme::from_theme_data(&data);
        assert_eq!(theme.color, data.color(ColorRole::OutlineVariant));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<DividerTheme>();
        assert_eq!(theme.color, data.color(ColorRole::OutlineVariant));
    }
}
