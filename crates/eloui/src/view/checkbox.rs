//! Themed checkbox view.

use std::{marker::PhantomData, sync::Arc};

use super::color::darken;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, TextStyle, TextTheme, TextVariant,
        ThemeData, focus_ring, resolve_component,
    },
    widgets::{ButtonStateColors, Checkbox, CheckboxToggled, StatefulButtonColors},
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length, parley::LineHeight, widgets::Label as MasonryLabel},
    style::Style,
    view::label,
};

/// The theme of [`CheckboxView`]s.
///
/// A `CheckboxTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one checkbox with [`CheckboxView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct CheckboxTheme {
    /// Colors of the box while unchecked, per interaction state.
    /// `foreground` is unused while unchecked.
    pub unchecked: StatefulButtonColors,
    /// Colors of the box while checked, per interaction state.
    /// `foreground` is the checkmark color.
    pub checked: StatefulButtonColors,
    /// Typography of the label. Its color is used while enabled.
    pub label_style: TextStyle,
    /// Label color while disabled.
    pub label_disabled_color: Color,
    /// Side length of the checkbox box.
    pub size: Length,
    /// Border width of the box.
    pub border_width: Length,
    /// Corner radius of the box.
    pub corner_radius: Length,
    /// Stroke width of the checkmark.
    pub check_width: Length,
    /// Gap between the box and the label.
    pub gap: Length,
}

impl CheckboxTheme {
    /// Derives checkbox colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let disabled = ButtonStateColors::new(
            scheme.surface_container_high,
            scheme.outline_variant,
            scheme.on_surface_variant,
        );
        let hovered_primary = darken(scheme.primary, 0.15);
        let active_primary = darken(scheme.primary, 0.30);

        Self {
            unchecked: StatefulButtonColors::new(
                ButtonStateColors::new(
                    Color::TRANSPARENT,
                    scheme.on_surface_variant,
                    scheme.primary,
                ),
                ButtonStateColors::new(
                    scheme.surface_container_high,
                    scheme.on_surface,
                    scheme.primary,
                ),
                ButtonStateColors::new(
                    scheme.surface_container_high,
                    scheme.primary,
                    scheme.primary,
                ),
                disabled,
            ),
            checked: StatefulButtonColors::new(
                ButtonStateColors::new(scheme.primary, scheme.primary, scheme.on_primary),
                ButtonStateColors::new(hovered_primary, hovered_primary, scheme.on_primary),
                ButtonStateColors::new(active_primary, active_primary, scheme.on_primary),
                disabled,
            ),
            label_style: TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium),
            label_disabled_color: scheme.on_surface_variant,
            size: Length::px(20.0),
            border_width: Length::px(2.0),
            corner_radius: Length::px(4.0),
            check_width: Length::px(2.0),
            gap: Length::px(8.0),
        }
    }

    /// Derives checkbox colors, typography and metrics from the complete
    /// theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut checkbox = Self::from_color_scheme(data.color_scheme());
        checkbox.label_style = data.text_style(TextVariant::BodyMedium);
        checkbox.gap = Length::px(data.spacing().sm);
        checkbox.corner_radius = Length::px(data.radius().sm);
        checkbox
    }
}

impl Default for CheckboxTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for CheckboxTheme {}

impl ComponentTheme for CheckboxTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        CheckboxTheme::from_theme_data(data)
    }
}

type CheckboxCallback<State, Action> = Arc<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

