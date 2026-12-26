//! Themed toggle button view.

use std::{marker::PhantomData, sync::Arc};

use super::button::{ButtonSize, ButtonSizeStyle};
use super::color::darken;
use eloui_base::widgets::{
    ButtonStateColors, StatefulButtonColors, ToggleButton, ToggleButtonToggled,
};
use eloui_theme::{
    Color, ColorScheme, ComponentTheme, FocusRing, Spacing, TextStyle, TextTheme, TextVariant,
    ThemeData, focus_ring, resolve_component,
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length, parley::LineHeight, widgets::Label as MasonryLabel},
    style::Style,
    view::label,
};

/// The theme of [`ToggleButtonView`]s.
///
/// A `ToggleButtonTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one toggle button with [`ToggleButtonView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct ToggleButtonTheme {
    /// Colors used when the button is not selected.
    pub unselected: StatefulButtonColors,
    /// Colors used when the button is selected.
    pub selected: StatefulButtonColors,
    /// Base label typography. Size and line height are selected per size.
    pub label_style: TextStyle,
    /// Corner radius.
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

impl ToggleButtonTheme {
    /// Derives toggle button colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let disabled = ButtonStateColors::new(
            scheme.surface_variant,
            scheme.outline_variant,
            scheme.on_surface_variant,
        );
        let unselected = StatefulButtonColors::new(
            ButtonStateColors::new(Color::TRANSPARENT, scheme.outline, scheme.on_surface),
            ButtonStateColors::new(
                scheme.surface_container_high,
                scheme.outline,
                scheme.on_surface,
            ),
            ButtonStateColors::new(
                scheme.surface_container_highest,
                scheme.outline,
                scheme.on_surface,
            ),
            disabled,
        );
        let selected = StatefulButtonColors::new(
            ButtonStateColors::new(
                scheme.secondary_container,
                scheme.secondary_container,
                scheme.on_secondary_container,
            ),
            ButtonStateColors::new(
                darken(scheme.secondary_container, 0.08),
                darken(scheme.secondary_container, 0.08),
                scheme.on_secondary_container,
            ),
            ButtonStateColors::new(
                darken(scheme.secondary_container, 0.16),
                darken(scheme.secondary_container, 0.16),
                scheme.on_secondary_container,
            ),
            disabled,
        );
        let text_theme = TextTheme::from_color_scheme(scheme);
        let spacing = Spacing::default();
        Self {
            unselected,
            selected,
            label_style: text_theme.style(TextVariant::LabelLarge),
            corner_radius: Length::px(8.0),
            border_width: Length::px(1.0),
            small: ButtonSizeStyle {
                text_size: 12.0,
                line_height: 16.0,
                padding_vertical: Length::px(spacing.xs),
                padding_horizontal: Length::px(spacing.sm),
                loading_size: Length::px(14.0),
            },
            medium: ButtonSizeStyle {
                text_size: 14.0,
                line_height: 20.0,
                padding_vertical: Length::px(spacing.sm),
                padding_horizontal: Length::px(spacing.md),
                loading_size: Length::px(16.0),
            },
            large: ButtonSizeStyle {
                text_size: 16.0,
                line_height: 24.0,
                padding_vertical: Length::px(spacing.sm + 2.0),
                padding_horizontal: Length::px(spacing.lg),
                loading_size: Length::px(18.0),
            },
        }
    }

    /// Derives toggle button colors and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        theme.label_style = data.text_style(TextVariant::LabelLarge);
        let spacing = data.spacing();
        let radius = data.radius();
        theme.corner_radius = Length::px(radius.md);
        theme.small.padding_vertical = Length::px(spacing.xs);
        theme.small.padding_horizontal = Length::px(spacing.sm);
        theme.medium.padding_vertical = Length::px(spacing.sm);
        theme.medium.padding_horizontal = Length::px(spacing.md);
        theme.large.padding_vertical = Length::px(spacing.sm + 2.0);
        theme.large.padding_horizontal = Length::px(spacing.lg);
        theme
    }

    fn size_style(&self, size: ButtonSize) -> &ButtonSizeStyle {
        match size {
            ButtonSize::Small => &self.small,
            ButtonSize::Medium => &self.medium,
            ButtonSize::Large => &self.large,
        }
    }
}

impl Default for ToggleButtonTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for ToggleButtonTheme {}

impl ComponentTheme for ToggleButtonTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        ToggleButtonTheme::from_theme_data(data)
    }
}

type ToggleCallback<State, Action> = Arc<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

