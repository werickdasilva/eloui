//! Themed multiline text area view.

use std::{marker::PhantomData, sync::Arc};

use crate::{
    theme::{
        Color, ColorRole, ColorScheme, ComponentTheme, FocusRing, Spacing, TextStyle, TextTheme,
        TextVariant, ThemeData, focus_ring, resolve_component,
    },
    widgets::{
        ReadOnlyText, TextArea as ThemedTextArea, TextAreaColors, TextAreaStateColors,
    },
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

/// The theme of [`TextAreaView`]s.
///
/// A `TextAreaTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one text area with [`TextAreaView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct TextAreaTheme {
    /// Background and border colors for each interaction state.
    pub colors: TextAreaStateColors,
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
    /// Default minimum height of the field, roughly three lines of text.
    pub min_height: Length,
    /// Padding between the border and the field contents.
    pub padding: Padding,
    /// Typography of the helper or error text shown below the field.
    pub helper_text_style: TextStyle,
    /// Color of the helper text shown below the field.
    pub helper_color: Color,
    /// Color of the error text shown below the field in the error state.
    pub error_color: Color,
    /// Gap between the field and the helper text.
    pub helper_gap: Length,
}

impl TextAreaTheme {
    /// Derives text area colors, typography and metrics from a color scheme.
    ///
    /// The field uses a `surface_container_high` background with an `outline`
    /// border. The border becomes `on_surface_variant` on hover and `primary`
    /// on focus. Error and disabled states use their respective semantic
    /// roles.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let background = scheme.surface_container_high;
        let text_style = TextTheme::from_color_scheme(scheme).style(TextVariant::BodyLarge);
        let spacing = Spacing::default();
        let padding = Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md));

        Self {
            colors: TextAreaStateColors::new(
                TextAreaColors::new(background, scheme.outline),
                TextAreaColors::new(background, scheme.on_surface_variant),
                TextAreaColors::new(background, scheme.primary),
                TextAreaColors::new(scheme.error_container, scheme.error),
                TextAreaColors::new(scheme.surface_container, scheme.outline_variant),
            ),
            text_style,
            placeholder_color: scheme.on_surface_variant,
            caret_color: scheme.primary,
            selection_color: scheme.primary_container,
            corner_radius: Length::px(6.0),
            border_width: Length::px(1.0),
            min_height: Length::px(
                text_style.line_height as f64 * 3.0 + padding.top.get() + padding.bottom.get(),
            ),
            padding,
            helper_text_style: TextTheme::from_color_scheme(scheme).style(TextVariant::BodySmall),
            helper_color: scheme.on_surface_variant,
            error_color: scheme.error,
            helper_gap: Length::px(spacing.xs),
        }
    }

    /// Derives text area colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut area = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        area.text_style = data.text_style(TextVariant::BodyLarge);
        area.corner_radius = Length::px(data.radius().md);
        area.padding = Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md));
        area.min_height = Length::px(
            area.text_style.line_height as f64 * 3.0
                + area.padding.top.get()
                + area.padding.bottom.get(),
        );
        area.helper_text_style = data.text_style(TextVariant::BodySmall);
        area.helper_color = data.color(ColorRole::OnSurfaceVariant);
        area.error_color = data.color(ColorRole::Error);
        area.helper_gap = Length::px(spacing.xs);
        area
    }
}

impl Default for TextAreaTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for TextAreaTheme {}

impl ComponentTheme for TextAreaTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        TextAreaTheme::from_theme_data(data)
    }
}

type TextAreaCallback<State, Action> = Arc<dyn Fn(&mut State, String) -> Action + Send + Sync>;

