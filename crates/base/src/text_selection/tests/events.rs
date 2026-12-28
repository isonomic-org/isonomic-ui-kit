use super::*;

#[gpui::test]
fn selection_events_preserve_snapshot_then_clear_order(cx: &mut TestAppContext) {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let observed_for_callback = observed.clone();
    let selection = cx.update(|cx| {
        let selection = TextSelectionHandle::new("selection", cx);
        selection
            .subscribe(
                move |event, _| {
                    if let TextSelectionEvent::SelectionChanged(snapshot) = event {
                        observed_for_callback.borrow_mut().push(snapshot.is_some());
                    }
                },
                cx,
            )
            .detach();
        selection
    });
    cx.run_until_parked();
    cx.update(|cx| {
        selection.0.update(cx, |state, cx| {
            state.set_snapshot(
                Some(plain_snapshot(point(px(1.), px(1.)), point(px(8.), px(1.)))),
                cx,
            );
            state.clear_state(cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(&*observed.borrow(), &[true, false]);
}

#[gpui::test]
fn selection_handle_is_the_public_adapter_seam(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new(false));
    let selected_from_callback = selected.clone();
    cx.update(|cx| {
        let selection = TextSelectionHandle::new("initial", cx);
        let entity_id = selection.entity_id();
        selection.set_fallback_copy_text("updated", cx);
        selection.set_local_selection(true, cx);
        selection
            .subscribe(
                move |event, _| {
                    if let TextSelectionEvent::SelectionChanged(snapshot) = event {
                        selected_from_callback.set(snapshot.is_some());
                    }
                },
                cx,
            )
            .detach();
        selection.focus_with(|_, _| {}, cx);
        selection.copy_with(|_| "copied".to_string(), cx);
        selection.resolve_content_key_with(|_, _| Some(TextSelectionContentKey::new(3)), cx);

        assert_eq!(selection.entity_id(), entity_id);
        assert_eq!(selection.snapshot(cx), None);
        assert_eq!(
            selection.update_runs(&[], cx),
            TextSelectionProjection::default()
        );
    });
    assert!(!selected.get());
}

#[gpui::test]
fn selection_handle_can_subscribe_its_window_to_refresh(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("refresh", cx),
    });
    cx.update(|window, cx| {
        let selection = TextSelectionHandle::new("refresh", cx);
        selection.refresh_window_on_change(window, cx).detach();
    });
}

#[gpui::test]
fn double_click_expands_a_plain_run_to_the_input_word_boundary(cx: &mut TestAppContext) {
    let (text, layout) = laid_out_runs(&["one café, three"], cx).pop().unwrap();
    let run = text_run(0, text, layout.clone());
    let click = layout.position_for_index(6).unwrap();

    let (anchor, cursor) = carets_for_multi_click(std::slice::from_ref(&run), click, 2).unwrap();
    let states = project_ranges(Some(plain_snapshot(anchor.origin, cursor.origin)), &[run]);

    assert_eq!(states.ranges(), &[Some(4..9)]);
}

#[gpui::test]
fn multi_click_uses_text_layout_window_coordinates_at_a_nonzero_origin(cx: &mut TestAppContext) {
    let mut runs = laid_out_runs(&["above", "alpha beta"], cx);
    let (text, layout) = runs.pop().unwrap();
    assert!(layout.bounds().origin.y > px(0.));
    let run = text_run(0, text, layout.clone());
    let click = layout.position_for_index(7).unwrap();

    let (anchor, cursor) = carets_for_multi_click(std::slice::from_ref(&run), click, 2).unwrap();
    let projection = project_ranges(Some(plain_snapshot(anchor.origin, cursor.origin)), &[run]);

    assert_eq!(projection.ranges(), &[Some(6..10)]);
}

#[gpui::test]
fn triple_click_beside_a_short_line_selects_that_line(cx: &mut TestAppContext) {
    let (text, layout) = laid_out_runs(&["a long first line\nend"], cx)
        .pop()
        .unwrap();
    let run = text_run(0, text, layout.clone());
    // Right of "end", inside the run: the first line is wider.
    let beside = layout.position_for_index(21).unwrap() + point(px(20.), px(2.));
    assert!(run.bounds.contains(&beside));
    assert!(layout.index_for_position(beside).is_err());

    let (anchor, cursor) = carets_for_multi_click(std::slice::from_ref(&run), beside, 3).unwrap();
    let states = project_ranges(
        Some(plain_snapshot(anchor.origin, cursor.origin)),
        std::slice::from_ref(&run),
    );
    assert_eq!(states.ranges(), &[Some(18..21)]);
    // Two clicks beside the text still select nothing.
    assert!(carets_for_multi_click(&[run], beside, 2).is_none());
}

#[gpui::test]
fn triple_click_expands_to_the_input_logical_line_not_the_visual_row(cx: &mut TestAppContext) {
    let (text, layout) = laid_out_runs(&["second line"], cx).pop().unwrap();
    let run = text_run(0, text, layout.clone());
    let click = layout.position_for_index(4).unwrap();

    let (anchor, cursor) = carets_for_multi_click(std::slice::from_ref(&run), click, 4).unwrap();
    let states = project_ranges(Some(plain_snapshot(anchor.origin, cursor.origin)), &[run]);

    assert_eq!(states.ranges(), &[Some(0..11)]);
    assert_eq!(line_range_at("first line\nsecond line\nthird", 15), 11..22);
}

#[gpui::test]
fn content_key_resolver_runs_outside_the_window_state_lease(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let state = cx.new(|_| WindowSelectionState::default());
        let participant = FakeParticipant::new("virtual", cx);
        let state_for_callback = state.clone();
        participant.selection.resolve_content_key_with(
            move |_, cx| {
                let _ = state_for_callback.read(cx).snapshot();
                Some(TextSelectionContentKey::new(7))
            },
            cx,
        );
        state.update(cx, |state, cx| {
            participant.register(state, 0., TextSelectionScopeId::default(), 0, cx);
            state.begin(point(px(1.), px(1.)), false, cx);
            state.update(point(px(8.), px(1.)), cx);
        });

        WindowSelectionState::resolve_content_keys(&state, cx);

        assert_eq!(
            state.read(cx).snapshot().unwrap().cursor().content_key(),
            Some(TextSelectionContentKey::new(7))
        );
    });
}

