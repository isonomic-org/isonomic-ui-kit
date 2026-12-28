use super::*;

#[gpui::test]
fn plain_projection_preserves_forward_reversed_and_unicode_ranges(cx: &mut TestAppContext) {
    let (text, layout) = laid_out_runs(&["aé🙂z"], cx).pop().unwrap();
    let run = text_run(0, text, layout.clone());
    let start = layout.position_for_index(1).unwrap();
    let end = layout.position_for_index(7).unwrap();

    let forward = project_ranges(Some(plain_snapshot(start, end)), std::slice::from_ref(&run));
    let reversed = project_ranges(Some(plain_snapshot(end, start)), &[run]);

    assert_eq!(forward.ranges(), &[Some(1..7)]);
    assert_eq!(reversed.ranges(), &[Some(1..7)]);
    assert!(forward.is_active());
    assert!(reversed.is_active());
}

#[gpui::test]
fn plain_projection_invalidates_cached_copy_when_the_snapshot_changes(cx: &mut TestAppContext) {
    let (text, layout) = laid_out_runs(&["first"], cx).pop().unwrap();
    let first_snapshot = plain_snapshot(
        layout.position_for_index(1).unwrap(),
        layout.position_for_index(3).unwrap(),
    );
    let changed_snapshot = plain_snapshot(
        layout.position_for_index(3).unwrap(),
        layout.position_for_index(5).unwrap(),
    );
    let run = text_run(0, text, layout);
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let participant = FakeParticipant::new("", cx);
        participant.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );
        participant.selection.0.update(cx, |state, cx| {
            state.set_snapshot(Some(first_snapshot), cx);
            state.update_runs(std::slice::from_ref(&run));
        });
        assert_eq!(selection_state.selected_text(cx), "ir");

        participant.selection.0.update(cx, |state, cx| {
            state.set_snapshot(Some(changed_snapshot), cx);
        });
        assert_eq!(selection_state.selected_text(cx), "");

        participant.selection.update_runs(&[run], cx);
        assert_eq!(selection_state.selected_text(cx), "st");
        selection_state.clear(cx);
        participant.selection.set_local_selection(true, cx);
        assert_eq!(selection_state.selected_text(cx), "");
    });
}

#[gpui::test]
fn plain_projection_orders_cached_runs_by_frame_order_not_input_order(cx: &mut TestAppContext) {
    let mut runs = laid_out_runs(&["one", "two"], cx);
    let (first_text, first_layout) = runs.remove(0);
    let (second_text, second_layout) = runs.remove(0);
    let snapshot = plain_snapshot(
        first_layout.position_for_index(1).unwrap(),
        second_layout.position_for_index(2).unwrap(),
    );
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let participant = FakeParticipant::new("", cx);
        participant.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );
        participant.selection.0.update(cx, |state, cx| {
            state.set_snapshot(Some(snapshot), cx);
            state.update_runs(&[
                text_run(1, first_text, first_layout),
                text_run(0, second_text, second_layout),
            ]);
        });

        assert_eq!(selection_state.selected_text(cx), "twne");
    });
}

#[gpui::test]
fn plain_projection_safely_rejects_a_text_layout_length_mismatch(cx: &mut TestAppContext) {
    let (_, layout) = laid_out_runs(&["short"], cx).pop().unwrap();
    let start = layout.position_for_index(0).unwrap();
    let end = layout.position_for_index(5).unwrap();
    let states = project_ranges(
        Some(plain_snapshot(start, end)),
        &[text_run(0, SharedString::from("longer"), layout)],
    );

    assert_eq!(states.ranges(), &[None]);
    assert!(states.is_active());
}

#[gpui::test]
fn proxy_endpoints_break_equal_position_ties_by_document_order(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let later = FakeParticipant::new("later", cx);
        let earlier = FakeParticipant::new("earlier", cx);
        later.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            2,
            cx,
        );
        earlier.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            1,
            cx,
        );

        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(200.), px(25.)), cx);
        let endpoint = selection_state.snapshot().unwrap().cursor();

        assert_eq!(endpoint.entity_id(), Some(earlier.selection.entity_id()));
    });
}

