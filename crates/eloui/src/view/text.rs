use crate::theme::{Color, TextStyle, TextTheme, TextVariant, current_theme};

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
    color: Option<Color>,
    text_alignment: TextAlign,
}

impl TextView {
    /// Creates a text view with the default [`TextVariant::BodyMedium`].
    pub fn new(text: impl Into<ArcStr>) -> Self {
        Self {
            text: text.into(),
            variant: TextVariant::default(),
            color: None,
            text_alignment: TextAlign::default(),
        }
    }

    /// Sets the type-scale role of this text.
    pub fn variant(mut self, variant: TextVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Overrides the color derived from the active theme.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the text alignment.
    pub fn text_alignment(mut self, text_alignment: TextAlign) -> Self {
        self.text_alignment = text_alignment;
        self
    }

    fn resolve_style(&self, ctx: &mut ViewCtx) -> TextStyle {
        let mut style = current_theme(ctx)
            .map(|theme| theme.text_style(self.variant))
            .unwrap_or_else(|| TextTheme::default().style(self.variant));

        if let Some(color) = self.color {
            style.color = color;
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
