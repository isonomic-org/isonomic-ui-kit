use super::*;

#[gpui::test]
fn test_combo_box_set_selected_values_uses_current_delegate(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).multiple(true));

        state.update(cx, |state, cx| {
            state.set_selected_values(&["Vue", "Missing"], window, cx);

            assert_eq!(state.selected_values(), vec!["Vue"]);
            assert_eq!(
                state
                    .selection()
                    .iter()
                    .map(|(index, _)| *index)
                    .collect::<Vec<_>>(),
                vec![IndexPath::new(1)],
            );
            assert_eq!(
                state
                    .state
                    .list
                    .read(cx)
                    .delegate()
                    .selection_snapshot
                    .as_slice(),
                state.selection(),
            );

            state.set_items(SearchableVec::new(vec!["Vue", "Rust", "Go"]), window, cx);
            state.set_selected_values(&["Go", "Vue"], window, cx);

            assert_eq!(state.selected_values(), vec!["Go", "Vue"]);
            assert_eq!(
                state
                    .selection()
                    .iter()
                    .map(|(index, _)| *index)
                    .collect::<Vec<_>>(),
                vec![IndexPath::new(2), IndexPath::new(0)],
            );
            assert_eq!(
                state
                    .state
                    .list
                    .read(cx)
                    .delegate()
                    .selection_snapshot
                    .as_slice(),
                state.selection(),
            );

            state.set_selected_values(&[], window, cx);

            assert!(state.selection().is_empty());
            assert!(
                state
                    .state
                    .list
                    .read(cx)
                    .delegate()
                    .selection_snapshot
                    .is_empty()
            );
        });
    });
}

/// A value projected in from outside is not a position in the filtered view,
/// so an active search must not decide which values can be selected.
#[gpui::test]
fn test_combo_box_set_selected_values_keeps_values_hidden_by_the_search(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).multiple(true));

        state.update(cx, |state, cx| {
            state.set_selected_values(&["React", "Vue"], window, cx);
            state.state.list.update(cx, |list, cx| {
                list.set_query("Angular", window, cx);
            });

            state.set_selected_values(&["React", "Vue", "Angular"], window, cx);

            assert_eq!(
                state.selected_values(),
                vec!["React", "Vue", "Angular"],
                "a value the search had hidden must survive being reapplied"
            );
            assert_eq!(
                state
                    .selection()
                    .iter()
                    .map(|(index, _)| *index)
                    .collect::<Vec<_>>(),
                vec![IndexPath::new(0), IndexPath::new(1), IndexPath::new(2)],
                "clearing the query puts every selected item back in view"
            );
        });
    });
}

#[gpui::test]
fn test_combo_box_set_selected_values_does_not_emit_events(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    let state = cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        cx.new(|cx| ComboboxState::new(items, vec![], window, cx).multiple(true))
    });
    let collector = cx.update(|_, cx| cx.new(|cx| TestComboboxEventCollector::new(&state, cx)));

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_selected_values(&["React", "Vue"], window, cx);
        });
    });

    cx.update(|_, cx| {
        assert_eq!(collector.read(cx).event_count.get(), 0);
    });
}

#[gpui::test]
fn test_combo_box_initial_selection_seeds_cursor(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| {
            ComboboxState::new(items, vec![IndexPath::new(1)], window, cx).multiple(true)
        });

        let state_ref = state.read(cx);
        assert_eq!(
            state_ref.state.list.read(cx).selected_index(),
            Some(IndexPath::new(1)),
            "initial selected_indices should seed ListState.selected_index, not just the snapshot",
        );
        assert_eq!(state_ref.selected_values(), vec!["Vue"]);
    });
}

