use super::*;

#[gpui::test]
fn selection_callback_can_reenter_its_selection_state(cx: &mut TestAppContext) {
    let called = Rc::new(Cell::new(false));
    let called_from_callback = called.clone();
    let (selection_state, participant) = cx.update(|cx| {
        let selection_state = cx.new(|_| WindowSelectionState::default());
        let selection_state_for_callback = selection_state.clone();
        let participant = FakeParticipant::new("participant", cx);
        participant
            .selection
            .subscribe(
                move |event, cx| {
                    if matches!(event, TextSelectionEvent::SelectionChanged(Some(_))) {
                        selection_state_for_callback
                            .update(cx, |_, _| called_from_callback.set(true));
                    }
                },
                cx,
            )
            .detach();
        (selection_state, participant)
    });
    cx.run_until_parked();
    cx.update(|cx| {
        selection_state.update(cx, |selection_state, cx| {
            participant.register(selection_state, 0., TextSelectionScopeId::default(), 0, cx);
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(20.), px(1.)), cx);
        });
    });
    cx.run_until_parked();
    assert!(called.get());
}

#[gpui::test]
fn public_selection_data_uses_builders_and_readers(cx: &mut TestAppContext) {
    let bounds = Bounds::new(point(px(1.), px(2.)), size(px(30.), px(10.)));
    let hitbox = Hitbox {
        id: HitboxId::placeholder(),
        bounds,
        content_mask: ContentMask { bounds },
        behavior: HitboxBehavior::Normal,
    };
    let scope = TextSelectionScopeId::from_raw(7);
    let endpoint = TextSelectionEndpoint::new(None, bounds.origin)
        .with_content_key(TextSelectionContentKey::new(11));
    let snapshot = TextSelectionSnapshot::new(endpoint, endpoint)
        .with_selecting(true)
        .with_window_points(Some(TextSelectionWindowPoints {
            anchor: bounds.origin,
            cursor: bounds.bottom_right(),
        }))
        .with_coverage(TextSelectionCoverage::Full);
    let registration = TextSelectionRegistration::new(hitbox, bounds)
        .with_scroll_offset(point(px(3.), px(4.)))
        .with_scope(scope)
        .with_document_order(9)
        .with_text_bounds(vec![bounds]);

    assert_eq!(endpoint.entity_id(), None);
    assert_eq!(endpoint.content_point(), bounds.origin);
    assert_eq!(
        endpoint.content_key(),
        Some(TextSelectionContentKey::new(11))
    );
    assert_eq!(snapshot.anchor(), endpoint);
    assert_eq!(snapshot.cursor(), endpoint);
    assert!(snapshot.is_selecting());
    assert_eq!(snapshot.coverage(), TextSelectionCoverage::Full);
    assert_eq!(
        snapshot.window_points(),
        Some(TextSelectionWindowPoints {
            anchor: bounds.origin,
            cursor: bounds.bottom_right(),
        })
    );
    assert_eq!(registration.bounds(), bounds);
    assert_eq!(registration.scroll_offset(), point(px(3.), px(4.)));
    assert_eq!(registration.scope(), scope);
    assert_eq!(registration.document_order(), 9);
    assert_eq!(registration.text_bounds(), &[bounds]);

    let (text, layout) = laid_out_runs(&["aé"], cx).pop().unwrap();
    let text_run =
        TextSelectionRun::new(text.clone(), layout.clone(), layout.bounds()).with_document_order(3);
    assert_eq!(text_run.document_order(), 3);
    assert_eq!(text_run.text(), &text);
    assert_eq!(text_run.layout().len(), layout.len());
    assert_eq!(text_run.bounds(), layout.bounds());

    let projection = TextSelectionProjection {
        ranges: vec![Some(1..3)],
        is_active: true,
    };
    assert_eq!(projection.ranges(), &[Some(1..3)]);
    assert!(projection.is_active());
}

#[gpui::test]
fn plain_projection_spans_multiple_runs_and_leaves_empty_gutters_unselected(
    cx: &mut TestAppContext,
) {
    let mut runs = laid_out_runs(&["first", "", "second"], cx);
    let (first_text, first_layout) = runs.remove(0);
    let (gutter_text, gutter_layout) = runs.remove(0);
    let (second_text, second_layout) = runs.remove(0);
    let start = first_layout.position_for_index(2).unwrap();
    let end = second_layout.position_for_index(3).unwrap();
    let states = project_ranges(
        Some(plain_snapshot(start, end)),
        &[
            text_run(2, second_text, second_layout),
            text_run(1, gutter_text, gutter_layout),
            text_run(0, first_text, first_layout),
        ],
    );

    assert_eq!(states.ranges(), &[Some(0..3), None, Some(2..5)]);
    assert!(states.is_active());
}

