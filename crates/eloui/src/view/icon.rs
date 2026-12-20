//! SVG icon view.
//!
//! The view lives here so icon-set crates can depend only on the lightweight
//! [`eloui_icon`] contract crate. Icon sources are rendered as SVG, tinted,
//! memoized, and placed inside a square [`SizedBox`](xilem::masonry::widgets::SizedBox).

use std::{any::Any, marker::PhantomData};

use eloui_icon::IconSource;
use xilem::{
    Color, Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker, memoize},
    masonry::{
        layout::{AsUnit, Dim, Length},
        widgets::SizedBox,
    },
    style::Style,
    view::{Svg, sized_box, svg},
};

type RawColor = [u8; 4];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MemoData<I: IconSource> {
    source: I,
    color: RawColor,
}

/// Creates a square SVG icon view from an [`IconSource`].
///
/// The icon defaults to `24px` and is tinted white. Use [`IconView::size`] and
/// [`IconView::color`] to override those defaults. Rendered SVG output is
/// memoized by the source's cache key and tint color.
pub fn icon<I: IconSource, State: 'static, Action: 'static>(
    source: I,
) -> IconView<I, State, Action> {
    IconView {
        source,
        size: 24.px(),
        color: [255, 255, 255, 255],
        _marker: PhantomData,
    }
}

/// The [`View`] created by [`icon`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct IconView<I: IconSource, State, Action = ()> {
    source: I,
    size: Length,
    color: RawColor,
    _marker: PhantomData<fn() -> (State, Action)>,
}

impl<I: IconSource, State: 'static, Action: 'static> IconView<I, State, Action> {
    /// Sets the width and height of the rendered icon.
    pub fn size(mut self, size: Length) -> Self {
        self.size = size;
        self
    }

    /// Sets the icon tint color.
    ///
    /// The source receives the color as RGBA8 when its SVG tree is built.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color.to_rgba8().to_u8_array();
        self
    }

    fn to_view(&self) -> impl View<State, Action, ViewCtx, Element = Pod<SizedBox>> {
        let cache_key = (self.source.cache_key(), self.color);
        let memo_data = MemoData {
            source: self.source.clone(),
            color: self.color,
        };

        let inner = memoize(
            (cache_key, memo_data),
            |(_, data): &((I::CacheKey, [u8; 4]), MemoData<I>)| -> Svg {
                svg(data.source.build_tree(data.color))
            },
        );

        let dim = Dim::Fixed(self.size);
        sized_box(inner).width(dim).height(dim)
    }
}

impl<I: IconSource, State: 'static, Action: 'static> ViewMarker for IconView<I, State, Action> {}

impl<I: IconSource, State: 'static, Action: 'static> View<State, Action, ViewCtx>
    for IconView<I, State, Action>
{
    type Element = Pod<SizedBox>;

    type ViewState = Box<dyn Any>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (element, inner_state) = self.to_view().build(ctx, app_state);
        (element, Box::new(inner_state))
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let current_view = self.to_view();
        let prev_view = prev.to_view();

        fn rebuild_inner<V, State: 'static, Action: 'static>(
            current: &V,
            prev: &V,
            state_any: &mut Box<dyn Any>,
            ctx: &mut ViewCtx,
            element: Mut<'_, V::Element>,
            app_state: &mut State,
        ) where
            V: View<State, Action, ViewCtx>,
            V::ViewState: 'static,
        {
            if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
                current.rebuild(prev, inner_state, ctx, element, app_state);
            } else {
                let (_, mut fresh_state) = current.build(ctx, app_state);
                current.rebuild(prev, &mut fresh_state, ctx, element, app_state);
                *state_any = Box::new(fresh_state);
            }
        }

        rebuild_inner(
            &current_view,
            &prev_view,
            view_state,
            ctx,
            element,
            app_state,
        );
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        let view = self.to_view();

        fn teardown_inner<V, State: 'static, Action: 'static>(
            view: &V,
            state_any: &mut Box<dyn Any>,
            ctx: &mut ViewCtx,
            element: Mut<'_, V::Element>,
        ) where
            V: View<State, Action, ViewCtx>,
            V::ViewState: 'static,
        {
            if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
                view.teardown(inner_state, ctx, element);
            }
        }

        teardown_inner::<_, State, Action>(&view, view_state, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let view = self.to_view();

        fn message_inner<V, State: 'static, Action: 'static>(
            view: &V,
            state_any: &mut Box<dyn Any>,
            message_ctx: &mut MessageCtx,
            element: Mut<'_, V::Element>,
            app_state: &mut State,
        ) -> MessageResult<Action>
        where
            V: View<State, Action, ViewCtx>,
            V::ViewState: 'static,
        {
            if let Some(inner_state) = state_any.downcast_mut::<V::ViewState>() {
                view.message(inner_state, message_ctx, element, app_state)
            } else {
                MessageResult::Nop
            }
        }

        message_inner(&view, view_state, message, element, app_state)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    struct TestIcon;

    impl IconSource for TestIcon {
        type CacheKey = ();

        fn cache_key(&self) {}

        fn build_tree(&self, _color: [u8; 4]) -> Arc<eloui_icon::usvg::Tree> {
            unreachable!("tests only inspect view options")
        }
    }

    #[test]
    fn icon_view_has_default_size_and_color() {
        let view: IconView<TestIcon, (), ()> = icon(TestIcon);
        assert_eq!(view.size, Length::px(24.0));
        assert_eq!(view.color, [255, 255, 255, 255]);
    }

    #[test]
    fn icon_view_builders_update_size_and_color() {
        let view: IconView<TestIcon, (), ()> = icon(TestIcon)
            .size(Length::px(32.0))
            .color(Color::from_rgb8(10, 20, 30));
        assert_eq!(view.size, Length::px(32.0));
        assert_eq!(view.color, [10, 20, 30, 255]);
    }
}
