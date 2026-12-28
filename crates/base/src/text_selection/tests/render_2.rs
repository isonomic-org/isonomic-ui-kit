use super::*;

#[gpui::test]
fn clear_or_unmount_stops_auto_scroll_before_discarding_the_anchor(cx: &mut TestAppContext) {
    for unmount in [false, true] {
        let commands = Rc::new(RefCell::new(Vec::new()));
        let observed = commands.clone();
        let (mut selection_state, participant) = cx.update(|cx| {
            let selection_state = WindowSelectionState::default();
            let participant = FakeParticipant::new("scroll", cx);
            participant
                .selection
                .subscribe(
                    move |event, _| {
                        if let TextSelectionEvent::AutoScroll(delta) = event {
                            observed.borrow_mut().push(*delta);
                        }
                    },
                    cx,
                )
                .detach();
            (selection_state, participant)
        });
        cx.run_until_parked();
        cx.update(|cx| {
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );

            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(1.), px(25.)), cx);
            if unmount {
                selection_state.finish_frame(cx);
                selection_state.finish_frame(cx);
            } else {
                selection_state.clear(cx);
            }
        });
        cx.run_until_parked();
        assert!(commands.borrow().iter().any(Option::is_some));
        assert_eq!(commands.borrow().last(), Some(&None));
    }
}

#[gpui::test]
fn text_selection_namespace_is_a_safe_no_op_until_the_element_is_rendered(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("not enabled", cx),
    });
    cx.update(|window, cx| {
        assert!(!TextSelection::has_selection(window, cx));
        assert_eq!(TextSelection::selected_text(window, cx), "");
        TextSelection::clear(window, cx);
        TextSelection::end(window, cx);
        assert!(!TextSelection::has_selection(window, cx));
    });
}

#[gpui::test]
fn unit_selection_element_supports_scope_and_registration_on_the_first_frame(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| FirstFrameScopedSelectionView {
        selection: TextSelectionHandle::new("first frame", cx),
    });
    let selection = cx.update(|_, cx| view.read(cx).selection.clone());

    cx.update(|window, cx| {
        let _ = window.draw(cx);
        let state = WindowSelectionState::existing(window, cx).unwrap();
        assert_eq!(
            state.read(cx).active_scope,
            TextSelectionScopeId::from_raw(23)
        );
        assert!(
            state
                .read(cx)
                .participants
                .borrow()
                .contains_key(&selection.entity_id())
        );
    });
}

#[gpui::test]
fn lazy_registration_does_not_enable_queries_without_the_element(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
        selection: TextSelectionHandle::new("registered", cx),
    });
    cx.update(|window, cx| {
        let selection = TextSelectionHandle::new("registered", cx);
        selection.set_local_selection(true, cx);
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(20.)));
        let hitbox = Hitbox {
            id: HitboxId::placeholder(),
            bounds,
            content_mask: ContentMask { bounds },
            behavior: HitboxBehavior::Normal,
        };
        selection.register(
            TextSelectionRegistration::new(hitbox, bounds).with_text_bounds(vec![bounds]),
            window,
            cx,
        );
        assert_eq!(TextSelection::selected_text(window, cx), "");
        assert!(!TextSelection::has_selection(window, cx));
        TextSelection::clear(window, cx);
        assert_eq!(TextSelection::selected_text(window, cx), "");
    });
}

#[cfg(feature = "gpui-fast")]
#[gpui::test]
fn scrolling_selected_text_does_not_rebuild_unrelated_document_order(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| {
        let scrolling = RetainedSelectionText::new("alpha\n\nbravo\n\ncharlie\n\ndelta", cx);
        scrolling.update(cx, |text, _| text.scrollable = true);
        RetainedSelectionRoot {
            texts: vec![scrolling, RetainedSelectionText::new("unrelated", cx)],
        }
    });
    draw_selection_frame(cx);
    draw_selection_frame(cx);
    assert_eq!(select_retained_texts(0, false, cx).trim(), "alpha");
    draw_selection_frame(cx);
    draw_selection_frame(cx);
    let unrelated = root.read_with(cx, |root, cx| root.texts[1].read(cx).renders.clone());
    let before = unrelated.get();
    let previous_offset = cx.update(|window, cx| {
        let state = WindowSelectionState::existing(window, cx).unwrap();
        let registration = state
            .read(cx)
            .participants
            .borrow()
            .values()
            .find(|participant| participant.registration.self_scroll)
            .unwrap()
            .registration
            .clone();
        let offset = registration.scroll_offset;
        window.dispatch_event(
            gpui::PlatformInput::Scroll(ScrollEvent {
                position: registration.bounds.center(),
                delta: ScrollDelta::Pixels(point(px(0.), px(-20.))),
                touch_phase: TouchPhase::Moved,
                ..Default::default()
            }),
            cx,
        );
        offset
    });
    for _ in 0..3 {
        draw_selection_frame(cx);
    }
    cx.update(|window, cx| {
        let state = WindowSelectionState::existing(window, cx).unwrap();
        let participants = state.read(cx).participants.borrow();
        let scrolling = participants
            .values()
            .find(|participant| participant.registration.self_scroll)
            .unwrap();
        assert_ne!(
            scrolling.registration.scroll_offset, previous_offset,
            "the content must actually scroll"
        );
        assert!(!state.read(cx).refresh_held_cursor.get());
    });
    assert_eq!(
        unrelated.get(),
        before,
        "a content scroll must not request a full order rebuild"
    );
}