#[gpui::test]
fn begin_update_and_end_publish_a_cross_participant_selection(cx: &mut TestAppContext) {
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
        second.register(
            &mut selection_state,
            20.,
            TextSelectionScopeId::default(),
            1,
            cx,
        );

        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(1.), px(25.)), cx);
        assert!(selection_state.has_selection(cx));
        assert_eq!(selection_state.selected_text(cx), "first\nsecond");

        selection_state.end(cx);
        assert!(!selection_state.is_selecting());
    });
}

#[gpui::test]
fn active_dnd_does_not_move_a_text_selection_cursor(cx: &mut TestAppContext) {
    let window = cx.add_window(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("unused", cx),
    });
    window
        .update(cx, |_, window, cx| {
            let mut state = WindowSelectionState::default();
            let participant = FakeParticipant::new("participant", cx);
            participant.register(&mut state, 0., TextSelectionScopeId::default(), 0, cx);
            state.begin(point(px(1.), px(1.)), false, cx);
            let before = state.cursor.as_ref().unwrap().point;
            state.update_in_window_with_active_drag(point(px(80.), px(1.)), true, window, cx);
            assert_eq!(state.cursor.as_ref().unwrap().point, before);
        })
        .unwrap();
}

#[gpui::test]
fn dead_participants_are_pruned_and_empty_selection_falls_back_safely(cx: &mut TestAppContext) {
    let selection_state = cx.update(|cx| {
        let selection_state = cx.new(|_| WindowSelectionState::default());
        let participant = FakeParticipant::new("gone", cx);
        selection_state.update(cx, |selection_state, cx| {
            participant.register(selection_state, 0., TextSelectionScopeId::default(), 0, cx)
        });
        selection_state
    });
    cx.update(|cx| {
        selection_state.update(cx, |selection_state, cx| {
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
            selection_state.end(cx);

            assert_eq!(selection_state.selected_text(cx), "");
            assert!(!selection_state.has_selection(cx));
        });
    });
}

#[gpui::test]
fn text_selection_namespace_reports_copies_ends_and_clears_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("copied", cx),
    });
    cx.update(|window, cx| {
        let selection = view.read(cx).selection.clone();
        let selection_state = WindowSelectionState::ensure(window, cx);
        selection_state.update(cx, |selection_state, cx| {
            FakeParticipant { selection }.register(
                selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
        });

        assert!(TextSelection::has_selection(window, cx));
        assert_eq!(TextSelection::selected_text(window, cx), "copied");
        TextSelection::end(window, cx);
        assert!(TextSelection::has_selection(window, cx));
        TextSelection::clear(window, cx);
        assert!(!TextSelection::has_selection(window, cx));
        assert_eq!(TextSelection::selected_text(window, cx), "");
    });
}

#[gpui::test]
fn two_windows_isolate_selection_copy_clear_and_release_ownership(cx: &mut TestAppContext) {
    let first = cx.add_window(|_, cx| WindowOwnedSelectionView {
        selection: TextSelectionHandle::new("first", cx),
    });
    let second = cx.add_window(|_, cx| WindowOwnedSelectionView {
        selection: TextSelectionHandle::new("second", cx),
    });
    let first_selection = cx.update(|cx| first.read(cx).unwrap().selection.clone());
    let second_selection = cx.update(|cx| second.read(cx).unwrap().selection.clone());

    let first_state = cx
        .update_window(*first, |_, window, cx| {
            let _ = window.draw(cx);
            first_selection.set_local_selection(true, cx);
            assert_eq!(TextSelection::selected_text(window, cx), "first");
            WindowSelectionState::existing(window, cx)
                .unwrap()
                .downgrade()
        })
        .unwrap();
    cx.update_window(*second, |_, window, cx| {
        let _ = window.draw(cx);
        second_selection.set_local_selection(true, cx);
        assert_eq!(TextSelection::selected_text(window, cx), "second");
    })
    .unwrap();

    cx.update_window(*first, |_, window, cx| {
        TextSelection::clear(window, cx);
        assert_eq!(TextSelection::selected_text(window, cx), "");
    })
    .unwrap();
    cx.update_window(*second, |_, window, cx| {
        assert_eq!(TextSelection::selected_text(window, cx), "second");
    })
    .unwrap();

    cx.update_window(*first, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();

    assert!(first_state.upgrade().is_none());
    cx.update_window(*second, |_, window, cx| {
        assert_eq!(TextSelection::selected_text(window, cx), "second");
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(cx.global::<SelectionStateRegistry>().0.len(), 1);
    });
}

#[gpui::test]
fn cross_participant_selection_excludes_participants_outside_its_document_interval(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let first = FakeParticipant::new("first", cx);
        let second = FakeParticipant::new("second", cx);
        let third = FakeParticipant::new("third", cx);
        first.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );
        second.register(
            &mut selection_state,
            20.,
            TextSelectionScopeId::default(),
            1,
            cx,
        );
        third.register(
            &mut selection_state,
            40.,
            TextSelectionScopeId::default(),
            2,
            cx,
        );

        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(1.), px(25.)), cx);
        selection_state.end(cx);

        assert_eq!(selection_state.selected_text(cx), "first\nsecond");
        assert!(third.selection.snapshot(cx).is_none());
    });
}

