use xilem::{
    Pod, TextAlign, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{core::ArcStr, widgets::Label},
};

pub struct TextView {
    text: ArcStr,
    text_alignment: TextAlign,
}

impl ViewMarker for TextView {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for TextView {
    type Element = Pod<Label>;

    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let pod =
            ctx.create_pod(Label::new(self.text.clone()).with_text_alignment(self.text_alignment));

        (pod, ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        _view_state: &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) {
        if prev.text != self.text {
            Label::set_text(&mut element, self.text.clone());
        }
        if prev.text_alignment != self.text_alignment {
            Label::set_text_alignment(&mut element, self.text_alignment);
        }
    }

    fn teardown(
        &self,
        _view_state: &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        _element: Mut<'_, Self::Element>,
    ) {
        todo!()
    }

    fn message(
        &self,
        _view_state: &mut Self::ViewState,
        _message: &mut MessageCtx,
        _element: Mut<'_, Self::Element>,
        _app_state: &mut State,
    ) -> MessageResult<Action> {
        MessageResult::Nop
    }
}
