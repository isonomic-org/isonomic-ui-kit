use super::*;

#[gpui::test]
fn arrows_multiple_choices_and_typing_never_confirm(cx: &mut TestAppContext) {
    let (harness, state, cx) = choose_harness(cx);

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.focus_choice("first", "a", window, cx);
            assert!(state.move_current_radio(1, window, cx));
        });
    });
    wait_out_hold(cx);
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("first").unwrap().choices().to_vec()),
        vec![SharedString::from("b")],
        "an arrow moves the selection"
    );
    assert_eq!(current(cx, &state), "first", "an arrow never confirms");

    // Typing after choosing drops the pending confirm.
    choose(cx, &state, "first", "a");
    let input = cx.read(|cx| harness.read(cx).input.clone());
    cx.update(|window, cx| input.update(cx, |input, cx| input.replace_all("draft", window, cx)));
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "first");
    assert!(cx.read(|cx| state.read(cx).answer("first").unwrap().freeform().is_some()));

    // A disabled choice ignores activation.
    choose(cx, &state, "first", "off");
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "first");

    cx.update(|window, cx| state.update(cx, |state, cx| state.go_next(window, cx)));
    choose(cx, &state, "second", "x");
    choose(cx, &state, "second", "y");
    choose(cx, &state, "second", "x");
    wait_out_hold(cx);
    assert_eq!(
        current(cx, &state),
        "second",
        "a multiple-answer item only toggles"
    );
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("second").unwrap().choices().to_vec()),
        vec![SharedString::from("y")]
    );
}

#[gpui::test]
fn reduced_motion_confirms_without_the_hold(cx: &mut TestAppContext) {
    let (_, state, cx) = choose_harness(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));

    choose(cx, &state, "first", "a");
    assert_eq!(
        current(cx, &state),
        "first",
        "the confirm waits for the answer change to be delivered"
    );
    cx.run_until_parked();
    assert_eq!(current(cx, &state), "second");
}