#[gpui::test]
fn scope_and_suppression_prevent_unrelated_participants_from_participating(
    cx: &mut TestAppContext,
) {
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
        modal.register(&mut selection_state, 20., TextSelectionScopeId(1), 1, cx);

        selection_state.set_active_scope(TextSelectionScopeId(1), cx);
        selection_state.begin(point(px(1.), px(21.)), false, cx);
        selection_state.update(point(px(8.), px(21.)), cx);
        selection_state.end(cx);
        assert_eq!(selection_state.selected_text(cx), "modal");

        selection_state.clear(cx);
        GlobalState::init(cx);
        GlobalState::suppress_text_selection(cx);
        selection_state.begin(point(px(1.), px(21.)), false, cx);
        selection_state.update(point(px(8.), px(21.)), cx);
        assert!(!selection_state.has_selection(cx));
    });
}

#[gpui::test]
fn copy_callback_can_reenter_window_and_handle_selection(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        let state = WindowSelectionState::existing(window, cx).unwrap();
        let selection = TextSelectionHandle::new("fallback", cx);
        let state_for_copy = state.clone();
        let selection_for_copy = selection.clone();
        selection.copy_with(
            move |cx: &mut App| {
                state_for_copy.update(cx, |state, _| {
                    assert!(state.snapshot().is_some());
                });
                assert!(selection_for_copy.snapshot(cx).is_some());
                selection_for_copy.set_fallback_copy_text("reentered", cx);
                "reentrant copy".to_string()
            },
            cx,
        );
        state.update(cx, |state, cx| {
            FakeParticipant {
                selection: selection.clone(),
            }
            .register(state, 0., TextSelectionScopeId::default(), 0, cx);
            state.begin(point(px(1.), px(1.)), false, cx);
            state.update(point(px(8.), px(1.)), cx);
            state.end(cx);
        });

        assert_eq!(TextSelection::selected_text(window, cx), "reentrant copy");
    });
}

#[gpui::test]
fn blank_only_drag_never_publishes_or_copies_selection(cx: &mut TestAppContext) {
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

        selection_state.begin(point(px(200.), px(1.)), false, cx);
        selection_state.update(point(px(200.), px(8.)), cx);
        selection_state.end(cx);

        assert!(!selection_state.has_selection(cx));
        assert_eq!(selection_state.selected_text(cx), "");
        assert!(participant.selection.snapshot(cx).is_none());
    });
}