#[cfg(feature = "gpui-fast")]
#[gpui::test]
fn ancestor_scrolling_keeps_unrelated_text_views_retained(cx: &mut TestAppContext) {
    for selected in [false, true] {
        cx.update(crate::init);
        let (root, cx) = cx.add_window_view(|_, cx| RetainedScrollingSelectionRoot {
            text: RetainedSelectionText::new("alpha", cx),
            unrelated: RetainedSelectionText::new("unrelated", cx),
            scroll: gpui::ScrollHandle::new(),
        });
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        if selected {
            assert_eq!(select_retained_texts(0, true, cx).trim(), "alpha");
            draw_selection_frame(cx);
            draw_selection_frame(cx);
        }
        let (scroll, renders, text) = root.read_with(cx, |root, cx| {
            (
                root.scroll.clone(),
                root.unrelated.read(cx).renders.clone(),
                root.text.read(cx).text.clone(),
            )
        });
        let before = renders.get();
        let bounds_before = text.read_with(cx, |text, _| text.bounds());
        for _ in 0..4 {
            let previous_offset = scroll.offset();
            cx.update(|window, cx| {
                window.dispatch_event(
                    gpui::PlatformInput::Scroll(ScrollEvent {
                        position: point(px(20.), px(20.)),
                        delta: ScrollDelta::Pixels(point(px(0.), px(-4.))),
                        touch_phase: TouchPhase::Moved,
                        ..Default::default()
                    }),
                    cx,
                );
            });
            for _ in 0..3 {
                draw_selection_frame(cx);
            }
            assert_ne!(scroll.offset(), previous_offset, "the ancestor must scroll");
            assert_eq!(
                renders.get(),
                before,
                "ancestor scrolling rebuilt an unrelated text view (selected: {selected})"
            );
            let copied = cx.update(|window, cx| TextSelection::selected_text(window, cx));
            assert_eq!(copied.trim(), if selected { "alpha" } else { "" });
        }
        assert_ne!(text.read_with(cx, |text, _| text.bounds()), bounds_before);
    }
}

/// Selectable text drawn again, nothing about its selection changed,
/// writes neither the window's selection state nor its own: a view
/// reading them is retained, as it would not be had they changed.
#[cfg(feature = "gpui-fast")]
#[gpui::test]
fn redrawing_selectable_text_leaves_its_readers_retained(cx: &mut TestAppContext) {
    let renders = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, cx| ReaderBesideSelectionView {
        text: cx.new(|cx| ToggleSelectionElementView {
            enabled: true,
            selection: TextSelectionHandle::new("text", cx),
        }),
        reader: cx.new(|_| SelectionStateReader {
            renders: renders.clone(),
        }),
    });
    let text = cx.update(|_, cx| view.read(cx).text.clone());
    let redraw = |cx: &mut gpui::VisualTestContext| {
        text.update(cx, |_, cx| cx.notify());
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
    };
    redraw(cx);
    redraw(cx);
    let before = renders.get();
    for _ in 0..4 {
        redraw(cx);
    }
    assert_eq!(renders.get(), before, "the reader rendered again");
}

#[gpui::test]
fn mounted_selection_element_does_not_keep_an_idle_frame_queue_alive(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
        assert_eq!(window.simulate_next_frame(cx), 0);
        assert!(live_text_selection_state(window, cx).is_some());
    });
}

#[gpui::test]
fn selection_element_initializes_suppression_and_respects_bubble_suppression(
    cx: &mut TestAppContext,
) {
    let (_, cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_down(
        point(px(1.), px(1.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(1.), px(1.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.update(|window, cx| {
        assert!(GlobalState::is_text_selection_suppressed(cx));
        assert!(!TextSelection::has_selection(window, cx));
    });
}

#[gpui::test]
fn frame_sweep_keeps_a_participant_registered_before_the_selection_element_paints(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        let mut selection_state = WindowSelectionState::default();
        let participant = FakeParticipant::new("painted first", cx);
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

        selection_state.finish_frame(cx);

        assert_eq!(selection_state.selected_text(cx), "painted first");
        assert!(participant.selection.snapshot(cx).is_some());
    });
}

#[gpui::test]
fn two_selection_elements_schedule_only_one_post_frame_sweep(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
        selection: TextSelectionHandle::new("once", cx),
    });
    cx.update(|window, cx| {
        let selection_state = WindowSelectionState::ensure(window, cx);
        let selection = view.read(cx).selection.clone();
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
            selection_state.end(cx);
        });

        let _ = window.draw(cx);
        window.simulate_next_frame(cx);

        let items = selection_state.read(cx).copy_items(cx);
        assert_eq!(resolve_copy_items(items, cx), "once");
    });
}

#[gpui::test]
fn duplicate_selection_elements_gate_real_pointer_gestures_and_reentrant_clear(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
        selection: TextSelectionHandle::new("once", cx),
    });
    let clear_count = Rc::new(Cell::new(0));
    cx.update(|window, cx| {
        let state = WindowSelectionState::ensure(window, cx);
        let state_for_clear = state;
        let count = clear_count.clone();
        let selection = view.read(cx).selection.clone();
        selection
            .subscribe(
                move |event, cx| {
                    if matches!(event, TextSelectionEvent::Cleared) {
                        count.set(count.get() + 1);
                        let _ = state_for_clear.read(cx).snapshot();
                    }
                },
                cx,
            )
            .detach();
        let _ = window.draw(cx);
    });

    cx.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(10.), px(10.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.simulate_mouse_down(
        point(px(70.), px(10.)),
        MouseButton::Left,
        gpui::Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    cx.simulate_mouse_up(
        point(px(70.), px(10.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.update(|window, cx| assert!(TextSelection::has_selection(window, cx)));

    cx.simulate_mouse_down(
        point(px(15.), px(10.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(85.), px(10.)),
        Some(MouseButton::Left),
        gpui::Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(85.), px(10.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.update(|window, cx| assert!(TextSelection::has_selection(window, cx)));
    assert_eq!(clear_count.get(), 3);
}
