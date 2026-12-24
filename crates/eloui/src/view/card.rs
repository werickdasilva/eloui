//! Themed card view.

use std::marker::PhantomData;

use eloui_base::widgets::Surface;
use eloui_theme::{
    Color, ColorRole, ColorScheme, ComponentTheme, Radius, Spacing, ThemeData, resolve_component,
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        layout::Length,
        properties::{BoxShadow, Padding},
    },
};

pub use eloui_base::widgets::SurfaceStyle;

/// The visual variant of a [`CardView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardVariant {
    /// Raised card with a drop shadow.
    #[default]
    Elevated,
    /// Tonal, unraised card without border or shadow.
    Filled,
    /// Flat card outlined with a border.
    Outlined,
}

/// The theme of [`CardView`]s.
///
/// A `CardTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one card with [`CardView::theme`]. When no theme is provided, it is
/// derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct CardTheme {
    /// Surface style of [`CardVariant::Elevated`] cards.
    pub elevated: SurfaceStyle,
    /// Surface style of [`CardVariant::Filled`] cards.
    pub filled: SurfaceStyle,
    /// Surface style of [`CardVariant::Outlined`] cards.
    pub outlined: SurfaceStyle,
    /// Padding between the card border and its content.
    pub padding: Padding,
}

impl CardTheme {
    /// Derives card colors and metrics from a color scheme.
    ///
    /// Elevated cards use `surface_container_low` with a soft shadow derived
    /// from the scheme's `shadow` color. Filled cards use
    /// `surface_container_highest`, and outlined cards use `surface` with an
    /// `outline_variant` border. Metrics come from the default [`Spacing`]
    /// and [`Radius`] scales.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let radius = Radius::default();
        let corner_radius = Length::px(radius.lg);
        let border_width = Length::px(1.0);
        let shadow =
            BoxShadow::new(scheme.shadow.with_alpha(0.18), (0.0, 2.0)).blur(Length::px(radius.xl));

        Self {
            elevated: SurfaceStyle {
                background: scheme.surface_container_low,
                border_color: Color::TRANSPARENT,
                border_width: Length::ZERO,
                corner_radius,
                shadow: Some(shadow),
            },
            filled: SurfaceStyle {
                background: scheme.surface_container_highest,
                border_color: Color::TRANSPARENT,
                border_width: Length::ZERO,
                corner_radius,
                shadow: None,
            },
            outlined: SurfaceStyle {
                background: scheme.surface,
                border_color: scheme.outline_variant,
                border_width,
                corner_radius,
                shadow: None,
            },
            padding: Padding::all(Length::px(spacing.lg)),
        }
    }

    /// Derives card colors and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        let corner_radius = Length::px(radius.lg);

        theme.elevated.corner_radius = corner_radius;
        theme.filled.corner_radius = corner_radius;
        theme.outlined.corner_radius = corner_radius;
        theme.elevated.shadow = Some(
            BoxShadow::new(data.color(ColorRole::Shadow).with_alpha(0.18), (0.0, 2.0))
                .blur(Length::px(radius.xl)),
        );
        theme.padding = Padding::all(Length::px(spacing.lg));
        theme
    }

    /// Returns the surface style of the given variant.
    pub fn style(&self, variant: CardVariant) -> SurfaceStyle {
        match variant {
            CardVariant::Elevated => self.elevated,
            CardVariant::Filled => self.filled,
            CardVariant::Outlined => self.outlined,
        }
    }
}

impl Default for CardTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for CardTheme {}

impl ComponentTheme for CardTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        CardTheme::from_theme_data(data)
    }
}

