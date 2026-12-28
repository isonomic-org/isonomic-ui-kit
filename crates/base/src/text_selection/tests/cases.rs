use super::*;

#[gpui::test]
fn scope_stack_is_cleaned_after_panicking_subtree(cx: &mut TestAppContext) {
    let window_id = {
        let (_, window_cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
        window_cx.update(|window, _| window.window_handle().window_id())
    };
    let scope = TextSelectionScopeId::from_raw(41);

    cx.update(|cx| {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_text_selection_scope(window_id, scope, cx, |_| panic!("subtree failed"));
        }));

        assert!(result.is_err());
        assert_eq!(current_text_selection_scope(window_id, cx), None);
    });
}

#[gpui::test]
fn reentrant_scope_from_one_window_does_not_pollute_another(cx: &mut TestAppContext) {
    let first_window_id = {
        let (_, window_cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
        window_cx.update(|window, _| window.window_handle().window_id())
    };
    let second_window_id = {
        let (_, window_cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
        window_cx.update(|window, _| window.window_handle().window_id())
    };
    let scope = TextSelectionScopeId::from_raw(42);

    cx.update(|cx| {
        with_text_selection_scope(first_window_id, scope, cx, |cx| {
            assert_eq!(current_text_selection_scope(second_window_id, cx), None);
            assert_eq!(
                current_text_selection_scope(first_window_id, cx),
                Some(scope)
            );
        });
    });
}

#[gpui::test]
fn plain_projection_caches_multiple_participant_copies_in_document_order(cx: &mut TestAppContext) {
    let mut runs = laid_out_runs(&["one", "two"], cx);
    let (first_text, first_layout) = runs.remove(0);
    let (second_text, second_layout) = runs.remove(0);
    let snapshot = plain_snapshot(
        first_layout.position_for_index(1).unwrap(),
        second_layout.position_for_index(2).unwrap(),
    );
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let first = FakeParticipant::new("", cx);
        let second = FakeParticipant::new("", cx);
        first.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            1,
            cx,
        );
        second.register(
            &mut selection_state,
            20.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );

        first
            .selection
            .0
            .update(cx, |state, cx| state.set_snapshot(Some(snapshot), cx));
        let projection = first
            .selection
            .update_runs(&[text_run(0, first_text, first_layout)], cx);
        assert_eq!(projection.ranges(), &[Some(1..3)]);
        assert!(projection.is_active());
        second
            .selection
            .0
            .update(cx, |state, cx| state.set_snapshot(Some(snapshot), cx));
        let projection = second
            .selection
            .update_runs(&[text_run(0, second_text, second_layout)], cx);
        assert_eq!(projection.ranges(), &[Some(0..2)]);
        assert!(projection.is_active());

        assert_eq!(selection_state.selected_text(cx), "tw\nne");
    });
}

#[gpui::test]
fn shift_extension_keeps_its_original_anchor_when_reversed(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let participant = FakeParticipant::new("participant", cx);
        participant.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );

        selection_state.begin(point(px(2.), px(2.)), false, cx);
        selection_state.end(cx);
        selection_state.begin(point(px(8.), px(2.)), true, cx);
        selection_state.end(cx);
        let first_anchor = selection_state.snapshot().unwrap().anchor();

        selection_state.begin(point(px(0.), px(2.)), true, cx);
        selection_state.end(cx);
        let reversed = selection_state.snapshot().unwrap();
        assert_eq!(reversed.anchor(), first_anchor);
        assert!(reversed.cursor().content_point().x < reversed.anchor().content_point().x);
    });
}

#[gpui::test]
fn shift_extension_falls_back_when_the_anchor_participant_was_swept(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let first = FakeParticipant::new("first", cx);
        let second = FakeParticipant::new("second", cx);
        first.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );
        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(8.), px(1.)), cx);
        selection_state.end(cx);

        selection_state.finish_frame(cx);
        selection_state.finish_frame(cx);
        second.register(
            &mut selection_state,
            20.,
            TextSelectionScopeId::default(),
            1,
            cx,
        );
        selection_state.begin(point(px(1.), px(21.)), true, cx);
        selection_state.update(point(px(8.), px(21.)), cx);
        selection_state.end(cx);

        assert_eq!(selection_state.selected_text(cx), "second");
    });
}
