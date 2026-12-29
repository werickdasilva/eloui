//! Themed disclosure (collapsible section) view.

use std::{marker::PhantomData, sync::Arc};

use super::color::darken;
use super::text::{TextView, text};
use eloui_base::widgets::{
    Disclosure as BaseDisclosure, DisclosureChanged, DisclosureColors, DisclosureStyle,
};
use eloui_theme::{
    ColorRole, ColorScheme, ComponentTheme, FocusRing, Spacing, TextVariant, ThemeData, focus_ring,
    resolve_component,
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length, properties::Padding},
};

const HEADER_VIEW_ID: ViewId = ViewId::new(0x0d15_c001);
const CONTENT_VIEW_ID: ViewId = ViewId::new(0x0d15_c002);

/// The theme of [`DisclosureView`]s.
#[derive(Clone, Debug, PartialEq)]
pub struct DisclosureTheme {
    /// Foreground colors for the header in each interaction state.
    pub colors: DisclosureColors,
    /// Divider color shown between header and expanded content.
    pub divider: xilem::masonry::peniko::Color,
    /// Divider thickness.
    pub divider_width: Length,
    /// Chevron size.
    pub chevron_size: Length,
    /// Gap between chevron and header content.
    pub chevron_gap: Length,
    /// Gap between header and expanded content.
    pub content_gap: Length,
    /// Header padding.
    pub header_padding: Padding,
    /// Content padding.
    pub content_padding: Padding,
    /// Header corner radius (used by focus ring).
    pub corner_radius: Length,
}

impl DisclosureTheme {
    /// Derives disclosure styling from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let spacing = Spacing::default();
        let normal = scheme.on_surface;
        Self {
            colors: DisclosureColors::new(
                normal,
                darken(normal, 0.10),
                darken(normal, 0.20),
                scheme.on_surface.with_alpha(0.38),
            ),
            divider: scheme.outline_variant,
            divider_width: Length::px(1.0),
            chevron_size: Length::px(10.0),
            chevron_gap: Length::px(spacing.sm),
            content_gap: Length::px(spacing.sm),
            header_padding: Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.xs)),
            content_padding: Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md)),
            corner_radius: Length::px(6.0),
        }
    }

    /// Derives disclosure styling from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let spacing = data.spacing();
        let normal = data.color(ColorRole::OnSurface);
        Self {
            colors: DisclosureColors::new(
                normal,
                darken(normal, 0.10),
                darken(normal, 0.20),
                data.color(ColorRole::OnSurface).with_alpha(0.38),
            ),
            divider: data.color(ColorRole::OutlineVariant),
            divider_width: Length::px(1.0),
            chevron_size: Length::px(10.0),
            chevron_gap: Length::px(spacing.sm),
            content_gap: Length::px(spacing.sm),
            header_padding: Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.xs)),
            content_padding: Padding::from_vh(Length::px(spacing.sm), Length::px(spacing.md)),
            corner_radius: Length::px(6.0),
        }
    }

    fn to_style(&self, focus_ring: FocusRing) -> DisclosureStyle {
        DisclosureStyle {
            colors: self.colors,
            divider: self.divider,
            divider_width: self.divider_width,
            chevron_size: self.chevron_size,
            chevron_gap: self.chevron_gap,
            content_gap: self.content_gap,
            header_padding: self.header_padding,
            content_padding: self.content_padding,
            corner_radius: self.corner_radius,
            focus_ring,
        }
    }
}

impl Default for DisclosureTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for DisclosureTheme {}

impl ComponentTheme for DisclosureTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        DisclosureTheme::from_theme_data(data)
    }
}

/// Creates a themed disclosure (collapsible section) with a text header.
///
/// `expanded` controls whether the content is visible. Set
/// [`DisclosureView::on_change`] to receive the target expanded state when the
/// user activates the header; the parent is expected to update its state.
pub fn disclosure<State: 'static, Action: 'static, C>(
    header: impl Into<ArcStr>,
    expanded: bool,
    content: C,
) -> DisclosureView<TextView, C, State, Action>
where
    C: WidgetView<State, Action>,
    DisclosureView<TextView, C, State, Action>: WidgetView<State, Action>,
{
    let header = header.into();
    disclosure_with(
        text(header.clone()).variant(TextVariant::TitleSmall),
        expanded,
        content,
    )
    .accessibility_label(header)
}

