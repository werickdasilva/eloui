//! Themed text input view.

use std::{any::Any, marker::PhantomData, sync::Arc};

use crate::{
    theme::{
        Color, ColorRole, ColorScheme, ComponentTheme, FocusRing, Spacing, TextStyle, TextTheme,
        TextVariant, ThemeData, focus_ring, resolve_component,
    },
    widgets::{
        PasswordText, PointerTransparent, ReadOnlyText, TextInput as ThemedTextInput,
        TextInputAction, TextInputColors, TextInputStateColors,
    },
};
use xilem::{
    AnyWidgetView, Pod, TextAlign, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        core::{ArcStr, NewWidget, PropertySet, Widget, WidgetMut},
        layout::Length,
        parley::{LineHeight, StyleProperty},
        properties::{
            Background, BorderColor, BorderWidth, CaretColor, ContentColor, CornerRadius, Padding,
            PlaceholderColor, SelectionColor,
        },
        widgets::{self, Passthrough, TextAction},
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
    /// Color of the placeholder shown while the field is empty. Also used for
    /// the clear affordance.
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
    /// Padding between the border and the field contents.
    pub padding: Padding,
    /// Gap between an optional prefix or suffix icon and the text.
    pub icon_gap: Length,
    /// Width reserved for the trailing clear affordance.
    pub clear_zone: Length,
    /// Typography of the helper or error text shown below the field.
    pub helper_text_style: TextStyle,
    /// Color of the helper text shown below the field.
    pub helper_color: Color,
    /// Color of the error text shown below the field in the error state.
    pub error_color: Color,
    /// Gap between the field and the helper text.
    pub helper_gap: Length,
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
        let spacing = Spacing::default();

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
            icon_gap: Length::px(spacing.sm),
            clear_zone: Length::px(spacing.xl),
            helper_text_style: TextTheme::from_color_scheme(scheme).style(TextVariant::BodySmall),
            helper_color: scheme.on_surface_variant,
            error_color: scheme.error,
            helper_gap: Length::px(spacing.xs),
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
        input.icon_gap = Length::px(spacing.sm);
        input.clear_zone = Length::px(spacing.xl);
        input.helper_text_style = data.text_style(TextVariant::BodySmall);
        input.helper_color = data.color(ColorRole::OnSurfaceVariant);
        input.error_color = data.color(ColorRole::Error);
        input.helper_gap = Length::px(spacing.xs);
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
/// [`TextInputTheme`] and supports placeholder, optional prefix/suffix icons,
/// an optional clear affordance, disabled and error states.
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
        read_only: false,
        password: false,
        error: false,
        helper_text: None,
        error_text: None,
        max_length: None,
        prefix_icon: None,
        suffix_icon: None,
        clearable: false,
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
    read_only: bool,
    password: bool,
    error: bool,
    helper_text: Option<ArcStr>,
    error_text: Option<ArcStr>,
    max_length: Option<usize>,
    prefix_icon: Option<Arc<AnyWidgetView<State, Action>>>,
    suffix_icon: Option<Arc<AnyWidgetView<State, Action>>>,
    clearable: bool,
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

    /// Sets whether the field is read-only.
    ///
    /// A read-only field cannot be edited, but its text can still be
    /// selected and copied. The clear affordance is hidden in this mode.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Sets whether the field obscures its contents as a password.
    ///
    /// The entered text is displayed as bullets and is never exposed to
    /// accessibility APIs; the real text is still delivered to
    /// [`on_change`](Self::on_change). Combined with
    /// [`read_only`](Self::read_only), the field shows masked text that
    /// cannot be edited.
    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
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

    /// Sets an optional icon shown before the text.
    ///
    /// The icon keeps its own color and size. For a consistent look, style it
    /// to match the field's text or placeholder color.
    pub fn prefix_icon(mut self, icon: impl WidgetView<State, Action>) -> Self {
        self.prefix_icon = Some(Arc::from(icon.boxed()));
        self
    }

    /// Sets an optional icon shown after the text.
    ///
    /// The icon keeps its own color and size. For a consistent look, style it
    /// to match the field's text or placeholder color.
    pub fn suffix_icon(mut self, icon: impl WidgetView<State, Action>) -> Self {
        self.suffix_icon = Some(Arc::from(icon.boxed()));
        self
    }

    /// Shows a trailing clear affordance while the field has text.
    ///
    /// Activating the clear affordance invokes the `on_change` callback with
    /// an empty string. The affordance is hidden while the field is empty or
    /// disabled.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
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

    fn styled_area<const EDITABLE: bool>(
        area: widgets::TextArea<EDITABLE>,
        style: TextStyle,
    ) -> widgets::TextArea<EDITABLE> {
        area.with_text_alignment(TextAlign::Start)
            .with_style(StyleProperty::FontSize(style.font_size))
            .with_style(StyleProperty::FontWeight(style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(style.letter_spacing))
    }

    fn text_area(&self, style: TextStyle) -> widgets::TextArea<true> {
        Self::styled_area(widgets::TextArea::new_editable(&self.value), style)
    }

    fn read_only_area(&self, style: TextStyle) -> widgets::TextArea<false> {
        Self::styled_area(widgets::TextArea::new_immutable(&self.value), style)
    }

    /// Builds the masked single-line editor used in password mode.
    fn password_area(&self, style: TextStyle) -> PasswordText {
        PasswordText::new(&self.value)
            .editable(!self.read_only)
            .with_clip(true)
            .with_text_alignment(TextAlign::Start)
            .with_placeholder(self.placeholder.clone())
            .with_style(StyleProperty::FontSize(style.font_size))
            .with_style(StyleProperty::FontWeight(style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(style.letter_spacing))
    }

    /// The helper text and color currently shown below the field.
    ///
    /// In the error state the error text takes precedence and is drawn with
    /// the error color; without one, the helper text remains visible.
    fn effective_helper(&self, theme: &TextInputTheme) -> Option<(ArcStr, Color)> {
        if self.error
            && let Some(text) = &self.error_text
        {
            return Some((text.clone(), theme.error_color));
        }
        self.helper_text
            .as_ref()
            .map(|text| (text.clone(), theme.helper_color))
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

    fn effective_clear_zone(&self, theme: &TextInputTheme) -> Length {
        if self.clearable && !self.value.is_empty() && !self.disabled && !self.read_only {
            theme.clear_zone
        } else {
            Length::ZERO
        }
    }

    fn clear_action(&self, app_state: &mut State) -> MessageResult<Action> {
        if self.disabled || self.read_only || !self.clearable || self.value.is_empty() {
            return MessageResult::Nop;
        }
        match &self.on_change {
            Some(on_change) => MessageResult::Action(on_change(app_state, String::new())),
            None => MessageResult::Nop,
        }
    }
}

/// The resolved theme and icon states retained by a [`TextInputView`] between
/// rebuilds.
pub struct TextInputViewState {
    theme: TextInputTheme,
    focus_ring: FocusRing,
    prefix_icon_state: Option<Box<dyn Any>>,
    suffix_icon_state: Option<Box<dyn Any>>,
}

const PREFIX_ICON_VIEW_ID: ViewId = ViewId::new(0xb7a1_e3d7);
const SUFFIX_ICON_VIEW_ID: ViewId = ViewId::new(0xb7a1_e3d8);

fn rebuild_icon_inner<V, State: 'static, Action: 'static>(
    current: &V,
    prev: &V,
    state_any: &mut Box<dyn Any>,
    ctx: &mut ViewCtx,
    mut child: WidgetMut<'_, dyn Widget>,
    app_state: &mut State,
) where
    V: View<State, Action, ViewCtx, Element = Pod<Passthrough>> + ?Sized,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        current.rebuild(
            prev,
            inner_state,
            ctx,
            child.downcast::<Passthrough>(),
            app_state,
        );
    } else {
        let (_, mut fresh_state) = current.build(ctx, app_state);
        current.rebuild(
            prev,
            &mut fresh_state,
            ctx,
            child.downcast::<Passthrough>(),
            app_state,
        );
        *state_any = Box::new(fresh_state);
    }
}

fn teardown_icon_inner<V, State: 'static, Action: 'static>(
    view: &V,
    state_any: &mut Box<dyn Any>,
    ctx: &mut ViewCtx,
    mut child: WidgetMut<'_, dyn Widget>,
) where
    V: View<State, Action, ViewCtx, Element = Pod<Passthrough>> + ?Sized,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        view.teardown(inner_state, ctx, child.downcast::<Passthrough>());
    }
}

