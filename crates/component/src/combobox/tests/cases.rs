use super::*;

#[gpui::test]
fn test_combo_box_builder(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["Rust", "Go", "C++"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).searchable(true));

        let _cb = Combobox::new(&state)
            .placeholder("Select language")
            .search_placeholder("Search...")
            .menu_width(gpui::px(300.))
            .menu_max_h(gpui::rems(15.))
            .cleanable(true)
            .disabled(false)
            .appearance(true);
    });
}

#[gpui::test]
fn test_combo_box_search_filters_items(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["Rust", "Go", "C++"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).searchable(true));

        let count_before = state
            .read(cx)
            .state
            .list
            .read(cx)
            .delegate()
            .delegate
            .items_count(0);
        assert_eq!(count_before, 3);

        state.update(cx, |s, cx| {
            s.state.list.update(cx, |list, cx| {
                let _ = list
                    .delegate_mut()
                    .delegate
                    .perform_search("Rust", window, cx);
            });
        });

        let count_after = state
            .read(cx)
            .state
            .list
            .read(cx)
            .delegate()
            .delegate
            .items_count(0);
        assert_eq!(count_after, 1);
    });
}

#[gpui::test]
fn test_combo_box_set_query_updates_text_and_filters_items(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["Rust", "Go", "C++"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).searchable(true));

        state.update(cx, |state, cx| state.set_query(" Rust ", window, cx));

        assert_eq!(state.read(cx).query(cx).as_ref(), " Rust ");
        assert_eq!(
            state
                .read(cx)
                .state
                .list
                .read(cx)
                .delegate()
                .delegate
                .items_count(0),
            1,
        );
    });
}

#[gpui::test]
fn test_multi_combo_box_builder(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| {
            ComboboxState::new(items, vec![IndexPath::new(0)], window, cx)
                .multiple(true)
                .searchable(true)
        });

        let _cb = Combobox::new(&state)
            .placeholder("Select frameworks")
            .search_placeholder("Search...")
            .menu_width(gpui::px(300.))
            .cleanable(true)
            .disabled(false);

        assert_eq!(state.read(cx).selected_values(), vec!["React"]);
    });
}

#[gpui::test]
fn test_multi_combo_box_toggle(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx).multiple(true));

        state.update(cx, |s, cx| s.add_selected_index(IndexPath::new(0), cx));
        assert_eq!(state.read(cx).selected_values(), &["React"]);

        state.update(cx, |s, cx| s.add_selected_index(IndexPath::new(1), cx));
        assert_eq!(state.read(cx).selected_values(), &["React", "Vue"]);

        state.update(cx, |s, cx| s.remove_selected_index(IndexPath::new(0), cx));
        assert_eq!(state.read(cx).selected_values(), &["Vue"]);
    });
}

#[gpui::test]
fn test_searchable_list_default_change_uses_value_identity(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let mut delegate = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let mut selection = vec![(IndexPath::new(1), "Vue")];

        let _ = delegate.perform_search("Vue", window, cx);
        delegate.on_will_change(
            &mut selection,
            &[SearchableListChange::Deselect {
                index: IndexPath::new(0),
            }],
        );
        assert!(selection.is_empty());

        delegate.on_will_change(
            &mut selection,
            &[SearchableListChange::Select {
                index: IndexPath::new(0),
            }],
        );
        assert_eq!(selection, vec![(IndexPath::new(0), "Vue")]);
    });
}

#[gpui::test]
fn test_multi_combo_box_clear(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["React", "Vue", "Angular"]);
        let state = cx.new(|cx| {
            ComboboxState::new(
                items,
                vec![IndexPath::new(0), IndexPath::new(1)],
                window,
                cx,
            )
            .multiple(true)
        });

        assert_eq!(state.read(cx).selected_values().len(), 2);
        state.update(cx, |s, cx| s.clear_selection(cx));
        assert!(state.read(cx).selected_values().is_empty());
    });
}

#[gpui::test]
fn test_single_combo_box_mode(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let items = SearchableVec::new(vec!["Rust", "Go", "C++"]);
        let state = cx.new(|cx| ComboboxState::new(items, vec![], window, cx));

        // Default mode is Single.
        state.update(cx, |s, cx| s.add_selected_index(IndexPath::new(0), cx));
        assert_eq!(state.read(cx).selected_values(), &["Rust"]);

        state.update(cx, |s, cx| s.add_selected_index(IndexPath::new(1), cx));
        assert_eq!(state.read(cx).selected_values(), &["Rust", "Go"]);
    });
}

#[gpui::test]
fn test_on_will_change_veto(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let delegate = VetoDelegate(SearchableVec::new(vec!["Rust", "Go", "C++"]));
        let state = cx.new(|cx| ComboboxState::new(delegate, vec![], window, cx));

        // Pre-select an item directly so we can verify veto prevents changes.
        state.update(cx, |s, cx| s.add_selected_index(IndexPath::new(0), cx));
        assert_eq!(state.read(cx).selected_values(), &["Rust"]);

        // Simulate a click on index 1 via handle_item_select; on_will_change vetoes it.
        state.update(cx, |s, cx| {
            s.handle_item_select(IndexPath::new(1), window, cx);
        });

        // Selection must remain unchanged because on_will_change left it unmodified.
        assert_eq!(state.read(cx).selected_values(), &["Rust"]);
    });
}

#[gpui::test]
fn current_item_acceptance_closes_without_change(cx: &mut TestAppContext) {
    use crate::list::ListDelegate as _;
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    for through_list in [false, true] {
        let state = cx.update(|window, cx| {
            cx.new(|cx| {
                ComboboxState::new(
                    SearchableVec::new(vec!["React", "Vue"]),
                    vec![IndexPath::new(0)],
                    window,
                    cx,
                )
            })
        });
        let collector = cx.update(|_, cx| cx.new(|cx| TestComboboxEventCollector::new(&state, cx)));
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_open(true, cx);
                if through_list {
                    state.state.list.update(cx, |list, cx| {
                        list.delegate_mut().confirm(false, window, cx)
                    });
                } else {
                    state.handle_item_select(IndexPath::new(0), window, cx);
                }
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(!state.read(cx).state.open);
            assert_eq!(state.read(cx).selected_values(), vec!["React"]);
            assert_eq!(
                collector.read(cx).event_count.get(),
                1,
                "only Confirm, no Change"
            );
        });
    }
}