/// Creates a themed checkbox with the given controlled checked state.
///
/// Set the label with [`CheckboxView::label`] and handle toggles with
/// [`CheckboxView::on_change`]. Without a callback the checkbox is still
/// rendered and focusable, but emits no action when activated.
///
/// Use [`CheckboxView::indeterminate`] for the mixed state shown by
/// "select all" style parents when only some children are checked.
pub fn checkbox<State: 'static, Action: 'static>(checked: bool) -> CheckboxView<State, Action> {
    CheckboxView {
        label: ArcStr::default(),
        checked,
        indeterminate: false,
        on_change: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`checkbox`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct CheckboxView<State: 'static, Action: 'static> {
    label: ArcStr,
    checked: bool,
    indeterminate: bool,
    on_change: Option<CheckboxCallback<State, Action>>,
    disabled: bool,
    theme: Option<CheckboxTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> CheckboxView<State, Action> {
    /// Sets the label shown next to the box.
    pub fn label(mut self, label: impl Into<ArcStr>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets the callback invoked with the target checked state when toggled.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether the checkbox is indeterminate.
    ///
    /// The box paints a horizontal dash instead of the checkmark and is
    /// exposed to accessibility services as mixed. The `checked` value is
    /// retained underneath: activating the checkbox reports `true` as the
    /// target state, so a "select all" parent can resolve the mixed state
    /// by checking every child.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Sets whether the checkbox is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `CheckboxTheme` provided in the
    /// environment and over the checkbox theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: CheckboxTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> CheckboxTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn styled_label(
        &self,
        theme: &CheckboxTheme,
    ) -> impl View<State, Action, ViewCtx, ViewState = (), Element = Pod<MasonryLabel>> {
        let color = if self.disabled {
            theme.label_disabled_color
        } else {
            theme.label_style.color
        };
        label(self.label.clone())
            .text_size(theme.label_style.font_size)
            .weight(theme.label_style.font_weight)
            .line_height(LineHeight::Absolute(theme.label_style.line_height))
            .letter_spacing(theme.label_style.letter_spacing)
            .color(color)
    }
}

/// Use a distinctive number here to catch message-routing bugs.
const LABEL_VIEW_ID: ViewId = ViewId::new(0x9c3a_f1d7);

/// The resolved state retained by a [`CheckboxView`] between rebuilds.
pub struct CheckboxViewState {
    theme: CheckboxTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for CheckboxView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for CheckboxView<State, Action> {
    type Element = Pod<Checkbox>;
    type ViewState = CheckboxViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme).build(ctx, app_state)
        });

        let widget = Checkbox::new(
            label_element.new_widget.erased(),
            theme.unchecked,
            theme.checked,
        )
        .checked(self.checked)
        .indeterminate(self.indeterminate)
        .label_colors(theme.label_style.color, theme.label_disabled_color)
        .size(theme.size)
        .border_width(theme.border_width)
        .corner_radius(theme.corner_radius)
        .check_width(theme.check_width)
        .gap(theme.gap)
        .has_label(!self.label.is_empty())
        .focus_ring(focus_ring)
        .disabled(self.disabled);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, CheckboxViewState { theme, focus_ring })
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

        if theme_changed {
            Checkbox::set_state_colors(&mut element, theme.unchecked, theme.checked);
            Checkbox::set_label_colors(
                &mut element,
                theme.label_style.color,
                theme.label_disabled_color,
            );
            Checkbox::set_metrics(
                &mut element,
                theme.size,
                theme.border_width,
                theme.corner_radius,
                theme.check_width,
                theme.gap,
            );
        }
        if !self.label.is_empty() != !prev.label.is_empty() {
            Checkbox::set_has_label(&mut element, !self.label.is_empty());
        }
        if focus_ring != view_state.focus_ring {
            Checkbox::set_focus_ring(&mut element, focus_ring);
        }
        if self.checked != prev.checked || self.indeterminate != prev.indeterminate {
            Checkbox::set_state(&mut element, self.checked, self.indeterminate);
        }
        if self.disabled != prev.disabled {
            Checkbox::set_disabled(&mut element, self.disabled);
        }

        let label_view = self.styled_label(&theme);
        let prev_label_view = prev.styled_label(&previous_theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                Checkbox::label_mut(&mut element).downcast(),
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
                Checkbox::label_mut(&mut element).downcast(),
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
                    Checkbox::label_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<CheckboxToggled>() {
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
    use crate::theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = CheckboxTheme::default();
        assert_eq!(theme.unchecked.normal.background, Color::TRANSPARENT);
        assert_eq!(theme.unchecked.normal.border, scheme.on_surface_variant);
        assert_eq!(theme.checked.normal.background, scheme.primary);
        assert_eq!(theme.checked.normal.foreground, scheme.on_primary);
        assert_eq!(
            theme.label_style,
            TextTheme::from_color_scheme(&scheme).style(TextVariant::BodyMedium)
        );
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = CheckboxTheme::from_theme_data(&data);
        assert_eq!(
            theme.checked.normal.background,
            data.color(ColorRole::Primary)
        );
        assert_eq!(
            theme.checked.normal.foreground,
            data.color(ColorRole::OnPrimary)
        );
        assert_eq!(theme.label_style, data.text_style(TextVariant::BodyMedium));
        assert_eq!(theme.gap, Length::px(data.spacing().sm));
        assert_eq!(theme.corner_radius, Length::px(data.radius().sm));
    }

    #[test]
    fn interaction_and_disabled_states_differ() {
        let theme = CheckboxTheme::default();
        assert_ne!(
            theme.unchecked.normal.border,
            theme.unchecked.hovered.border
        );
        assert_ne!(
            theme.unchecked.hovered.border,
            theme.unchecked.active.border
        );
        assert_ne!(
            theme.checked.normal.background,
            theme.checked.hovered.background
        );
        assert_ne!(
            theme.checked.hovered.background,
            theme.checked.active.background
        );
        assert_ne!(
            theme.checked.disabled.background,
            theme.checked.normal.background
        );
    }

    #[test]
    fn indeterminate_builder_preserves_value() {
        let view: CheckboxView<(), ()> = checkbox(true).indeterminate(true);
        assert!(view.checked);
        assert!(view.indeterminate);

        let view: CheckboxView<(), ()> = checkbox(false);
        assert!(!view.indeterminate);
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let checkbox = data.component::<CheckboxTheme>();
        assert_eq!(
            checkbox.checked.normal.background,
            data.color(ColorRole::Primary)
        );
        assert_eq!(
            checkbox.label_style,
            data.text_style(TextVariant::BodyMedium)
        );
    }
}