/// Creates a themed toggle button.
///
/// The button is controlled: `selected` sets the current state and
/// [`ToggleButtonView::on_change`] receives the target state when activated.
pub fn toggle_button<State: 'static, Action: 'static>(
    label: impl Into<ArcStr>,
    selected: bool,
) -> ToggleButtonView<State, Action> {
    ToggleButtonView {
        label: label.into(),
        selected,
        on_change: None,
        disabled: false,
        accessibility_label: None,
        size: ButtonSize::default(),
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`toggle_button`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ToggleButtonView<State: 'static, Action: 'static> {
    label: ArcStr,
    selected: bool,
    on_change: Option<ToggleCallback<State, Action>>,
    disabled: bool,
    accessibility_label: Option<ArcStr>,
    size: ButtonSize,
    theme: Option<ToggleButtonTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> ToggleButtonView<State, Action> {
    /// Sets the callback invoked with the target selected state.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets an accessible name overriding the name derived from the label.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the button size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Uses the small size preset.
    pub fn small(self) -> Self {
        self.size(ButtonSize::Small)
    }

    /// Uses the medium size preset.
    pub fn medium(self) -> Self {
        self.size(ButtonSize::Medium)
    }

    /// Uses the large size preset.
    pub fn large(self) -> Self {
        self.size(ButtonSize::Large)
    }

    /// Sets a per-instance theme override.
    pub fn theme(mut self, theme: ToggleButtonTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ToggleButtonTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn styled_label(
        &self,
        theme: &ToggleButtonTheme,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let size = theme.size_style(self.size);
        let color = if self.disabled {
            theme.unselected.disabled.foreground
        } else if self.selected {
            theme.selected.normal.foreground
        } else {
            theme.unselected.normal.foreground
        };
        label(self.label.clone())
            .text_size(size.text_size)
            .weight(theme.label_style.font_weight)
            .line_height(LineHeight::Absolute(size.line_height))
            .letter_spacing(theme.label_style.letter_spacing)
            .color(color)
    }
}

const LABEL_VIEW_ID: ViewId = ViewId::new(0x70_66_62_01);

/// The resolved state retained by a [`ToggleButtonView`] between rebuilds.
pub struct ToggleButtonViewState {
    theme: ToggleButtonTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for ToggleButtonView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for ToggleButtonView<State, Action>
{
    type Element = Pod<ToggleButton>;
    type ViewState = ToggleButtonViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let size = theme.size_style(self.size);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme).build(ctx, app_state)
        });

        let mut widget = ToggleButton::new(
            label_element.new_widget.erased(),
            theme.unselected,
            theme.selected,
            theme.corner_radius,
            theme.border_width,
        )
        .selected(self.selected)
        .focus_ring(focus_ring)
        .disabled(self.disabled);
        if let Some(label) = &self.accessibility_label {
            widget = widget.accessibility_label(label.clone());
        }

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod.new_widget.properties.insert(size.padding());
            pod
        });

        (element, ToggleButtonViewState { theme, focus_ring })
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
        let size = theme.size_style(self.size);

        if theme != view_state.theme || self.size != prev.size {
            ToggleButton::set_state_colors(&mut element, theme.unselected, theme.selected);
            ToggleButton::set_corner_radius(&mut element, theme.corner_radius);
            ToggleButton::set_border_width(&mut element, theme.border_width);
            element.insert_prop(size.padding());
        }
        if focus_ring != view_state.focus_ring {
            ToggleButton::set_focus_ring(&mut element, focus_ring);
        }
        if self.selected != prev.selected {
            ToggleButton::set_selected(&mut element, self.selected);
        }
        if self.disabled != prev.disabled {
            ToggleButton::set_disabled(&mut element, self.disabled);
        }
        if self.accessibility_label != prev.accessibility_label {
            ToggleButton::set_accessibility_label(&mut element, self.accessibility_label.clone());
        }

        let label_view = self.styled_label(&theme);
        let prev_label_view = prev.styled_label(&view_state.theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                ToggleButton::label_mut(&mut element).downcast(),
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
                ToggleButton::label_mut(&mut element).downcast(),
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
                    ToggleButton::label_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<ToggleButtonToggled>() {
                Some(toggled) => match &self.on_change {
                    Some(on_change) => MessageResult::Action(on_change(app_state, toggled.0)),
                    None => MessageResult::Nop,
                },
                None => MessageResult::Nop,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = ToggleButtonTheme::default();
        let expected = ToggleButtonTheme::from_color_scheme(&scheme);
        assert_eq!(theme.unselected, expected.unselected);
        assert_eq!(theme.selected, expected.selected);
        assert_eq!(theme.corner_radius, expected.corner_radius);
    }

    #[test]
    fn from_theme_data_uses_active_scheme() {
        let data = ThemeData::dark();
        let theme = ToggleButtonTheme::from_theme_data(&data);
        assert_eq!(
            theme.selected.normal.background,
            data.color_scheme().secondary_container
        );
        assert_eq!(theme.corner_radius, Length::px(data.radius().md));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::dark();
        let theme = data.component::<ToggleButtonTheme>();
        assert_eq!(theme, ToggleButtonTheme::from_theme_data(&data));
    }
}
