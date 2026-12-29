//! Themed combobox and multi-select views.

use std::{marker::PhantomData, sync::Arc};

use super::TextInputTheme;
use eloui_base::widgets::{
    Combobox, ComboboxChanged, ComboboxSearchStyle, SelectorItemColors, SelectorMenuStyle,
};
use eloui_theme::{
    Color, ColorScheme, ComponentTheme, FocusRing, TextTheme, TextVariant, ThemeData, focus_ring,
    resolve_component,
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

/// The theme of [`ComboboxView`]s and [`MultiSelectView`]s.
///
/// A `ComboboxTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one view with `.theme(...)`. When no theme is provided, it is
/// derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct ComboboxTheme {
    /// The trigger field: background/border colors per state, typography,
    /// placeholder color, corner radius, border width, minimum height and
    /// inner padding.
    pub field: TextInputTheme,
    /// Text color of selected values in the trigger field.
    pub text_color: Color,
    /// Text and chevron color while disabled.
    pub disabled_text_color: Color,
    /// Color of the checkmark indicator on selected rows in the dropdown.
    pub check_color: Color,
    /// Size of the dropdown chevron.
    pub chevron_size: Length,
    /// Space reserved for the dropdown chevron.
    pub chevron_space: Length,
    /// Width reserved for the optional trailing clear affordance.
    pub clear_zone: Length,
    /// The dropdown menu style.
    pub menu: SelectorMenuStyle,
    /// The search bar and empty-state style.
    pub search: ComboboxSearchStyle,
}

impl ComboboxTheme {
    /// Derives combobox colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let body_medium = TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium);
        Self {
            field: TextInputTheme::from_color_scheme(scheme),
            text_color: scheme.on_surface,
            disabled_text_color: scheme.on_surface_variant,
            check_color: scheme.primary,
            chevron_size: Length::px(10.0),
            chevron_space: Length::px(24.0),
            clear_zone: Length::px(24.0),
            menu: SelectorMenuStyle {
                background: scheme.surface_container,
                border: scheme.outline_variant,
                item_text_style: body_medium,
                item_colors: SelectorItemColors::new(
                    Color::TRANSPARENT,
                    scheme.surface_container_high,
                    scheme.primary_container,
                ),
                ..SelectorMenuStyle::default()
            },
            search: ComboboxSearchStyle {
                background: Color::TRANSPARENT,
                divider: scheme.outline_variant,
                icon_color: scheme.on_surface_variant,
                placeholder_color: scheme.on_surface_variant,
                empty_text_color: scheme.on_surface_variant,
                text_style: body_medium,
                ..ComboboxSearchStyle::default()
            },
        }
    }

    /// Derives combobox colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let mut theme = Self::from_color_scheme(data.color_scheme());
        theme.field = TextInputTheme::from_theme_data(data);

        let spacing = data.spacing();
        let radius = data.radius();
        let item_text_style = data.text_style(TextVariant::BodyMedium);
        theme.chevron_space = Length::px(spacing.lg + spacing.sm);
        theme.clear_zone = Length::px(spacing.lg + spacing.sm);
        theme.menu.corner_radius = Length::px(radius.md);
        theme.menu.padding = Length::px(spacing.xs);
        theme.menu.item_padding_x = Length::px(spacing.md);
        theme.menu.item_corner_radius = Length::px(radius.sm);
        theme.menu.item_text_style = item_text_style;
        theme.menu.item_height = Length::px(item_text_style.line_height as f64 + 2.0 * spacing.sm);
        theme.search.text_style = item_text_style;
        theme.search.padding_x = Length::px(spacing.md);
        theme.search.height =
            Length::px(item_text_style.line_height as f64 + 2.0 * spacing.sm + 2.0);
        theme
    }
}

impl Default for ComboboxTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for ComboboxTheme {}

impl ComponentTheme for ComboboxTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        ComboboxTheme::from_theme_data(data)
    }
}

type ComboboxCallback<State, Action, V> = Arc<dyn Fn(&mut State, V) -> Action + Send + Sync>;
type MultiSelectCallback<State, Action, V> =
    Arc<dyn Fn(&mut State, Vec<V>) -> Action + Send + Sync>;

/// The resolved state retained by [`ComboboxView`] and [`MultiSelectView`]
/// between rebuilds.
pub struct ComboboxViewState {
    theme: ComboboxTheme,
    focus_ring: FocusRing,
}