fn message_icon_inner<V, State: 'static, Action: 'static>(
    view: &V,
    state_any: &mut Box<dyn Any>,
    message: &mut MessageCtx,
    mut child: WidgetMut<'_, dyn Widget>,
    app_state: &mut State,
) -> MessageResult<Action>
where
    V: View<State, Action, ViewCtx, Element = Pod<Passthrough>> + ?Sized,
    V::ViewState: 'static,
{
    if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
        view.message(
            inner_state,
            message,
            child.downcast::<Passthrough>(),
            app_state,
        )
    } else {
        MessageResult::Nop
    }
}

impl<State: 'static, Action: 'static> ViewMarker for TextInputView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for TextInputView<State, Action>
{
    type Element = Pod<ThemedTextInput>;
    type ViewState = TextInputViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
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
        let mut widget = if self.password {
            let input = NewWidget::new(self.password_area(theme.text_style)).with_props(props);
            let area_id = input.id();
            ctx.record_action_source(area_id);
            ThemedTextInput::new_password(input, theme.colors)
        } else if self.read_only {
            let area = self.read_only_area(theme.text_style);
            let inner =
                ReadOnlyText::from_text_area(NewWidget::new(area).with_props(text_props))
                    .clip(true);
            let area_id = inner.area_pod().id();
            ctx.record_action_source(area_id);
            ThemedTextInput::new_read_only(
                NewWidget::new(inner).with_props(props),
                theme.colors,
            )
        } else {
            let input = widgets::TextInput::from_text_area(
                NewWidget::new(self.text_area(theme.text_style)).with_props(text_props),
            )
            .with_text_alignment(TextAlign::Start)
            .with_clip(true)
            .with_placeholder(self.placeholder.clone());
            let area_id = input.area_pod().id();
            ctx.record_action_source(area_id);
            ThemedTextInput::new(NewWidget::new(input).with_props(props), theme.colors)
        };

