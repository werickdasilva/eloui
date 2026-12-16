//! Themed button view.

use std::{marker::PhantomData, sync::Arc};

use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, TextTheme, TextVariant, ThemeData,
        focus_ring, resolve_component,
    },
    widgets::{Button, ButtonStateColors, StatefulButtonColors},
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

/// The visual variant of a [`ButtonView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Filled button using the theme's `primary` role.
    #[default]
    Primary,
    /// Filled button using the theme's `secondary` role.
    Secondary,
    /// Filled button using the theme's `tertiary` role.
    Tertiary,
    /// Filled destructive button using the theme's `error` role.
    Danger,
    /// Transparent button with an outline border.
    Outline,
    /// Transparent button without a border.
    Ghost,
}

impl ButtonVariant {
    fn colors(self, theme: &ButtonTheme) -> StatefulButtonColors {
        match self {
            Self::Primary => theme.primary,
            Self::Secondary => theme.secondary,
            Self::Tertiary => theme.tertiary,
            Self::Danger => theme.danger,
            Self::Outline => theme.outline,
            Self::Ghost => theme.ghost,
        }
    }
}

/// The size of a [`ButtonView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    /// Compact button.
    Small,
    /// Default button size.
    #[default]
    Medium,
    /// Large button.
    Large,
}

impl ButtonSize {
    fn style(self, theme: &ButtonTheme) -> &ButtonSizeStyle {
        match self {
            Self::Small => &theme.small,
            Self::Medium => &theme.medium,
            Self::Large => &theme.large,
        }
    }
}

/// Typography and padding for one [`ButtonSize`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonSizeStyle {
    /// Font size in logical pixels.
    pub text_size: f32,
    /// Line height in logical pixels.
    pub line_height: f32,
    /// Vertical padding.
    pub padding_vertical: Length,
    /// Horizontal padding.
    pub padding_horizontal: Length,
}

impl ButtonSizeStyle {
    fn padding(self) -> Padding {
        Padding::from_vh(self.padding_vertical, self.padding_horizontal)
    }
}

/// The theme of [`ButtonView`]s.
///
/// A `ButtonTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one button with [`ButtonView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonTheme {
    /// Colors of [`ButtonVariant::Primary`] buttons.
    pub primary: StatefulButtonColors,
    /// Colors of [`ButtonVariant::Secondary`] buttons.
    pub secondary: StatefulButtonColors,
    /// Colors of [`ButtonVariant::Tertiary`] buttons.
    pub tertiary: StatefulButtonColors,
    /// Colors of [`ButtonVariant::Danger`] buttons.
    pub danger: StatefulButtonColors,
    /// Colors of [`ButtonVariant::Outline`] buttons.
    pub outline: StatefulButtonColors,
    /// Colors of [`ButtonVariant::Ghost`] buttons.
    pub ghost: StatefulButtonColors,
    /// Base label typography. Size and line height are selected per size.
    pub label_style: crate::theme::TextStyle,
    /// Corner radius of the button background and border.
    pub corner_radius: Length,
    /// Border width.
    pub border_width: Length,
    /// Small button metrics.
    pub small: ButtonSizeStyle,
    /// Medium button metrics.
    pub medium: ButtonSizeStyle,
    /// Large button metrics.
    pub large: ButtonSizeStyle,
}

