//! Themed badge view.

use std::marker::PhantomData;

pub use crate::widgets::BadgeColors;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
        ThemeData, resolve_component,
    },
    widgets::Badge as LowLevelBadge,
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        core::ArcStr, layout::Length, parley::LineHeight, properties::Padding,
        widgets::Label as MasonryLabel,
    },
    style::Style,
    view::label,
};

/// The semantic variant of a [`BadgeView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    /// Filled badge using the theme's `primary` role.
    #[default]
    Primary,
    /// Filled badge using the theme's `secondary` role.
    Secondary,
    /// Filled badge using the theme's `success` role.
    Success,
    /// Filled badge using the theme's `warning` role.
    Warning,
    /// Filled badge using the theme's `error` role.
    Danger,
    /// Transparent badge with an outline border.
    Outline,
}

impl BadgeVariant {
    fn colors(self, theme: &BadgeTheme) -> BadgeColors {
        match self {
            Self::Primary => theme.primary,
            Self::Secondary => theme.secondary,
            Self::Success => theme.success,
            Self::Warning => theme.warning,
            Self::Danger => theme.danger,
            Self::Outline => theme.outline,
        }
    }
}

/// The theme of [`BadgeView`]s.
///
/// A `BadgeTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one badge with [`BadgeView::theme`]. When no theme is provided, it
/// is derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct BadgeTheme {
    /// Colors of [`BadgeVariant::Primary`] badges.
    pub primary: BadgeColors,
    /// Colors of [`BadgeVariant::Secondary`] badges.
    pub secondary: BadgeColors,
    /// Colors of [`BadgeVariant::Success`] badges.
    pub success: BadgeColors,
    /// Colors of [`BadgeVariant::Warning`] badges.
    pub warning: BadgeColors,
    /// Colors of [`BadgeVariant::Danger`] badges.
    pub danger: BadgeColors,
    /// Colors of [`BadgeVariant::Outline`] badges.
    pub outline: BadgeColors,
    /// Badge typography. The variant foreground color overrides its color.
    pub label_style: TextStyle,
    /// Inner padding of the pill.
    pub padding: Padding,
    /// Corner radius of the pill.
    pub corner_radius: Length,
    /// Border width of the pill.
    pub border_width: Length,
}

impl BadgeTheme {
    /// Derives badge colors and metrics from a color scheme.
    ///
    /// Filled variants use their semantic role and matching `on_*` content
    /// color. The outline variant uses a transparent background and the
    /// `outline` role for its border.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let radius = Radius::default();
        Self {
            primary: BadgeColors::new(scheme.primary, scheme.on_primary, scheme.primary),
            secondary: BadgeColors::new(scheme.secondary, scheme.on_secondary, scheme.secondary),
            success: BadgeColors::new(scheme.success, scheme.on_success, scheme.success),
            warning: BadgeColors::new(scheme.warning, scheme.on_warning, scheme.warning),
            danger: BadgeColors::new(scheme.error, scheme.on_error, scheme.error),
            outline: BadgeColors::new(Color::TRANSPARENT, scheme.on_surface, scheme.outline),
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::LabelMedium),
            padding: Padding::from_vh(Length::px(spacing.xs / 2.0), Length::px(spacing.sm)),
            corner_radius: Length::px(radius.full),
            border_width: Length::px(1.0),
        }
    }

    /// Derives badge colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut badge = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        badge.label_style = data.text_style(TextVariant::LabelMedium);
        badge.padding = Padding::from_vh(Length::px(spacing.xs / 2.0), Length::px(spacing.sm));
        badge.corner_radius = Length::px(radius.full);
        badge
    }
}

impl Default for BadgeTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for BadgeTheme {}

impl ComponentTheme for BadgeTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        BadgeTheme::from_theme_data(data)
    }
}

