use crate::theme::{
    Color, ColorRole, ColorScheme, TextStyle, TextTheme, TextVariant, ThemeData, current_theme,
};

use xilem::{
    Pod, TextAlign, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        core::{ArcStr, PropertySet, StyleProperty},
        parley::LineHeight,
        properties::{ContentColor, LineBreaking},
        widgets::Label,
    },
};

/// Creates a [`TextView`] styled from the current [`TextTheme`].
///
/// The text wraps at word boundaries and uses [`TextVariant::BodyMedium`] by
/// default. Use [`TextView::variant`] to select another role from the type
/// scale, and [`TextView::color`] to override the role's color.
pub fn text(text: impl Into<ArcStr>) -> TextView {
    TextView::new(text)
}

/// A per-instance [`TextView`] theme override.
///
/// This is accepted by [`TextView::theme`]. Passing a [`TextTheme`] replaces
/// the type scale while still allowing [`TextView::variant`] to select a role.
/// Passing a [`TextStyle`] sets the complete style directly and bypasses the
/// type scale.
#[derive(Clone, Debug, PartialEq)]
pub enum TextViewTheme {
    /// Replaces the type scale used by [`TextView::variant`].
    Scale(Box<TextTheme>),
    /// Sets an exact style, ignoring the active [`TextVariant`].
    Style(TextStyle),
}

impl From<TextTheme> for TextViewTheme {
    fn from(theme: TextTheme) -> Self {
        Self::Scale(Box::new(theme))
    }
}

