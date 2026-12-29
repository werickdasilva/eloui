//! Themed one-time-code / PIN input view.

use std::{marker::PhantomData, sync::Arc};

use eloui_base::widgets::{PinInput as ThemedPinInput, PinInputChanged};
use eloui_theme::{
    Color, ColorRole, ColorScheme, ComponentTheme, FocusRing, Spacing, TextStyle, ThemeData,
    focus_ring, resolve_component,
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{core::ArcStr, layout::Length, properties::Padding},
};

use super::TextInputTheme;

/// The theme of [`PinInputView`]s.
#[derive(Clone, Debug, PartialEq)]
pub struct PinInputTheme {
    /// Background and border colors for each interaction state.
    pub colors: eloui_base::widgets::TextInputStateColors,
    /// Typography of entered characters.
    pub text_style: TextStyle,
    /// Color of entered characters.
    pub text_color: Color,
    /// Color of entered characters while disabled.
    pub disabled_text_color: Color,
    /// Color used for placeholders / inactive accents.
    pub placeholder_color: Color,
    /// Corner radius of each segment.
    pub corner_radius: Length,
    /// Border width of each segment.
    pub border_width: Length,
    /// Width of each segment.
    pub segment_width: Length,
    /// Height of each segment.
    pub segment_height: Length,
    /// Gap between segments.
    pub gap: Length,
    /// Outer padding around the whole control.
    pub padding: Padding,
}

impl PinInputTheme {
    /// Derives PIN input colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let input = TextInputTheme::from_color_scheme(scheme);
        Self {
            colors: input.colors,
            text_style: input.text_style,
            text_color: scheme.on_surface,
            disabled_text_color: scheme.on_surface.with_alpha(0.38),
            placeholder_color: scheme.on_surface_variant,
            corner_radius: input.corner_radius,
            border_width: input.border_width,
            segment_width: Length::px(40.0),
            segment_height: Length::px(input.text_style.line_height as f64 + 24.0),
            gap: Length::px(Spacing::default().sm),
            padding: Padding::ZERO,
        }
    }

    /// Derives PIN input colors and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let input = TextInputTheme::from_theme_data(data);
        Self {
            colors: input.colors,
            text_style: input.text_style,
            text_color: data.color(ColorRole::OnSurface),
            disabled_text_color: data.color(ColorRole::OnSurface).with_alpha(0.38),
            placeholder_color: data.color(ColorRole::OnSurfaceVariant),
            corner_radius: input.corner_radius,
            border_width: input.border_width,
            segment_width: Length::px(40.0),
            segment_height: Length::px(input.text_style.line_height as f64 + 2.0 * spacing.md),
            gap: Length::px(spacing.sm),
            padding: Padding::ZERO,
        }
    }
}

impl Default for PinInputTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for PinInputTheme {}

impl ComponentTheme for PinInputTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        PinInputTheme::from_theme_data(data)
    }
}

type PinCallback<State, Action> = Arc<dyn Fn(&mut State, String) -> Action + Send + Sync>;

/// Creates a themed segmented one-time-code / PIN input.
///
/// `value` is the controlled current code. `length` is the number of segments
/// shown; the value is clamped to that length. On input, paste, backspace or
/// delete, [`PinInputView::on_change`] receives the new value and the parent is
/// expected to store it.
pub fn pin_input<State: 'static, Action: 'static>(
    value: impl Into<ArcStr>,
    length: usize,
) -> PinInputView<State, Action> {
    PinInputView {
        value: value.into(),
        length: length.max(1),
        on_change: None,
        disabled: false,
        masked: false,
        mask_char: '•',
        theme: None,
        phantom: PhantomData,
    }
}

/// Alias of [`pin_input`] for one-time-code (OTP) fields.
pub fn otp_input<State: 'static, Action: 'static>(
    value: impl Into<ArcStr>,
    length: usize,
) -> PinInputView<State, Action> {
    pin_input(value, length)
}