fn build_field_label(
    text: ArcStr,
    has_selection: bool,
    disabled: bool,
    theme: &ComboboxTheme,
) -> NewWidget<MasonryLabel> {
    let color = if has_selection {
        if disabled {
            theme.disabled_text_color
        } else {
            theme.text_color
        }
    } else {
        theme.field.placeholder_color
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

fn effective_search_style(
    theme: &ComboboxTheme,
    search_placeholder: &Option<ArcStr>,
    empty_text: &Option<ArcStr>,
) -> ComboboxSearchStyle {
    let mut style = theme.search.clone();
    if let Some(text) = search_placeholder {
        style.placeholder_text = text.clone();
    }
    if let Some(text) = empty_text {
        style.empty_text = text.clone();
    }
    style
}

/// The common builder options of [`ComboboxView`] and [`MultiSelectView`],
/// grouped so theme and option rebuilds can share one helper.
struct ComboboxCommon<'a> {
    search_placeholder: &'a Option<ArcStr>,
    empty_text: &'a Option<ArcStr>,
    placeholder: &'a ArcStr,
    searchable: bool,
    clearable: bool,
    disabled: bool,
}

fn rebuild_theme_and_common(
    element: &mut Mut<'_, Pod<Combobox>>,
    view_state: &mut ComboboxViewState,
    theme: &ComboboxTheme,
    focus_ring: FocusRing,
    common: ComboboxCommon<'_>,
    prev: ComboboxCommon<'_>,
) {
    let previous_theme = &view_state.theme;
    if theme != previous_theme {
        if theme.field.colors != previous_theme.field.colors {
            Combobox::set_state_colors(element, theme.field.colors);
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
            Combobox::set_metrics(
                element,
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
            Combobox::set_text_colors(
                element,
                theme.text_color,
                theme.disabled_text_color,
                theme.field.placeholder_color,
            );
        }
        if theme.check_color != previous_theme.check_color {
            Combobox::set_check_color(element, theme.check_color);
        }
        if (theme.chevron_space, theme.chevron_size)
            != (previous_theme.chevron_space, previous_theme.chevron_size)
        {
            Combobox::set_chevron(element, theme.chevron_space, theme.chevron_size);
        }
        if theme.clear_zone != previous_theme.clear_zone {
            Combobox::set_clear_zone(element, theme.clear_zone);
        }
        if theme.menu != previous_theme.menu {
            Combobox::set_menu_style(element, theme.menu.clone());
        }
        if theme.field.text_style != previous_theme.field.text_style {
            let style = theme.field.text_style;
            let old = previous_theme.field.text_style;
            let mut label = Combobox::label_mut(element);
            if style.font_size != old.font_size {
                MasonryLabel::insert_style(&mut label, StyleProperty::FontSize(style.font_size));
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

    if theme.search != previous_theme.search
        || common.search_placeholder != prev.search_placeholder
        || common.empty_text != prev.empty_text
    {
        Combobox::set_search_style(
            element,
            effective_search_style(theme, common.search_placeholder, common.empty_text),
        );
    }
    if common.placeholder != prev.placeholder {
        Combobox::set_placeholder(element, Some(common.placeholder.clone()));
    }
    if focus_ring != view_state.focus_ring {
        Combobox::set_focus_ring(element, focus_ring);
    }
    if common.searchable != prev.searchable {
        Combobox::set_searchable(element, common.searchable);
    }
    if common.clearable != prev.clearable {
        Combobox::set_clearable(element, common.clearable);
    }
    if common.disabled != prev.disabled {
        Combobox::set_disabled(element, common.disabled);
    }
}

/// Creates a themed searchable single-select dropdown whose current value is
/// `selected`.
///
/// `options` pairs each possible value with the label shown for it. The
/// current value must be stored in the app state and kept in sync with
/// [`ComboboxView::on_change`].
pub fn combobox<State: 'static, Action: 'static, V, S>(
    selected: V,
    options: impl IntoIterator<Item = (V, S)>,
) -> ComboboxView<State, Action, V>
where
    V: Clone + PartialEq + 'static,
    S: Into<ArcStr>,
{
    ComboboxView {
        selected,
        options: options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect(),
        on_change: None,
        placeholder: ArcStr::default(),
        search_placeholder: None,
        empty_text: None,
        searchable: true,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`combobox`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ComboboxView<State: 'static, Action: 'static, V: 'static> {
    selected: V,
    options: Vec<(V, ArcStr)>,
    on_change: Option<ComboboxCallback<State, Action, V>>,
    placeholder: ArcStr,
    search_placeholder: Option<ArcStr>,
    empty_text: Option<ArcStr>,
    searchable: bool,
    disabled: bool,
    theme: Option<ComboboxTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static>
    ComboboxView<State, Action, V>
{
    /// Sets the callback invoked with the picked value when selection changes.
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

    /// Sets the placeholder text shown in the search input.
    pub fn search_placeholder(mut self, placeholder: impl Into<ArcStr>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    /// Sets the text shown when a search matches no options.
    pub fn empty_text(mut self, text: impl Into<ArcStr>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    /// Enables or disables live search inside the dropdown panel.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// Sets whether the combobox is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    pub fn theme(mut self, theme: ComboboxTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ComboboxTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn selected_indices(&self) -> Vec<usize> {
        self.options
            .iter()
            .position(|(value, _)| *value == self.selected)
            .into_iter()
            .collect()
    }

    fn display_text(&self) -> (ArcStr, bool) {
        match self
            .options
            .iter()
            .find(|(value, _)| *value == self.selected)
        {
            Some((_, label)) => (label.clone(), true),
            None => (self.placeholder.clone(), false),
        }
    }
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static> ViewMarker
    for ComboboxView<State, Action, V>
{
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static> View<State, Action, ViewCtx>
    for ComboboxView<State, Action, V>
{
    type Element = Pod<Combobox>;
    type ViewState = ComboboxViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (label_text, has_selection) = self.display_text();
        let options = self
            .options
            .iter()
            .map(|(_, label)| label.clone())
            .collect();

        let widget = Combobox::new(
            build_field_label(label_text, has_selection, self.disabled, &theme),
            options,
            self.selected_indices(),
            theme.field.colors,
        )
        .multiple(false)
        .searchable(self.searchable)
        .text_colors(
            theme.text_color,
            theme.disabled_text_color,
            theme.field.placeholder_color,
        )
        .check_color(theme.check_color)
        .placeholder(self.placeholder.clone())
        .metrics(
            theme.field.corner_radius,
            theme.field.border_width,
            theme.field.min_height,
            theme.field.padding,
        )
        .chevron(theme.chevron_space, theme.chevron_size)
        .clear_zone(theme.clear_zone)
        .focus_ring(focus_ring)
        .disabled(self.disabled)
        .menu_style(theme.menu.clone())
        .search_style(effective_search_style(
            &theme,
            &self.search_placeholder,
            &self.empty_text,
        ));

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, ComboboxViewState { theme, focus_ring })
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

        rebuild_theme_and_common(
            &mut element,
            view_state,
            &theme,
            focus_ring,
            ComboboxCommon {
                search_placeholder: &self.search_placeholder,
                empty_text: &self.empty_text,
                placeholder: &self.placeholder,
                searchable: self.searchable,
                clearable: false,
                disabled: self.disabled,
            },
            ComboboxCommon {
                search_placeholder: &prev.search_placeholder,
                empty_text: &prev.empty_text,
                placeholder: &prev.placeholder,
                searchable: prev.searchable,
                clearable: false,
                disabled: prev.disabled,
            },
        );

        let new_selected = self.selected_indices();
        if self.options != prev.options
            || self.selected != prev.selected
            || element.widget.selected() != new_selected.as_slice()
        {
            let options = self
                .options
                .iter()
                .map(|(_, label)| label.clone())
                .collect();
            Combobox::set_options(&mut element, options, new_selected);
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
        let Some(changed) = message.take_message::<ComboboxChanged>() else {
            return MessageResult::Nop;
        };
        let Some(&index) = changed.selected.first() else {
            return MessageResult::Nop;
        };
        match (self.options.get(index), &self.on_change) {
            (Some((value, _)), Some(on_change)) => {
                MessageResult::Action(on_change(app_state, value.clone()))
            }
            _ => MessageResult::Nop,
        }
    }
}

/// Creates a themed searchable multi-select dropdown whose currently selected
/// values are `selected`.
///
/// Picking an option toggles it and keeps the dropdown open so multiple items
/// can be chosen. The current values must be stored in app state and kept in
/// sync with [`MultiSelectView::on_change`].
pub fn multi_select<State: 'static, Action: 'static, V, S>(
    selected: impl IntoIterator<Item = V>,
    options: impl IntoIterator<Item = (V, S)>,
) -> MultiSelectView<State, Action, V>
where
    V: Clone + PartialEq + 'static,
    S: Into<ArcStr>,
{
    MultiSelectView {
        selected: selected.into_iter().collect(),
        options: options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect(),
        on_change: None,
        placeholder: ArcStr::default(),
        search_placeholder: None,
        empty_text: None,
        searchable: true,
        clearable: false,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`multi_select`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct MultiSelectView<State: 'static, Action: 'static, V: 'static> {
    selected: Vec<V>,
    options: Vec<(V, ArcStr)>,
    on_change: Option<MultiSelectCallback<State, Action, V>>,
    placeholder: ArcStr,
    search_placeholder: Option<ArcStr>,
    empty_text: Option<ArcStr>,
    searchable: bool,
    clearable: bool,
    disabled: bool,
    theme: Option<ComboboxTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static>
    MultiSelectView<State, Action, V>
{
    /// Sets the callback invoked with the updated list of selected values.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, Vec<V>) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets the placeholder text shown when no options are selected.
    pub fn placeholder(mut self, placeholder: impl Into<ArcStr>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the placeholder text shown in the search input.
    pub fn search_placeholder(mut self, placeholder: impl Into<ArcStr>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    /// Sets the text shown when a search matches no options.
    pub fn empty_text(mut self, text: impl Into<ArcStr>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    /// Enables or disables live search inside the dropdown panel.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// Shows a trailing clear button in the trigger field when non-empty.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Sets whether the multi-select is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    pub fn theme(mut self, theme: ComboboxTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ComboboxTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    fn selected_indices(&self) -> Vec<usize> {
        self.options
            .iter()
            .enumerate()
            .filter(|(_, (value, _))| self.selected.contains(value))
            .map(|(index, _)| index)
            .collect()
    }

    fn display_text(&self, indices: &[usize]) -> (ArcStr, bool) {
        if indices.is_empty() {
            return (self.placeholder.clone(), false);
        }
        let joined: Vec<&str> = indices
            .iter()
            .filter_map(|&index| self.options.get(index).map(|(_, label)| label.as_ref()))
            .collect();
        (ArcStr::from(joined.join(", ")), true)
    }
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static> ViewMarker
    for MultiSelectView<State, Action, V>
{
}

impl<State: 'static, Action: 'static, V: Clone + PartialEq + 'static> View<State, Action, ViewCtx>
    for MultiSelectView<State, Action, V>
{
    type Element = Pod<Combobox>;
    type ViewState = ComboboxViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let indices = self.selected_indices();
        let (label_text, has_selection) = self.display_text(&indices);
        let options = self
            .options
            .iter()
            .map(|(_, label)| label.clone())
            .collect();

        let widget = Combobox::new(
            build_field_label(label_text, has_selection, self.disabled, &theme),
            options,
            indices,
            theme.field.colors,
        )
        .multiple(true)
        .searchable(self.searchable)
        .clearable(self.clearable)
        .text_colors(
            theme.text_color,
            theme.disabled_text_color,
            theme.field.placeholder_color,
        )
        .check_color(theme.check_color)
        .placeholder(self.placeholder.clone())
        .metrics(
            theme.field.corner_radius,
            theme.field.border_width,
            theme.field.min_height,
            theme.field.padding,
        )
        .chevron(theme.chevron_space, theme.chevron_size)
        .clear_zone(theme.clear_zone)
        .focus_ring(focus_ring)
        .disabled(self.disabled)
        .menu_style(theme.menu.clone())
        .search_style(effective_search_style(
            &theme,
            &self.search_placeholder,
            &self.empty_text,
        ));

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, ComboboxViewState { theme, focus_ring })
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

        rebuild_theme_and_common(
            &mut element,
            view_state,
            &theme,
            focus_ring,
            ComboboxCommon {
                search_placeholder: &self.search_placeholder,
                empty_text: &self.empty_text,
                placeholder: &self.placeholder,
                searchable: self.searchable,
                clearable: self.clearable,
                disabled: self.disabled,
            },
            ComboboxCommon {
                search_placeholder: &prev.search_placeholder,
                empty_text: &prev.empty_text,
                placeholder: &prev.placeholder,
                searchable: prev.searchable,
                clearable: prev.clearable,
                disabled: prev.disabled,
            },
        );

        let new_selected = self.selected_indices();
        if self.options != prev.options
            || self.selected != prev.selected
            || element.widget.selected() != new_selected.as_slice()
        {
            let options = self
                .options
                .iter()
                .map(|(_, label)| label.clone())
                .collect();
            Combobox::set_options(&mut element, options, new_selected);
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
        let Some(changed) = message.take_message::<ComboboxChanged>() else {
            return MessageResult::Nop;
        };
        let Some(on_change) = &self.on_change else {
            return MessageResult::Nop;
        };
        let values = changed
            .selected
            .into_iter()
            .filter_map(|index| self.options.get(index).map(|(value, _)| value.clone()))
            .collect();
        MessageResult::Action(on_change(app_state, values))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eloui_theme::ColorRole;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = ComboboxTheme::default();
        assert_eq!(theme.field, TextInputTheme::default());
        assert_eq!(theme.text_color, scheme.on_surface);
        assert_eq!(theme.disabled_text_color, scheme.on_surface_variant);
        assert_eq!(theme.check_color, scheme.primary);
        assert_eq!(theme.menu.background, scheme.surface_container);
        assert_eq!(theme.menu.border, scheme.outline_variant);
        assert_eq!(theme.search.divider, scheme.outline_variant);
        assert_eq!(theme.search.placeholder_color, scheme.on_surface_variant);
    }

    #[test]
    fn from_theme_data_resolves_dark_scheme_and_metrics() {
        let data = ThemeData::dark();
        let theme = ComboboxTheme::from_theme_data(&data);
        let item_style = data.text_style(TextVariant::BodyMedium);
        assert_eq!(theme.field, TextInputTheme::from_theme_data(&data));
        assert_eq!(theme.check_color, data.color(ColorRole::Primary));
        assert_eq!(theme.menu.item_text_style, item_style);
        assert_eq!(theme.search.text_style, item_style);
        assert_eq!(theme.search.padding_x, Length::px(data.spacing().md));
        assert_eq!(theme.menu.corner_radius, Length::px(data.radius().md));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<ComboboxTheme>();
        assert_eq!(theme.text_color, data.color(ColorRole::OnSurface));
        assert_eq!(theme.check_color, data.color(ColorRole::Primary));
    }

    #[test]
    fn combobox_selected_index_matches_value() {
        let view: ComboboxView<(), (), i32> = combobox(2, vec![(1, "One"), (2, "Two")]);
        assert_eq!(view.selected_indices(), vec![1]);

        let missing: ComboboxView<(), (), i32> = combobox(9, vec![(1, "One"), (2, "Two")]);
        assert!(missing.selected_indices().is_empty());
    }

    #[test]
    fn multi_select_indices_and_display_text_follow_option_order() {
        let view: MultiSelectView<(), (), &'static str> = multi_select(
            vec!["rs", "go"],
            vec![("go", "Go"), ("rs", "Rust"), ("ts", "TypeScript")],
        );
        let indices = view.selected_indices();
        assert_eq!(indices, vec![0, 1]);
        assert_eq!(
            view.display_text(&indices),
            (ArcStr::from("Go, Rust"), true)
        );
    }

    #[test]
    fn multi_select_empty_shows_placeholder() {
        let view: MultiSelectView<(), (), &'static str> =
            multi_select(Vec::<&'static str>::new(), vec![("rs", "Rust")])
                .placeholder("Select languages");
        let indices = view.selected_indices();
        assert!(indices.is_empty());
        assert_eq!(
            view.display_text(&indices),
            (ArcStr::from("Select languages"), false)
        );
    }

    #[test]
    fn effective_search_style_applies_copy_overrides() {
        let theme = ComboboxTheme::default();
        let style = effective_search_style(
            &theme,
            &Some(ArcStr::from("Filter items")),
            &Some(ArcStr::from("Nothing found")),
        );
        assert_eq!(style.placeholder_text, ArcStr::from("Filter items"));
        assert_eq!(style.empty_text, ArcStr::from("Nothing found"));
    }
}