impl ButtonTheme {
    /// Derives button colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let disabled = ButtonStateColors::new(
            scheme.surface_variant,
            scheme.outline_variant,
            scheme.on_surface_variant,
        );

        let primary = StatefulButtonColors::new(
            ButtonStateColors::new(scheme.primary, scheme.primary, scheme.on_primary),
            ButtonStateColors::new(
                darken(scheme.primary, 0.15),
                darken(scheme.primary, 0.15),
                scheme.on_primary,
            ),
            ButtonStateColors::new(
                darken(scheme.primary, 0.3),
                darken(scheme.primary, 0.3),
                scheme.on_primary,
            ),
            disabled,
        );
        let secondary = StatefulButtonColors::new(
            ButtonStateColors::new(scheme.secondary, scheme.secondary, scheme.on_secondary),
            ButtonStateColors::new(
                darken(scheme.secondary, 0.15),
                darken(scheme.secondary, 0.15),
                scheme.on_secondary,
            ),
            ButtonStateColors::new(
                darken(scheme.secondary, 0.3),
                darken(scheme.secondary, 0.3),
                scheme.on_secondary,
            ),
            disabled,
        );
        let tertiary = StatefulButtonColors::new(
            ButtonStateColors::new(scheme.tertiary, scheme.tertiary, scheme.on_tertiary),
            ButtonStateColors::new(
                darken(scheme.tertiary, 0.15),
                darken(scheme.tertiary, 0.15),
                scheme.on_tertiary,
            ),
            ButtonStateColors::new(
                darken(scheme.tertiary, 0.3),
                darken(scheme.tertiary, 0.3),
                scheme.on_tertiary,
            ),
            disabled,
        );
        let danger = StatefulButtonColors::new(
            ButtonStateColors::new(scheme.error, scheme.error, scheme.on_error),
            ButtonStateColors::new(
                darken(scheme.error, 0.15),
                darken(scheme.error, 0.15),
                scheme.on_error,
            ),
            ButtonStateColors::new(
                darken(scheme.error, 0.3),
                darken(scheme.error, 0.3),
                scheme.on_error,
            ),
            disabled,
        );
        let outline = StatefulButtonColors::new(
            ButtonStateColors::new(Color::TRANSPARENT, scheme.outline, scheme.on_surface),
            ButtonStateColors::new(scheme.surface_variant, scheme.outline, scheme.on_surface),
            ButtonStateColors::new(
                darken(scheme.surface_variant, 0.08),
                scheme.outline,
                scheme.on_surface,
            ),
            disabled,
        );
        let ghost = StatefulButtonColors::new(
            ButtonStateColors::new(
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                scheme.on_surface_variant,
            ),
            ButtonStateColors::new(
                scheme.surface_variant,
                Color::TRANSPARENT,
                scheme.on_surface,
            ),
            ButtonStateColors::new(
                darken(scheme.surface_variant, 0.08),
                Color::TRANSPARENT,
                scheme.on_surface,
            ),
            disabled,
        );

        Self {
            primary,
            secondary,
            tertiary,
            danger,
            outline,
            ghost,
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::LabelLarge),
            corner_radius: Length::px(8.0),
            border_width: Length::px(1.0),
            small: ButtonSizeStyle {
                text_size: 12.0,
                line_height: 16.0,
                padding_vertical: Length::px(4.0),
                padding_horizontal: Length::px(8.0),
            },
            medium: ButtonSizeStyle {
                text_size: 14.0,
                line_height: 20.0,
                padding_vertical: Length::px(8.0),
                padding_horizontal: Length::px(12.0),
            },
            large: ButtonSizeStyle {
                text_size: 16.0,
                line_height: 24.0,
                padding_vertical: Length::px(12.0),
                padding_horizontal: Length::px(16.0),
            },
        }
    }

    /// Derives button colors and metrics from the complete theme.
    pub fn from_theme_data(theme: &ThemeData) -> Self {
        let mut button = Self::from_color_scheme(theme.color_scheme());
        let spacing = theme.spacing();
        button.label_style = theme.text_style(TextVariant::LabelLarge);
        button.corner_radius = Length::px(theme.radius().lg);
        button.small.padding_vertical = Length::px(spacing.xs);
        button.small.padding_horizontal = Length::px(spacing.sm);
        button.medium.padding_vertical = Length::px(spacing.sm);
        button.medium.padding_horizontal = Length::px(spacing.md);
        button.large.padding_vertical = Length::px(spacing.md);
        button.large.padding_horizontal = Length::px(spacing.lg);
        button
    }
}

impl Default for ButtonTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for ButtonTheme {}

impl ComponentTheme for ButtonTheme {
    fn from_theme_data(theme: &ThemeData) -> Self {
        ButtonTheme::from_theme_data(theme)
    }
}

