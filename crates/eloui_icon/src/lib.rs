use std::{any::Any, hash::Hash, marker::PhantomData, sync::Arc};

use usvg::Tree;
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

pub use usvg;

type RawColor = [u8; 4];

pub trait IconSource: Clone + PartialEq + Eq + Hash + Send + Sync + 'static {
    type CacheKey: Clone + PartialEq + Eq + Hash + Send + Sync + 'static;

    fn cache_key(&self) -> Self::CacheKey;

    ///
    fn build_tree(&self, color: RawColor) -> Arc<Tree>;
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MemoData<I: IconSource> {
    source: I,
    color: RawColor,
}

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

pub struct IconView<I: IconSource, State, Action = ()> {
    source: I,
    size: Length,
    color: RawColor,
    _marker: PhantomData<fn() -> (State, Action)>,
}

impl<I: IconSource, State: 'static, Action: 'static> IconView<I, State, Action> {
    pub fn size(mut self, size: Length) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color.to_rgba8().to_u8_array();
        self
    }

    fn into_view(&self) -> impl View<State, Action, ViewCtx, Element = Pod<SizedBox>> {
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
        let (element, inner_state) = self.into_view().build(ctx, app_state);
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
        let current_view = self.into_view();
        let prev_view = prev.into_view();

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
        let view = self.into_view();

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
        let view = self.into_view();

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