#[gpui::test]
fn changing_scope_clears_the_previous_scope_selection(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let base = FakeParticipant::new("base", cx);
        let modal = FakeParticipant::new("modal", cx);
        base.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );
        modal.register(
            &mut selection_state,
            20.,
            TextSelectionScopeId::from_raw(1),
            1,
            cx,
        );

        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(8.), px(1.)), cx);
        selection_state.end(cx);
        selection_state.set_active_scope(TextSelectionScopeId::from_raw(1), cx);

        assert!(!selection_state.has_selection(cx));
        assert!(base.selection.snapshot(cx).is_none());
    });
}

#[gpui::test]
fn unmounted_selection_does_not_revive_when_the_participant_returns(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let participant = FakeParticipant::new("stale", cx);
        participant.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );
        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(8.), px(1.)), cx);
        selection_state.end(cx);
        assert_eq!(selection_state.selected_text(cx), "stale");

        selection_state.finish_frame(cx);
        selection_state.finish_frame(cx);
        assert_eq!(selection_state.selected_text(cx), "");
        assert!(participant.selection.snapshot(cx).is_none());
        participant.register(
            &mut selection_state,
            0.,
            TextSelectionScopeId::default(),
            0,
            cx,
        );
        assert_eq!(selection_state.selected_text(cx), "");
        assert!(participant.selection.snapshot(cx).is_none());

        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(8.), px(1.)), cx);
        selection_state.end(cx);
        assert_eq!(selection_state.selected_text(cx), "stale");
    });
}

#[gpui::test]
fn removing_an_unselected_participant_preserves_the_current_selection(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let selected = FakeParticipant::new("selected", cx);
        let unrelated = FakeParticipant::new("unrelated", cx);
        let scope = TextSelectionScopeId::default();
        selected.register(&mut selection_state, 0., scope, 0, cx);
        unrelated.register(&mut selection_state, 20., scope, 1, cx);
        selection_state.begin(point(px(1.), px(1.)), false, cx);
        selection_state.update(point(px(8.), px(1.)), cx);
        selection_state.end(cx);
        assert_eq!(selection_state.selected_text(cx), "selected");

        selection_state.finish_frame(cx);
        selected.register(&mut selection_state, 0., scope, 0, cx);
        selection_state.finish_frame(cx);
        assert_eq!(selection_state.selected_text(cx), "selected");
        unrelated.register(&mut selection_state, 20., scope, 1, cx);
        assert_eq!(selection_state.selected_text(cx), "selected");
    });
}

#[gpui::test]
fn removing_either_range_endpoint_discards_the_shared_selection(cx: &mut TestAppContext) {
    for remove_anchor in [true, false] {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let anchor = FakeParticipant::new("anchor", cx);
            let cursor = FakeParticipant::new("cursor", cx);
            let scope = TextSelectionScopeId::default();
            anchor.register(&mut selection_state, 0., scope, 0, cx);
            cursor.register(&mut selection_state, 20., scope, 1, cx);
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(21.)), cx);
            selection_state.end(cx);
            assert_eq!(selection_state.selected_text(cx), "anchor\ncursor");
            selection_state.finish_frame(cx);

            if remove_anchor {
                cursor.register(&mut selection_state, 20., scope, 1, cx);
            } else {
                anchor.register(&mut selection_state, 0., scope, 0, cx);
            }
            selection_state.finish_frame(cx);
            assert_eq!(selection_state.selected_text(cx), "");
            anchor.register(&mut selection_state, 0., scope, 0, cx);
            cursor.register(&mut selection_state, 20., scope, 1, cx);
            assert_eq!(selection_state.selected_text(cx), "");
        });
    }
}
