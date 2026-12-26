//! Themed form field composition: label, control, helper and error message.

use std::{marker::PhantomData, sync::Arc};

use super::text::{TextView, text};
use eloui_theme::{
    Color, ColorRole, ColorScheme, ComponentTheme, Spacing, TextStyle, TextTheme, TextVariant,
    ThemeData, resolve_component,
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        core::ArcStr,
        layout::Length,
        properties::{Gap, types::CrossAxisAlignment},
        widgets::Flex as MasonryFlex,
    },
    style::Style,
    view::{Flex, Prop, flex_col, flex_row},
};

/// The theme of [`FormFieldView`]s.
///
/// A `FormFieldTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one field with [`FormFieldView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct FormFieldTheme {
    /// Typography of the field label.
    pub label_text_style: TextStyle,
    /// Color of the required marker shown next to the label.
    pub required_color: Color,
    /// Base typography of the helper and error message; its color is replaced
    /// by [`helper_color`](Self::helper_color) or
    /// [`error_color`](Self::error_color).
    pub message_text_style: TextStyle,
    /// Color of the helper message.
    pub helper_color: Color,
    /// Color of the error message.
    pub error_color: Color,
    /// Gap between the label row and the control.
    pub label_gap: Length,
    /// Gap between the label and the required marker.
    pub required_gap: Length,
    /// Gap between the control and the helper/error message.
    pub message_gap: Length,
}

impl FormFieldTheme {
    /// Derives field colors, typography and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(scheme);
        let spacing = Spacing::default();

        Self {
            label_text_style: text_theme.style(TextVariant::LabelLarge),
            required_color: scheme.error,
            message_text_style: text_theme.style(TextVariant::BodySmall),
            helper_color: scheme.on_surface_variant,
            error_color: scheme.error,
            label_gap: Length::px(spacing.xs),
            required_gap: Length::px(spacing.xs),
            message_gap: Length::px(spacing.xs),
        }
    }

    /// Derives field colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let gap = Length::px(spacing.xs);

        Self {
            label_text_style: data.text_style(TextVariant::LabelLarge),
            required_color: data.color(ColorRole::Error),
            message_text_style: data.text_style(TextVariant::BodySmall),
            helper_color: data.color(ColorRole::OnSurfaceVariant),
            error_color: data.color(ColorRole::Error),
            label_gap: gap,
            required_gap: gap,
            message_gap: gap,
        }
    }
}

impl Default for FormFieldTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for FormFieldTheme {}

impl ComponentTheme for FormFieldTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        FormFieldTheme::from_theme_data(data)
    }
}

type FieldLabel<State, Action> =
    Prop<Gap, Flex<(TextView, Option<TextView>), State, Action>, State, Action>;
type FieldBody<State, Action, V> =
    Prop<Gap, Flex<(Arc<V>, Option<TextView>), State, Action>, State, Action>;
type FieldLayout<State, Action, V> = Prop<
    Gap,
    Flex<
        (
            Option<FieldLabel<State, Action>>,
            FieldBody<State, Action, V>,
        ),
        State,
        Action,
    >,
    State,
    Action,
>;

/// The resolved label, required flag and message of a [`FormFieldView`].
#[derive(Clone, Debug, PartialEq)]
struct FieldContent {
    label: Option<ArcStr>,
    required: bool,
    message: Option<(ArcStr, Color)>,
}