/// Creates a themed multiline text area whose content is `value`.
///
/// The current text must be stored in the app state and kept in sync with
/// [`TextAreaView::on_change`]. The field renders with the active
/// [`TextAreaTheme`] and supports placeholder, optional rows, helper/error
/// text, disabled and read-only states. By default Enter inserts a newline;
/// use [`TextAreaView::submit_on_enter`] to make Enter submit and
/// Shift+Enter insert a newline instead.
pub fn text_area<State: 'static, Action: 'static>(
    value: impl Into<String>,
) -> TextAreaView<State, Action> {
    TextAreaView {
        value: value.into(),
        on_change: None,
        on_submit: None,
        on_cancel: None,
        placeholder: ArcStr::default(),
        disabled: false,
        read_only: false,
        error: false,
        helper_text: None,
        error_text: None,
        max_length: None,
        rows: None,
        submit_on_enter: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`text_area`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct TextAreaView<State: 'static, Action: 'static> {
    value: String,
    on_change: Option<TextAreaCallback<State, Action>>,
    on_submit: Option<TextAreaCallback<State, Action>>,
    on_cancel: Option<TextAreaCallback<State, Action>>,
    placeholder: ArcStr,
    disabled: bool,
    read_only: bool,
    error: bool,
    helper_text: Option<ArcStr>,
    error_text: Option<ArcStr>,
    max_length: Option<usize>,
    rows: Option<usize>,
    submit_on_enter: bool,
    theme: Option<TextAreaTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> TextAreaView<State, Action> {
    /// Sets the callback invoked with the new text whenever it changes.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, String) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets the callback invoked with the current text when the area is
    /// submitted with Enter.
    ///
    /// Enter only submits when [`submit_on_enter`](Self::submit_on_enter) is
    /// enabled.
    pub fn on_submit(
        mut self,
        on_submit: impl Fn(&mut State, String) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_submit = Some(Arc::new(on_submit));
        self
    }

    /// Alias for [`on_submit`](Self::on_submit).
    pub fn on_enter(
        self,
        on_enter: impl Fn(&mut State, String) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_submit(on_enter)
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

    /// Sets whether the field is read-only.
    ///
    /// A read-only field cannot be edited, but its text can still be selected
    /// and copied.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Sets whether the field is in an error state.
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    /// Sets the helper text shown below the field.
    ///
    /// The helper is hidden while the field is in the error state and an
    /// [`error_text`](Self::error_text) is set; otherwise it remains visible.
    pub fn helper_text(mut self, text: impl Into<ArcStr>) -> Self {
        self.helper_text = Some(text.into());
        self
    }

    /// Sets the error message shown below the field while [`error`](Self::error)
    /// is set.
    ///
    /// When no error text is configured, the [`helper_text`](Self::helper_text)
    /// remains visible in the error state.
    pub fn error_text(mut self, text: impl Into<ArcStr>) -> Self {
        self.error_text = Some(text.into());
        self
    }

    /// Sets the maximum number of characters the field accepts.
    ///
    /// The limit is counted in characters, not bytes, and only applies to
    /// text entered through editing; a `value` that is already longer is
    /// displayed in full until the next edit clamps it.
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Sets the minimum visible height of the field in lines.
    ///
    /// This overrides the theme's default `min_height`. The field still grows
    /// with its content when more lines are entered.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = Some(rows.max(1));
        self
    }

    /// Configures whether pressing Enter submits the area.
    ///
    /// When `false` (the default), Enter inserts a newline. When `true`,
    /// Enter invokes [`on_submit`](Self::on_submit) and Shift+Enter inserts a
    /// newline.
    pub fn submit_on_enter(mut self, submit_on_enter: bool) -> Self {
        self.submit_on_enter = submit_on_enter;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `TextAreaTheme` provided in the
    /// environment and over the text area theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: TextAreaTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> TextAreaTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn styled_area<const EDITABLE: bool>(
        area: widgets::TextArea<EDITABLE>,
        style: TextStyle,
    ) -> widgets::TextArea<EDITABLE> {
        area.with_text_alignment(TextAlign::Start)
            .with_word_wrap(true)
            .with_style(StyleProperty::FontSize(style.font_size))
            .with_style(StyleProperty::FontWeight(style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(style.letter_spacing))
    }

    fn editable_area(&self, style: TextStyle) -> widgets::TextArea<true> {
        let area = widgets::TextArea::new_editable(&self.value);
        Self::styled_area(area, style).with_insert_newline(if self.submit_on_enter {
            widgets::InsertNewline::OnShiftEnter
        } else {
            widgets::InsertNewline::OnEnter
        })
    }

    fn read_only_area(&self, style: TextStyle) -> widgets::TextArea<false> {
        Self::styled_area(widgets::TextArea::new_immutable(&self.value), style)
    }

    /// The helper text and color currently shown below the field.
    ///
    /// In the error state the error text takes precedence and is drawn with
    /// the error color; without one, the helper text remains visible.
    fn effective_helper(&self, theme: &TextAreaTheme) -> Option<(ArcStr, Color)> {
        if self.error
            && let Some(text) = &self.error_text
        {
            return Some((text.clone(), theme.error_color));
        }
        self.helper_text
            .as_ref()
            .map(|text| (text.clone(), theme.helper_color))
    }

    /// The field's minimum height after applying the optional [`rows`](Self::rows)
    /// override.
    fn effective_min_height(&self, theme: &TextAreaTheme) -> Length {
        match self.rows {
            Some(rows) => {
                let line_height = theme.text_style.line_height as f64 * rows as f64;
                let padding = theme.padding.top.get() + theme.padding.bottom.get();
                Length::px((line_height + padding).max(0.0))
            }
            None => theme.min_height,
        }
    }

    /// Builds the helper label shown below the field.
    fn helper_label(
        text: &ArcStr,
        color: Color,
        style: TextStyle,
    ) -> NewWidget<widgets::Label> {
        let mut props = PropertySet::new();
        props.insert(ContentColor::new(color));
        NewWidget::new(
            widgets::Label::new(text.clone())
                .with_text_alignment(TextAlign::Start)
                .with_style(StyleProperty::FontSize(style.font_size))
                .with_style(StyleProperty::FontWeight(style.font_weight))
                .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                    style.line_height,
                )))
                .with_style(StyleProperty::LetterSpacing(style.letter_spacing)),
        )
        .with_props(props)
    }

    /// Returns the text truncated to [`max_length`](Self::max_length) when it
    /// exceeds the limit, or `None` when no truncation is needed.
    fn clamp_text<'a>(&self, text: &'a str) -> Option<&'a str> {
        let max = self.max_length?;
        let (end, _) = text.char_indices().nth(max)?;
        Some(&text[..end])
    }
}

