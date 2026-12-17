//! Themed switch view.

use std::{marker::PhantomData, sync::Arc};

use super::color::{darken, lighten};
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, TextStyle, TextTheme, TextVariant,
        ThemeData, focus_ring, resolve_component,
    },
    widgets::{ButtonStateColors, StatefulButtonColors, Switch, SwitchToggled},
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length, parley::LineHeight, widgets::Label as MasonryLabel},
    style::Style,
    view::label,
};

/// The theme of [`SwitchView`]s.
///
/// A `SwitchTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one switch with [`SwitchView::theme`]. When no theme is provided,
/// it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchTheme {
    /// Colors of the track while unchecked, per interaction state.
    /// `background` is the track fill, `border` the track outline and
    /// `foreground` the thumb color.
    pub unchecked: StatefulButtonColors,
    /// Colors of the track while checked, per interaction state.
    /// `foreground` is the thumb color.
    pub checked: StatefulButtonColors,
    /// Typography of the label. Its color is used while enabled.
    pub label_style: TextStyle,
    /// Label color while disabled.
    pub label_disabled_color: Color,
    /// Width of the pill-shaped track.
    pub track_width: Length,
    /// Height of the pill-shaped track.
    pub track_height: Length,
    /// Diameter of the thumb.
    pub thumb_size: Length,
    /// Border width of the track.
    pub border_width: Length,
    /// Gap between the track and the label.
    pub gap: Length,
}

impl SwitchTheme {
    /// Derives switch colors and metrics from a color scheme.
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
                    scheme.surface_container_highest,
                    scheme.outline,
                    scheme.on_surface_variant,
                ),
                ButtonStateColors::new(
                    lighten(scheme.surface_container_highest, 0.04),
                    scheme.outline,
                    scheme.on_surface_variant,
                ),
                ButtonStateColors::new(
                    lighten(scheme.surface_container_highest, 0.08),
                    scheme.outline,
                    scheme.on_surface_variant,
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
            track_width: Length::px(52.0),
            track_height: Length::px(32.0),
            thumb_size: Length::px(24.0),
            border_width: Length::px(2.0),
            gap: Length::px(8.0),
        }
    }

    /// Derives switch colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut switch = Self::from_color_scheme(data.color_scheme());
        switch.label_style = data.text_style(TextVariant::BodyMedium);
        switch.gap = Length::px(data.spacing().sm);
        switch
    }
}

impl Default for SwitchTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for SwitchTheme {}

impl ComponentTheme for SwitchTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        SwitchTheme::from_theme_data(data)
    }
}

type SwitchCallback<State, Action> = Arc<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

/// Creates a themed switch with the given controlled checked state.
///
/// Set the label with [`SwitchView::label`] and handle toggles with
/// [`SwitchView::on_change`]. Without a callback the switch is still rendered
/// and focusable, but emits no action when activated.
pub fn switch<State: 'static, Action: 'static>(checked: bool) -> SwitchView<State, Action> {
    SwitchView {
        label: ArcStr::default(),
        checked,
        on_change: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`switch`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct SwitchView<State: 'static, Action: 'static> {
    label: ArcStr,
    checked: bool,
    on_change: Option<SwitchCallback<State, Action>>,
    disabled: bool,
    theme: Option<SwitchTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> SwitchView<State, Action> {
    /// Sets the label shown next to the switch.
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

    /// Sets whether the switch is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `SwitchTheme` provided in the environment
    /// and over the switch theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: SwitchTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> SwitchTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn styled_label(
        &self,
        theme: &SwitchTheme,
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
const LABEL_VIEW_ID: ViewId = ViewId::new(0x3f9a_1c7d);

/// The resolved state retained by a [`SwitchView`] between rebuilds.
pub struct SwitchViewState {
    theme: SwitchTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for SwitchView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for SwitchView<State, Action> {
    type Element = Pod<Switch>;
    type ViewState = SwitchViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (label_element, ()) = ctx.with_id(LABEL_VIEW_ID, |ctx| {
            self.styled_label(&theme).build(ctx, app_state)
        });

        let widget = Switch::new(
            label_element.new_widget.erased(),
            theme.unchecked,
            theme.checked,
        )
        .checked(self.checked)
        .label_colors(theme.label_style.color, theme.label_disabled_color)
        .track_size(theme.track_width, theme.track_height)
        .thumb_size(theme.thumb_size)
        .border_width(theme.border_width)
        .gap(theme.gap)
        .has_label(!self.label.is_empty())
        .focus_ring(focus_ring)
        .disabled(self.disabled);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, SwitchViewState { theme, focus_ring })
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
            Switch::set_state_colors(&mut element, theme.unchecked, theme.checked);
            Switch::set_label_colors(
                &mut element,
                theme.label_style.color,
                theme.label_disabled_color,
            );
            Switch::set_metrics(
                &mut element,
                theme.track_width,
                theme.track_height,
                theme.thumb_size,
                theme.border_width,
                theme.gap,
            );
        }
        if !self.label.is_empty() != !prev.label.is_empty() {
            Switch::set_has_label(&mut element, !self.label.is_empty());
        }
        if focus_ring != view_state.focus_ring {
            Switch::set_focus_ring(&mut element, focus_ring);
        }
        if self.checked != prev.checked {
            Switch::set_checked(&mut element, self.checked);
        }
        if self.disabled != prev.disabled {
            Switch::set_disabled(&mut element, self.disabled);
        }

        let label_view = self.styled_label(&theme);
        let prev_label_view = prev.styled_label(&previous_theme);
        let mut label_state = ();
        ctx.with_id(LABEL_VIEW_ID, |ctx| {
            label_view.rebuild(
                &prev_label_view,
                &mut label_state,
                ctx,
                Switch::label_mut(&mut element).downcast(),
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
                Switch::label_mut(&mut element).downcast(),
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
                    Switch::label_mut(&mut element).downcast(),
                    app_state,
                )
            }
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<SwitchToggled>() {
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
        let theme = SwitchTheme::default();
        assert_eq!(
            theme.unchecked.normal.background,
            scheme.surface_container_highest
        );
        assert_eq!(theme.unchecked.normal.border, scheme.outline);
        assert_eq!(theme.unchecked.normal.foreground, scheme.on_surface_variant);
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
        let theme = SwitchTheme::from_theme_data(&data);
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
    }

    #[test]
    fn interaction_and_disabled_states_differ() {
        let theme = SwitchTheme::default();
        assert_ne!(
            theme.unchecked.normal.background,
            theme.unchecked.hovered.background
        );
        assert_ne!(
            theme.unchecked.hovered.background,
            theme.unchecked.active.background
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
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let switch = data.component::<SwitchTheme>();
        assert_eq!(
            switch.checked.normal.background,
            data.color(ColorRole::Primary)
        );
        assert_eq!(switch.label_style, data.text_style(TextVariant::BodyMedium));
    }
}
