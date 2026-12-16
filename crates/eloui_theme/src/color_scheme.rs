//! Semantic color roles used by all `eloui` widgets.

use xilem::Color;

use crate::palette as colors;

/// Whether a color scheme is intended for a light or dark interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brightness {
    /// Bright surfaces with dark content.
    #[default]
    Light,
    /// Dark surfaces with light content.
    Dark,
}

/// A semantic color scheme.
///
/// Components should consume these roles instead of raw palette colors.
/// The names are inspired by Material Design 3, but the set is intentionally
/// ours: roles such as [`success`](Self::success) and
/// [`warning`](Self::warning) are first-class here.
///
/// A scheme can be built manually:
///
/// ```
/// use eloui_theme::{ColorScheme, palette};
///
/// let scheme = ColorScheme {
///     primary: palette::PURPLE_600,
///     ..ColorScheme::default()
/// };
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct ColorScheme {
    /// Whether this is a light or dark scheme.
    pub brightness: Brightness,

    /// The main accent color, used for primary actions.
    pub primary: Color,
    /// Content drawn on top of [`primary`](Self::primary).
    pub on_primary: Color,
    /// A softer container color for primary content.
    pub primary_container: Color,
    /// Content drawn on top of [`primary_container`](Self::primary_container).
    pub on_primary_container: Color,

    /// A secondary accent color for less prominent actions.
    pub secondary: Color,
    /// Content drawn on top of [`secondary`](Self::secondary).
    pub on_secondary: Color,
    /// A softer container color for secondary content.
    pub secondary_container: Color,
    /// Content drawn on top of [`secondary_container`](Self::secondary_container).
    pub on_secondary_container: Color,

    /// A contrasting accent color.
    pub tertiary: Color,
    /// Content drawn on top of [`tertiary`](Self::tertiary).
    pub on_tertiary: Color,
    /// A softer container color for tertiary content.
    pub tertiary_container: Color,
    /// Content drawn on top of [`tertiary_container`](Self::tertiary_container).
    pub on_tertiary_container: Color,

    /// The color used for successful states and actions.
    pub success: Color,
    /// Content drawn on top of [`success`](Self::success).
    pub on_success: Color,
    /// A softer container color for success content.
    pub success_container: Color,
    /// Content drawn on top of [`success_container`](Self::success_container).
    pub on_success_container: Color,

    /// The color used for warning states and actions.
    pub warning: Color,
    /// Content drawn on top of [`warning`](Self::warning).
    pub on_warning: Color,
    /// A softer container color for warning content.
    pub warning_container: Color,
    /// Content drawn on top of [`warning_container`](Self::warning_container).
    pub on_warning_container: Color,

    /// The color used for errors and destructive actions.
    pub error: Color,
    /// Content drawn on top of [`error`](Self::error).
    pub on_error: Color,
    /// A softer container color for error content.
    pub error_container: Color,
    /// Content drawn on top of [`error_container`](Self::error_container).
    pub on_error_container: Color,

    /// The default background color of screens and large areas.
    pub surface: Color,
    /// The default content color on [`surface`](Self::surface).
    pub on_surface: Color,
    /// An alternate surface color for filled areas.
    pub surface_variant: Color,
    /// Content drawn on top of [`surface_variant`](Self::surface_variant).
    pub on_surface_variant: Color,

    /// The lowest-emphasis surface container.
    pub surface_container_lowest: Color,
    /// A low-emphasis surface container.
    pub surface_container_low: Color,
    /// A medium-emphasis surface container.
    pub surface_container: Color,
    /// A high-emphasis surface container.
    pub surface_container_high: Color,
    /// The highest-emphasis surface container.
    pub surface_container_highest: Color,

    /// The color used for borders and dividers.
    pub outline: Color,
    /// A subtler border/divider color.
    pub outline_variant: Color,

    /// The color of drop shadows.
    pub shadow: Color,
    /// The color of modal scrims.
    pub scrim: Color,

    /// An inverted surface, useful for snackbars and tooltips.
    pub inverse_surface: Color,
    /// Content drawn on top of [`inverse_surface`](Self::inverse_surface).
    pub inverse_on_surface: Color,
    /// The primary color as used on an inverse surface.
    pub inverse_primary: Color,
}

macro_rules! define_color_roles {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $field:ident,
    )+) => {
        /// A semantic color role in a [`ColorScheme`].
        ///
        /// Roles mirror the tokens used by theme systems such as Material 3
        /// and daisyUI: a base role (`Primary`), its foreground
        /// (`OnPrimary`), and container variants (`PrimaryContainer`).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum ColorRole {
            $(
                $(#[$doc])*
                $variant,
            )+
        }

        impl ColorScheme {
            /// Returns the color assigned to `role`.
            pub fn color(&self, role: ColorRole) -> Color {
                match role {
                    $(ColorRole::$variant => self.$field,)+
                }
            }

            fn color_mut(&mut self, role: ColorRole) -> &mut Color {
                match role {
                    $(ColorRole::$variant => &mut self.$field,)+
                }
            }
        }
    };
}