/// Creates a themed disclosure with a custom header view.
pub fn disclosure_with<State: 'static, Action: 'static, H, C>(
    header: H,
    expanded: bool,
    content: C,
) -> DisclosureView<H, C, State, Action>
where
    H: WidgetView<State, Action>,
    C: WidgetView<State, Action>,
    DisclosureView<H, C, State, Action>: WidgetView<State, Action>,
{
    DisclosureView {
        header,
        content,
        expanded,
        on_change: None,
        disabled: false,
        accessibility_label: None,
        theme: None,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

/// Alias for [`disclosure`].
///
/// This name matches the "Accordion / Disclosure" roadmap item; a single
/// collapsible section is a disclosure, and multiple disclosures can be composed
/// into an accordion.
pub fn accordion<State: 'static, Action: 'static, C>(
    header: impl Into<ArcStr>,
    expanded: bool,
    content: C,
) -> DisclosureView<TextView, C, State, Action>
where
    C: WidgetView<State, Action>,
    DisclosureView<TextView, C, State, Action>: WidgetView<State, Action>,
{
    disclosure(header, expanded, content)
}

type ChangeCallback<State, Action> = Arc<dyn Fn(&mut State, bool) -> Action + Send + Sync>;

/// The [`View`] created by [`disclosure`] or [`disclosure_with`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct DisclosureView<H, C, State: 'static, Action: 'static> {
    header: H,
    content: C,
    expanded: bool,
    on_change: Option<ChangeCallback<State, Action>>,
    disabled: bool,
    accessibility_label: Option<ArcStr>,
    theme: Option<DisclosureTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<H, C, State: 'static, Action: 'static> DisclosureView<H, C, State, Action>
where
    H: WidgetView<State, Action>,
    C: WidgetView<State, Action>,
{
    /// Sets the callback invoked when the header is activated.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(on_change));
        self
    }

    /// Sets whether the disclosure is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets an accessible name overriding the name derived from the header.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets a per-instance theme override.
    pub fn theme(mut self, theme: DisclosureTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> DisclosureTheme {
        resolve_component(ctx, self.theme.as_ref())
    }
}

/// The resolved state retained by a [`DisclosureView`] between rebuilds.
pub struct DisclosureViewState<HState, CState> {
    header: HState,
    content: CState,
    theme: DisclosureTheme,
    focus_ring: FocusRing,
}

impl<H, C, State: 'static, Action: 'static> ViewMarker for DisclosureView<H, C, State, Action> {}

impl<H, C, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for DisclosureView<H, C, State, Action>
where
    H: WidgetView<State, Action>,
    C: WidgetView<State, Action>,
{
    type Element = Pod<BaseDisclosure>;
    type ViewState = DisclosureViewState<H::ViewState, C::ViewState>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (header_element, header_state) =
            ctx.with_id(HEADER_VIEW_ID, |ctx| self.header.build(ctx, app_state));
        let (content_element, content_state) =
            ctx.with_id(CONTENT_VIEW_ID, |ctx| self.content.build(ctx, app_state));

        let mut widget = BaseDisclosure::new(
            header_element.new_widget.erased(),
            content_element.new_widget.erased(),
            theme.to_style(focus_ring),
        )
        .expanded(self.expanded)
        .disabled(self.disabled);
        if let Some(label) = &self.accessibility_label {
            widget = widget.accessibility_label(label.clone());
        }

        let element = ctx.with_action_widget(|ctx| ctx.create_pod(widget));
        (
            element,
            DisclosureViewState {
                header: header_state,
                content: content_state,
                theme,
                focus_ring,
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
        let ring = focus_ring(ctx);

        if theme != view_state.theme || ring != view_state.focus_ring {
            BaseDisclosure::set_style(&mut element, theme.to_style(ring));
        }
        if self.expanded != prev.expanded {
            BaseDisclosure::set_expanded(&mut element, self.expanded);
        }
        if self.disabled != prev.disabled {
            BaseDisclosure::set_disabled(&mut element, self.disabled);
        }
        if self.accessibility_label != prev.accessibility_label {
            BaseDisclosure::set_accessibility_label(&mut element, self.accessibility_label.clone());
        }

        ctx.with_id(HEADER_VIEW_ID, |ctx| {
            self.header.rebuild(
                &prev.header,
                &mut view_state.header,
                ctx,
                BaseDisclosure::header_mut(&mut element).downcast::<H::Widget>(),
                app_state,
            );
        });
        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.rebuild(
                &prev.content,
                &mut view_state.content,
                ctx,
                BaseDisclosure::content_mut(&mut element).downcast::<C::Widget>(),
                app_state,
            );
        });

        view_state.theme = theme;
        view_state.focus_ring = ring;
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(HEADER_VIEW_ID, |ctx| {
            self.header.teardown(
                &mut view_state.header,
                ctx,
                BaseDisclosure::header_mut(&mut element).downcast::<H::Widget>(),
            );
        });
        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.teardown(
                &mut view_state.content,
                ctx,
                BaseDisclosure::content_mut(&mut element).downcast::<C::Widget>(),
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
            Some(HEADER_VIEW_ID) => self.header.message(
                &mut view_state.header,
                message,
                BaseDisclosure::header_mut(&mut element).downcast::<H::Widget>(),
                app_state,
            ),
            Some(CONTENT_VIEW_ID) => self.content.message(
                &mut view_state.content,
                message,
                BaseDisclosure::content_mut(&mut element).downcast::<C::Widget>(),
                app_state,
            ),
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<DisclosureChanged>() {
                Some(changed) => match &self.on_change {
                    Some(on_change) => MessageResult::Action(on_change(app_state, changed.0)),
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
        let theme = DisclosureTheme::default();
        let expected = DisclosureTheme::from_color_scheme(&scheme);
        assert_eq!(theme.colors, expected.colors);
        assert_eq!(theme.divider, scheme.outline_variant);
    }

    #[test]
    fn from_theme_data_uses_active_scheme() {
        let data = ThemeData::dark();
        let theme = DisclosureTheme::from_theme_data(&data);
        assert_eq!(theme.divider, data.color(ColorRole::OutlineVariant));
        assert_eq!(theme.colors.normal, data.color(ColorRole::OnSurface));
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::dark();
        let theme = data.component::<DisclosureTheme>();
        assert_eq!(theme, DisclosureTheme::from_theme_data(&data));
    }
}