/// The resolved theme and focus ring retained by a [`TextAreaView`] between
/// rebuilds.
pub struct TextAreaViewState {
    theme: TextAreaTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for TextAreaView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for TextAreaView<State, Action>
{
    type Element = Pod<ThemedTextArea>;
    type ViewState = TextAreaViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);

        let mut text_props = PropertySet::new();
        text_props.insert(ContentColor::new(theme.text_style.color));

        // Masonry's default property set gives its TextInput a dark
        // background, border, corner radius and padding. The themed outer
        // widget owns all of those, so neutralize them on the inner input.
        let mut props = PropertySet::new();
        props.insert(Background::Color(Color::TRANSPARENT));
        props.insert(BorderWidth {
            width: Length::ZERO,
        });
        props.insert(BorderColor {
            color: Color::TRANSPARENT,
        });
        props.insert(CornerRadius {
            radius: Length::ZERO,
        });
        props.insert(Padding::ZERO);
        props.insert(CaretColor {
            color: theme.caret_color,
        });
        props.insert(SelectionColor {
            color: theme.selection_color,
        });
        props.insert(PlaceholderColor::new(theme.placeholder_color));

        // Ensure that the actions from the inner text widget are routed here.
        let mut widget = if self.read_only {
            let area = self.read_only_area(theme.text_style);
            let inner = ReadOnlyText::from_text_area(NewWidget::new(area).with_props(text_props))
                .clip(true)
                .multiline(true);
            let area_id = inner.area_pod().id();
            ctx.record_action_source(area_id);
            ThemedTextArea::new_read_only(
                NewWidget::new(inner).with_props(props),
                theme.colors,
            )
        } else {
            let input = widgets::TextInput::from_text_area(
                NewWidget::new(self.editable_area(theme.text_style)).with_props(text_props),
            )
            .with_text_alignment(TextAlign::Start)
            .with_clip(true)
            .with_placeholder(self.placeholder.clone());
            let area_id = input.area_pod().id();
            ctx.record_action_source(area_id);
            ThemedTextArea::new(NewWidget::new(input).with_props(props), theme.colors)
        };