define_color_roles! {
    /// Main accent color used for primary actions.
    Primary => primary,
    /// Content drawn on top of [`ColorRole::Primary`].
    OnPrimary => on_primary,
    /// A softer container color for primary content.
    PrimaryContainer => primary_container,
    /// Content drawn on top of [`ColorRole::PrimaryContainer`].
    OnPrimaryContainer => on_primary_container,
    /// Secondary accent color for less prominent actions.
    Secondary => secondary,
    /// Content drawn on top of [`ColorRole::Secondary`].
    OnSecondary => on_secondary,
    /// A softer container color for secondary content.
    SecondaryContainer => secondary_container,
    /// Content drawn on top of [`ColorRole::SecondaryContainer`].
    OnSecondaryContainer => on_secondary_container,
    /// Contrasting accent color.
    Tertiary => tertiary,
    /// Content drawn on top of [`ColorRole::Tertiary`].
    OnTertiary => on_tertiary,
    /// A softer container color for tertiary content.
    TertiaryContainer => tertiary_container,
    /// Content drawn on top of [`ColorRole::TertiaryContainer`].
    OnTertiaryContainer => on_tertiary_container,
    /// Color used for successful states and actions.
    Success => success,
    /// Content drawn on top of [`ColorRole::Success`].
    OnSuccess => on_success,
    /// A softer container color for success content.
    SuccessContainer => success_container,
    /// Content drawn on top of [`ColorRole::SuccessContainer`].
    OnSuccessContainer => on_success_container,
    /// Color used for warning states and actions.
    Warning => warning,
    /// Content drawn on top of [`ColorRole::Warning`].
    OnWarning => on_warning,
    /// A softer container color for warning content.
    WarningContainer => warning_container,
    /// Content drawn on top of [`ColorRole::WarningContainer`].
    OnWarningContainer => on_warning_container,
    /// Color used for errors and destructive actions.
    Error => error,
    /// Content drawn on top of [`ColorRole::Error`].
    OnError => on_error,
    /// A softer container color for error content.
    ErrorContainer => error_container,
    /// Content drawn on top of [`ColorRole::ErrorContainer`].
    OnErrorContainer => on_error_container,
    /// Default background color of screens and large areas.
    Surface => surface,
    /// Default content color on [`ColorRole::Surface`].
    OnSurface => on_surface,
    /// Alternate surface color for filled areas.
    SurfaceVariant => surface_variant,
    /// Content drawn on top of [`ColorRole::SurfaceVariant`].
    OnSurfaceVariant => on_surface_variant,
    /// Lowest-emphasis surface container.
    SurfaceContainerLowest => surface_container_lowest,
    /// Low-emphasis surface container.
    SurfaceContainerLow => surface_container_low,
    /// Medium-emphasis surface container.
    SurfaceContainer => surface_container,
    /// High-emphasis surface container.
    SurfaceContainerHigh => surface_container_high,
    /// Highest-emphasis surface container.
    SurfaceContainerHighest => surface_container_highest,
    /// Color used for borders and dividers.
    Outline => outline,
    /// Subtler border and divider color.
    OutlineVariant => outline_variant,
    /// Drop shadow color.
    Shadow => shadow,
    /// Modal scrim color.
    Scrim => scrim,
    /// Inverted surface color, useful for snackbars and tooltips.
    InverseSurface => inverse_surface,
    /// Content drawn on top of [`ColorRole::InverseSurface`].
    InverseOnSurface => inverse_on_surface,
    /// Primary color used on an inverse surface.
    InversePrimary => inverse_primary,
}

impl ColorScheme {
    /// Returns a copy of this scheme with one semantic color role replaced.
    ///
    /// This is the color-scheme equivalent of a `copyWith` call. Other roles,
    /// including paired `on_*` or `*_container` roles, are left unchanged.
    ///
    /// ```
    /// use eloui_theme::{ColorRole, ColorScheme, palette};
    ///
    /// let scheme =
    ///     ColorScheme::default().with_color(ColorRole::Primary, palette::PURPLE_600);
    /// assert_eq!(scheme.color(ColorRole::Primary), palette::PURPLE_600);
    /// ```
    pub fn with_color(mut self, role: ColorRole, color: Color) -> Self {
        *self.color_mut(role) = color;
        self
    }
}

impl ColorScheme {
    /// Creates the default light color scheme.
    pub fn light() -> Self {
        Self::default()
    }

