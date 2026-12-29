//! Themed link view for text navigation and rich inline content.

use std::{marker::PhantomData, sync::Arc};

use super::color::darken;
use super::text::{TextView, text};
use eloui_base::widgets::Link;
pub use eloui_base::widgets::{LinkActivated, LinkColors};
use eloui_theme::{
    ColorRole, ColorScheme, ComponentTheme, FocusRing, ThemeData, focus_ring, resolve_component,
};
use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, Resource, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{core::ArcStr, layout::Length},
};

const CHILD_VIEW_ID: ViewId = ViewId::new(0x110c_e001);

/// The theme of [`LinkView`]s.
///
/// A `LinkTheme` can be provided to a subtree with Xilem's `provides`, or set
/// on one link with [`LinkView::theme`]. When no theme is provided, it is
/// derived from the active [`ThemeData`], then falls back to [`Default`].
#[derive(Clone, Debug, PartialEq)]
pub struct LinkTheme {
    /// Foreground colors for each interaction state.
    pub colors: LinkColors,
    /// Width of the underline shown while hovered, pressed or keyboard-focused.
    /// Use [`Length::ZERO`] to disable it.
    pub underline_width: Length,
}

impl LinkTheme {
    /// Derives link colors and metrics from a color scheme.
    pub fn from_color_scheme(scheme: &ColorScheme) -> Self {
        let normal = scheme.primary;
        Self {
            colors: LinkColors::new(
                normal,
                darken(normal, 0.15),
                darken(normal, 0.3),
                scheme.on_surface.with_alpha(0.38),
            ),
            underline_width: Length::px(1.0),
        }
    }

    /// Derives link colors and metrics from the complete theme.
    pub fn from_theme_data(data: &ThemeData) -> Self {
        let normal = data.color(ColorRole::Primary);
        Self {
            colors: LinkColors::new(
                normal,
                darken(normal, 0.15),
                darken(normal, 0.3),
                data.color(ColorRole::OnSurface).with_alpha(0.38),
            ),
            underline_width: Length::px(1.0),
        }
    }
}

impl Default for LinkTheme {
    fn default() -> Self {
        Self::from_color_scheme(&ColorScheme::default())
    }
}

impl Resource for LinkTheme {}

impl ComponentTheme for LinkTheme {
    fn from_theme_data(data: &ThemeData) -> Self {
        LinkTheme::from_theme_data(data)
    }
}

/// Creates a themed text link.
///
/// The link uses `TextVariant::BodyMedium` typography by default;
/// use [`link_with`] with [`text`](crate::view::text) to customize typography,
/// or with any other [`WidgetView`] to compose an icon and text.
///
/// Activation happens via primary pointer click, `Enter`, or the accessibility
/// `Click` action. Set [`LinkView::on_click`] to handle navigation; without a
/// callback the link is still focusable and exposed as `Role::Link`, but emits
/// no application action.
pub fn link<State: 'static, Action: 'static>(
    label: impl Into<ArcStr>,
) -> LinkView<TextView, State, Action> {
    link_with(text(label))
}

/// Creates a themed link wrapping an arbitrary child view.
///
/// The child can be a styled [`text`](crate::view::text) view, a `flex_row`
/// combining an icon and text, or any other [`WidgetView`]. The link pushes its
/// interaction foreground color to the child through Masonry's `ContentColor`
/// property; child views that set a fixed color override it.
pub fn link_with<State: 'static, Action: 'static, V>(child: V) -> LinkView<V, State, Action>
where
    V: WidgetView<State, Action>,
    LinkView<V, State, Action>: WidgetView<State, Action>,
{
    LinkView {
        child,
        on_click: None,
        disabled: false,
        accessibility_label: None,
        theme: None,
        phantom: PhantomData,
    }
    .check_impl_widget_view()
}

type ClickCallback<State, Action> = Arc<dyn Fn(&mut State) -> Action + Send + Sync>;