/// The [`View`] created by [`pin_input`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct PinInputView<State: 'static, Action: 'static> {
    value: ArcStr,
    length: usize,
    on_change: Option<PinCallback<State, Action>>,
    disabled: bool,
    masked: bool,
    mask_char: char,
    theme: Option<PinInputTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> PinInputView<State, Action> {
    /// Sets the callback invoked with the new controlled value.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, String) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether the input is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Masks entered characters (useful for PINs).
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Sets the masking character.
    pub fn mask_char(mut self, mask_char: char) -> Self {
        self.mask_char = mask_char;
        self
    }

    /// Sets a per-instance theme override.
    pub fn theme(mut self, theme: PinInputTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> PinInputTheme {
        resolve_component(ctx, self.theme.as_ref())
    }
}

/// The resolved state retained by a [`PinInputView`] between rebuilds.
pub struct PinInputViewState {
    theme: PinInputTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for PinInputView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for PinInputView<State, Action> {
    type Element = Pod<ThemedPinInput>;
    type ViewState = PinInputViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);

        let widget = ThemedPinInput::new(self.value.clone(), self.length, theme.colors)
            .text_colors(
                theme.text_color,
                theme.disabled_text_color,
                theme.placeholder_color,
            )
            .metrics(
                theme.corner_radius,
                theme.border_width,
                theme.segment_width,
                theme.segment_height,
                theme.gap,
                theme.padding,
            )
            .focus_ring(focus_ring)
            .text_style(theme.text_style)
            .disabled(self.disabled)
            .masked(self.masked)
            .mask_char(self.mask_char);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, PinInputViewState { theme, focus_ring })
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
        let focus = focus_ring(ctx);
        let previous_theme = view_state.theme.clone();

        if theme != previous_theme {
            ThemedPinInput::set_state_colors(&mut element, theme.colors);
            ThemedPinInput::set_text_colors(
                &mut element,
                theme.text_color,
                theme.disabled_text_color,
                theme.placeholder_color,
            );
            ThemedPinInput::set_metrics(
                &mut element,
                theme.corner_radius,
                theme.border_width,
                theme.segment_width,
                theme.segment_height,
                theme.gap,
                theme.padding,
            );
            ThemedPinInput::set_text_style(&mut element, theme.text_style);
        }
        if focus != view_state.focus_ring {
            ThemedPinInput::set_focus_ring(&mut element, focus);
        }
        if self.disabled != prev.disabled {
            ThemedPinInput::set_disabled(&mut element, self.disabled);
        }
        if self.masked != prev.masked {
            ThemedPinInput::set_masked(&mut element, self.masked);
        }
        if self.mask_char != prev.mask_char {
            ThemedPinInput::set_mask_char(&mut element, self.mask_char);
        }
        if self.length != prev.length {
            ThemedPinInput::set_length(&mut element, self.length);
        }
        if self.value != prev.value || self.length != prev.length {
            ThemedPinInput::set_value(&mut element, self.value.clone());
        }

        view_state.theme = theme;
        view_state.focus_ring = focus;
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
        match message.take_message::<PinInputChanged>() {
            Some(changed) => match &self.on_change {
                Some(on_change) => {
                    MessageResult::Action(on_change(app_state, changed.value.to_string()))
                }
                None => MessageResult::Nop,
            },
            None => MessageResult::Nop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eloui_theme::TextVariant;

    fn view() -> PinInputView<(), ()> {
        pin_input("12", 6)
    }

    #[test]
    fn default_theme_uses_scheme_and_metrics() {
        let scheme = ColorScheme::default();
        let theme = PinInputTheme::default();
        let input = TextInputTheme::default();
        assert_eq!(theme.colors, input.colors);
        assert_eq!(theme.text_color, scheme.on_surface);
        assert_eq!(theme.segment_width, Length::px(40.0));
        assert_eq!(theme.gap, Length::px(Spacing::default().sm));
    }

    #[test]
    fn from_theme_data_uses_active_spacing_and_scheme() {
        let data = ThemeData::dark().with_spacing(Spacing {
            sm: 11.0,
            md: 9.0,
            ..Spacing::default()
        });
        let theme = PinInputTheme::from_theme_data(&data);
        assert_eq!(theme.text_color, data.color(ColorRole::OnSurface));
        assert_eq!(theme.gap, Length::px(11.0));
        assert_eq!(
            theme.segment_height,
            Length::px(data.text_style(TextVariant::BodyLarge).line_height as f64 + 18.0)
        );
        assert_eq!(data.component::<PinInputTheme>(), theme);
    }

    #[test]
    fn builders_store_configuration() {
        let view = view().disabled(true).masked(true).mask_char('*');
        assert!(view.disabled);
        assert!(view.masked);
        assert_eq!(view.mask_char, '*');
        assert_eq!(view.length, 6);
        assert_eq!(view.value.as_ref(), "12");
    }

    #[test]
    fn otp_input_alias_builds_same_view() {
        let view: PinInputView<(), ()> = otp_input("12", 6);
        assert_eq!(view.value.as_ref(), "12");
        assert_eq!(view.length, 6);
    }
}
