//! Themed divider view.

use std::marker::PhantomData;

use crate::theme::{Color, ColorScheme, ComponentTheme, ThemeData, resolve_component};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        kurbo::Axis,
        layout::Length,
        properties::{ContentColor, Padding},
    },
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
    /// Thickness of the dividing line.
    ///
    /// `None` keeps the hairline default, i.e. 1 device pixel.
    pub thickness: Option<Length>,
    /// Inset between each end of the line and the divider's edges.
    pub inset: Length,
}

impl DividerTheme {
    /// Derives the divider color from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        Self {
            color: scheme.outline_variant,
            thickness: None,
            inset: Length::ZERO,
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
/// [`DividerView::color`]. The line `thickness` and end `inset` can be set
/// with [`DividerView::thickness`] and [`DividerView::inset`].
pub fn divider<State: 'static, Action: 'static>() -> DividerView<State, Action> {
    DividerView {
        axis: Axis::Horizontal,
        theme: None,
        color: None,
        thickness: None,
        inset: None,
        phantom: PhantomData,
    }
}

/// Creates a vertical themed divider, for separating columns in a `flex_row`.
pub fn divider_vertical<State: 'static, Action: 'static>() -> DividerView<State, Action> {
    DividerView {
        axis: Axis::Vertical,
        theme: None,
        color: None,
        thickness: None,
        inset: None,
        phantom: PhantomData,
    }
}

/// A themed divider view created by [`divider`] or [`divider_vertical`].
///
/// This wraps Xilem's divider and injects the themed [`ContentColor`] used
/// by the Masonry divider widget for its line.
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct DividerView<State: 'static, Action: 'static> {
    axis: Axis,
    theme: Option<DividerTheme>,
    color: Option<Color>,
    thickness: Option<Length>,
    inset: Option<Length>,
    phantom: PhantomData<fn(State) -> Action>,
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

    /// Sets the line thickness, taking precedence over the theme.
    ///
    /// By default the divider is a hairline, i.e. 1 device pixel thick.
    pub fn thickness(mut self, thickness: Length) -> Self {
        self.thickness = Some(thickness);
        self
    }

    /// Sets the inset between each end of the line and the divider's edges,
    /// taking precedence over the theme.
    ///
    /// For a horizontal divider this insets the left and right ends; for a
    /// vertical divider it insets the top and bottom ends.
    pub fn inset(mut self, inset: Length) -> Self {
        self.inset = Some(inset);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> DividerTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn line_color(&self, theme: &DividerTheme) -> Color {
        self.color.unwrap_or(theme.color)
    }

    fn inner_view(&self, thickness: Option<Length>) -> XilemDivider<State, Action> {
        let inner = match self.axis {
            Axis::Horizontal => xilem::view::divider_h(),
            Axis::Vertical => xilem::view::divider_v(),
        };
        match thickness {
            Some(thickness) => inner.thickness(thickness),
            None => inner,
        }
    }

    /// The [`Padding`] property that insets the line along the divider's axis.
    fn inset_padding(&self, inset: Length) -> Padding {
        match self.axis {
            Axis::Horizontal => Padding::horizontal(inset),
            Axis::Vertical => Padding::vertical(inset),
        }
    }
}

/// The resolved state retained by a [`DividerView`] between rebuilds.
pub struct DividerViewState<State: 'static, Action: 'static> {
    inner: <XilemDivider<State, Action> as View<State, Action, ViewCtx>>::ViewState,
    color: Color,
    padding: Padding,
    thickness: Option<Length>,
}

impl<State: 'static, Action: 'static> ViewMarker for DividerView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for DividerView<State, Action> {
    type Element = Pod<xilem::masonry::widgets::Divider>;
    type ViewState = DividerViewState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let color = self.line_color(&theme);
        let padding = self.inset_padding(self.inset.unwrap_or(theme.inset));
        let thickness = self.thickness.or(theme.thickness);
        let (mut pod, inner) = self.inner_view(thickness).build(ctx, app_state);
        pod.new_widget.properties.insert(ContentColor::new(color));
        pod.new_widget.properties.insert(padding);
        (
            pod,
            DividerViewState {
                inner,
                color,
                padding,
                thickness,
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
        let thickness = self.thickness.or(theme.thickness);
        self.inner_view(thickness).rebuild(
            &prev.inner_view(view_state.thickness),
            &mut view_state.inner,
            ctx,
            element.reborrow_mut(),
            app_state,
        );
        view_state.thickness = thickness;

        let color = self.line_color(&theme);
        if color != view_state.color {
            element.insert_prop(ContentColor::new(color));
            view_state.color = color;
        }

        let padding = self.inset_padding(self.inset.unwrap_or(theme.inset));
        if padding != view_state.padding {
            element.insert_prop(padding);
            view_state.padding = padding;
        }
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.inner_view(view_state.thickness)
            .teardown(&mut view_state.inner, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.inner_view(view_state.thickness).message(
            &mut view_state.inner,
            message,
            element,
            app_state,
        )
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

    #[test]
    fn thickness_and_inset_are_stored_per_instance() {
        let view = divider::<(), ()>()
            .thickness(Length::px(2.))
            .inset(Length::px(16.));
        assert_eq!(view.thickness, Some(Length::px(2.)));
        assert_eq!(view.inset, Some(Length::px(16.)));
        assert_eq!(
            view.inset_padding(Length::px(16.)),
            Padding::from_vh(Length::ZERO, Length::px(16.))
        );

        let vertical = divider_vertical::<(), ()>().inset(Length::px(8.));
        assert_eq!(
            vertical.inset_padding(Length::px(8.)),
            Padding::from_vh(Length::px(8.), Length::ZERO)
        );
    }

    #[test]
    fn theme_defaults_keep_hairline_and_zero_inset() {
        let theme = DividerTheme::default();
        assert_eq!(theme.thickness, None);
        assert_eq!(theme.inset, Length::ZERO);
    }
}