/// Creates a themed pill badge with a short text label.
///
/// The default variant is [`BadgeVariant::Primary`]. Use
/// [`BadgeView::variant`] to select a semantic color and
/// [`BadgeView::theme`] to override the ambient theme.
pub fn badge<State: 'static, Action: 'static>(text: impl Into<ArcStr>) -> BadgeView<State, Action> {
    BadgeView {
        text: text.into(),
        variant: BadgeVariant::default(),
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`badge`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct BadgeView<State: 'static, Action: 'static> {
    text: ArcStr,
    variant: BadgeVariant,
    theme: Option<BadgeTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> BadgeView<State, Action> {
    /// Sets the semantic color variant.
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `BadgeTheme` provided in the environment
    /// and over the badge theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: BadgeTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> BadgeTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn styled_label(
        &self,
        theme: &BadgeTheme,
        colors: BadgeColors,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let style = theme.label_style;
        label(self.text.clone())
            .text_size(style.font_size)
            .weight(style.font_weight)
            .line_height(LineHeight::Absolute(style.line_height))
            .letter_spacing(style.letter_spacing)
            .color(colors.foreground)
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0xbad6_e001);

/// The resolved state retained by a [`BadgeView`] between rebuilds.
pub struct BadgeViewState {
    theme: BadgeTheme,
    variant: BadgeVariant,
}

impl<State: 'static, Action: 'static> ViewMarker for BadgeView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for BadgeView<State, Action> {
    type Element = Pod<LowLevelBadge>;
    type ViewState = BadgeViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let colors = self.variant.colors(&theme);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme, colors).build(ctx, app_state)
        });

        let widget = LowLevelBadge::new(
            label_element.new_widget.erased(),
            colors,
            theme.corner_radius,
            theme.border_width,
        );
        let mut pod = ctx.create_pod(widget);
        pod.new_widget.properties.insert(theme.padding);
        (
            pod,
            BadgeViewState {
                theme,
                variant: self.variant,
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
        let variant_changed = self.variant != view_state.variant;
        let colors = self.variant.colors(&theme);

        if theme_changed || variant_changed {
            LowLevelBadge::set_colors(&mut element, colors);
        }
        if theme_changed {
            LowLevelBadge::set_corner_radius(&mut element, theme.corner_radius);
            LowLevelBadge::set_border_width(&mut element, theme.border_width);
            if theme.padding != previous_theme.padding {
                element.insert_prop(theme.padding);
            }
        }

        let label_view = self.styled_label(&theme, colors);
        let prev_label_view =
            prev.styled_label(&previous_theme, prev.variant.colors(&previous_theme));
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                LowLevelBadge::child_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
        view_state.variant = self.variant;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let colors = view_state.variant.colors(&view_state.theme);
        let label_view = self.styled_label(&view_state.theme, colors);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.teardown(
                &mut label_state,
                ctx,
                LowLevelBadge::child_mut(&mut element).downcast(),
            );
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_first() {
            Some(LABEL_VIEW_ID) => {
                let colors = view_state.variant.colors(&view_state.theme);
                let label_view = self.styled_label(&view_state.theme, colors);
                let mut label_state = ();
                label_view.message(
                    &mut label_state,
                    message,
                    LowLevelBadge::child_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(_) => MessageResult::Nop,
            None => MessageResult::Nop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = BadgeTheme::default();
        assert_eq!(
            theme.primary,
            BadgeColors::new(scheme.primary, scheme.on_primary, scheme.primary)
        );
        assert_eq!(
            theme.secondary,
            BadgeColors::new(scheme.secondary, scheme.on_secondary, scheme.secondary)
        );
        assert_eq!(
            theme.success,
            BadgeColors::new(scheme.success, scheme.on_success, scheme.success)
        );
        assert_eq!(
            theme.warning,
            BadgeColors::new(scheme.warning, scheme.on_warning, scheme.warning)
        );
        assert_eq!(
            theme.danger,
            BadgeColors::new(scheme.error, scheme.on_error, scheme.error)
        );
        assert_eq!(
            theme.outline,
            BadgeColors::new(Color::TRANSPARENT, scheme.on_surface, scheme.outline)
        );
        assert_eq!(
            theme.label_style,
            TextTheme::from_color_scheme(&scheme).style(TextVariant::LabelMedium)
        );
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = BadgeTheme::from_theme_data(&data);
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
        assert_eq!(theme.success.background, data.color(ColorRole::Success));
        assert_eq!(theme.success.foreground, data.color(ColorRole::OnSuccess));
        assert_eq!(theme.outline.border, data.color(ColorRole::Outline));
        assert_eq!(
            theme.padding,
            Padding::from_vh(
                Length::px(data.spacing().xs / 2.0),
                Length::px(data.spacing().sm)
            )
        );
        assert_eq!(theme.corner_radius, Length::px(data.radius().full));
    }

    #[test]
    fn variants_map_to_theme_colors() {
        let theme = BadgeTheme::default();
        assert_eq!(BadgeVariant::Primary.colors(&theme), theme.primary);
        assert_eq!(BadgeVariant::Secondary.colors(&theme), theme.secondary);
        assert_eq!(BadgeVariant::Success.colors(&theme), theme.success);
        assert_eq!(BadgeVariant::Warning.colors(&theme), theme.warning);
        assert_eq!(BadgeVariant::Danger.colors(&theme), theme.danger);
        assert_eq!(BadgeVariant::Outline.colors(&theme), theme.outline);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<BadgeTheme>();
        assert_eq!(theme.primary.background, data.color(ColorRole::Primary));
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelMedium));
    }
}