    /// Creates a dark color scheme.
    pub fn dark() -> Self {
        Self {
            brightness: Brightness::Dark,

            primary: colors::BLUE_400,
            on_primary: colors::NEUTRAL_900,
            primary_container: colors::BLUE_900,
            on_primary_container: colors::BLUE_100,

            secondary: colors::NEUTRAL_400,
            on_secondary: colors::NEUTRAL_900,
            secondary_container: colors::NEUTRAL_800,
            on_secondary_container: colors::NEUTRAL_100,

            tertiary: colors::PURPLE_400,
            on_tertiary: colors::NEUTRAL_900,
            tertiary_container: colors::PURPLE_900,
            on_tertiary_container: colors::PURPLE_100,

            success: colors::GREEN_400,
            on_success: colors::NEUTRAL_900,
            success_container: colors::GREEN_900,
            on_success_container: colors::GREEN_100,

            warning: colors::AMBER_400,
            on_warning: colors::NEUTRAL_900,
            warning_container: colors::AMBER_900,
            on_warning_container: colors::AMBER_100,

            error: colors::RED_400,
            on_error: colors::NEUTRAL_900,
            error_container: colors::RED_900,
            on_error_container: colors::RED_100,

            surface: colors::NEUTRAL_950,
            on_surface: colors::NEUTRAL_50,
            surface_variant: colors::NEUTRAL_800,
            on_surface_variant: colors::NEUTRAL_400,

            surface_container_lowest: colors::NEUTRAL_950,
            surface_container_low: colors::NEUTRAL_900,
            surface_container: colors::NEUTRAL_800,
            surface_container_high: colors::NEUTRAL_700,
            surface_container_highest: colors::NEUTRAL_600,

            outline: colors::NEUTRAL_600,
            outline_variant: colors::NEUTRAL_700,

            shadow: colors::BLACK,
            scrim: colors::BLACK,

            inverse_surface: colors::NEUTRAL_50,
            inverse_on_surface: colors::NEUTRAL_900,
            inverse_primary: colors::BLUE_700,
        }
    }

    /// Returns `true` when this is a dark scheme.
    pub fn is_dark(&self) -> bool {
        self.brightness == Brightness::Dark
    }
}

impl Default for ColorScheme {
    fn default() -> Self {
        Self {
            brightness: Brightness::Light,

            primary: colors::BLUE_600,
            on_primary: colors::WHITE,
            primary_container: colors::BLUE_100,
            on_primary_container: colors::BLUE_900,

            secondary: colors::NEUTRAL_600,
            on_secondary: colors::WHITE,
            secondary_container: colors::NEUTRAL_100,
            on_secondary_container: colors::NEUTRAL_900,

            tertiary: colors::PURPLE_500,
            on_tertiary: colors::WHITE,
            tertiary_container: colors::PURPLE_100,
            on_tertiary_container: colors::PURPLE_900,

            success: colors::GREEN_600,
            on_success: colors::WHITE,
            success_container: colors::GREEN_100,
            on_success_container: colors::GREEN_900,

            warning: colors::AMBER_500,
            on_warning: colors::AMBER_950,
            warning_container: colors::AMBER_100,
            on_warning_container: colors::AMBER_900,

            error: colors::RED_600,
            on_error: colors::WHITE,
            error_container: colors::RED_100,
            on_error_container: colors::RED_900,

            surface: colors::WHITE,
            on_surface: colors::NEUTRAL_900,
            surface_variant: colors::NEUTRAL_100,
            on_surface_variant: colors::NEUTRAL_600,

            surface_container_lowest: colors::WHITE,
            surface_container_low: colors::NEUTRAL_50,
            surface_container: colors::NEUTRAL_100,
            surface_container_high: colors::NEUTRAL_200,
            surface_container_highest: colors::NEUTRAL_300,

            outline: colors::NEUTRAL_300,
            outline_variant: colors::NEUTRAL_200,

            shadow: colors::BLACK,
            scrim: colors::BLACK,

            inverse_surface: colors::NEUTRAL_900,
            inverse_on_surface: colors::NEUTRAL_50,
            inverse_primary: colors::BLUE_300,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color) -> f32 {
        let [r, g, b, _] = color.components;
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    #[test]
    fn light_scheme_has_bright_surfaces() {
        let scheme = ColorScheme::light();
        assert!(luminance(scheme.surface) > 0.8);
        assert!(luminance(scheme.on_surface) < 0.3);
        assert!(!scheme.is_dark());
    }

    #[test]
    fn dark_scheme_has_dark_surfaces() {
        let scheme = ColorScheme::dark();
        assert!(luminance(scheme.surface) < 0.3);
        assert!(luminance(scheme.on_surface) > 0.7);
        assert!(scheme.is_dark());
    }

    #[test]
    fn color_role_reads_the_matching_field() {
        let scheme = ColorScheme::dark();
        assert_eq!(scheme.color(ColorRole::Primary), scheme.primary);
        assert_eq!(scheme.color(ColorRole::Secondary), scheme.secondary);
        assert_eq!(
            scheme.color(ColorRole::OnErrorContainer),
            scheme.on_error_container
        );
        assert_eq!(
            scheme.color(ColorRole::InversePrimary),
            scheme.inverse_primary
        );
    }

    #[test]
    fn with_color_replaces_only_one_role() {
        let base = ColorScheme::default();
        let custom = base
            .clone()
            .with_color(ColorRole::Secondary, crate::palette::PURPLE_600);

        assert_eq!(
            custom.color(ColorRole::Secondary),
            crate::palette::PURPLE_600
        );
        assert_eq!(custom.color(ColorRole::Primary), base.primary);
        assert_eq!(custom.color(ColorRole::OnSecondary), base.on_secondary);
    }
}
