//! Themed list view.

use std::{marker::PhantomData, sync::Arc};

use crate::{
    theme::{
        Color, ColorRole, ColorScheme, ComponentTheme, FocusRing, Radius, Spacing, TextStyle,
        TextTheme, TextVariant, ThemeData, focus_ring, resolve_component,
    },
    widgets::{ListItemColors, ListSelectionChanged, ListView as ThemedListView, ListViewStyle},
};
use xilem::{
    Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewMarker},
    masonry::{core::ArcStr, layout::Length},
};

/// The theme of [`ListViewView`]s.
///
/// A `ListViewTheme` can be provided to a subtree with Xilem's `provides`, or
/// set on one list with [`ListViewView::theme`]. When no theme is provided, it
/// is derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct ListViewTheme {
    /// The list container background color.
    pub background: Color,
    /// The list container border color.
    pub border: Color,
    /// The list container border width.
    pub border_width: Length,
    /// The list container corner radius.
    pub corner_radius: Length,
    /// The padding between the border and the rows.
    pub padding: Length,
    /// The height of each row.
    pub item_height: Length,
    /// The horizontal padding inside each row.
    pub item_padding_x: Length,
    /// The corner radius of each row.
    pub item_corner_radius: Length,
    /// The typography of row labels. Its color is used for normal rows.
    pub item_text_style: TextStyle,
    /// The row colors for normal, hovered, selected and disabled states.
    pub item_colors: ListItemColors,
}

impl ListViewTheme {
    /// Derives list colors, typography and metrics from a color scheme.
    ///
    /// The list uses a `surface_container` background with an
    /// `outline_variant` border. Rows are transparent by default, use
    /// `surface_container_high` on hover and `primary_container` when
    /// selected.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let text_style = TextTheme::from_color_scheme(scheme).style(TextVariant::BodyMedium);
        let spacing = Spacing::default();
        let radius = Radius::default();

        Self {
            background: scheme.surface_container,
            border: scheme.outline_variant,
            border_width: Length::px(1.0),
            corner_radius: Length::px(radius.md),
            padding: Length::px(spacing.xs),
            item_height: Length::px(text_style.line_height as f64 + 2.0 * spacing.sm),
            item_padding_x: Length::px(spacing.md),
            item_corner_radius: Length::px(radius.sm),
            item_text_style: text_style,
            item_colors: ListItemColors::new(
                Color::TRANSPARENT,
                scheme.surface_container_high,
                scheme.primary_container,
                scheme.on_surface,
                scheme.on_primary_container,
                scheme.on_surface_variant,
            ),
        }
    }

    /// Derives list colors, typography and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let radius = data.radius();
        let text_style = data.text_style(TextVariant::BodyMedium);

        Self {
            background: data.color(ColorRole::SurfaceContainer),
            border: data.color(ColorRole::OutlineVariant),
            border_width: Length::px(1.0),
            corner_radius: Length::px(radius.md),
            padding: Length::px(spacing.xs),
            item_height: Length::px(text_style.line_height as f64 + 2.0 * spacing.sm),
            item_padding_x: Length::px(spacing.md),
            item_corner_radius: Length::px(radius.sm),
            item_text_style: text_style,
            item_colors: ListItemColors::new(
                Color::TRANSPARENT,
                data.color(ColorRole::SurfaceContainerHigh),
                data.color(ColorRole::PrimaryContainer),
                data.color(ColorRole::OnSurface),
                data.color(ColorRole::OnPrimaryContainer),
                data.color(ColorRole::OnSurfaceVariant),
            ),
        }
    }

    fn to_style(&self) -> ListViewStyle {
        ListViewStyle {
            background: self.background,
            border: self.border,
            border_width: self.border_width,
            corner_radius: self.corner_radius,
            padding: self.padding,
            item_height: self.item_height,
            item_padding_x: self.item_padding_x,
            item_corner_radius: self.item_corner_radius,
            item_text_style: self.item_text_style,
            item_colors: self.item_colors,
        }
    }
}

impl Default for ListViewTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for ListViewTheme {}

impl ComponentTheme for ListViewTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        ListViewTheme::from_theme_data(data)
    }
}

type ListViewCallback<State, Action> = Arc<dyn Fn(&mut State, usize) -> Action + Send + Sync>;

/// Creates a themed, non-virtualized vertical list of selectable rows.
///
/// `selected` is the controlled selected row index and `items` are the row
/// labels. Clicking a row or navigating with the arrow/Home/End keys emits the
/// requested index through [`ListViewView::on_select`]; the parent is expected
/// to update its state and pass the new selection back in.
///
/// All rows are created eagerly. For long lists, place the view inside a
/// [`scroll_area`](crate::view::scroll_area) to keep it within a bounded
/// viewport.
pub fn list_view<State: 'static, Action: 'static, S>(
    selected: Option<usize>,
    items: impl IntoIterator<Item = S>,
) -> ListViewView<State, Action>
where
    S: Into<ArcStr>,
{
    ListViewView {
        selected,
        items: items.into_iter().map(Into::into).collect(),
        on_select: None,
        disabled: false,
        theme: None,
        phantom: PhantomData,
    }
}