/// Creates a themed form field around `control`.
///
/// Composes a label, the control, and an optional helper or error message into
/// a vertical layout. Any [`WidgetView`] can be used as the control — for
/// example [`text_input`](crate::view::text_input),
/// [`text_area`](crate::view::text_area) or [`selector`](crate::view::selector).
///
/// When the field is in the error state and [`error_text`](FormFieldView::error_text)
/// is set, the error message replaces [`helper_text`](FormFieldView::helper_text)
/// and uses the theme's error color. Otherwise the helper text remains visible.
/// The control itself keeps its own interactions, messages and accessibility
/// role; the label and message are exposed as text nodes in the same tree.
///
/// An empty `label` omits the label row. To avoid duplicate messages, do not
/// also set `helper_text` or `error_text` on the control itself.
pub fn form_field<State: 'static, Action: 'static, V>(
    label: impl Into<ArcStr>,
    control: V,
) -> FormFieldView<V, State, Action>
where
    V: WidgetView<State, Action>,
    FormFieldView<V, State, Action>: WidgetView<State, Action>,
{
    FormFieldView {
        label: label.into(),
        control: Arc::new(control),
        required: false,
        helper_text: None,
        error_text: None,
        error: false,
        theme: None,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// The [`View`] created by [`form_field`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct FormFieldView<V, State: 'static, Action: 'static> {
    label: ArcStr,
    control: Arc<V>,
    required: bool,
    helper_text: Option<ArcStr>,
    error_text: Option<ArcStr>,
    error: bool,
    theme: Option<FormFieldTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> FormFieldView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    /// Shows a required marker (`*`) next to the label.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Sets the helper text shown below the control.
    ///
    /// The helper is hidden while the field is in the error state and an
    /// [`error_text`](Self::error_text) is set; otherwise it remains visible.
    pub fn helper_text(mut self, text: impl Into<ArcStr>) -> Self {
        self.helper_text = Some(text.into());
        self
    }

    /// Sets the error message shown below the control while [`error`](Self::error)
    /// is set.
    ///
    /// When no error text is configured, the [`helper_text`](Self::helper_text)
    /// remains visible in the error state.
    pub fn error_text(mut self, text: impl Into<ArcStr>) -> Self {
        self.error_text = Some(text.into());
        self
    }

    /// Sets whether the field is in an error state.
    ///
    /// This controls which message and color are shown by the field; set the
    /// same state on the control (for example `text_input(...).error(...)`) to
    /// update its border and colors as well.
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `FormFieldTheme` provided in the
    /// environment and over the field theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: FormFieldTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> FormFieldTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    /// The message and color currently shown below the control.
    fn effective_message(&self, theme: &FormFieldTheme) -> Option<(ArcStr, Color)> {
        if self.error
            && let Some(text) = &self.error_text
        {
            return Some((text.clone(), theme.error_color));
        }
        self.helper_text
            .as_ref()
            .map(|text| (text.clone(), theme.helper_color))
    }

    /// The resolved parts of the field, used both for layout and tests.
    fn content(&self, theme: &FormFieldTheme) -> FieldContent {
        FieldContent {
            label: (!self.label.is_empty()).then(|| self.label.clone()),
            required: self.required,
            message: self.effective_message(theme),
        }
    }

    fn required_style(theme: &FormFieldTheme) -> TextStyle {
        TextStyle {
            color: theme.required_color,
            ..theme.label_text_style
        }
    }

    fn message_style(theme: &FormFieldTheme, color: Color) -> TextStyle {
        TextStyle {
            color,
            ..theme.message_text_style
        }
    }

    fn layout(&self, theme: &FormFieldTheme) -> FieldLayout<State, Action, V> {
        let content = self.content(theme);
        let label_row = content.label.map(|label| {
            let required = content
                .required
                .then(|| text("*").theme(Self::required_style(theme)));
            flex_row((text(label).theme(theme.label_text_style), required))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(theme.required_gap)
        });

        let message = content
            .message
            .map(|(message, color)| text(message).theme(Self::message_style(theme, color)));

        let body = flex_col((self.control.clone(), message))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(theme.message_gap);

        flex_col((label_row, body))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(theme.label_gap)
    }
}

/// The resolved theme retained by a [`FormFieldView`] between rebuilds.
pub struct FormFieldViewState<InnerState> {
    inner: InnerState,
    theme: FormFieldTheme,
}

impl<V, State: 'static, Action: 'static> ViewMarker for FormFieldView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for FormFieldView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<MasonryFlex>;
    type ViewState = FormFieldViewState<
        <FieldLayout<State, Action, V> as View<State, Action, ViewCtx>>::ViewState,
    >;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let (element, inner) = self.layout(&theme).build(ctx, app_state);
        (element, FormFieldViewState { inner, theme })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let theme = self.resolve_theme(ctx);
        self.layout(&theme).rebuild(
            &prev.layout(&view_state.theme),
            &mut view_state.inner,
            ctx,
            element,
            app_state,
        );
        view_state.theme = theme;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.layout(&view_state.theme)
            .teardown(&mut view_state.inner, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.layout(&view_state.theme)
            .message(&mut view_state.inner, message, element, app_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eloui_theme::FontWeight;

    fn view() -> FormFieldView<TextView, (), ()> {
        form_field("Email", text(""))
    }

    #[test]
    fn default_theme_uses_scheme_roles_and_default_scales() {
        let scheme = ColorScheme::default();
        let text_theme = TextTheme::from_color_scheme(&scheme);
        let spacing = Spacing::default();
        let theme = FormFieldTheme::default();

        assert_eq!(
            theme.label_text_style,
            text_theme.style(TextVariant::LabelLarge)
        );
        assert_eq!(
            theme.message_text_style,
            text_theme.style(TextVariant::BodySmall)
        );
        assert_eq!(theme.required_color, scheme.error);
        assert_eq!(theme.helper_color, scheme.on_surface_variant);
        assert_eq!(theme.error_color, scheme.error);
        assert_eq!(theme.label_gap, Length::px(spacing.xs));
        assert_eq!(theme.required_gap, Length::px(spacing.xs));
        assert_eq!(theme.message_gap, Length::px(spacing.xs));
    }

    #[test]
    fn from_theme_data_uses_active_scheme_and_metrics() {
        let spacing = Spacing {
            xs: 7.0,
            ..Spacing::default()
        };
        let data = ThemeData::dark().with_spacing(spacing);
        let theme = FormFieldTheme::from_theme_data(&data);

        assert_eq!(
            theme.label_text_style,
            data.text_style(TextVariant::LabelLarge)
        );
        assert_eq!(
            theme.message_text_style,
            data.text_style(TextVariant::BodySmall)
        );
        assert_eq!(theme.required_color, data.color(ColorRole::Error));
        assert_eq!(theme.helper_color, data.color(ColorRole::OnSurfaceVariant));
        assert_eq!(theme.error_color, data.color(ColorRole::Error));
        assert_eq!(theme.label_gap, Length::px(7.0));
        assert_eq!(theme.required_gap, Length::px(7.0));
        assert_eq!(theme.message_gap, Length::px(7.0));
    }

    #[test]
    fn effective_message_prefers_error_text_in_error_state() {
        let theme = FormFieldTheme::default();
        let field = view()
            .helper_text("We never share your email.")
            .error_text("Enter a valid email address.")
            .error(true);

        assert_eq!(
            field.content(&theme),
            FieldContent {
                label: Some(ArcStr::from("Email")),
                required: false,
                message: Some((
                    ArcStr::from("Enter a valid email address."),
                    theme.error_color
                )),
            }
        );
    }

    #[test]
    fn error_state_without_error_text_keeps_helper() {
        let theme = FormFieldTheme::default();
        let field = view()
            .helper_text("We never share your email.")
            .error_text("Enter a valid email address.")
            .error(false);

        assert_eq!(
            field.effective_message(&theme),
            Some((
                ArcStr::from("We never share your email."),
                theme.helper_color
            ))
        );

        let field = view().helper_text("We never share your email.").error(true);
        assert_eq!(
            field.effective_message(&theme),
            Some((
                ArcStr::from("We never share your email."),
                theme.helper_color
            ))
        );
    }

    #[test]
    fn no_message_when_neither_helper_nor_error_text_is_set() {
        let theme = FormFieldTheme::default();
        assert_eq!(view().effective_message(&theme), None);
        assert_eq!(view().error(true).effective_message(&theme), None);
    }

    #[test]
    fn empty_label_omits_label_row() {
        let theme = FormFieldTheme::default();
        let field: FormFieldView<TextView, (), ()> = form_field("", text("")).helper_text("Hint");
        assert_eq!(field.content(&theme).label, None);
    }

    #[test]
    fn required_flag_is_reflected_in_content() {
        let theme = FormFieldTheme::default();
        let field = view().required(true);
        assert!(field.content(&theme).required);
    }

    #[test]
    fn required_style_uses_required_color_on_top_of_label_typography() {
        let theme = FormFieldTheme {
            required_color: Color::from_rgb8(1, 2, 3),
            label_text_style: TextStyle {
                color: Color::from_rgb8(4, 5, 6),
                font_weight: FontWeight::BOLD,
                ..FormFieldTheme::default().label_text_style
            },
            ..FormFieldTheme::default()
        };

        assert_eq!(
            FormFieldView::<TextView, (), ()>::required_style(&theme),
            TextStyle {
                color: theme.required_color,
                ..theme.label_text_style
            }
        );
    }

    #[test]
    fn message_style_uses_message_color_on_top_of_message_typography() {
        let theme = FormFieldTheme {
            error_color: Color::from_rgb8(9, 8, 7),
            message_text_style: TextStyle {
                font_size: 13.0,
                ..FormFieldTheme::default().message_text_style
            },
            ..FormFieldTheme::default()
        };

        assert_eq!(
            FormFieldView::<TextView, (), ()>::message_style(&theme, theme.error_color),
            TextStyle {
                color: theme.error_color,
                ..theme.message_text_style
            }
        );
    }
}