#[gpui::test]
fn test_multi_combo_box_search_selection_uses_value_identity(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).multiple(true));

        state.update(cx, |s, cx| s.add_selected_index(IndexPath::new(0), cx));
        assert_eq!(state.read(cx).selected_values(), &["React"]);

        state.update(cx, |s, cx| {
            s.state.list.update(cx, |list, cx| {
                let _ = list
                    .delegate_mut()
                    .delegate
                    .perform_search("Vue", window, cx);
            });
        });

        state.read_with(cx, |s, cx| {
            let selection = s.state.selection.clone();
            let list = s.state.list.read(cx);
            let delegate = &list.delegate().delegate;
            let ix = IndexPath::new(0);
            let item = delegate.item(ix).expect("filtered item exists");

            assert_eq!(item.value(), &"Vue");
            assert!(
                !delegate.is_item_checked(ix, item, &selection, cx),
                "filtered row 0 should not inherit React's checked state",
            );
        });

        state.update(cx, |s, cx| {
            s.handle_item_select(IndexPath::new(0), window, cx);
        });
        assert_eq!(state.read(cx).selected_values(), &["React", "Vue"]);
    });
}

#[gpui::test]
fn test_multi_combo_box_search_deselects_by_value(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).multiple(true));

        state.update(cx, |s, cx| s.add_selected_index(IndexPath::new(0), cx));

        state.update(cx, |s, cx| {
            s.state.list.update(cx, |list, cx| {
                let _ = list
                    .delegate_mut()
                    .delegate
                    .perform_search("React", window, cx);
            });
        });

        state.update(cx, |s, cx| {
            s.handle_item_select(IndexPath::new(0), window, cx);
        });
        assert!(state.read(cx).selected_values().is_empty());
    });
}

#[gpui::test]
fn single_select_confirms_delegate_replacement(cx: &mut TestAppContext) {
    use crate::list::ListDelegate as _;
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    for through_list in [false, true] {
        let confirmations = Rc::new(Cell::new(0));
        let state = cx.update(|window, cx| {
            cx.new(|cx| {
                ComboboxState::new(
                    RedirectDelegate {
                        items: SearchableVec::new(vec!["Rust", "Go", "C++"]),
                        confirmations: confirmations.clone(),
                    },
                    vec![IndexPath::new(0)],
                    window,
                    cx,
                )
            })
        });
        let events = Rc::new(Cell::new(0));
        let event_count = events.clone();
        let _subscription = cx.update(|_, cx| {
            cx.subscribe(&state, move |_, _: &ComboboxEvent<RedirectDelegate>, _| {
                event_count.set(event_count.get() + 1);
            })
        });
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_open(true, cx);
                if through_list {
                    state.state.list.update(cx, |list, cx| {
                        list.set_selected_index(Some(IndexPath::new(1)), window, cx);
                        list.delegate_mut().confirm(false, window, cx);
                    });
                } else {
                    state.handle_item_select(IndexPath::new(1), window, cx);
                }
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(state.read(cx).selected_values(), vec!["C++"]);
            assert!(!state.read(cx).state.open);
            assert_eq!(confirmations.get(), 1);
            assert_eq!(events.get(), 2, "one Change and one Confirm");
        });
    }
}

#[gpui::test]
fn test_combo_box_dismiss_ignores_press_on_trigger(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    let state = cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        cx.new(|cx| ComboboxState::new(items, vec![], window, cx).multiple(true))
    });
    let collector = cx.update(|_, cx| cx.new(|cx| TestComboboxEventCollector::new(&state, cx)));

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.state.bounds = Bounds {
                origin: point(px(10.), px(10.)),
                size: size(px(200.), px(32.)),
            };
            state.set_open(true, cx);
            state.dismiss(&left_press(point(px(20.), px(20.))), window, cx);
        });
    });

    cx.update(|_, cx| {
        assert!(
            state.read(cx).state.open,
            "a press on the trigger must reach nested controls, so the menu stays open \
                 and `toggle_menu` closes it on release instead",
        );
        assert_eq!(collector.read(cx).event_count.get(), 0);
    });

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.dismiss(&left_press(point(px(20.), px(200.))), window, cx);
        });
    });

    cx.update(|_, cx| {
        assert!(!state.read(cx).state.open);
        assert_eq!(
            collector.read(cx).event_count.get(),
            1,
            "dismissing from outside the trigger emits Confirm",
        );
    });
}

#[gpui::test]
fn test_filtered_row_replacement_direct(cx: &mut TestAppContext) {
    assert_filtered_row_replacement(cx, false);
}

#[gpui::test]
fn test_filtered_row_replacement_list_confirm(cx: &mut TestAppContext) {
    assert_filtered_row_replacement(cx, true);
}