/// The [`View`] created by [`list_view`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct ListViewView<State: 'static, Action: 'static> {
    selected: Option<usize>,
    items: Vec<ArcStr>,
    on_select: Option<ListViewCallback<State, Action>>,
    disabled: bool,
    theme: Option<ListViewTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<State: 'static, Action: 'static> ListViewView<State, Action> {
    /// Sets the callback invoked with the selected row index.
    pub fn on_select(
        mut self,
        on_select: impl Fn(&mut State, usize) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_select = Some(Arc::new(on_select));
        self
    }

    /// Alias for [`on_select`](Self::on_select).
    pub fn on_change(
        self,
        on_change: impl Fn(&mut State, usize) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_select(on_change)
    }

    /// Sets whether the list is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `ListViewTheme` provided in the
    /// environment and over the list theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: ListViewTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> ListViewTheme {
        resolve_component(ctx, self.theme.as_ref())
    }

    /// The selected index after clamping out-of-bounds values to `None`.
    fn normalized_selected(&self) -> Option<usize> {
        self.selected.filter(|index| *index < self.items.len())
    }
}

/// The resolved state retained by a [`ListViewView`] between rebuilds.
pub struct ListViewViewState {
    theme: ListViewTheme,
    focus_ring: FocusRing,
}

impl<State: 'static, Action: 'static> ViewMarker for ListViewView<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for ListViewView<State, Action> {
    type Element = Pod<ThemedListView>;
    type ViewState = ListViewViewState;

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);

        let widget = ThemedListView::new(
            self.items.clone(),
            self.normalized_selected(),
            theme.to_style(),
        )
        .focus_ring(focus_ring)
        .disabled(self.disabled);

        let element = ctx.with_action_widget(|ctx| {
            let mut pod = ctx.create_pod(widget);
            pod.new_widget.options.disabled = self.disabled;
            pod
        });

        (element, ListViewViewState { theme, focus_ring })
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

        if theme != previous_theme && theme.to_style() != previous_theme.to_style() {
            ThemedListView::set_style(&mut element, theme.to_style());
        }
        if focus_ring != view_state.focus_ring {
            ThemedListView::set_focus_ring(&mut element, focus_ring);
        }
        if self.disabled != prev.disabled {
            ThemedListView::set_disabled(&mut element, self.disabled);
        }

        let selected = self.normalized_selected();
        if self.items != prev.items {
            ThemedListView::set_items(&mut element, self.items.clone(), selected);
        } else if element.widget.selected() != selected {
            ThemedListView::set_selected(&mut element, selected);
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
        match message.take_message::<ListSelectionChanged>() {
            Some(changed) if changed.index < self.items.len() => match &self.on_select {
                Some(on_select) => MessageResult::Action(on_select(app_state, changed.index)),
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
        let theme = ListViewTheme::default();
        assert_eq!(theme.background, scheme.surface_container);
        assert_eq!(theme.border, scheme.outline_variant);
        assert_eq!(theme.item_colors.background, Color::TRANSPARENT);
        assert_eq!(theme.item_colors.hovered, scheme.surface_container_high);
        assert_eq!(theme.item_colors.selected, scheme.primary_container);
        assert_eq!(theme.item_colors.text, scheme.on_surface);
        assert_eq!(theme.item_colors.selected_text, scheme.on_primary_container);
        assert_eq!(theme.item_colors.disabled_text, scheme.on_surface_variant);
        assert_eq!(
            theme.item_height,
            Length::px(theme.item_text_style.line_height as f64 + 2.0 * Spacing::default().sm)
        );
    }

    #[test]
    fn from_theme_data_uses_active_scheme_typography_and_metrics() {
        let data = ThemeData::dark();
        let theme = ListViewTheme::from_theme_data(&data);
        let text_style = data.text_style(TextVariant::BodyMedium);
        assert_eq!(theme.background, data.color(ColorRole::SurfaceContainer));
        assert_eq!(theme.border, data.color(ColorRole::OutlineVariant));
        assert_eq!(theme.corner_radius, Length::px(data.radius().md));
        assert_eq!(theme.item_corner_radius, Length::px(data.radius().sm));
        assert_eq!(theme.padding, Length::px(data.spacing().xs));
        assert_eq!(theme.item_padding_x, Length::px(data.spacing().md));
        assert_eq!(theme.item_text_style, text_style);
        assert_eq!(
            theme.item_height,
            Length::px(text_style.line_height as f64 + 2.0 * data.spacing().sm)
        );
        assert_eq!(theme.item_colors.text, data.color(ColorRole::OnSurface));
        assert_eq!(
            theme.item_colors.selected_text,
            data.color(ColorRole::OnPrimaryContainer)
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::light();
        let theme = data.component::<ListViewTheme>();
        assert_eq!(theme.background, data.color(ColorRole::SurfaceContainer));
        assert_eq!(theme.border, data.color(ColorRole::OutlineVariant));
    }

    #[test]
    fn builders_preserve_selection_items_and_configuration() {
        let view: ListViewView<(), usize> = list_view(Some(1), vec!["One", "Two"])
            .disabled(true)
            .on_select(|state: &mut (), index| {
                *state = ();
                index
            });
        assert_eq!(view.selected, Some(1));
        assert_eq!(view.items, vec![ArcStr::from("One"), ArcStr::from("Two")]);
        assert!(view.disabled);
        assert!(view.on_select.is_some());
        assert_eq!(view.normalized_selected(), Some(1));
    }

    #[test]
    fn out_of_bounds_selection_normalizes_to_none() {
        let view: ListViewView<(), ()> = list_view(Some(5), vec!["One", "Two"]);
        assert_eq!(view.normalized_selected(), None);
    }
}
