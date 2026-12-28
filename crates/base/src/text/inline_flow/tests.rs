use super::*;
use gpui::SharedUri;

mod frames {
    use super::super::FLOW_LAYOUTS;
    use crate::text::{TextView, TextViewState};
    use gpui::{
        AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    };

    struct Answer {
        state: Entity<TextViewState>,
        width: Pixels,
    }

    impl Render for Answer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(self.width).child(TextView::new(&self.state))
        }
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn layouts() -> usize {
        FLOW_LAYOUTS.with(|layouts| layouts.get())
    }

    /// Scrolling redraws every visible paragraph each frame; a flow whose
    /// text, style and width are unchanged has nothing to wrap or shape.
    #[gpui::test]
    fn an_unchanged_flow_is_not_laid_out_again(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, cx| Answer {
            state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
            width: px(300.),
        });
        cx.run_until_parked();
        draw(cx);
        let after_first_frame = layouts();
        assert!(after_first_frame >= 1, "the first frame lays the flow out");

        for _ in 0..3 {
            draw(cx);
        }

        assert_eq!(layouts(), after_first_frame, "a frame that changes nothing");
    }

    #[gpui::test]
    fn a_flow_is_laid_out_again_at_another_width(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (answer, cx) = cx.add_window_view(|_, cx| Answer {
            state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
            width: px(300.),
        });
        cx.run_until_parked();
        draw(cx);
        let before = layouts();

        answer.update(cx, |answer, cx| {
            answer.width = px(120.);
            cx.notify();
        });
        draw(cx);

        assert!(layouts() > before, "a narrower flow wraps differently");
    }

    #[gpui::test]
    fn a_flow_is_laid_out_again_when_its_text_changes(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (answer, cx) = cx.add_window_view(|_, cx| Answer {
            state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
            width: px(300.),
        });
        cx.run_until_parked();
        draw(cx);
        let before = layouts();

        answer.update(cx, |answer, cx| {
            answer.state.update(cx, |state, cx| {
                state.set_text("Call `foo` and `bar` now.", cx);
            })
        });
        cx.run_until_parked();
        draw(cx);

        assert!(layouts() > before, "a new text has a new layout");
    }
}

mod layout;
mod layout_2;