/// The [`View`] created by [`link`] or [`link_with`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct LinkView<V, State: 'static, Action: 'static> {
    child: V,
    on_click: Option<ClickCallback<State, Action>>,
    disabled: bool,
    accessibility_label: Option<ArcStr>,
    theme: Option<LinkTheme>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State: 'static, Action: 'static> LinkView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    /// Sets the callback invoked when the link is activated.
    ///
    /// Activation happens via primary pointer click, `Enter`, or the
    /// accessibility `Click` action.
    pub fn on_click(
        mut self,
        on_click: impl Fn(&mut State) -> Action + Send + Sync + 'static,
    ) -> Self {
        self.on_click = Some(Arc::new(on_click));
        self
    }

    /// Sets whether the link is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets an accessible name overriding the name derived from the child.
    pub fn accessibility_label(mut self, label: impl Into<ArcStr>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets a per-instance theme override.
    ///
    /// This takes precedence over a `LinkTheme` provided in the environment and
    /// over the link theme derived from [`ThemeData`].
    pub fn theme(mut self, theme: LinkTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    fn resolve_theme(&self, ctx: &mut ViewCtx) -> LinkTheme {
        resolve_component(ctx, self.theme.as_ref())
    }
}

/// The resolved theme retained by a [`LinkView`] between rebuilds.
pub struct LinkViewState<ChildState> {
    child: ChildState,
    theme: LinkTheme,
    focus_ring: FocusRing,
}

impl<V, State: 'static, Action: 'static> ViewMarker for LinkView<V, State, Action> {}

impl<V, State: 'static, Action: 'static> View<State, Action, ViewCtx> for LinkView<V, State, Action>
where
    V: WidgetView<State, Action>,
{
    type Element = Pod<Link>;
    type ViewState = LinkViewState<V::ViewState>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let theme = self.resolve_theme(ctx);
        let focus_ring = focus_ring(ctx);
        let (child_element, child_state) =
            ctx.with_id(CHILD_VIEW_ID, |ctx| self.child.build(ctx, app_state));

        let mut widget = Link::new(
            child_element.new_widget.erased(),
            theme.colors,
            theme.underline_width,
        )
        .focus_ring(focus_ring)
        .disabled(self.disabled);
        if let Some(label) = &self.accessibility_label {
            widget = widget.accessibility_label(label.clone());
        }

        let element = ctx.with_action_widget(|ctx| ctx.create_pod(widget));
        (
            element,
            LinkViewState {
                child: child_state,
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

        if theme != view_state.theme {
            Link::set_colors(&mut element, theme.colors);
            Link::set_underline_width(&mut element, theme.underline_width);
        }
        if ring != view_state.focus_ring {
            Link::set_focus_ring(&mut element, ring);
        }
        if self.disabled != prev.disabled {
            Link::set_disabled(&mut element, self.disabled);
        }
        if self.accessibility_label != prev.accessibility_label {
            Link::set_accessibility_label(&mut element, self.accessibility_label.clone());
        }

        ctx.with_id(CHILD_VIEW_ID, |ctx| {
            self.child.rebuild(
                &prev.child,
                &mut view_state.child,
                ctx,
                Link::child_mut(&mut element).downcast::<V::Widget>(),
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
        ctx.with_id(CHILD_VIEW_ID, |ctx| {
            self.child.teardown(
                &mut view_state.child,
                ctx,
                Link::child_mut(&mut element).downcast::<V::Widget>(),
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
            Some(CHILD_VIEW_ID) => self.child.message(
                &mut view_state.child,
                message,
                Link::child_mut(&mut element).downcast::<V::Widget>(),
                app_state,
            ),
            Some(_) => MessageResult::Nop,
            None => match message.take_message::<LinkActivated>() {
                Some(_) => match &self.on_click {
                    Some(on_click) => MessageResult::Action(on_click(app_state)),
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
    use eloui_theme::FontWeight;

    #[test]
    fn default_theme_uses_default_scheme_colors() {
        let scheme = ColorScheme::default();
        let theme = LinkTheme::default();

        assert_eq!(
            theme.colors,
            LinkColors::new(
                scheme.primary,
                darken(scheme.primary, 0.15),
                darken(scheme.primary, 0.3),
                scheme.on_surface.with_alpha(0.38),
            )
        );
        assert_eq!(theme.underline_width, Length::px(1.0));
    }

    #[test]
    fn from_theme_data_uses_active_scheme() {
        let data = ThemeData::dark();
        let theme = LinkTheme::from_theme_data(&data);
        let normal = data.color(ColorRole::Primary);

        assert_eq!(
            theme.colors,
            LinkColors::new(
                normal,
                darken(normal, 0.15),
                darken(normal, 0.3),
                data.color(ColorRole::OnSurface).with_alpha(0.38),
            )
        );
    }

    #[test]
    fn component_theme_resolves_from_theme_data() {
        let data = ThemeData::dark();
        let theme = data.component::<LinkTheme>();
        assert_eq!(theme, LinkTheme::from_theme_data(&data),);
    }

    #[test]
    fn view_builders_store_configuration() {
        let theme = LinkTheme {
            underline_width: Length::ZERO,
            ..LinkTheme::default()
        };
        let view: LinkView<TextView, (), ()> = link("Documentation")
            .disabled(true)
            .accessibility_label("Open documentation")
            .theme(theme.clone());

        assert!(view.disabled);
        assert_eq!(
            view.accessibility_label.as_deref(),
            Some("Open documentation")
        );
        assert_eq!(view.theme, Some(theme));
    }

    #[test]
    fn link_with_accepts_custom_styled_child() {
        let style = eloui_theme::TextStyle {
            font_size: 18.0,
            font_weight: FontWeight::BOLD,
            ..eloui_theme::TextTheme::default().style(eloui_theme::TextVariant::BodyMedium)
        };
        let view: LinkView<TextView, (), ()> = link_with(text("Styled link").theme(style));
        assert!(view.theme.is_none());
    }
}
