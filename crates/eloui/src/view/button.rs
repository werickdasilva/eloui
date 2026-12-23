//! Themed button view.

use std::{any::Any, marker::PhantomData, sync::Arc};

use super::color::darken;
pub use crate::widgets::ButtonIconPosition;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, Spacing, TextTheme, TextVariant, ThemeData,
        focus_ring, resolve_component,
    },
    widgets::{Button, ButtonStateColors, StatefulButtonColors},
};
use xilem::{
    AnyWidgetView, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        core::{ArcStr, Widget, WidgetMut},
        layout::Length,
        parley::LineHeight,
        properties::Padding,
        widgets::{Label as MasonryLabel, Passthrough},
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
    pub(crate) fn colors(self, theme: &ButtonTheme) -> StatefulButtonColors {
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
    pub(crate) fn style(self, theme: &ButtonTheme) -> &ButtonSizeStyle {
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
    /// Box size of the loading spinner shown while [`ButtonView::loading`] is set.
    pub loading_size: Length,
}

impl ButtonSizeStyle {
    pub(crate) fn padding(self) -> Padding {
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
    /// Gap between an optional icon and the label.
    pub icon_gap: Length,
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

        let spacing = Spacing::default();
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
            icon_gap: Length::px(spacing.sm),
            small: ButtonSizeStyle {
                text_size: 12.0,
                line_height: 16.0,
                padding_vertical: Length::px(4.0),
                padding_horizontal: Length::px(8.0),
                loading_size: Length::px(16.0),
            },
            medium: ButtonSizeStyle {
                text_size: 14.0,
                line_height: 20.0,
                padding_vertical: Length::px(8.0),
                padding_horizontal: Length::px(12.0),
                loading_size: Length::px(20.0),
            },
            large: ButtonSizeStyle {
                text_size: 16.0,
                line_height: 24.0,
                padding_vertical: Length::px(12.0),
                padding_horizontal: Length::px(16.0),
                loading_size: Length::px(24.0),
            },
        }
    }

    /// Derives button colors and metrics from the complete theme.
    pub fn from_theme_data(theme: &ThemeData) -> Self {
        let mut button = Self::from_color_scheme(theme.color_scheme());
        let spacing = theme.spacing();
        button.label_style = theme.text_style(TextVariant::LabelLarge);
        button.corner_radius = Length::px(theme.radius().lg);
        button.icon_gap = Length::px(spacing.sm);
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
        icon: None,
        icon_only: false,
        icon_position: ButtonIconPosition::Left,
        on_press: None,
        disabled: false,
        loading: false,
        accessibility_label: None,
        theme: None,
        phantom: PhantomData,
    }
}

/// Creates a themed button that shows only an icon, without a text label.
///
/// Since there is no visible text, set an accessible name with
/// [`ButtonView::accessibility_label`] so assistive technologies can
/// announce the button's purpose.
pub fn icon_button<State: 'static, Action: 'static>(
    icon: impl WidgetView<State, Action>,
) -> ButtonView<State, Action> {
    ButtonView {
        icon: Some(Arc::from(icon.boxed())),
        icon_only: true,
        ..button("")
    }
}

type PressCallback<State, Action> = Arc<dyn Fn(&mut State) -> Action + Send + Sync>;

/// The [`View`] created by [`button`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ButtonView<State: 'static, Action: 'static> {
    variant: ButtonVariant,
    size: ButtonSize,
    label: ArcStr,
    icon: Option<Arc<AnyWidgetView<State, Action>>>,
    icon_only: bool,
    icon_position: ButtonIconPosition,
    on_press: Option<PressCallback<State, Action>>,
    disabled: bool,
    loading: bool,
    accessibility_label: Option<ArcStr>,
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

    /// Sets an optional icon view shown next to the label.
    ///
    /// The icon keeps its own color and size. For a consistent look, style it
    /// to match the button's variant foreground color.
    pub fn icon(mut self, icon: impl WidgetView<State, Action>) -> Self {
        self.icon = Some(Arc::from(icon.boxed()));
        self
    }

    /// Sets the horizontal placement of the icon relative to the label.
    ///
    /// Defaults to [`ButtonIconPosition::Left`]. Has no effect when no icon is
    /// set.
    pub fn icon_position(mut self, position: ButtonIconPosition) -> Self {
        self.icon_position = position;
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the accessible name announced for the button.
    ///
    /// This overrides the visible label for assistive technologies. It is
    /// mainly useful for [`icon_button`]s, which have no visible text.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets whether the button is in a loading state.
    ///
    /// While loading, the button ignores activation and shows an animated
    /// spinner in place of its label and icon. The spinner size comes from
    /// the active [`ButtonSize`] style.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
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

    /// The padding applied to the button: square for icon-only buttons.
    fn resolved_padding(&self, theme: &ButtonTheme) -> Padding {
        let size = self.size.style(theme);
        if self.icon_only {
            Padding::all(size.padding_vertical)
        } else {
            size.padding()
        }
    }

    /// The gap between icon and label; icon-only buttons have no label.
    fn resolved_icon_gap(&self, theme: &ButtonTheme) -> Length {
        if self.icon_only {
            Length::ZERO
        } else {
            theme.icon_gap
        }
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0xb7a1_e3d5);
const ICON_VIEW_ID: ViewId = ViewId::new(0xb7a1_e3d6);

/// The resolved state retained by a [`ButtonView`] between rebuilds.
pub struct ButtonViewState {
    theme: ButtonTheme,
    focus_ring: FocusRing,
    icon_state: Option<Box<dyn Any>>,
}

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

        let mut widget = Button::new(
            label_element.new_widget.erased(),
            self.variant.colors(&theme),
            theme.corner_radius,
            theme.border_width,
        )
        .icon_position(self.icon_position)
        .icon_gap(self.resolved_icon_gap(&theme))
        .focus_ring(focus_ring)
        .disabled(self.disabled)
        .loading(self.loading)
        .loading_size(self.size.style(&theme).loading_size);

        if let Some(label) = &self.accessibility_label {
            widget = widget.accessibility_label(label.clone());
        }

        let icon_state: Option<Box<dyn Any>> = match &self.icon {
            Some(icon) => {
                let (icon_element, icon_state) =
                    ctx.with_id(ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                widget = widget.icon(icon_element.new_widget.erased());
                Some(Box::new(icon_state))
            }
            None => None,
        };

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget
                .properties
                .insert(self.resolved_padding(&theme));
            pod
        });

        (
            element,
            ButtonViewState {
                theme,
                focus_ring,
                icon_state,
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

        if theme_changed || self.variant != prev.variant {
            Button::set_colors(&mut element, self.variant.colors(&theme));
        }
        if theme_changed {
            Button::set_corner_radius(&mut element, theme.corner_radius);
            Button::set_border_width(&mut element, theme.border_width);
        }
        if theme_changed || self.icon_only != prev.icon_only {
            Button::set_icon_gap(&mut element, self.resolved_icon_gap(&theme));
        }
        if self.icon_position != prev.icon_position {
            Button::set_icon_position(&mut element, self.icon_position);
        }
        if focus_ring != view_state.focus_ring {
            Button::set_focus_ring(&mut element, focus_ring);
        }
        if theme_changed || self.size != prev.size || self.icon_only != prev.icon_only {
            element.insert_prop(self.resolved_padding(&theme));
            Button::set_loading_size(&mut element, self.size.style(&theme).loading_size);
        }
        if self.disabled != prev.disabled {
            Button::set_disabled(&mut element, self.disabled);
        }
        if self.loading != prev.loading {
            Button::set_loading(&mut element, self.loading);
        }
        if self.accessibility_label != prev.accessibility_label {
            Button::set_accessibility_label(&mut element, self.accessibility_label.clone());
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

        match (&self.icon, &prev.icon) {
            (Some(icon), Some(prev_icon)) => {
                let mut icon_state = view_state
                    .icon_state
                    .take()
                    .expect("button icon state missing");
                let child = Button::icon_mut(&mut element).expect("button icon child missing");
                ctx.with_id(ICON_VIEW_ID, |ctx| {
                    rebuild_icon_inner(
                        &**icon,
                        &**prev_icon,
                        &mut icon_state,
                        ctx,
                        child,
                        app_state,
                    );
                });
                view_state.icon_state = Some(icon_state);
            }
            (Some(icon), None) => {
                let (icon_element, icon_state) =
                    ctx.with_id(ICON_VIEW_ID, |ctx| icon.build(ctx, app_state));
                Button::set_icon(&mut element, icon_element.new_widget.erased());
                view_state.icon_state = Some(Box::new(icon_state));
            }
            (None, Some(prev_icon)) => {
                if let Some(mut icon_state) = view_state.icon_state.take() {
                    let child = Button::icon_mut(&mut element).expect("button icon child missing");
                    ctx.with_id(ICON_VIEW_ID, |ctx| {
                        teardown_icon_inner(&**prev_icon, &mut icon_state, ctx, child);
                    });
                }
                Button::remove_icon(&mut element);
            }
            (None, None) => {}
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
        let label_view = self.styled_label(&view_state.theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.teardown(
                &mut label_state,
                ctx,
                Button::label_mut(&mut element).downcast(),
            );
        });
        if let Some(icon) = &self.icon
            && let Some(mut icon_state) = view_state.icon_state.take()
        {
            let child = Button::icon_mut(&mut element).expect("button icon child missing");
            ctx.with_id(ICON_VIEW_ID, |ctx| {
                teardown_icon_inner(&**icon, &mut icon_state, ctx, child);
            });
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
            Some(ICON_VIEW_ID) => {
                let Some(icon) = &self.icon else {
                    return MessageResult::Nop;
                };
                let Some(icon_state) = view_state.icon_state.as_mut() else {
                    return MessageResult::Nop;
                };
                let child = Button::icon_mut(&mut element).expect("button icon child missing");
                message_icon_inner(&**icon, icon_state, message, child, app_state)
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
        assert_eq!(button.icon_gap, Length::px(data.spacing().sm));
    }

    #[test]
    fn button_defaults_to_no_icon_and_left_position() {
        let view: ButtonView<(), ()> = button("Save");
        assert!(view.icon.is_none());
        assert_eq!(view.icon_position, ButtonIconPosition::Left);
        assert!(!view.loading);
        assert_eq!(ButtonIconPosition::default(), ButtonIconPosition::Left);
        assert_eq!(
            ButtonTheme::default().icon_gap,
            Length::px(Spacing::default().sm)
        );
    }

    #[test]
    fn button_icon_builders_preserve_values() {
        let view: ButtonView<(), ()> = button("Save")
            .icon(label("icon"))
            .icon_position(ButtonIconPosition::Right);
        assert!(view.icon.is_some());
        assert_eq!(view.icon_position, ButtonIconPosition::Right);
    }

    #[test]
    fn button_loading_builder_preserves_value() {
        let view: ButtonView<(), ()> = button("Save").loading(true);
        assert!(view.loading);
        assert_eq!(ButtonTheme::default().medium.loading_size, Length::px(20.0));
    }

    #[test]
    fn icon_button_has_no_label_and_square_padding() {
        let view: ButtonView<(), ()> = icon_button(label("icon"));
        assert!(view.icon_only);
        assert!(view.icon.is_some());
        assert!(view.label.is_empty());

        let theme = ButtonTheme::default();
        let size = ButtonSize::Medium.style(&theme);
        assert_eq!(
            view.resolved_padding(&theme),
            Padding::all(size.padding_vertical)
        );
        assert_eq!(view.resolved_icon_gap(&theme), Length::ZERO);

        let regular: ButtonView<(), ()> = button("Save");
        assert!(!regular.icon_only);
        assert_eq!(regular.resolved_padding(&theme), size.padding());
        assert_eq!(regular.resolved_icon_gap(&theme), theme.icon_gap);
    }

    #[test]
    fn accessibility_label_builder_preserves_value() {
        let view: ButtonView<(), ()> = button("Save").accessibility_label("Guardar");
        assert_eq!(view.accessibility_label.as_deref(), Some("Guardar"));

        let icon_only: ButtonView<(), ()> =
            icon_button(label("icon")).accessibility_label("Delete");
        assert_eq!(icon_only.accessibility_label.as_deref(), Some("Delete"));
    }
}