fn darken(color: Color, amount: f32) -> Color {
    let [r, g, b, a] = color.components;
    let channel = |value: f32| ((value * (1.0 - amount) * 255.0).round().clamp(0.0, 255.0)) as u8;
    Color::from_rgba8(
        channel(r),
        channel(g),
        channel(b),
        (a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Creates a themed button with the given label.
///
/// Set the press callback with [`ButtonView::on_press`]. A button without a
/// callback is still rendered and focusable, but emits no action when
/// activated.
pub fn button<State: 'static, Action: 'static>(
    label: impl Into<ArcStr>,
) -> ButtonView<State, Action> {
    ButtonView {
        variant: ButtonVariant::Primary,
        size: ButtonSize::Medium,
        label: label.into(),
        on_press: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

type PressCallback<State, Action> = Arc<dyn Fn(&mut State) -> Action + Send + Sync>;

/// The [`View`] created by [`button`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ButtonView<State: 'static, Action: 'static> {
    variant: ButtonVariant,
    size: ButtonSize,
    label: ArcStr,
    on_press: Option<PressCallback<State, Action>>,
    disabled: bool,
    theme: Option<ButtonTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> ButtonView<State, Action> {
    /// Sets the callback invoked when the button is activated.
    ///
    /// Activation happens via primary pointer click, keyboard (`Space` or
    /// `Enter`), or the accessibility `Click` action.
    pub fn on_press(
        mut self,
        on_press: impl Fn(&mut State) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_press = Some(Arc::new(on_press));
        self
    }

    /// Sets the visual variant.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Uses the primary variant.
    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Primary)
    }

    /// Uses the secondary variant.
    pub fn secondary(self) -> Self {
        self.variant(ButtonVariant::Secondary)
    }

    /// Uses the tertiary variant.
    pub fn tertiary(self) -> Self {
        self.variant(ButtonVariant::Tertiary)
    }

    /// Uses the destructive danger variant.
    pub fn danger(self) -> Self {
        self.variant(ButtonVariant::Danger)
    }

    /// Uses the outline variant.
    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }

    /// Uses the transparent ghost variant.
    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    /// Sets the button size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `ButtonTheme` provided in the environment
    /// and over the button theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: ButtonTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ButtonTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn styled_label(
        &self,
        theme: &ButtonTheme,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let size = self.size.style(theme);
        let foreground = self.variant.colors(theme).normal.foreground;
        label(self.label.clone())
            .text_size(size.text_size)
            .weight(theme.label_style.font_weight)
            .line_height(LineHeight::Absolute(size.line_height))
            .letter_spacing(theme.label_style.letter_spacing)
            .color(foreground)
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0xb7a1_e3d5);

/// The resolved state retained by a [`ButtonView`] between rebuilds.
pub struct ButtonViewState {
    theme: ButtonTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for ButtonView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for ButtonView<State, Action> {
    type Element = Pod<Button>;
    type ViewState = ButtonViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme).build(ctx, app_state)
        });

        let widget = Button::new(
            label_element.new_widget.erased(),
            self.variant.colors(&theme),
            theme.corner_radius,
            theme.border_width,
        )
        .focus_ring(focus_ring)
        .disabled(self.disabled);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget
                .properties
                .insert(self.size.style(&theme).padding());
            pod
        });

        (element, ButtonViewState { theme, focus_ring })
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

        if theme_changed || self.variant != prev.variant {
            Button::set_colors(&mut element, self.variant.colors(&theme));
        }
        if theme_changed {
            Button::set_corner_radius(&mut element, theme.corner_radius);
            Button::set_border_width(&mut element, theme.border_width);
        }
        if focus_ring != view_state.focus_ring {
            Button::set_focus_ring(&mut element, focus_ring);
        }
        if theme_changed || self.size != prev.size {
            element.insert_prop(self.size.style(&theme).padding());
        }
        if self.disabled != prev.disabled {
            Button::set_disabled(&mut element, self.disabled);
        }

        let label_view = self.styled_label(&theme);
        let prev_label_view = prev.styled_label(&previous_theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                Button::label_mut(&mut element).downcast(),
                app_state,
            );
        });

        view_state.theme = theme;
        view_state.focus_ring = focus_ring;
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
                Button::label_mut(&mut element).downcast(),
            );
        });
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
            Some(LABEL_VIEW_ID) => {
                let label_view = self.styled_label(&view_state.theme);
                let mut label_state = ();
                label_view.message(
                    &mut label_state,
                    message,
                    Button::label_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<xilem::masonry::widgets::ButtonPress>() {
                Some(press) => match press.button {
                    None | Some(xilem::masonry::core::PointerButton::Primary) => {
                        match &self.on_press {
                            Some(on_press) => MessageResult::Action(on_press(app_state)),
                            None => MessageResult::Nop,
                        }
                    }
                    _ => MessageResult::Nop,
                },
                None => MessageResult::Nop,
            },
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
        let theme = ButtonTheme::default();
        assert_eq!(theme.primary.normal.background, scheme.primary);
        assert_eq!(theme.primary.normal.foreground, scheme.on_primary);
        assert_eq!(theme.danger.normal.background, scheme.error);
    }

    #[test]
    fn from_theme_data_uses_active_scheme() {
        let data = ThemeData::dark();
        let theme = ButtonTheme::from_theme_data(&data);
        assert_eq!(
            theme.primary.normal.background,
            data.color(ColorRole::Primary)
        );
        assert_eq!(
            theme.primary.normal.foreground,
            data.color(ColorRole::OnPrimary)
        );
    }

    #[test]
    fn states_are_derived_for_each_variant() {
        let theme = ButtonTheme::default();
        assert_ne!(
            theme.primary.normal.background,
            theme.primary.hovered.background
        );
        assert_ne!(
            theme.primary.hovered.background,
            theme.primary.active.background
        );
        assert_ne!(
            theme.primary.disabled.background,
            theme.primary.normal.background
        );
        assert_eq!(theme.ghost.normal.background, Color::TRANSPARENT);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let button = data.component::<ButtonTheme>();
        assert_eq!(
            button.primary.normal.background,
            data.color(ColorRole::Primary)
        );
        assert_eq!(
            button.primary.normal.foreground,
            data.color(ColorRole::OnPrimary)
        );
    }
}