        widget = widget
            .disabled(self.disabled)
            .error(self.error)
            .metrics(theme.corner_radius, self.effective_min_height(&theme))
            .border_width(theme.border_width)
            .focus_ring(focus_ring)
            .placeholder_style(theme.text_style);

        if let Some((text, color)) = self.effective_helper(&theme) {
            widget = widget
                .helper(Self::helper_label(&text, color, theme.helper_text_style).erased())
                .helper_gap(theme.helper_gap);
        }

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod.new_widget.properties.insert(theme.padding);
            pod
        });

        (
            element,
            TextAreaViewState { theme, focus_ring },
        )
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
            ThemedTextArea::set_state_colors(&mut element, theme.colors);
        }
        if self.error != prev.error {
            ThemedTextArea::set_error(&mut element, self.error);
        }
        if self.disabled != prev.disabled {
            ThemedTextArea::set_disabled(&mut element, self.disabled);
        }
        let inner_changed = self.read_only != prev.read_only;
        if inner_changed {
            let area_id = ThemedTextArea::set_read_only(&mut element, self.read_only);
            ctx.record_action_source(area_id);
        }
        let new_min_height = self.effective_min_height(&theme);
        let previous_min_height = prev.effective_min_height(&previous_theme);
        if (theme.corner_radius, new_min_height)
            != (previous_theme.corner_radius, previous_min_height)
        {
            ThemedTextArea::set_metrics(&mut element, theme.corner_radius, new_min_height);
        }
        if theme.border_width != previous_theme.border_width {
            ThemedTextArea::set_border_width(&mut element, theme.border_width);
        }
        if theme.padding != previous_theme.padding {
            element.insert_prop(theme.padding);
        }
        if focus_ring != view_state.focus_ring {
            ThemedTextArea::set_focus_ring(&mut element, focus_ring);
        }
        if (self.placeholder != prev.placeholder || inner_changed) && !self.read_only {
            ThemedTextArea::set_placeholder(&mut element, self.placeholder.clone());
        }
        if (self.submit_on_enter != prev.submit_on_enter || inner_changed) && !self.read_only {
            ThemedTextArea::set_insert_newline(
                &mut element,
                if self.submit_on_enter {
                    widgets::InsertNewline::OnShiftEnter
                } else {
                    widgets::InsertNewline::OnEnter
                },
            );
        }
        if inner_changed || theme.text_style != previous_theme.text_style {
            ThemedTextArea::set_placeholder_style(&mut element, theme.text_style);
        }

        if theme_changed || inner_changed {
            let mut input = ThemedTextArea::input_mut(&mut element);
            if inner_changed || theme.caret_color != previous_theme.caret_color {
                input.insert_prop(CaretColor {
                    color: theme.caret_color,
                });
            }
            if inner_changed || theme.selection_color != previous_theme.selection_color {
                input.insert_prop(SelectionColor {
                    color: theme.selection_color,
                });
            }
            if inner_changed || theme.placeholder_color != previous_theme.placeholder_color {
                input.insert_prop(PlaceholderColor::new(theme.placeholder_color));
            }
        }

        {
            // Compare against the element's current text instead of the previous
            // prop value so edits already written back to the app state are not
            // reset during rebuilds.
            if ThemedTextArea::text(&mut element) != self.value {
                ThemedTextArea::reset_text(&mut element, &self.value);
            }

            if theme.text_style != previous_theme.text_style || inner_changed {
                if inner_changed || theme.text_style.color != previous_theme.text_style.color {
                    ThemedTextArea::insert_area_prop(
                        &mut element,
                        ContentColor::new(theme.text_style.color),
                    );
                }
                if inner_changed
                    || theme.text_style.font_size != previous_theme.text_style.font_size
                {
                    let _ = ThemedTextArea::insert_style(
                        &mut element,
                        StyleProperty::FontSize(theme.text_style.font_size),
                    );
                }
                if inner_changed
                    || theme.text_style.font_weight != previous_theme.text_style.font_weight
                {
                    let _ = ThemedTextArea::insert_style(
                        &mut element,
                        StyleProperty::FontWeight(theme.text_style.font_weight),
                    );
                }
                if inner_changed
                    || theme.text_style.line_height != previous_theme.text_style.line_height
                {
                    let _ = ThemedTextArea::insert_style(
                        &mut element,
                        StyleProperty::LineHeight(LineHeight::Absolute(
                            theme.text_style.line_height,
                        )),
                    );
                }
                if inner_changed
                    || theme.text_style.letter_spacing != previous_theme.text_style.letter_spacing
                {
                    let _ = ThemedTextArea::insert_style(
                        &mut element,
                        StyleProperty::LetterSpacing(theme.text_style.letter_spacing),
                    );
                }
            }
        }

        if theme.helper_gap != previous_theme.helper_gap {
            ThemedTextArea::set_helper_gap(&mut element, theme.helper_gap);
        }
        let prev_helper = prev.effective_helper(&previous_theme);
        let new_helper = self.effective_helper(&theme);
        let helper_style_changed = new_helper.is_some()
            && (theme.helper_text_style != previous_theme.helper_text_style
                || theme.helper_color != previous_theme.helper_color
                || theme.error_color != previous_theme.error_color);
        if new_helper != prev_helper || helper_style_changed {
            ThemedTextArea::set_helper(
                &mut element,
                new_helper.map(|(text, color)| {
                    Self::helper_label(&text, color, theme.helper_text_style).erased()
                }),
            );
        }

        view_state.theme = theme;
        view_state.focus_ring = focus_ring;
    }

    fn teardown(
        &self,
        _view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        {
            let mut input = ThemedTextArea::input_mut(&mut element);
            if self.read_only {
                let mut area = input.downcast::<ReadOnlyText>();
                let area = ReadOnlyText::area_mut(&mut area);
                ctx.teardown_action_source(area);
            } else {
                let mut input = input.downcast::<widgets::TextInput>();
                let area = widgets::TextInput::text_mut(&mut input);
                ctx.teardown_action_source(area);
            }
        }
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        _view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_first() {
            Some(_) => MessageResult::Nop,
            None => {
                if let Some(action) = message.take_message::<TextAction>() {
                    match *action {
                        TextAction::Changed(text) => {
                            // The inner text area has no length limit, so
                            // edits are clamped here: the widget is reset to
                            // the truncated text and the callback receives it.
                            if let Some(truncated) = self.clamp_text(&text) {
                                ThemedTextArea::reset_text(&mut element, truncated);
                                match &self.on_change {
                                    Some(on_change) => {
                                        MessageResult::Action(on_change(
                                            app_state,
                                            truncated.to_string(),
                                        ))
                                    }
                                    None => MessageResult::Nop,
                                }
                            } else {
                                match &self.on_change {
                                    Some(on_change) => {
                                        MessageResult::Action(on_change(app_state, text))
                                    }
                                    None => MessageResult::Nop,
                                }
                            }
                        }
                        TextAction::Entered(text) => match &self.on_submit {
                            Some(on_submit) => MessageResult::Action(on_submit(app_state, text)),
                            None => MessageResult::Nop,
                        },
                        TextAction::Cancelled => match &self.on_cancel {
                            Some(on_cancel) => {
                                MessageResult::Action(on_cancel(app_state, self.value.clone()))
                            }
                            None => MessageResult::Nop,
                        },
                    }
                } else {
                    MessageResult::Stale
                }
            }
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
        let theme = TextAreaTheme::default();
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
        assert_eq!(theme.helper_gap, Length::px(Spacing::default().xs));
        assert_eq!(theme.helper_color, scheme.on_surface_variant);
        assert_eq!(theme.error_color, scheme.error);
        assert_eq!(theme.helper_text_style.font_size, 12.0);
        assert!(theme.min_height.get() > theme.text_style.line_height as f64);
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_type() {
        let data = ThemeData::dark();
        let theme = TextAreaTheme::from_theme_data(&data);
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
        assert_eq!(theme.helper_gap, Length::px(data.spacing().xs));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<TextAreaTheme>();
        assert_eq!(theme.colors.normal.border, data.color(ColorRole::Outline));
        assert_eq!(theme.colors.error.border, data.color(ColorRole::Error));
    }

    #[test]
    fn builders_preserve_multiline_configuration() {
        let view: TextAreaView<(), ()> = text_area("notes")
            .placeholder("Write notes")
            .rows(5)
            .submit_on_enter(true)
            .max_length(200)
            .read_only(true)
            .error(true)
            .helper_text("hint")
            .error_text("invalid");
        assert_eq!(&*view.placeholder, "Write notes");
        assert_eq!(view.rows, Some(5));
        assert!(view.submit_on_enter);
        assert_eq!(view.max_length, Some(200));
        assert!(view.read_only);
        assert!(view.error);
        assert_eq!(view.helper_text.as_deref(), Some("hint"));
        assert_eq!(view.error_text.as_deref(), Some("invalid"));
    }

    #[test]
    fn rows_override_min_height() {
        let theme = TextAreaTheme::default();
        let default_view: TextAreaView<(), ()> = text_area("notes");
        assert_eq!(default_view.effective_min_height(&theme), theme.min_height);

        let view: TextAreaView<(), ()> = text_area("notes").rows(5);
        let expected = Length::px(
            theme.text_style.line_height as f64 * 5.0
                + theme.padding.top.get()
                + theme.padding.bottom.get(),
        );
        assert_eq!(view.effective_min_height(&theme), expected);
    }

    #[test]
    fn effective_helper_resolves_text_and_color() {
        let theme = TextAreaTheme::default();

        let view: TextAreaView<(), ()> = text_area("notes").helper_text("hint");
        let (text, color) = view.effective_helper(&theme).unwrap();
        assert_eq!(&*text, "hint");
        assert_eq!(color, theme.helper_color);

        let view: TextAreaView<(), ()> = text_area("notes")
            .helper_text("hint")
            .error_text("invalid")
            .error(true);
        let (text, color) = view.effective_helper(&theme).unwrap();
        assert_eq!(&*text, "invalid");
        assert_eq!(color, theme.error_color);

        let view: TextAreaView<(), ()> = text_area("notes").helper_text("hint").error(true);
        let (text, color) = view.effective_helper(&theme).unwrap();
        assert_eq!(&*text, "hint");
        assert_eq!(color, theme.helper_color);

        let view: TextAreaView<(), ()> = text_area("notes").error_text("invalid");
        assert!(view.effective_helper(&theme).is_none());
    }

    #[test]
    fn clamp_text_truncates_at_char_boundary() {
        let view: TextAreaView<(), ()> = text_area("notes").max_length(3);
        assert_eq!(view.clamp_text("abcdef"), Some("abc"));
        assert_eq!(view.clamp_text("abc"), None);
        assert_eq!(view.clamp_text("ab"), None);
        assert_eq!(view.clamp_text("héllo!"), Some("hél"));
        assert_eq!(view.clamp_text(""), None);

        let unlimited: TextAreaView<(), ()> = text_area("notes");
        assert_eq!(unlimited.clamp_text("anything goes"), None);
    }
}
