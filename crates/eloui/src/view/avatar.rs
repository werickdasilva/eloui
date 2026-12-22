//! Themed avatar view.

use std::marker::PhantomData;

pub use crate::widgets::AvatarColors;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, Radius, Spacing, TextStyle, TextTheme, TextVariant,
        ThemeData, resolve_component,
    },
    widgets::Avatar as LowLevelAvatar,
};
use xilem::{
    ImageBrush, Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length, parley::LineHeight, widgets::Label as MasonryLabel},
    style::Style,
    view::label,
};

/// The size of an [`AvatarView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarSize {
    /// Compact avatar.
    Small,
    /// Default avatar size.
    #[default]
    Medium,
    /// Large avatar.
    Large,
}

impl AvatarSize {
    fn style(self, theme: &AvatarTheme) -> &AvatarSizeStyle {
        match self {
            Self::Small => &theme.small,
            Self::Medium => &theme.medium,
            Self::Large => &theme.large,
        }
    }
}

/// Diameter and typography for one [`AvatarSize`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarSizeStyle {
    /// Fixed diameter of the avatar.
    pub diameter: Length,
    /// Initials font size in logical pixels.
    pub text_size: f32,
    /// Initials line height in logical pixels.
    pub line_height: f32,
    /// Diameter of the status dot shown at the bottom-right corner.
    pub status_size: Length,
}

/// The presence status shown by an [`AvatarView`] status dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarStatus {
    /// The user is available.
    Online,
    /// The user is away.
    Away,
    /// The user is busy or do not disturb.
    Busy,
    /// The user is offline or their status is unknown.
    Offline,
}

/// The colors used for each [`AvatarStatus`] dot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarStatusColors {
    /// Dot color for [`AvatarStatus::Online`].
    pub online: Color,
    /// Dot color for [`AvatarStatus::Away`].
    pub away: Color,
    /// Dot color for [`AvatarStatus::Busy`].
    pub busy: Color,
    /// Dot color for [`AvatarStatus::Offline`].
    pub offline: Color,
}

impl AvatarStatusColors {
    /// Returns the dot color for `status`.
    pub fn color(self, status: AvatarStatus) -> Color {
        match status {
            AvatarStatus::Online => self.online,
            AvatarStatus::Away => self.away,
            AvatarStatus::Busy => self.busy,
            AvatarStatus::Offline => self.offline,
        }
    }
}

/// The theme of [`AvatarView`]s.
///
/// An `AvatarTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one avatar with [`AvatarView::theme`]. When no theme is provided, it
/// is derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct AvatarTheme {
    /// Background, foreground and border colors of the fallback avatar.
    pub colors: AvatarColors,
    /// Base initials typography. Size and line height are selected per size.
    pub label_style: TextStyle,
    /// Small avatar metrics.
    pub small: AvatarSizeStyle,
    /// Medium avatar metrics.
    pub medium: AvatarSizeStyle,
    /// Large avatar metrics.
    pub large: AvatarSizeStyle,
    /// Corner radius of the avatar. Defaults to a circle.
    pub corner_radius: Length,
    /// Border width of the avatar.
    pub border_width: Length,
    /// Dot colors for each [`AvatarStatus`].
    pub status_colors: AvatarStatusColors,
    /// Width of the separation ring around the status dot.
    pub status_ring_width: Length,
}

impl AvatarTheme {
    /// Derives avatar colors and metrics from a color scheme.
    ///
    /// The fallback uses the secondary container roles with an outline variant
    /// border, keeping neutral identity placeholders visually distinct from
    /// semantic badges and tags.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let radius = Radius::default();
        Self {
            colors: AvatarColors::new(
                scheme.secondary_container,
                scheme.on_secondary_container,
                scheme.outline_variant,
            ),
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::LabelLarge),
            small: AvatarSizeStyle {
                diameter: Length::px(spacing.xxl),
                text_size: 12.0,
                line_height: 16.0,
                status_size: Length::px(10.0),
            },
            medium: AvatarSizeStyle {
                diameter: Length::px(spacing.xxl + spacing.sm),
                text_size: 14.0,
                line_height: 20.0,
                status_size: Length::px(12.0),
            },
            large: AvatarSizeStyle {
                diameter: Length::px(spacing.xxxl),
                text_size: 16.0,
                line_height: 24.0,
                status_size: Length::px(14.0),
            },
            corner_radius: Length::px(radius.full),
            border_width: Length::px(1.0),
            status_colors: AvatarStatusColors {
                online: scheme.success,
                away: scheme.warning,
                busy: scheme.error,
                offline: scheme.on_surface_variant,
            },
            status_ring_width: Length::px(2.0),
        }
    }

    /// Derives avatar colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut avatar = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        avatar.label_style = data.text_style(TextVariant::LabelLarge);
        avatar.small.diameter = Length::px(spacing.xxl);
        avatar.medium.diameter = Length::px(spacing.xxl + spacing.sm);
        avatar.large.diameter = Length::px(spacing.xxxl);
        avatar.corner_radius = Length::px(radius.full);
        avatar
    }
}

