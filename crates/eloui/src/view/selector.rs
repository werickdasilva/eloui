//! Themed selector (dropdown select) view.

use std::{marker::PhantomData, sync::Arc};

use super::TextInputTheme;
use crate::{
    theme::{
        Color, ColorScheme, ComponentTheme, FocusRing, TextTheme, TextVariant, ThemeData,
        focus_ring, resolve_component,
    },
    widgets::{Selector, SelectorChanged, SelectorItemColors, SelectorMenuStyle},
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        core::{ArcStr, NewWidget},
        layout::Length,
        parley::{LineHeight, StyleProperty},
        properties::ContentColor,
        widgets::Label as MasonryLabel,
    },
};

/// The theme of [`SelectorView`]s.
///
/// A `SelectorTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one selector with [`SelectorView::theme`]. When no theme is
/// provided, it is derived from the active [`ThemeData`], then falls back to
/// [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct SelectorTheme {
    /// The field itself: background/border colors per state, typography,
    /// placeholder color, corner radius, border width, minimum height and
    /// inner padding.
    pub field: TextInputTheme,
    /// Text color of the selected option.
    pub text_color: Color,
    /// Text and chevron color while disabled.
    pub disabled_text_color: Color,
    /// Size of the dropdown chevron.
    pub chevron_size: Length,
    /// Space reserved for the dropdown chevron.
    pub chevron_space: Length,
    /// The dropdown menu style.
    pub menu: SelectorMenuStyle,
}

impl SelectorTheme {
    /// Derives selector colors and metrics from a color scheme.
    ///
    /// The field reuses the [`TextInputTheme`] colors and metrics. The menu
    /// uses a `surface_container` background with an `outline_variant` border,
    /// a `surface_container_high` item hover and a `primary_container`
    /// selected item.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        Self {
            field: TextInputTheme::from_color_scheme(scheme),
            text_color: scheme.on_surface,
            disabled_text_color: scheme.on_surface_variant,
            chevron_size: Length::px(10.0),
            chevron_space: Length::px(24.0),
            menu: SelectorMenuStyle {
                background: scheme.surface_container,
                border: scheme.outline_variant,
                item_text_style: TextTheme::from_color_scheme(scheme)
                    .style(TextVariant::BodyMedium),
                item_colors: SelectorItemColors::new(
                    Color::TRANSPARENT,
                    scheme.surface_container_high,
                    scheme.primary_container,
                ),
                ..SelectorMenuStyle::default()
            },
        }
    }

    /// Derives selector colors, typography and metrics from the complete
    /// theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut selector = Self::from_color_scheme(data.color_scheme());
        selector.field = TextInputTheme::from_theme_data(data);

        let spacing = data.spacing();
        let radius = data.radius();
        let item_text_style = data.text_style(TextVariant::BodyMedium);
        selector.chevron_space = Length::px(spacing.lg + spacing.sm);
        selector.menu.corner_radius = Length::px(radius.md);
        selector.menu.padding = Length::px(spacing.xs);
        selector.menu.item_padding_x = Length::px(spacing.md);
        selector.menu.item_corner_radius = Length::px(radius.sm);
        selector.menu.item_text_style = item_text_style;
        selector.menu.item_height =
            Length::px(item_text_style.line_height as f64 + 2.0 * spacing.sm);
        selector
    }
}

impl Default for SelectorTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for SelectorTheme {}

impl ComponentTheme for SelectorTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        SelectorTheme::from_theme_data(data)
    }
}

type SelectorCallback<State, Action, V> = Arc<dyn Fn(&mut State, V) -> Action + Send + Sync>;