impl From<TextStyle> for TextViewTheme {
    fn from(style: TextStyle) -> Self {
        Self::Style(style)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ColorOverride {
    Fixed(Color),
    Role(ColorRole),
}

/// A text view styled by the active `ThemeData`.
///
/// The resolved [`TextStyle`] is stored in the view state and compared in
/// [`View::rebuild`], so changing the theme in a [`ThemeStore`] updates the
/// label even when the text, variant, and alignment did not change.
///
/// [`ThemeStore`]: crate::theme::ThemeStore
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct TextView {
    text: ArcStr,
    variant: TextVariant,
    color: Option<ColorOverride>,
    theme: Option<TextViewTheme>,
    text_alignment: TextAlign,
}

impl TextView {
    /// Creates a text view with the default [`TextVariant::BodyMedium`].
    pub fn new(text: impl Into<ArcStr>) -> Self {
        Self {
            text: text.into(),
            variant: TextVariant::default(),
            color: None,
            theme: None,
            text_alignment: TextAlign::default(),
        }
    }

    /// Sets the type-scale role of this text.
    pub fn variant(mut self, variant: TextVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Overrides the theme for this text instance.
    ///
    /// Pass a [`TextTheme`] to replace the type scale while still selecting a
    /// role with [`variant`](Self::variant), or pass a [`TextStyle`] to set the
    /// complete style and bypass the type scale entirely. This takes precedence
    /// over the shared theme in the environment.
    ///
    /// A per-instance [`color`](Self::color) override is still applied on top
    /// of the chosen style.
    pub fn theme(mut self, theme: impl Into<TextViewTheme>) -> Self {
        self.theme = Some(theme.into());
        self
    }

    /// Overrides the color derived from the active theme.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(ColorOverride::Fixed(color));
        self
    }

    /// Overrides the text color with a semantic role from the active
    /// [`ColorScheme`].
    ///
    /// For example, `ColorRole::Primary`, `ColorRole::Secondary`, or
    /// `ColorRole::Error`. When no theme is provided, the default
    /// [`ColorScheme`] is used.
    pub fn color_role(mut self, role: ColorRole) -> Self {
        self.color = Some(ColorOverride::Role(role));
        self
    }

    /// Sets the text alignment.
    pub fn text_alignment(mut self, text_alignment: TextAlign) -> Self {
        self.text_alignment = text_alignment;
        self
    }

    fn resolve_style(&self, ctx: &mut ViewCtx) -> TextStyle {
        let global_theme = current_theme(ctx);
        self.resolve_style_with(global_theme.as_deref())
    }

    fn resolve_style_with(&self, global_theme: Option<&ThemeData>) -> TextStyle {
        let mut style = match &self.theme {
            Some(TextViewTheme::Scale(theme)) => theme.style(self.variant),
            Some(TextViewTheme::Style(style)) => *style,
            None => global_theme
                .map(|theme| theme.text_style(self.variant))
                .unwrap_or_else(|| TextTheme::default().style(self.variant)),
        };

        if let Some(color) = self.color {
            style.color = match color {
                ColorOverride::Fixed(color) => color,
                ColorOverride::Role(role) => global_theme
                    .map(|theme| theme.color(role))
                    .unwrap_or_else(|| ColorScheme::default().color(role)),
            };
        }

        style
    }
}

impl ViewMarker for TextView {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for TextView {
    type Element = Pod<Label>;
    type ViewState = TextStyle;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let style = self.resolve_style(ctx);
        let label = Label::new(self.text.clone())
            .with_text_alignment(self.text_alignment)
            .with_style(StyleProperty::FontSize(style.font_size))
            .with_style(StyleProperty::FontWeight(style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(style.letter_spacing));

        let props = PropertySet::new()
            .with(LineBreaking::WordWrap)
            .with(ContentColor::new(style.color));

        (Pod::new_with_props(label, props), style)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) {
        let style = self.resolve_style(ctx);

        if prev.text != self.text {
            Label::set_text(&mut element, self.text.clone());
        }
        if prev.text_alignment != self.text_alignment {
            Label::set_text_alignment(&mut element, self.text_alignment);
        }

        if *view_state != style {
            Label::insert_style(&mut element, StyleProperty::FontSize(style.font_size));
            Label::insert_style(&mut element, StyleProperty::FontWeight(style.font_weight));
            Label::insert_style(
                &mut element,
                StyleProperty::LineHeight(LineHeight::Absolute(style.line_height)),
            );
            Label::insert_style(
                &mut element,
                StyleProperty::LetterSpacing(style.letter_spacing),
            );
            element.insert_prop(ContentColor::new(style.color));
            *view_state = style;
        }
    }

    fn teardown(
        &self,
        _view_state: &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        _element: Mut<'_, Self::Element>,
    ) {
    }

    fn message(
        &self,
        _view_state: &mut Self::ViewState,
        _message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) -> MessageResult<Action> {
        MessageResult::Nop
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::FontWeight;

    fn custom_style() -> TextStyle {
        TextStyle {
            font_size: 20.0,
            font_weight: FontWeight::BOLD,
            line_height: 28.0,
            letter_spacing: 1.0,
            color: Color::from_rgb8(1, 2, 3),
        }
    }

    #[test]
    fn explicit_text_style_bypasses_variant_and_global_theme() {
        let view = TextView::new("hello")
            .variant(TextVariant::DisplayLarge)
            .theme(custom_style());

        assert_eq!(
            view.resolve_style_with(Some(&ThemeData::dark())),
            custom_style()
        );
    }

    #[test]
    fn explicit_color_overrides_explicit_style_color() {
        let override_color = Color::from_rgb8(9, 8, 7);
        let view = TextView::new("hello")
            .theme(custom_style())
            .color(override_color);

        let style = view.resolve_style_with(None);
        assert_eq!(style.color, override_color);
        assert_eq!(style.font_size, custom_style().font_size);
    }

    #[test]
    fn color_role_uses_active_color_scheme() {
        let global = ThemeData::dark();
        let view = TextView::new("hello").color_role(ColorRole::Secondary);

        assert_eq!(
            view.resolve_style_with(Some(&global)).color,
            global.color(ColorRole::Secondary)
        );
    }

    #[test]
    fn color_role_falls_back_to_default_scheme() {
        let view = TextView::new("hello").color_role(ColorRole::Primary);

        assert_eq!(
            view.resolve_style_with(None).color,
            ColorScheme::default().color(ColorRole::Primary)
        );
    }

    #[test]
    fn explicit_text_theme_uses_variant_selection() {
        let custom_theme = TextTheme {
            body_medium: custom_style(),
            ..TextTheme::default()
        };
        let view = TextView::new("hello").theme(custom_theme);

        assert_eq!(
            view.resolve_style_with(Some(&ThemeData::dark())),
            custom_style()
        );
    }

    #[test]
    fn global_theme_is_used_without_override() {
        let global = ThemeData::dark();
        let view = TextView::new("hello").variant(TextVariant::HeadlineSmall);

        assert_eq!(
            view.resolve_style_with(Some(&global)),
            global.text_style(TextVariant::HeadlineSmall)
        );
    }

    #[test]
    fn default_text_theme_is_fallback_without_global() {
        let view = TextView::new("hello").variant(TextVariant::BodySmall);

        assert_eq!(
            view.resolve_style_with(None),
            TextTheme::default().style(TextVariant::BodySmall)
        );
    }
}