        widget = widget
            .disabled(self.disabled)
            .error(self.error)
            .metrics(theme.corner_radius, theme.min_height)
            .border_width(theme.border_width)
            .icon_gap(theme.icon_gap)
            .clear_zone(self.effective_clear_zone(&theme))
            .clear_color(theme.placeholder_color)
            .focus_ring(focus_ring);

        let prefix_icon_state: Option<Box<dyn Any>> = match &self.prefix_icon {
            Some(icon) => {
                let (icon_element, icon_state) =
                    ctx.with_id(PREFIX_ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                widget = widget.prefix_icon(icon_element.new_widget.erased());
                Some(Box::new(icon_state))
            }
            None => None,
        };
        let suffix_icon_state: Option<Box<dyn Any>> = match &self.suffix_icon {
            Some(icon) => {
                let (icon_element, icon_state) =
                    ctx.with_id(SUFFIX_ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                widget = widget.suffix_icon(icon_element.new_widget.erased());
                Some(Box::new(icon_state))
            }
            None => None,
        };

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
            TextInputViewState {
                theme,
                focus_ring,
                prefix_icon_state,
                suffix_icon_state,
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
        let inner_changed =
            self.read_only != prev.read_only || self.password != prev.password;
        if inner_changed {
            // The inner text widget is swapped; its id changes, so action
            // routing must be re-registered and styling re-applied below.
            // Read-only is applied first so a simultaneous change of both
            // flags converges on the right inner widget; the id returned by
            // the last swap is the final action source.
            let mut area_id = None;
            if self.read_only != prev.read_only {
                area_id = Some(ThemedTextInput::set_read_only(&mut element, self.read_only));
            }
            if self.password != prev.password {
                area_id = Some(ThemedTextInput::set_password(&mut element, self.password));
            }
            if let Some(area_id) = area_id {
                ctx.record_action_source(area_id);
            }
        }
        if (theme.corner_radius, theme.min_height)
            != (previous_theme.corner_radius, previous_theme.min_height)
        {
            ThemedTextInput::set_metrics(&mut element, theme.corner_radius, theme.min_height);
        }
        if theme.border_width != previous_theme.border_width {
            ThemedTextInput::set_border_width(&mut element, theme.border_width);
        }
        if theme.icon_gap != previous_theme.icon_gap {
            ThemedTextInput::set_icon_gap(&mut element, theme.icon_gap);
        }
        if theme.placeholder_color != previous_theme.placeholder_color {
            ThemedTextInput::set_clear_color(&mut element, theme.placeholder_color);
        }
        if theme.padding != previous_theme.padding {
            element.insert_prop(theme.padding);
        }
        if focus_ring != view_state.focus_ring {
            ThemedTextInput::set_focus_ring(&mut element, focus_ring);
        }
        if (self.placeholder != prev.placeholder || inner_changed) && !self.read_only {
            let mut input = ThemedTextInput::input_mut(&mut element);
            if self.password {
                let mut input = input.downcast::<PasswordText>();
                PasswordText::set_placeholder(&mut input, self.placeholder.clone());
            } else {
                let mut input = input.downcast::<widgets::TextInput>();
                widgets::TextInput::set_placeholder(&mut input, self.placeholder.clone());
            }
        }

        ThemedTextInput::set_clear_zone(&mut element, self.effective_clear_zone(&theme));

        if theme_changed || inner_changed {
            let mut input = ThemedTextInput::input_mut(&mut element);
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
            if ThemedTextInput::text(&mut element) != self.value {
                ThemedTextInput::reset_text(&mut element, &self.value);
            }

            if theme.text_style != previous_theme.text_style || inner_changed {
                if inner_changed || theme.text_style.color != previous_theme.text_style.color {
                    ThemedTextInput::insert_area_prop(
                        &mut element,
                        ContentColor::new(theme.text_style.color),
                    );
                }
                if inner_changed
                    || theme.text_style.font_size != previous_theme.text_style.font_size
                {
                    let _ = ThemedTextInput::insert_style(
                        &mut element,
                        StyleProperty::FontSize(theme.text_style.font_size),
                    );
                }
                if inner_changed
                    || theme.text_style.font_weight != previous_theme.text_style.font_weight
                {
                    let _ = ThemedTextInput::insert_style(
                        &mut element,
                        StyleProperty::FontWeight(theme.text_style.font_weight),
                    );
                }
                if inner_changed
                    || theme.text_style.line_height != previous_theme.text_style.line_height
                {
                    let _ = ThemedTextInput::insert_style(
                        &mut element,
                        StyleProperty::LineHeight(LineHeight::Absolute(
                            theme.text_style.line_height,
                        )),
                    );
                }
                if inner_changed
                    || theme.text_style.letter_spacing != previous_theme.text_style.letter_spacing
                {
                    let _ = ThemedTextInput::insert_style(
                        &mut element,
                        StyleProperty::LetterSpacing(theme.text_style.letter_spacing),
                    );
                }
            }
        }

        match (&self.prefix_icon, &prev.prefix_icon) {
            (Some(icon), Some(prev_icon)) => {
                let mut icon_state = view_state
                    .prefix_icon_state
                    .take()
                    .expect("text input prefix icon state missing");
                let mut slot_any = ThemedTextInput::prefix_icon_mut(&mut element)
                    .expect("text input prefix icon child missing");
                let mut slot = slot_any.downcast::<PointerTransparent>();
                let child = PointerTransparent::child_mut(&mut slot);
                ctx.with_id(PREFIX_ICON_VIEW_ID, |ctx| {
                    rebuild_icon_inner(
                        &**icon,
                        &**prev_icon,
                        &mut icon_state,
                        ctx,
                        child,
                        app_state,
                    );
                });
                view_state.prefix_icon_state = Some(icon_state);
            }
            (Some(icon), None) => {
                let (icon_element, icon_state) =
                    ctx.with_id(PREFIX_ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                ThemedTextInput::set_prefix_icon(&mut element, icon_element.new_widget.erased());
                view_state.prefix_icon_state = Some(Box::new(icon_state));
            }
            (None, Some(prev_icon)) => {
                if let Some(mut icon_state) = view_state.prefix_icon_state.take() {
                    let mut slot_any = ThemedTextInput::prefix_icon_mut(&mut element)
                        .expect("text input prefix icon child missing");
                    let mut slot = slot_any.downcast::<PointerTransparent>();
                    let child = PointerTransparent::child_mut(&mut slot);
                    ctx.with_id(PREFIX_ICON_VIEW_ID, |ctx| {
                        teardown_icon_inner(&**prev_icon, &mut icon_state, ctx, child);
                    });
                }
                ThemedTextInput::remove_prefix_icon(&mut element);
            }
            (None, None) => {}
        }

        match (&self.suffix_icon, &prev.suffix_icon) {
            (Some(icon), Some(prev_icon)) => {
                let mut icon_state = view_state
                    .suffix_icon_state
                    .take()
                    .expect("text input suffix icon state missing");
                let mut slot_any = ThemedTextInput::suffix_icon_mut(&mut element)
                    .expect("text input suffix icon child missing");
                let mut slot = slot_any.downcast::<PointerTransparent>();
                let child = PointerTransparent::child_mut(&mut slot);
                ctx.with_id(SUFFIX_ICON_VIEW_ID, |ctx| {
                    rebuild_icon_inner(
                        &**icon,
                        &**prev_icon,
                        &mut icon_state,
                        ctx,
                        child,
                        app_state,
                    );
                });
                view_state.suffix_icon_state = Some(icon_state);
            }
            (Some(icon), None) => {
                let (icon_element, icon_state) =
                    ctx.with_id(SUFFIX_ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                ThemedTextInput::set_suffix_icon(&mut element, icon_element.new_widget.erased());
                view_state.suffix_icon_state = Some(Box::new(icon_state));
            }
            (None, Some(prev_icon)) => {
                if let Some(mut icon_state) = view_state.suffix_icon_state.take() {
                    let mut slot_any = ThemedTextInput::suffix_icon_mut(&mut element)
                        .expect("text input suffix icon child missing");
                    let mut slot = slot_any.downcast::<PointerTransparent>();
                    let child = PointerTransparent::child_mut(&mut slot);
                    ctx.with_id(SUFFIX_ICON_VIEW_ID, |ctx| {
                        teardown_icon_inner(&**prev_icon, &mut icon_state, ctx, child);
                    });
                }
                ThemedTextInput::remove_suffix_icon(&mut element);
            }
            (None, None) => {}
        }

        if theme.helper_gap != previous_theme.helper_gap {
            ThemedTextInput::set_helper_gap(&mut element, theme.helper_gap);
        }
        let prev_helper = prev.effective_helper(&previous_theme);
        let new_helper = self.effective_helper(&theme);
        let helper_style_changed = new_helper.is_some()
            && (theme.helper_text_style != previous_theme.helper_text_style
                || theme.helper_color != previous_theme.helper_color
                || theme.error_color != previous_theme.error_color);
        if new_helper != prev_helper || helper_style_changed {
            ThemedTextInput::set_helper(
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
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        if let Some(icon) = &self.prefix_icon
            && let Some(mut icon_state) = view_state.prefix_icon_state.take()
        {
            let mut slot_any = ThemedTextInput::prefix_icon_mut(&mut element)
                .expect("text input prefix icon child missing");
            let mut slot = slot_any.downcast::<PointerTransparent>();
            let child = PointerTransparent::child_mut(&mut slot);
            ctx.with_id(PREFIX_ICON_VIEW_ID, |ctx| {
                teardown_icon_inner(&**icon, &mut icon_state, ctx, child);
            });
        }
        if let Some(icon) = &self.suffix_icon
            && let Some(mut icon_state) = view_state.suffix_icon_state.take()
        {
            let mut slot_any = ThemedTextInput::suffix_icon_mut(&mut element)
                .expect("text input suffix icon child missing");
            let mut slot = slot_any.downcast::<PointerTransparent>();
            let child = PointerTransparent::child_mut(&mut slot);
            ctx.with_id(SUFFIX_ICON_VIEW_ID, |ctx| {
                teardown_icon_inner(&**icon, &mut icon_state, ctx, child);
            });
        }
        {
            let mut input = ThemedTextInput::input_mut(&mut element);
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
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_first() {
            Some(PREFIX_ICON_VIEW_ID) => {
                let Some(icon) = &self.prefix_icon else {
                    return MessageResult::Nop;
                };
                let Some(icon_state) = view_state.prefix_icon_state.as_mut() else {
                    return MessageResult::Nop;
                };
                let mut slot_any = ThemedTextInput::prefix_icon_mut(&mut element)
                    .expect("text input prefix icon child missing");
                let mut slot = slot_any.downcast::<PointerTransparent>();
                let child = PointerTransparent::child_mut(&mut slot);
                message_icon_inner(&**icon, icon_state, message, child, app_state)
            }
            Some(SUFFIX_ICON_VIEW_ID) => {
                let Some(icon) = &self.suffix_icon else {
                    return MessageResult::Nop;
                };
                let Some(icon_state) = view_state.suffix_icon_state.as_mut() else {
                    return MessageResult::Nop;
                };
                let mut slot_any = ThemedTextInput::suffix_icon_mut(&mut element)
                    .expect("text input suffix icon child missing");
                let mut slot = slot_any.downcast::<PointerTransparent>();
                let child = PointerTransparent::child_mut(&mut slot);
                message_icon_inner(&**icon, icon_state, message, child, app_state)
            }
            Some(_) => MessageResult::Nop,
            None => {
                if let Some(action) = message.take_message::<TextAction>() {
                    match *action {
                        TextAction::Changed(text) => {
                            // The inner text area has no length limit, so
                            // edits are clamped here: the widget is reset to
                            // the truncated text and the callback receives it.
                            if let Some(truncated) = self.clamp_text(&text) {
                                ThemedTextInput::reset_text(&mut element, truncated);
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
                    }
                } else if let Some(action) = message.take_message::<TextInputAction>() {
                    match *action {
                        TextInputAction::Clear => self.clear_action(app_state),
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
    use xilem::view::label;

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
        assert_eq!(theme.icon_gap, Length::px(Spacing::default().sm));
        assert_eq!(theme.clear_zone, Length::px(Spacing::default().xl));
        assert_eq!(theme.helper_gap, Length::px(Spacing::default().xs));
        assert_eq!(theme.helper_color, scheme.on_surface_variant);
        assert_eq!(theme.error_color, scheme.error);
        assert_eq!(theme.helper_text_style.font_size, 12.0);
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
        assert_eq!(theme.icon_gap, Length::px(data.spacing().sm));
        assert_eq!(theme.clear_zone, Length::px(data.spacing().xl));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<TextInputTheme>();
        assert_eq!(theme.colors.normal.border, data.color(ColorRole::Outline));
        assert_eq!(theme.colors.error.border, data.color(ColorRole::Error));
    }

    #[test]
    fn builders_preserve_icons_and_clearable() {
        let view: TextInputView<(), ()> = text_input("query")
            .prefix_icon(label("prefix"))
            .suffix_icon(label("suffix"))
            .clearable();
        assert!(view.prefix_icon.is_some());
        assert!(view.suffix_icon.is_some());
        assert!(view.clearable);
    }

    #[test]
    fn clear_zone_is_only_reserved_when_clearable_and_non_empty() {
        let theme = TextInputTheme::default();
        let clearable: TextInputView<(), ()> = text_input("query").clearable();
        assert_eq!(clearable.effective_clear_zone(&theme), theme.clear_zone);

        let empty: TextInputView<(), ()> = text_input("").clearable();
        assert_eq!(empty.effective_clear_zone(&theme), Length::ZERO);

        let disabled: TextInputView<(), ()> = text_input("query").clearable().disabled(true);
        assert_eq!(disabled.effective_clear_zone(&theme), Length::ZERO);

        let not_clearable: TextInputView<(), ()> = text_input("query");
        assert_eq!(not_clearable.effective_clear_zone(&theme), Length::ZERO);

        let read_only: TextInputView<(), ()> = text_input("query").clearable().read_only(true);
        assert_eq!(read_only.effective_clear_zone(&theme), Length::ZERO);
    }

    #[test]
    fn read_only_builder_preserves_value() {
        let view: TextInputView<(), ()> = text_input("query").read_only(true);
        assert!(view.read_only);
    }

    #[test]
    fn password_builder_preserves_value() {
        let view: TextInputView<(), ()> = text_input("query").password(true);
        assert!(view.password);
        assert!(!view.read_only);
    }

    #[test]
    fn helper_and_error_text_builders_preserve_values() {
        let view: TextInputView<(), ()> =
            text_input("query").helper_text("hint").error_text("invalid");
        assert_eq!(view.helper_text.as_deref(), Some("hint"));
        assert_eq!(view.error_text.as_deref(), Some("invalid"));
    }

    #[test]
    fn effective_helper_resolves_text_and_color() {
        let theme = TextInputTheme::default();

        let view: TextInputView<(), ()> = text_input("query").helper_text("hint");
        let (text, color) = view.effective_helper(&theme).unwrap();
        assert_eq!(&*text, "hint");
        assert_eq!(color, theme.helper_color);

        // Error state prefers the error text and its color.
        let view: TextInputView<(), ()> = text_input("query")
            .helper_text("hint")
            .error_text("invalid")
            .error(true);
        let (text, color) = view.effective_helper(&theme).unwrap();
        assert_eq!(&*text, "invalid");
        assert_eq!(color, theme.error_color);

        // Without error text the helper remains visible in the error state.
        let view: TextInputView<(), ()> =
            text_input("query").helper_text("hint").error(true);
        let (text, color) = view.effective_helper(&theme).unwrap();
        assert_eq!(&*text, "hint");
        assert_eq!(color, theme.helper_color);

        // The error text alone does not show outside the error state.
        let view: TextInputView<(), ()> = text_input("query").error_text("invalid");
        assert!(view.effective_helper(&theme).is_none());
    }

    #[test]
    fn max_length_builder_preserves_value() {
        let view: TextInputView<(), ()> = text_input("query").max_length(8);
        assert_eq!(view.max_length, Some(8));
    }

    #[test]
    fn clamp_text_truncates_at_char_boundary() {
        let view: TextInputView<(), ()> = text_input("query").max_length(3);
        assert_eq!(view.clamp_text("abcdef"), Some("abc"));
        assert_eq!(view.clamp_text("abc"), None);
        assert_eq!(view.clamp_text("ab"), None);
        // Multi-byte characters count as single chars and are never split.
        assert_eq!(view.clamp_text("héllo!"), Some("hél"));
        assert_eq!(view.clamp_text(""), None);

        let unlimited: TextInputView<(), ()> = text_input("query");
        assert_eq!(unlimited.clamp_text("anything goes"), None);
    }

    #[test]
    fn clear_action_invokes_on_change_with_empty_text() {
        let mut state = String::from("query");
        let view: TextInputView<String, ()> =
            text_input("query")
                .clearable()
                .on_change(|state: &mut String, value| {
                    *state = value;
                });
        let result = view.clear_action(&mut state);
        assert!(matches!(result, MessageResult::Action(())));
        assert!(state.is_empty());
    }

    #[test]
    fn clear_action_is_ignored_when_unavailable() {
        let mut state = String::from("query");
        let not_clearable: TextInputView<String, ()> = text_input("query");
        assert!(matches!(
            not_clearable.clear_action(&mut state),
            MessageResult::Nop
        ));

        let empty: TextInputView<String, ()> = text_input("").clearable();
        assert!(matches!(empty.clear_action(&mut state), MessageResult::Nop));

        let disabled: TextInputView<String, ()> = text_input("query").clearable().disabled(true);
        assert!(matches!(
            disabled.clear_action(&mut state),
            MessageResult::Nop
        ));

        let read_only: TextInputView<String, ()> =
            text_input("query").clearable().read_only(true);
        assert!(matches!(read_only.clear_action(&mut state), MessageResult::Nop));
    }
}