/// Creates a themed single-select dropdown whose current value is `selected`.
///
/// `options` pairs each possible value with the label shown for it. The
/// current value must be stored in the app state and kept in sync with
/// [`SelectorView::on_change`]. If `selected` matches no option, the field
/// shows the placeholder.
pub fn selector<State: 'static, Action: 'static, V, S>(
    selected: V,
    options: impl IntoIterator<Item = (V, S)>,
) -> SelectorView<State, Action, V>
where
    V: Clone + PartialEq + 'static,
    S: Into<ArcStr>,
{
    SelectorView {
        selected,
        options: options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect(),
        on_change: None,
        placeholder: ArcStr::default(),
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`selector`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct SelectorView<State: 'static, Action: 'static, V: 'static> {
    selected: V,
    options: Vec<(V, ArcStr)>,
    on_change: Option<SelectorCallback<State, Action, V>>,
    placeholder: ArcStr,
    disabled: bool,
    theme: Option<SelectorTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static>
    SelectorView<State, Action, V>
{
    /// Sets the callback invoked with the picked value when the selection
    /// changes.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, V) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets the placeholder text shown when no option matches `selected`.
    pub fn placeholder(mut self, placeholder: impl Into<ArcStr>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets whether the selector is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `SelectorTheme` provided in the
    /// environment and over the selector theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: SelectorTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> SelectorTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    /// The index of the option matching `selected`, if any.
    fn selected_index(&self) -> Option<usize> {
        self.options
            .iter()
            .position(|(value, _)| *value == self.selected)
    }

    fn display_text(&self) -> ArcStr {
        match self.selected_index() {
            Some(index) => self.options[index].1.clone(),
            None => self.placeholder.clone(),
        }
    }

    fn field_label(&self, theme: &SelectorTheme) -> NewWidget<MasonryLabel> {
        let text = self.display_text();
        let color = match self.selected_index() {
            Some(_) => {
                if self.disabled {
                    theme.disabled_text_color
                } else {
                    theme.text_color
                }
            }
            None => theme.field.placeholder_color,
        };
        let text_style = theme.field.text_style;
        let label = MasonryLabel::new(text)
            .with_style(StyleProperty::FontSize(text_style.font_size))
            .with_style(StyleProperty::FontWeight(text_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                text_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(text_style.letter_spacing));
        NewWidget::new(label).with_props(ContentColor::new(color))
    }
}

/// The resolved state retained by a [`SelectorView`] between rebuilds.
pub struct SelectorViewState {
    theme: SelectorTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static> ViewMarker
    for SelectorView<State, Action, V>
{
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static> View<State, Action, ViewCtx>
    for SelectorView<State, Action, V>
{
    type Element = Pod<Selector>;
    type ViewState = SelectorViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let options = self
            .options
            .iter()
            .map(|(_, label)| label.clone())
            .collect();

        let widget = Selector::new(
            self.field_label(&theme),
            options,
            self.selected_index(),
            theme.field.colors,
        )
        .text_colors(
            theme.text_color,
            theme.disabled_text_color,
            theme.field.placeholder_color,
        )
        .placeholder(self.placeholder.clone())
        .metrics(
            theme.field.corner_radius,
            theme.field.border_width,
            theme.field.min_height,
            theme.field.padding,
        )
        .chevron(theme.chevron_space, theme.chevron_size)
        .focus_ring(focus_ring)
        .disabled(self.disabled)
        .menu_style(theme.menu.clone());

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, SelectorViewState { theme, focus_ring })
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

        if theme != previous_theme {
            if theme.field.colors != previous_theme.field.colors {
                Selector::set_state_colors(&mut element, theme.field.colors);
            }
            if (
                theme.field.corner_radius,
                theme.field.border_width,
                theme.field.min_height,
                theme.field.padding,
            ) != (
                previous_theme.field.corner_radius,
                previous_theme.field.border_width,
                previous_theme.field.min_height,
                previous_theme.field.padding,
            ) {
                Selector::set_metrics(
                    &mut element,
                    theme.field.corner_radius,
                    theme.field.border_width,
                    theme.field.min_height,
                    theme.field.padding,
                );
            }
            if theme.text_color != previous_theme.text_color
                || theme.disabled_text_color != previous_theme.disabled_text_color
                || theme.field.placeholder_color != previous_theme.field.placeholder_color
            {
                Selector::set_text_colors(
                    &mut element,
                    theme.text_color,
                    theme.disabled_text_color,
                    theme.field.placeholder_color,
                );
            }
            if (theme.chevron_space, theme.chevron_size)
                != (previous_theme.chevron_space, previous_theme.chevron_size)
            {
                Selector::set_chevron(&mut element, theme.chevron_space, theme.chevron_size);
            }
            if theme.menu != previous_theme.menu {
                Selector::set_menu_style(&mut element, theme.menu.clone());
            }
            if theme.field.text_style != previous_theme.field.text_style {
                let style = theme.field.text_style;
                let old = previous_theme.field.text_style;
                let mut label = Selector::label_mut(&mut element);
                if style.font_size != old.font_size {
                    MasonryLabel::insert_style(
                        &mut label,
                        StyleProperty::FontSize(style.font_size),
                    );
                }
                if style.font_weight != old.font_weight {
                    MasonryLabel::insert_style(
                        &mut label,
                        StyleProperty::FontWeight(style.font_weight),
                    );
                }
                if style.line_height != old.line_height {
                    MasonryLabel::insert_style(
                        &mut label,
                        StyleProperty::LineHeight(LineHeight::Absolute(style.line_height)),
                    );
                }
                if style.letter_spacing != old.letter_spacing {
                    MasonryLabel::insert_style(
                        &mut label,
                        StyleProperty::LetterSpacing(style.letter_spacing),
                    );
                }
            }
        }

        if self.placeholder != prev.placeholder {
            Selector::set_placeholder(&mut element, Some(self.placeholder.clone()));
        }
        if focus_ring != view_state.focus_ring {
            Selector::set_focus_ring(&mut element, focus_ring);
        }
        if self.disabled != prev.disabled {
            Selector::set_disabled(&mut element, self.disabled);
        }

        let new_index = self.selected_index();
        let current_index = element.widget.selected();
        if self.options != prev.options
            || self.selected != prev.selected
            || current_index != new_index
        {
            let options = self
                .options
                .iter()
                .map(|(_, label)| label.clone())
                .collect();
            Selector::set_options(&mut element, options, new_index);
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
        match message.take_message::<SelectorChanged>() {
            Some(changed) => match self.options.get(changed.index) {
                Some((value, _)) => match &self.on_change {
                    Some(on_change) => MessageResult::Action(on_change(app_state, value.clone())),
                    None => MessageResult::Nop,
                },
                None => MessageResult::Nop,
            },
            None => MessageResult::Nop,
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
        let theme = SelectorTheme::default();
        assert_eq!(theme.field, TextInputTheme::default());
        assert_eq!(theme.text_color, scheme.on_surface);
        assert_eq!(theme.disabled_text_color, scheme.on_surface_variant);
        assert_eq!(theme.field.placeholder_color, scheme.on_surface_variant);
        assert_eq!(theme.menu.background, scheme.surface_container);
        assert_eq!(theme.menu.border, scheme.outline_variant);
        assert_eq!(
            theme.menu.item_colors.hovered,
            scheme.surface_container_high
        );
        assert_eq!(theme.menu.item_colors.selected, scheme.primary_container);
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = SelectorTheme::from_theme_data(&data);
        let item_style = data.text_style(TextVariant::BodyMedium);
        assert_eq!(theme.field, TextInputTheme::from_theme_data(&data));
        assert_eq!(
            theme.field.colors.normal.background,
            data.color(ColorRole::SurfaceContainerHigh)
        );
        assert_eq!(theme.text_color, data.color(ColorRole::OnSurface));
        assert_eq!(
            theme.disabled_text_color,
            data.color(ColorRole::OnSurfaceVariant)
        );
        assert_eq!(theme.menu.corner_radius, Length::px(data.radius().md));
        assert_eq!(theme.menu.item_corner_radius, Length::px(data.radius().sm));
        assert_eq!(theme.menu.padding, Length::px(data.spacing().xs));
        assert_eq!(theme.menu.item_padding_x, Length::px(data.spacing().md));
        assert_eq!(theme.menu.item_text_style, item_style);
        assert_eq!(
            theme.menu.item_height,
            Length::px(item_style.line_height as f64 + 2.0 * data.spacing().sm)
        );
    }

    #[test]
    fn field_and_menu_states_differ() {
        let theme = SelectorTheme::default();
        assert_ne!(
            theme.field.colors.normal.border,
            theme.field.colors.focused.border
        );
        assert_ne!(
            theme.field.colors.normal.border,
            theme.field.colors.hovered.border
        );
        assert_ne!(theme.field.colors.normal, theme.field.colors.disabled);
        assert_ne!(
            theme.menu.item_colors.background,
            theme.menu.item_colors.hovered
        );
        assert_ne!(
            theme.menu.item_colors.hovered,
            theme.menu.item_colors.selected
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let selector = data.component::<SelectorTheme>();
        assert_eq!(selector.field, TextInputTheme::from_theme_data(&data));
        assert_eq!(selector.text_color, data.color(ColorRole::OnSurface));
    }

    #[test]
    fn selected_index_matches_value() {
        let view: SelectorView<(), (), i32> = selector(2, vec![(1, "One"), (2, "Two")]);
        assert_eq!(view.selected_index(), Some(1));

        let missing: SelectorView<(), (), i32> = selector(9, vec![(1, "One"), (2, "Two")]);
        assert_eq!(missing.selected_index(), None);
    }
}