#[gpui::test]
fn retained_text_order_survives_partial_frames_insertion_and_reordering(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| RetainedSelectionRoot {
        texts: ["alpha", "bravo", "charlie"]
            .into_iter()
            .map(|text| RetainedSelectionText::new(text, cx))
            .collect(),
    });
    draw_selection_frame(cx);
    draw_selection_frame(cx);
    let words = |text: String| {
        text.split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        words(select_retained_texts(2, true, cx)),
        ["alpha", "bravo", "charlie"]
    );
    let texts = root.read_with(cx, |root, _| root.texts.clone());
    for _ in 0..3 {
        texts[1].update(cx, |_, cx| cx.notify());
        draw_selection_frame(cx);
        assert_eq!(
            words(cx.update(|window, cx| TextSelection::selected_text(window, cx))),
            ["alpha", "bravo", "charlie"]
        );
    }
    root.update(cx, |root, cx| {
        root.texts
            .insert(1, RetainedSelectionText::new("delta", cx));
        cx.notify();
    });
    for _ in 0..3 {
        draw_selection_frame(cx);
    }
    assert_eq!(
        words(cx.update(|window, cx| TextSelection::selected_text(window, cx))),
        ["alpha", "delta", "bravo", "charlie"]
    );
    root.update(cx, |root, cx| {
        root.texts.swap(1, 2);
        cx.notify();
    });
    for _ in 0..3 {
        draw_selection_frame(cx);
    }
    assert_eq!(
        words(cx.update(|window, cx| TextSelection::selected_text(window, cx))),
        ["alpha", "bravo", "delta", "charlie"]
    );
    #[cfg(feature = "gpui-fast")]
    {
        let renders = texts[0].read_with(cx, |text, _| text.renders.clone());
        let before = renders.get();
        for _ in 0..3 {
            draw_selection_frame(cx);
        }
        assert_eq!(renders.get(), before, "order recovery must settle");
    }
    // Keep the endpoint's entity alive after removing its element. A
    // later remount must not resurrect the retired window gesture.
    root.update(cx, |root, cx| {
        root.texts.pop();
        cx.notify();
    });
    draw_selection_frame(cx);
    draw_selection_frame(cx);
    assert!(
        cx.update(|window, cx| TextSelection::selected_text(window, cx))
            .is_empty()
    );
    root.update(cx, |root, cx| {
        root.texts.push(texts[2].clone());
        cx.notify();
    });
    draw_selection_frame(cx);
    assert!(
        cx.update(|window, cx| TextSelection::selected_text(window, cx))
            .is_empty()
    );
}

#[gpui::test]
fn selection_layer_handles_real_double_and_triple_click_events(cx: &mut TestAppContext) {
    let (text, layout) = laid_out_runs(&["alpha beta"], cx).pop().unwrap();
    let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
        selection: TextSelectionHandle::new("", cx),
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        let selection = view.read(cx).selection.clone();
        selection.resolve_content_key_with(|_, _| Some(TextSelectionContentKey::new(17)), cx);
        selection.update_runs(&[text_run(0, text.clone(), layout.clone())], cx);
    });

    let position = layout.position_for_index(7).unwrap();
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: gpui::Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: gpui::Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.update(|window, cx| {
        let selection = view.read(cx).selection.clone();
        selection.update_runs(&[text_run(0, text.clone(), layout.clone())], cx);
        assert_eq!(TextSelection::selected_text(window, cx), "beta");
        let snapshot = selection.snapshot(cx).unwrap();
        assert_eq!(
            snapshot.anchor().content_key(),
            Some(TextSelectionContentKey::new(17))
        );
        assert_eq!(
            snapshot.cursor().content_key(),
            Some(TextSelectionContentKey::new(17))
        );
    });

    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: gpui::Modifiers::default(),
        button: MouseButton::Left,
        click_count: 3,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: gpui::Modifiers::default(),
        button: MouseButton::Left,
        click_count: 3,
    });
    cx.update(|window, cx| {
        let selection = view.read(cx).selection.clone();
        selection.update_runs(&[text_run(0, text, layout)], cx);
        assert_eq!(TextSelection::selected_text(window, cx), "alpha beta");
    });
}

#[gpui::test]
fn double_click_drag_extends_the_selection_by_words(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| SelectableTextsView {
        texts: vec!["one two three", "four five six"],
    });
    painted_selection(cx);

    press_at("one two three", 5, 2, false, cx);
    assert_eq!(painted_selection(cx), "two");
    assert_eq!(drag_to("one two three", 9, cx), "two three");
    // Backward, the whole of the word the drag started from stays.
    assert_eq!(drag_to("one two three", 1, cx), "one two");
    assert_eq!(drag_to("four five six", 6, cx), "two three\nfour five");
    release(2, cx);
    assert_eq!(painted_selection(cx), "two three\nfour five");
}

#[gpui::test]
fn triple_click_drag_extends_the_selection_by_lines(cx: &mut TestAppContext) {
    let text = "first line\nsecond line\nthird line";
    let (_, cx) = cx.add_window_view(|_, _| SelectableTextsView { texts: vec![text] });
    painted_selection(cx);

    press_at(text, 13, 3, false, cx);
    assert_eq!(painted_selection(cx), "second line");
    assert_eq!(drag_to(text, 25, cx), "second line\nthird line");
    assert_eq!(drag_to(text, 2, cx), "first line\nsecond line");
    release(3, cx);
    assert_eq!(painted_selection(cx), "first line\nsecond line");
}

#[gpui::test]
fn shift_click_after_a_double_click_extends_by_words(cx: &mut TestAppContext) {
    let text = "one two three";
    let (_, cx) = cx.add_window_view(|_, _| SelectableTextsView { texts: vec![text] });
    painted_selection(cx);

    press_at(text, 5, 2, false, cx);
    release(2, cx);
    press_at(text, 9, 1, true, cx);
    release(1, cx);
    assert_eq!(painted_selection(cx), "two three");
    press_at(text, 1, 1, true, cx);
    release(1, cx);
    assert_eq!(painted_selection(cx), "one two");

    // A plain click ends the word selection: a drag from it is by characters.
    press_at(text, 5, 1, false, cx);
    assert_eq!(drag_to(text, 9, cx), "wo t");
    release(1, cx);
}