#[gpui::test]
fn drag_auto_scroll_stops_when_the_content_mask_collapses(cx: &mut TestAppContext) {
    let window = cx.add_window(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("unused", cx),
    });
    window
        .update(cx, |_, window, cx| {
            let state = cx.new(|_| WindowSelectionState::default());
            let participant = FakeParticipant::new("participant", cx);
            state.update(cx, |state, cx| {
                participant.register(state, 0., TextSelectionScopeId::default(), 0, cx);
                state.begin(point(px(1.), px(1.)), false, cx);
            });
            // The scrollable ancestor got clipped away mid-drag, so the
            // refreshed registration carries a collapsed content mask.
            let collapsed = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(0.)));
            state.update(cx, |state, cx| {
                state.register_participant(
                    participant.selection.clone(),
                    TextSelectionRegistration::new(
                        Hitbox {
                            id: HitboxId::placeholder(),
                            bounds: collapsed,
                            content_mask: ContentMask { bounds: collapsed },
                            behavior: HitboxBehavior::Normal,
                        },
                        collapsed,
                    )
                    .with_text_bounds(vec![collapsed]),
                    cx,
                );
                state.update_in_window(point(px(1.), px(50.)), window, cx);
                assert!(!state.auto_scroll.is_active());
                assert!(state.auto_scroll.last_drag_position.is_none());
            });
        })
        .unwrap();
}

#[gpui::test]
fn drag_auto_scroll_starts_at_the_edge_that_hides_text(cx: &mut TestAppContext) {
    let window = cx.add_window(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("unused", cx),
    });
    let registration = |bounds: Bounds<Pixels>, mask: Bounds<Pixels>| {
        TextSelectionRegistration::new(
            Hitbox {
                id: HitboxId::placeholder(),
                bounds,
                content_mask: ContentMask { bounds: mask },
                behavior: HitboxBehavior::Normal,
            },
            bounds,
        )
        .with_text_bounds(vec![bounds])
    };
    window
        .update(cx, |_, window, cx| {
            let state = cx.new(|_| WindowSelectionState::default());
            let card = FakeParticipant::new("card", cx);
            let below = FakeParticipant::new("below", cx);
            // A card clips its own text and hides none of it.
            let card_bounds = Bounds::new(point(px(0.), px(40.)), size(px(100.), px(20.)));
            state.update(cx, |state, cx| {
                state.register_participant(
                    card.selection.clone(),
                    registration(card_bounds, card_bounds),
                    cx,
                );
                state.begin(point(px(1.), px(45.)), false, cx);

                // Nothing is hidden: leaving the card scrolls nothing.
                state.update_in_window(point(px(1.), px(70.)), window, cx);
                assert!(!state.auto_scroll.is_active());

                // The viewport ends at 200 and cuts the text below the card.
                let cut = Bounds::new(point(px(0.), px(190.)), size(px(100.), px(20.)));
                let seen = Bounds::new(point(px(0.), px(190.)), size(px(100.), px(10.)));
                state.register_participant(below.selection.clone(), registration(cut, seen), cx);
                state.update_in_window(point(px(1.), px(70.)), window, cx);
                assert!(!state.auto_scroll.is_active());
                state.update_in_window(point(px(1.), px(195.)), window, cx);
                assert!(state.auto_scroll.is_active());
                assert_eq!(
                    state.auto_scroll.last_drag_position,
                    Some(point(px(1.), px(195.)))
                );
                // Back inside the viewport, the scroll stops.
                state.update_in_window(point(px(1.), px(70.)), window, cx);
                assert!(!state.auto_scroll.is_active());
                state.clear(cx);
            });
        })
        .unwrap();
}

#[gpui::test]
fn pointer_moves_after_a_click_do_not_auto_scroll(cx: &mut TestAppContext) {
    let window = cx.add_window(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("unused", cx),
    });
    window
        .update(cx, |_, window, cx| {
            let state = cx.new(|_| WindowSelectionState::default());
            let participant = FakeParticipant::new("participant", cx);
            state.update(cx, |state, cx| {
                participant.register(state, 0., TextSelectionScopeId::default(), 0, cx);
                // A click on text keeps its anchor so shift-click can extend it.
                state.begin(point(px(1.), px(1.)), false, cx);
                state.end(cx);
                assert!(state.anchor.is_some());

                state.update_in_window(point(px(1.), px(50.)), window, cx);
                assert!(!state.auto_scroll.is_active());
            });
        })
        .unwrap();
}

#[gpui::test]
fn equal_area_hovered_participants_break_ties_by_document_order(cx: &mut TestAppContext) {
    cx.update(|cx| {
        for _ in 0..64 {
            let mut selection_state = WindowSelectionState::default();
            let later = FakeParticipant::new("later", cx);
            let earliest = FakeParticipant::new("earliest", cx);
            let middle = FakeParticipant::new("middle", cx);
            later.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                30,
                cx,
            );
            earliest.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                10,
                cx,
            );
            middle.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                20,
                cx,
            );

            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);

            assert_eq!(
                selection_state.snapshot().unwrap().anchor().entity_id(),
                Some(earliest.selection.entity_id())
            );
        }
    });
}