impl Default for AvatarTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for AvatarTheme {}

impl ComponentTheme for AvatarTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        AvatarTheme::from_theme_data(data)
    }
}

/// Creates a themed avatar showing fallback initials.
///
/// Use [`AvatarView::image`] to show an image instead. The initials remain the
/// fallback and default accessible description when the image is removed.
pub fn avatar<State: 'static, Action: 'static>(
    initials: impl Into<ArcStr>,
) -> AvatarView<State, Action> {
    AvatarView {
        initials: initials.into(),
        image: None,
        alt_text: None,
        size: AvatarSize::default(),
        status: None,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`avatar`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct AvatarView<State: 'static, Action: 'static> {
    initials: ArcStr,
    image: Option<ImageBrush>,
    alt_text: Option<ArcStr>,
    size: AvatarSize,
    status: Option<AvatarStatus>,
    theme: Option<AvatarTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> AvatarView<State, Action> {
    /// Sets the avatar size.
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the image shown instead of the fallback initials.
    ///
    /// Images are cropped to cover and clipped to the avatar shape.
    pub fn image(mut self, image: impl Into<ImageBrush>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// Sets the accessible description used when an image is shown.
    ///
    /// Defaults to the fallback initials when an image is set.
    pub fn alt_text(mut self, alt_text: impl Into<ArcStr>) -> Self {
        self.alt_text = Some(alt_text.into());
        self
    }

    /// Sets the presence status shown as a dot at the bottom-right corner.
    ///
    /// The dot color comes from [`AvatarTheme::status_colors`]; pass `None`
    /// to hide the indicator. The dot size scales with [`AvatarView::size`].
    pub fn status(mut self, status: Option<AvatarStatus>) -> Self {
        self.status = status;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over an `AvatarTheme` provided in the
    /// environment and over the avatar theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: AvatarTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> AvatarTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn display_text(&self) -> ArcStr {
        if self.image.is_some() {
            ArcStr::from("")
        } else {
            self.initials.clone()
        }
    }

    fn effective_alt_text(&self) -> Option<ArcStr> {
        if self.image.is_some() {
            Some(
                self.alt_text
                    .clone()
                    .unwrap_or_else(|| self.initials.clone()),
            )
        } else {
            None
        }
    }

    /// The status dot color for the current status, if any.
    fn status_color(&self, theme: &AvatarTheme) -> Option<Color> {
        self.status.map(|status| theme.status_colors.color(status))
    }

    fn styled_label(
        &self,
        theme: &AvatarTheme,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let size = self.size.style(theme);
        let base = theme.label_style;
        label(self.display_text())
            .text_size(size.text_size)
            .weight(base.font_weight)
            .line_height(LineHeight::Absolute(size.line_height))
            .letter_spacing(base.letter_spacing)
            .color(theme.colors.foreground)
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0x0a7a_e001);

/// The resolved state retained by an [`AvatarView`] between rebuilds.
pub struct AvatarViewState {
    theme: AvatarTheme,
    size: AvatarSize,
}

impl<State: 'static, Action: 'static> ViewMarker for AvatarView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for AvatarView<State, Action> {
    type Element = Pod<LowLevelAvatar>;
    type ViewState = AvatarViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let size = self.size.style(&theme);
        let alt_text = self.effective_alt_text();
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme).build(ctx, app_state)
        });

        let widget = LowLevelAvatar::new(
            label_element.new_widget.erased(),
            theme.colors,
            size.diameter,
            theme.corner_radius,
            theme.border_width,
        )
        .image(self.image.clone())
        .alt_text(alt_text)
        .status_color(self.status_color(&theme))
        .status_size(size.status_size)
        .status_ring_width(theme.status_ring_width);

        let pod = ctx.create_pod(widget);
        (
            pod,
            AvatarViewState {
                theme,
                size: self.size,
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
        let size_changed = self.size != view_state.size;
        let size = self.size.style(&theme);

        if theme_changed {
            LowLevelAvatar::set_colors(&mut element, theme.colors);
            LowLevelAvatar::set_corner_radius(&mut element, theme.corner_radius);
            LowLevelAvatar::set_border_width(&mut element, theme.border_width);
            LowLevelAvatar::set_status_ring_width(&mut element, theme.status_ring_width);
        }
        if theme_changed || size_changed {
            LowLevelAvatar::set_diameter(&mut element, size.diameter);
            LowLevelAvatar::set_status_size(&mut element, size.status_size);
        }
        if self.status_color(&theme) != prev.status_color(&previous_theme) {
            LowLevelAvatar::set_status_color(&mut element, self.status_color(&theme));
        }
        if self.image != prev.image {
            LowLevelAvatar::set_image(&mut element, self.image.clone());
        }
        let alt_text = self.effective_alt_text();
        if alt_text != prev.effective_alt_text() {
            LowLevelAvatar::set_alt_text(&mut element, alt_text);
        }

        let label_view = self.styled_label(&theme);
        let prev_label_view = prev.styled_label(&previous_theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                LowLevelAvatar::label_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
        view_state.size = self.size;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let label_view = self.styled_label(&view_state.theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.teardown(
                &mut label_state,
                ctx,
                LowLevelAvatar::label_mut(&mut element).downcast(),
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
                let label_view = self.styled_label(&view_state.theme);
                let mut label_state = ();
                label_view.message(
                    &mut label_state,
                    message,
                    LowLevelAvatar::label_mut(&mut element).downcast(),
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
        let theme = AvatarTheme::default();
        assert_eq!(
            theme.colors,
            AvatarColors::new(
                scheme.secondary_container,
                scheme.on_secondary_container,
                scheme.outline_variant
            )
        );
        assert_eq!(theme.corner_radius, Length::px(Radius::default().full));
        assert_eq!(theme.border_width, Length::px(1.0));
        assert_eq!(
            theme.label_style,
            TextTheme::from_color_scheme(&scheme).style(TextVariant::LabelLarge)
        );
        let spacing = Spacing::default();
        assert_eq!(theme.small.diameter, Length::px(spacing.xxl));
        assert_eq!(theme.medium.diameter, Length::px(spacing.xxl + spacing.sm));
        assert_eq!(theme.large.diameter, Length::px(spacing.xxxl));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = AvatarTheme::from_theme_data(&data);
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelLarge));
        assert_eq!(
            theme.colors.background,
            data.color(ColorRole::SecondaryContainer)
        );
        assert_eq!(
            theme.colors.foreground,
            data.color(ColorRole::OnSecondaryContainer)
        );
        assert_eq!(theme.colors.border, data.color(ColorRole::OutlineVariant));
        assert_eq!(theme.small.diameter, Length::px(data.spacing().xxl));
        assert_eq!(
            theme.medium.diameter,
            Length::px(data.spacing().xxl + data.spacing().sm)
        );
        assert_eq!(theme.large.diameter, Length::px(data.spacing().xxxl));
        assert_eq!(theme.corner_radius, Length::px(data.radius().full));
    }

    #[test]
    fn sizes_scale_diameter_and_typography() {
        let theme = AvatarTheme::default();
        assert!(theme.small.diameter.get() < theme.medium.diameter.get());
        assert!(theme.medium.diameter.get() < theme.large.diameter.get());
        assert!(theme.small.text_size < theme.medium.text_size);
        assert!(theme.medium.text_size < theme.large.text_size);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<AvatarTheme>();
        assert_eq!(
            theme.colors.background,
            data.color(ColorRole::SecondaryContainer)
        );
        assert_eq!(theme.label_style, data.text_style(TextVariant::LabelLarge));
    }

    #[test]
    fn status_colors_come_from_scheme_roles() {
        let scheme = ColorScheme::default();
        let theme = AvatarTheme::default();
        assert_eq!(theme.status_colors.online, scheme.success);
        assert_eq!(theme.status_colors.away, scheme.warning);
        assert_eq!(theme.status_colors.busy, scheme.error);
        assert_eq!(theme.status_colors.offline, scheme.on_surface_variant);
        assert!(theme.small.status_size.get() < theme.medium.status_size.get());
        assert!(theme.medium.status_size.get() < theme.large.status_size.get());
        assert!(theme.status_ring_width.get() > 0.0);
    }

    #[test]
    fn status_builder_and_color_resolution() {
        let theme = AvatarTheme::default();
        let view: AvatarView<(), ()> = avatar("AB");
        assert!(view.status.is_none());
        assert!(view.status_color(&theme).is_none());

        for status in [
            AvatarStatus::Online,
            AvatarStatus::Away,
            AvatarStatus::Busy,
            AvatarStatus::Offline,
        ] {
            let view: AvatarView<(), ()> = avatar("AB").status(Some(status));
            assert_eq!(view.status, Some(status));
            assert_eq!(
                view.status_color(&theme),
                Some(theme.status_colors.color(status))
            );
        }

        let cleared: AvatarView<(), ()> = avatar("AB").status(None);
        assert!(cleared.status_color(&theme).is_none());
    }
}