/// Wraps `content` in a themed card surface.
///
/// The card uses the resolved [`CardTheme`]. By default it is an elevated
/// card with a soft shadow and padding from the theme; select another look
/// with [`CardView::variant`], override the padding with
/// [`CardView::padding`], or override the theme for one instance with
/// [`CardView::theme`].
///
/// The content is laid out inside the surface's padding and keeps its own
/// interactions and messages.
pub fn card<State: 'static, Action: 'static, V>(content: V) -> CardView<V, State, Action>
where
    V: WidgetView<State, Action>,
    CardView<V, State, Action>: WidgetView<State, Action>,
{
    CardView {
        content,
        variant: CardVariant::default(),
        padding: None,
        theme: None,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`card`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct CardView<V, State: 'static, Action: 'static> {
    content: V,
    variant: CardVariant,
    padding: Option<Padding>,
    theme: Option<CardTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> CardView<V, State, Action> {
    /// Sets the visual variant of the card.
    pub fn variant(mut self, variant: CardVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Overrides the padding between the card border and its content.
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = Some(padding.into());
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `CardTheme` provided in the environment
    /// and over the card theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: CardTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> CardTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn style(&self, theme: &CardTheme) -> SurfaceStyle {
        theme.style(self.variant)
    }

    fn resolved_padding(&self, theme: &CardTheme) -> Padding {
        self.padding.unwrap_or(theme.padding)
    }
}

/// The resolved state retained by a [`CardView`] between rebuilds.
pub struct CardViewState<InnerState> {
    inner: InnerState,
    style: SurfaceStyle,
    padding: Padding,
}

impl<V, State: 'static, Action: 'static> ViewMarker for CardView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx> for CardView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<Surface>;
    type ViewState = CardViewState<V::ViewState>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let style = self.style(&theme);
        let padding = self.resolved_padding(&theme);
        let (child, child_state) = self.content.build(ctx, app_state);

        let mut pod = ctx.create_pod(Surface::new(child.new_widget.erased(), style));
        pod.new_widget.properties.insert(padding);

        (
            pod,
            CardViewState {
                inner: child_state,
                style,
                padding,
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
        let style = self.style(&theme);
        if style != view_state.style {
            Surface::set_style(&mut element, style);
            view_state.style = style;
        }

        let padding = self.resolved_padding(&theme);
        if padding != view_state.padding {
            element.insert_prop(padding);
            view_state.padding = padding;
        }

        let mut child = Surface::child_mut(&mut element);
        self.content.rebuild(
            &prev.content,
            &mut view_state.inner,
            ctx,
            child.downcast(),
            app_state,
        );
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child = Surface::child_mut(&mut element);
        self.content
            .teardown(&mut view_state.inner, ctx, child.downcast());
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message_ctx: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let mut child = Surface::child_mut(&mut element);
        self.content.message(
            &mut view_state.inner,
            message_ctx,
            child.downcast(),
            app_state,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::text;
    use eloui_theme::ColorRole;

    #[test]
    fn default_theme_uses_scheme_roles_and_default_scales() {
        let scheme = ColorScheme::default();
        let spacing = Spacing::default();
        let radius = Radius::default();
        let theme = CardTheme::default();

        assert_eq!(theme.elevated.background, scheme.surface_container_low);
        assert!(theme.elevated.shadow.is_some());
        assert_eq!(theme.filled.background, scheme.surface_container_highest);
        assert_eq!(theme.filled.shadow, None);
        assert_eq!(theme.outlined.background, scheme.surface);
        assert_eq!(theme.outlined.border_color, scheme.outline_variant);
        assert_eq!(theme.outlined.shadow, None);
        assert_eq!(theme.outlined.border_width, Length::px(1.0));
        assert_eq!(theme.elevated.corner_radius, Length::px(radius.lg));
        assert_eq!(theme.filled.corner_radius, Length::px(radius.lg));
        assert_eq!(theme.outlined.corner_radius, Length::px(radius.lg));
        assert_eq!(theme.padding, Padding::all(Length::px(spacing.lg)));
        assert!(
            theme
                .elevated
                .shadow
                .is_some_and(|shadow| shadow.is_visible())
        );
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_metrics() {
        let spacing = Spacing {
            lg: 20.0,
            ..Spacing::default()
        };
        let radius = Radius {
            lg: 10.0,
            xl: 18.0,
            ..Radius::default()
        };
        let data = ThemeData::dark().with_spacing(spacing).with_radius(radius);
        let theme = CardTheme::from_theme_data(&data);

        assert_eq!(
            theme.elevated.background,
            data.color(ColorRole::SurfaceContainerLow)
        );
        assert_eq!(
            theme.filled.background,
            data.color(ColorRole::SurfaceContainerHighest)
        );
        assert_eq!(
            theme.outlined.border_color,
            data.color(ColorRole::OutlineVariant)
        );
        assert_eq!(theme.elevated.corner_radius, Length::px(10.0));
        assert_eq!(theme.filled.corner_radius, Length::px(10.0));
        assert_eq!(theme.outlined.corner_radius, Length::px(10.0));
        assert_eq!(theme.padding, Padding::all(Length::px(20.0)));
        assert_eq!(
            theme.elevated.shadow.expect("elevated shadow").blur_radius,
            Length::px(18.0)
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<CardTheme>();
        assert_eq!(
            theme.elevated.background,
            data.color(ColorRole::SurfaceContainerLow)
        );
    }

    #[test]
    fn style_resolves_each_variant() {
        let theme = CardTheme::default();
        assert_eq!(theme.style(CardVariant::Elevated), theme.elevated);
        assert_eq!(theme.style(CardVariant::Filled), theme.filled);
        assert_eq!(theme.style(CardVariant::Outlined), theme.outlined);
    }

    #[test]
    fn builders_preserve_variant_padding_and_theme() {
        let theme = CardTheme::default();
        let custom_padding = Padding::all(Length::px(4.0));
        let view: CardView<_, (), ()> = card::<(), (), _>(text("Content"))
            .variant(CardVariant::Outlined)
            .padding(custom_padding)
            .theme(theme.clone());

        assert_eq!(view.variant, CardVariant::Outlined);
        assert_eq!(view.padding, Some(custom_padding));
        assert_eq!(view.theme, Some(theme.clone()));
        assert_eq!(view.style(&theme), theme.outlined);
        assert_eq!(view.resolved_padding(&theme), custom_padding);
    }

    #[test]
    fn padding_accepts_a_length() {
        let view: CardView<_, (), ()> =
            card::<(), (), _>(text("Content")).padding(Length::px(12.0));
        assert_eq!(view.padding, Some(Padding::all(Length::px(12.0))));
    }
}
