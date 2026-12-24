//! Themed action menu view.

use std::{marker::PhantomData, sync::Arc};

use eloui_base::widgets::{Menu, MenuAction, MenuItemColors, MenuStyle, MenuTriggerColors};
use eloui_theme::{
    Color, ColorRole, ColorScheme, ComponentTheme, FocusRing, Radius, Spacing, TextStyle,
    TextTheme, TextVariant, ThemeData, focus_ring, resolve_component,
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{
        core::{ArcStr, NewWidget},
        layout::Length,
        parley::{LineHeight, StyleProperty},
        properties::{ContentColor, Padding},
        widgets::Label as MasonryLabel,
    },
};

pub use eloui_base::widgets::MenuEntry;

/// Creates an activatable entry for [`menu`].
pub fn menu_item(label: impl Into<ArcStr>) -> MenuEntry {
    MenuEntry::action(label)
}

/// Creates a horizontal separator entry for [`menu`].
pub const fn menu_separator() -> MenuEntry {
    MenuEntry::separator()
}

/// The theme of [`MenuView`]s.
///
/// A `MenuTheme` can be provided to a subtree with Xilem's `provides`, or set
/// on one menu with [`MenuView::theme`]. When no theme is provided, it is
/// derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct MenuTheme {
    /// Colors of the trigger button in its interaction states.
    pub trigger_colors: MenuTriggerColors,
    /// Typography of the trigger label. Its color is supplied by
    /// [`trigger_colors`](Self::trigger_colors).
    pub trigger_text_style: TextStyle,
    /// Trigger corner radius.
    pub corner_radius: Length,
    /// Trigger border width.
    pub border_width: Length,
    /// Trigger minimum height.
    pub min_height: Length,
    /// Trigger inner padding.
    pub padding: Padding,
    /// Size of the dropdown chevron.
    pub chevron_size: Length,
    /// Space reserved for the dropdown chevron.
    pub chevron_space: Length,
    /// Gap between the trigger and the dropdown panel.
    pub gap: Length,
    /// Visual style of the dropdown panel.
    pub panel: MenuStyle,
}

impl MenuTheme {
    /// Derives menu colors, typography and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_theme = TextTheme::from_color_scheme(scheme);
        let text_style = text_theme.style(TextVariant::LabelLarge);
        let item_style = text_theme.style(TextVariant::BodyMedium);
        let spacing = Spacing::default();
        let radius = Radius::default();

        Self {
            trigger_colors: MenuTriggerColors::new(
                scheme.surface_container,
                scheme.surface_container_high,
                scheme.outline_variant,
                scheme.on_surface,
                scheme.on_surface_variant,
            ),
            trigger_text_style: text_style,
            corner_radius: Length::px(radius.lg),
            border_width: Length::px(1.0),
            min_height: Length::px(text_style.line_height as f64 + 2.0 * spacing.sm),
            padding: Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md)),
            chevron_size: Length::px(10.0),
            chevron_space: Length::px(spacing.lg + spacing.sm),
            gap: Length::px(spacing.xs),
            panel: MenuStyle {
                background: scheme.surface_container,
                border: scheme.outline_variant,
                corner_radius: Length::px(radius.md),
                border_width: Length::px(1.0),
                padding: Length::px(spacing.xs),
                item_height: Length::px(item_style.line_height as f64 + 2.0 * spacing.sm),
                item_padding_x: Length::px(spacing.md),
                item_corner_radius: Length::px(radius.sm),
                item_text_style: item_style,
                item_colors: MenuItemColors::new(
                    Color::TRANSPARENT,
                    scheme.surface_container_high,
                    scheme.on_surface,
                    scheme.on_surface_variant,
                ),
                separator_color: scheme.outline_variant,
                separator_thickness: Length::px(1.0),
                separator_margin_y: Length::px(spacing.xs),
                max_height: Some(Length::px(320.0)),
            },
        }
    }

    /// Derives menu colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut menu = Self::from_color_scheme(data.color_scheme());
        let spacing = data.spacing();
        let radius = data.radius();
        let trigger_style = data.text_style(TextVariant::LabelLarge);
        let item_style = data.text_style(TextVariant::BodyMedium);

        menu.trigger_colors = MenuTriggerColors::new(
            data.color(ColorRole::SurfaceContainer),
            data.color(ColorRole::SurfaceContainerHigh),
            data.color(ColorRole::OutlineVariant),
            data.color(ColorRole::OnSurface),
            data.color(ColorRole::OnSurfaceVariant),
        );
        menu.trigger_text_style = trigger_style;
        menu.corner_radius = Length::px(radius.lg);
        menu.min_height = Length::px(trigger_style.line_height as f64 + 2.0 * spacing.sm);
        menu.padding = Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md));
        menu.chevron_space = Length::px(spacing.lg + spacing.sm);
        menu.gap = Length::px(spacing.xs);
        menu.panel = MenuStyle {
            background: data.color(ColorRole::SurfaceContainer),
            border: data.color(ColorRole::OutlineVariant),
            corner_radius: Length::px(radius.md),
            border_width: Length::px(1.0),
            padding: Length::px(spacing.xs),
            item_height: Length::px(item_style.line_height as f64 + 2.0 * spacing.sm),
            item_padding_x: Length::px(spacing.md),
            item_corner_radius: Length::px(radius.sm),
            item_text_style: item_style,
            item_colors: MenuItemColors::new(
                Color::TRANSPARENT,
                data.color(ColorRole::SurfaceContainerHigh),
                data.color(ColorRole::OnSurface),
                data.color(ColorRole::OnSurfaceVariant),
            ),
            separator_color: data.color(ColorRole::OutlineVariant),
            separator_thickness: Length::px(1.0),
            separator_margin_y: Length::px(spacing.xs),
            max_height: Some(Length::px(320.0)),
        };
        menu
    }
}

