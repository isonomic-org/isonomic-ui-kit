use super::*;

impl Render for DialogHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        div().size_full().child(
            // A target beneath the dialog's backdrop, so tests can observe
            // whether presses reach the application while it is covered.
            div()
                .id("background-target")
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(200.))
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
        )
    }
}

#[gpui::test]
fn reduced_motion_displays_every_entrance_at_rest(cx: &mut TestAppContext) {
    for entrance in [
        DialogEntrance::SlideDown,
        DialogEntrance::Fade,
        DialogEntrance::FadeSlide,
        DialogEntrance::None,
    ] {
        let cx = window(cx, size(px(1000.), px(800.)));
        open(cx, move |dialog, _, _| {
            dialog
                .title("Entrance")
                .child("body")
                .entrance(entrance)
                .margin_top(px(300.))
        });
        assert_eq!(surface(cx, 0).top(), px(300.));
    }
}

#[gpui::test]
fn no_entrance_displays_immediately_and_keeps_keyboard_dismissal(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    open(cx, |dialog, _, _| {
        dialog
            .title("Immediate")
            .child("body")
            .entrance(DialogEntrance::None)
            .margin_top(px(300.))
    });
    assert_eq!(surface(cx, 0).top(), px(300.));
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| assert!(WindowState::read(window, cx).active_dialogs.is_empty()));
}

#[gpui::test]
fn a_title_that_is_an_element_needs_a_name(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    open(cx, |dialog, _, _| dialog.title(div().child("Drawn")));
    assert_eq!(spoken_names(cx), [None]);
}

#[gpui::test]
fn reduced_motion_closes_in_a_single_frame(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    open(cx, |dialog, _, _| dialog.title("Reduced").child("body"));
    cx.update(|window, cx| window.close_dialog(cx));
    cx.update(|window, cx| {
        assert!(WindowState::read(window, cx).active_dialogs.is_empty());
        assert!(!window.has_active_dialog(cx));
    });
}

/// A leaving dialog releases input: a press that the open backdrop used to
/// swallow now reaches the application beneath it.
#[gpui::test]
fn closing_dialog_does_not_block_input_beneath_it(cx: &mut TestAppContext) {
    let (cx, clicks) = window_with_click_count(cx, size(px(1000.), px(800.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    open(cx, |dialog, _, _| {
        dialog
            .title("Closing")
            .child("body")
            .margin_top(px(300.))
            .overlay_closable(false)
    });

    // The open dialog covers the window: the backdrop stops the press
    // before it can reach the target underneath.
    let backdrop_point = point(px(100.), px(60.));
    cx.simulate_click(backdrop_point, gpui::Modifiers::default());
    assert_eq!(clicks.get(), 0, "an open dialog blocked the application");

    cx.background_executor.advance_clock(*ANIMATION_DURATION);
    frame(cx);
    cx.update(|window, cx| window.close_dialog(cx));
    frame(cx);
    cx.simulate_click(backdrop_point, gpui::Modifiers::default());
    assert_eq!(
        clicks.get(),
        1,
        "the closing dialog swallowed a press meant for the application"
    );
}

#[gpui::test]
fn exiting_content_rejects_clicks_focus_and_text_input(cx: &mut TestAppContext) {
    use crate::input::{Input, InputState};
    use gpui::Focusable as _;

    for deferred in [false, true] {
        let cx = window(cx, size(px(1000.), px(800.)));
        let input = cx.update(|window, cx| cx.new(|cx| InputState::new(window, cx)));
        let clicks = Rc::new(Cell::new(0));
        let counter = clicks.clone();
        let field = input.clone();
        cx.update(|_, cx| cx.set_reduce_motion(false));
        open(cx, move |dialog, _, _| {
            let counter = counter.clone();
            dialog
                .title("Form")
                .child(
                    div()
                        .debug_selector(|| "exit-input".into())
                        .child(Input::new(&field)),
                )
                .footer(
                    div().debug_selector(|| "exit-button".into()).child(
                        Button::new("custom")
                            .label("Custom action")
                            .w_full()
                            .on_click(move |_, _, _| counter.set(counter.get() + 1)),
                    ),
                )
        });
        cx.background_executor.advance_clock(*ANIMATION_DURATION);
        frame(cx);
        let button = cx.debug_bounds("exit-button").unwrap().center();
        cx.simulate_click(button, gpui::Modifiers::default());
        assert_eq!(clicks.get(), 1);
        cx.update(|window, cx| input.focus_handle(cx).focus(window, cx));
        cx.simulate_input("before");
        assert_eq!(input.read_with(cx, |input, _| input.value()), "before");
        cx.update(|window, cx| {
            if deferred {
                Dialog::defer_close_dialog(window, cx);
            } else {
                window.close_dialog(cx);
            }
        });
        frame(cx);
        let button = cx.debug_bounds("exit-button").unwrap().center();
        cx.simulate_click(button, gpui::Modifiers::default());
        assert_eq!(clicks.get(), 1, "a closing footer button ran its callback");
        let field = cx.debug_bounds("exit-input").unwrap().center();
        cx.simulate_click(field, gpui::Modifiers::default());
        cx.simulate_input("after");
        assert_eq!(input.read_with(cx, |input, _| input.value()), "before");
        for key in ["tab", "shift-tab"] {
            cx.simulate_keystrokes(key);
            frame(cx);
            cx.update(|window, cx| assert!(!input.focus_handle(cx).is_focused(window)));
        }
        // Keyboard/a11y focus requests must not revive the exiting scope.
        cx.update(|window, cx| input.focus_handle(cx).focus(window, cx));
        frame(cx);
        cx.update(|window, cx| assert!(!input.focus_handle(cx).is_focused(window)));
        cx.simulate_input("after");
        assert_eq!(input.read_with(cx, |input, _| input.value()), "before");
    }
}
