//! Themed text input view.

use std::{marker::PhantomData, sync::Arc};

use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, TextStyle, TextTheme, TextVariant,
        ThemeData, focus_ring, resolve_component,
    },
    widgets::{TextInput as ThemedTextInput, TextInputColors, TextInputStateColors},
};
use xilem::{
    Pod, TextAlign, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        core::{ArcStr, NewWidget, PropertySet},
        layout::Length,
        parley::{LineHeight, StyleProperty},
        properties::{
            Background, BorderColor, BorderWidth, CaretColor, ContentColor, CornerRadius, Padding,
            PlaceholderColor, SelectionColor,
        },
        widgets::{self, TextAction},
    },
};

/// The theme of [`TextInputView`]s.
///
/// A `TextInputTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one input with [`TextInputView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct TextInputTheme {
    /// Background and border colors for each interaction state.
    pub colors: TextInputStateColors,
    /// Typography of the entered text. The color is also used for the text
    /// content.
    pub text_style: TextStyle,
    /// Color of the placeholder shown while the field is empty.
    pub placeholder_color: Color,
    /// Color of the insertion caret.
    pub caret_color: Color,
    /// Color of selected text.
    pub selection_color: Color,
    /// Corner radius of the field background and border.
    pub corner_radius: Length,
    /// Border width.
    pub border_width: Length,
    /// Minimum height of the field.
    pub min_height: Length,
    /// Padding between the border and the text.
    pub padding: Padding,
}

impl TextInputTheme {
    /// Derives input colors, typography and metrics from a color scheme.
    ///
    /// The field uses a `surface_container_high` background with an `outline`
    /// border. The border becomes `on_surface_variant` on hover and `primary`
    /// on focus. Error and disabled states use their respective semantic
    /// roles.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let background = scheme.surface_container_high;
        let text_style = TextTheme::from_color_scheme(scheme).style(TextVariant::BodyLarge);

        Self {
            colors: TextInputStateColors::new(
                TextInputColors::new(background, scheme.outline),
                TextInputColors::new(background, scheme.on_surface_variant),
                TextInputColors::new(background, scheme.primary),
                TextInputColors::new(scheme.error_container, scheme.error),
                TextInputColors::new(scheme.surface_container, scheme.outline_variant),
            ),
            text_style,
            placeholder_color: scheme.on_surface_variant,
            caret_color: scheme.primary,
            selection_color: scheme.primary_container,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            min_height: Length::px(text_style.line_height as f64 + 16.0),
            padding: Padding::from_vh(Length::px(8.0), Length::px(12.0)),
        }
    }

    /// Derives input colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut input = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        input.text_style = data.text_style(TextVariant::BodyLarge);
        input.corner_radius = Length::px(data.radius().md);
        input.padding = Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md));
        input.min_height = Length::px(input.text_style.line_height as f64 + 2.0 * spacing.sm);
        input
    }
}

impl Default for TextInputTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for TextInputTheme {}

impl ComponentTheme for TextInputTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        TextInputTheme::from_theme_data(data)
    }
}

type TextInputCallback<State, Action> = Arc<dyn Fn(&mut State, String) -> Action + Send + Sync>;