impl Default for MenuTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for MenuTheme {}

impl ComponentTheme for MenuTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        MenuTheme::from_theme_data(data)
    }
}

type MenuCallback<State, Action> = Arc<dyn Fn(&mut State, usize) -> Action + Send + Sync>;

/// Creates a themed dropdown action menu button.
///
/// `label` is the trigger text and `entries` are the menu entries. Separators
/// created with [`menu_separator`] are skipped during keyboard navigation and
/// do not consume an action index. Action entries created with [`menu_item`]
/// can be disabled with [`MenuEntry::disabled`].
///
/// Activating an entry emits its action index through [`MenuView::on_action`].
/// The index counts action entries only, in order, ignoring separators.
pub fn menu<State: 'static, Action: 'static>(
    label: impl Into<ArcStr>,
    entries: impl IntoIterator<Item = MenuEntry>,
) -> MenuView<State, Action> {
    MenuView {
        label: label.into(),
        entries: entries.into_iter().collect(),
        on_action: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`menu`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct MenuView<State: 'static, Action: 'static> {
    label: ArcStr,
    entries: Vec<MenuEntry>,
    on_action: Option<MenuCallback<State, Action>>,
    disabled: bool,
    theme: Option<MenuTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> MenuView<State, Action> {
    /// Sets the callback invoked with the activated action index.
    pub fn on_action(
        mut self,
        on_action: impl Fn(&mut State, usize) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_action = Some(Arc::new(on_action));
        self
    }

    /// Alias for [`on_action`](Self::on_action).
    pub fn on_select(
        self,
        on_select: impl Fn(&mut State, usize) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_action(on_select)
    }

    /// Sets whether the menu button is disabled.
    ///
    /// A disabled menu never opens and closes its panel when disabled at
    /// runtime.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `MenuTheme` provided in the environment
    /// and over the menu theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: MenuTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> MenuTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn action_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| !entry.is_separator())
            .count()
    }

    fn trigger_label(&self, theme: &MenuTheme) -> NewWidget<MasonryLabel> {
        let text_style = theme.trigger_text_style;
        let color = if self.disabled {
            theme.trigger_colors.disabled_text
        } else {
            theme.trigger_colors.text
        };
        let label = MasonryLabel::new(self.label.clone())
            .with_style(StyleProperty::FontSize(text_style.font_size))
            .with_style(StyleProperty::FontWeight(text_style.font_weight))
            .with_style(StyleProperty::LineHeight(LineHeight::Absolute(
                text_style.line_height,
            )))
            .with_style(StyleProperty::LetterSpacing(text_style.letter_spacing));
        NewWidget::new(label).with_props(ContentColor::new(color))
    }
}

/// The resolved state retained by a [`MenuView`] between rebuilds.
pub struct MenuViewState {
    theme: MenuTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for MenuView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for MenuView<State, Action> {
    type Element = Pod<Menu>;
    type ViewState = MenuViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);

        let widget = Menu::new(self.trigger_label(&theme), self.entries.clone())
            .colors(theme.trigger_colors)
            .metrics(
                theme.corner_radius,
                theme.border_width,
                theme.min_height,
                theme.padding,
            )
            .chevron(theme.chevron_space, theme.chevron_size)
            .focus_ring(focus_ring)
            .disabled(self.disabled)
            .panel_style(theme.panel.clone())
            .gap(theme.gap);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, MenuViewState { theme, focus_ring })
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
            if theme.trigger_colors != previous_theme.trigger_colors {
                Menu::set_colors(&mut element, theme.trigger_colors);
            }
            if (
                theme.corner_radius,
                theme.border_width,
                theme.min_height,
                theme.padding,
            ) != (
                previous_theme.corner_radius,
                previous_theme.border_width,
                previous_theme.min_height,
                previous_theme.padding,
            ) {
                Menu::set_metrics(
                    &mut element,
                    theme.corner_radius,
                    theme.border_width,
                    theme.min_height,
                    theme.padding,
                );
            }
            if (theme.chevron_space, theme.chevron_size)
                != (previous_theme.chevron_space, previous_theme.chevron_size)
            {
                Menu::set_chevron(&mut element, theme.chevron_space, theme.chevron_size);
            }
            if theme.panel != previous_theme.panel {
                Menu::set_panel_style(&mut element, theme.panel.clone());
            }
            if theme.gap != previous_theme.gap {
                Menu::set_gap(&mut element, theme.gap);
            }
            if theme.trigger_text_style != previous_theme.trigger_text_style {
                let style = theme.trigger_text_style;
                let old = previous_theme.trigger_text_style;
                let mut label = Menu::label_mut(&mut element);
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

        if focus_ring != view_state.focus_ring {
            Menu::set_focus_ring(&mut element, focus_ring);
        }
        if self.disabled != prev.disabled {
            Menu::set_disabled(&mut element, self.disabled);
        }
        if self.label != prev.label {
            let label = self.label.clone();
            let mut trigger_label = Menu::label_mut(&mut element);
            MasonryLabel::set_text(&mut trigger_label, label);
        }
        if self.entries != prev.entries {
            Menu::set_entries(&mut element, self.entries.clone());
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
        match message.take_message::<MenuAction>() {
            Some(action) if action.index < self.action_count() => match &self.on_action {
                Some(on_action) => MessageResult::Action(on_action(app_state, action.index)),
                None => MessageResult::Nop,
            },
            _ => MessageResult::Nop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = MenuTheme::default();
        assert_eq!(theme.trigger_colors.text, scheme.on_surface);
        assert_eq!(
            theme.trigger_colors.disabled_text,
            scheme.on_surface_variant
        );
        assert_eq!(theme.trigger_colors.hovered, scheme.surface_container_high);
        assert_eq!(theme.panel.background, scheme.surface_container);
        assert_eq!(theme.panel.border, scheme.outline_variant);
        assert_eq!(
            theme.panel.item_colors.hovered,
            scheme.surface_container_high
        );
        assert_eq!(theme.panel.item_colors.text, scheme.on_surface);
        assert_eq!(
            theme.panel.item_colors.disabled_text,
            scheme.on_surface_variant
        );
        assert_eq!(theme.panel.separator_color, scheme.outline_variant);
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = MenuTheme::from_theme_data(&data);
        let trigger_style = data.text_style(TextVariant::LabelLarge);
        let item_style = data.text_style(TextVariant::BodyMedium);
        assert_eq!(theme.trigger_text_style, trigger_style);
        assert_eq!(theme.trigger_colors.text, data.color(ColorRole::OnSurface));
        assert_eq!(
            theme.trigger_colors.disabled_text,
            data.color(ColorRole::OnSurfaceVariant)
        );
        assert_eq!(theme.corner_radius, Length::px(data.radius().lg));
        assert_eq!(
            theme.min_height,
            Length::px(trigger_style.line_height as f64 + 2.0 * data.spacing().sm)
        );
        assert_eq!(theme.panel.corner_radius, Length::px(data.radius().md));
        assert_eq!(theme.panel.item_corner_radius, Length::px(data.radius().sm));
        assert_eq!(theme.panel.padding, Length::px(data.spacing().xs));
        assert_eq!(theme.panel.item_padding_x, Length::px(data.spacing().md));
        assert_eq!(theme.panel.item_text_style, item_style);
        assert_eq!(
            theme.panel.item_height,
            Length::px(item_style.line_height as f64 + 2.0 * data.spacing().sm)
        );
        assert_eq!(
            theme.panel.separator_margin_y,
            Length::px(data.spacing().xs)
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<MenuTheme>();
        assert_eq!(
            theme.trigger_text_style,
            data.text_style(TextVariant::LabelLarge)
        );
        assert_eq!(
            theme.panel.item_colors.text,
            data.color(ColorRole::OnSurface)
        );
    }

    #[test]
    fn builders_preserve_entries_and_configuration() {
        let view: MenuView<(), usize> = menu(
            "Actions",
            [
                menu_item("Open"),
                menu_separator(),
                menu_item("Delete").disabled(true),
            ],
        )
        .disabled(true)
        .on_action(|state: &mut (), index| {
            *state = ();
            index
        });
        assert_eq!(view.label, ArcStr::from("Actions"));
        assert_eq!(view.entries.len(), 3);
        assert_eq!(view.entries[0], MenuEntry::action("Open"));
        assert_eq!(view.entries[1], MenuEntry::separator());
        assert_eq!(view.entries[2], MenuEntry::action("Delete").disabled(true));
        assert_eq!(view.action_count(), 2);
        assert!(view.disabled);
        assert!(view.on_action.is_some());
    }
}