/// Creates a themed single-line text input whose content is `value`.
///
/// The current text must be stored in the app state and kept in sync with
/// [`TextInputView::on_change`]. The field renders with the active
/// [`TextInputTheme`] and supports placeholder, disabled and error states.
pub fn text_input<State: 'static, Action: 'static>(
    value: impl Into<String>,
) -> TextInputView<State, Action> {
    TextInputView {
        value: value.into(),
        on_change: None,
        on_enter: None,
        on_cancel: None,
        placeholder: ArcStr::default(),
        disabled: false,
        error: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`text_input`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct TextInputView<State: 'static, Action: 'static> {
    value: String,
    on_change: Option<TextInputCallback<State, Action>>,
    on_enter: Option<TextInputCallback<State, Action>>,
    on_cancel: Option<TextInputCallback<State, Action>>,
    placeholder: ArcStr,
    disabled: bool,
    error: bool,
    theme: Option<TextInputTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> TextInputView<State, Action> {
    /// Sets the callback invoked with the new text whenever it changes.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, String) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets the callback invoked with the current text when Enter is pressed.
    pub fn on_enter(
        mut self,
        on_enter: impl Fn(&mut State, String) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_enter = Some(Arc::new(on_enter));
        self
    }

    /// Sets the callback invoked with the current text when Escape is pressed.
    pub fn on_cancel(
        mut self,
        on_cancel: impl Fn(&mut State, String) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_cancel = Some(Arc::new(on_cancel));
        self
    }

    /// Sets the placeholder shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<ArcStr>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets whether the field is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether the field is in an error state.
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `TextInputTheme` provided in the
    /// environment and over the input theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: TextInputTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> TextInputTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn text_area(&self, style: TextStyle) -> widgets::TextArea<true> {
        widgets::TextArea::new_editable(&self.value)
            .with_text_alignment(TextAlign::Start)
            .with_style(StyleProperty::FontSize(style.font_size))
            .with_style(StyleProperty::FontWeight(style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(style.letter_spacing))
    }

    fn initial_colors(&self, theme: &TextInputTheme) -> TextInputColors {
        if self.disabled {
            theme.colors.disabled
        } else if self.error {
            theme.colors.error
        } else {
            theme.colors.normal
        }
    }
}

/// The resolved theme retained by a [`TextInputView`] between rebuilds.
pub struct TextInputViewState {
    theme: TextInputTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for TextInputView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for TextInputView<State, Action>
{
    type Element = Pod<ThemedTextInput>;
    type ViewState = TextInputViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let initial = self.initial_colors(&theme);

        let text_area = self.text_area(theme.text_style);
        let mut text_props = PropertySet::new();
        text_props.insert(ContentColor::new(theme.text_style.color));

        let input =
            widgets::TextInput::from_text_area(NewWidget::new(text_area).with_props(text_props))
                .with_text_alignment(TextAlign::Start)
                .with_clip(true)
                .with_placeholder(self.placeholder.clone());

        let mut props = PropertySet::new();
        props.insert(BorderWidth {
            width: theme.border_width,
        });
        props.insert(CornerRadius {
            radius: theme.corner_radius,
        });
        props.insert(theme.padding);
        props.insert(CaretColor {
            color: theme.caret_color,
        });
        props.insert(SelectionColor {
            color: theme.selection_color,
        });
        props.insert(PlaceholderColor::new(theme.placeholder_color));
        props.insert(Background::Color(initial.background));
        props.insert(BorderColor {
            color: initial.border,
        });

        // Ensure that the actions from the inner TextArea are routed here.
        let area_id = input.area_pod().id();
        ctx.record_action_source(area_id);

        let widget = ThemedTextInput::new(NewWidget::new(input).with_props(props), theme.colors)
            .disabled(self.disabled)
            .error(self.error)
            .metrics(theme.corner_radius, theme.min_height)
            .focus_ring(focus_ring);

        let mut pod = ctx.create_pod(widget);
        pod.new_widget.options.disabled = self.disabled;
        (pod, TextInputViewState { theme, focus_ring })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let previous_theme = view_state.theme.clone();
        let theme_changed = theme != previous_theme;

        if theme.colors != previous_theme.colors {
            ThemedTextInput::set_state_colors(&mut element, theme.colors);
        }
        if self.error != prev.error {
            ThemedTextInput::set_error(&mut element, self.error);
        }
        if self.disabled != prev.disabled {
            ThemedTextInput::set_disabled(&mut element, self.disabled);
        }
        if (theme.corner_radius, theme.min_height)
            != (previous_theme.corner_radius, previous_theme.min_height)
        {
            ThemedTextInput::set_metrics(&mut element, theme.corner_radius, theme.min_height);
        }
        if focus_ring != view_state.focus_ring {
            ThemedTextInput::set_focus_ring(&mut element, focus_ring);
        }
        if self.placeholder != prev.placeholder {
            let mut input = ThemedTextInput::input_mut(&mut element);
            widgets::TextInput::set_placeholder(&mut input, self.placeholder.clone());
        }

        if theme_changed {
            let mut input = ThemedTextInput::input_mut(&mut element);
            if theme.border_width != previous_theme.border_width {
                input.insert_prop(BorderWidth {
                    width: theme.border_width,
                });
            }
            if theme.corner_radius != previous_theme.corner_radius {
                input.insert_prop(CornerRadius {
                    radius: theme.corner_radius,
                });
            }
            if theme.padding != previous_theme.padding {
                input.insert_prop(theme.padding);
            }
            if theme.caret_color != previous_theme.caret_color {
                input.insert_prop(CaretColor {
                    color: theme.caret_color,
                });
            }
            if theme.selection_color != previous_theme.selection_color {
                input.insert_prop(SelectionColor {
                    color: theme.selection_color,
                });
            }
            if theme.placeholder_color != previous_theme.placeholder_color {
                input.insert_prop(PlaceholderColor::new(theme.placeholder_color));
            }
        }

        let mut input = ThemedTextInput::input_mut(&mut element);
        let mut text_area = widgets::TextInput::text_mut(&mut input);

        // Compare against the element's current text instead of the previous
        // prop value so edits already written back to the app state are not
        // reset during rebuilds.
        if text_area.widget.text() != self.value.as_str() {
            widgets::TextArea::reset_text(&mut text_area, &self.value);
        }

        if theme.text_style != previous_theme.text_style {
            if theme.text_style.color != previous_theme.text_style.color {
                text_area.insert_prop(ContentColor::new(theme.text_style.color));
            }
            if theme.text_style.font_size != previous_theme.text_style.font_size {
                widgets::TextArea::insert_style(
                    &mut text_area,
                    StyleProperty::FontSize(theme.text_style.font_size),
                );
            }
            if theme.text_style.font_weight != previous_theme.text_style.font_weight {
                widgets::TextArea::insert_style(
                    &mut text_area,
                    StyleProperty::FontWeight(theme.text_style.font_weight),
                );
            }
            if theme.text_style.line_height != previous_theme.text_style.line_height {
                widgets::TextArea::insert_style(
                    &mut text_area,
                    StyleProperty::LineHeight(LineHeight::Absolute(theme.text_style.line_height)),
                );
            }
            if theme.text_style.letter_spacing != previous_theme.text_style.letter_spacing {
                widgets::TextArea::insert_style(
                    &mut text_area,
                    StyleProperty::LetterSpacing(theme.text_style.letter_spacing),
                );
            }
        }

        view_state.theme = theme;
        view_state.focus_ring = focus_ring;
    }

    fn teardown(
        &self,
        _view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        _view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        debug_assert!(
            message.remaining_path().is_empty(),
            "id path should be empty in TextInputView::message"
        );

        match message.take_message::<TextAction>() {
            Some(action) => match *action {
                TextAction::Changed(text) => match &self.on_change {
                    Some(on_change) => MessageResult::Action(on_change(app_state, text)),
                    None => MessageResult::Nop,
                },
                TextAction::Entered(text) => match &self.on_enter {
                    Some(on_enter) => MessageResult::Action(on_enter(app_state, text)),
                    None => MessageResult::Nop,
                },
                TextAction::Cancelled => match &self.on_cancel {
                    Some(on_cancel) => {
                        MessageResult::Action(on_cancel(app_state, self.value.clone()))
                    }
                    None => MessageResult::Nop,
                },
            },
            None => MessageResult::Stale,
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
        let theme = TextInputTheme::default();
        assert_eq!(
            theme.colors.normal.background,
            scheme.surface_container_high
        );
        assert_eq!(theme.colors.normal.border, scheme.outline);
        assert_eq!(theme.colors.hovered.border, scheme.on_surface_variant);
        assert_eq!(theme.colors.focused.border, scheme.primary);
        assert_eq!(theme.colors.error.background, scheme.error_container);
        assert_eq!(theme.colors.error.border, scheme.error);
        assert_eq!(theme.colors.disabled.border, scheme.outline_variant);
        assert_eq!(theme.caret_color, scheme.primary);
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_type() {
        let data = ThemeData::dark();
        let theme = TextInputTheme::from_theme_data(&data);
        assert_eq!(theme.text_style, data.text_style(TextVariant::BodyLarge));
        assert_eq!(
            theme.colors.normal.background,
            data.color(ColorRole::SurfaceContainerHigh)
        );
        assert_eq!(theme.colors.focused.border, data.color(ColorRole::Primary));
        assert_eq!(theme.corner_radius, Length::px(data.radius().md));
        assert_eq!(
            theme.padding,
            Padding::from_vh(Length::px(data.spacing().sm), Length::px(data.spacing().md))
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<TextInputTheme>();
        assert_eq!(theme.colors.normal.border, data.color(ColorRole::Outline));
        assert_eq!(theme.colors.error.border, data.color(ColorRole::Error));
    }
}
