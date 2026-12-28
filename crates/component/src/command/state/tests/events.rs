use super::*;

#[gpui::test]
fn query_and_selection_callbacks_run_after_the_state_lease_in_defined_order(
    cx: &mut TestAppContext,
) {
    cx.update(crate::init);
    let (harness, cx) = cx.add_window_view(|window, cx| ReentrantCallbackHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        events: Vec::new(),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
        state.update(cx, |state, cx| {
            state.selected_index = Some(1);
            state.set_query("alpha", window, cx);
        });
    });

    assert_eq!(
        harness.read_with(cx, |harness, _| harness.events.clone()),
        ["select:0:0", "query:alpha"]
    );
}

#[gpui::test]
fn actionless_confirm_callback_runs_after_the_state_lease(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (harness, cx) = cx.add_window_view(|window, cx| ReentrantCallbackHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        events: Vec::new(),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
        state.update(cx, |state, cx| state.confirm(0, window, cx));
    });

    assert_eq!(
        harness.read_with(cx, |harness, _| harness.events.clone()),
        ["confirm:0:0"]
    );
}

#[gpui::test]
fn action_that_removes_command_state_still_confirms_after_dispatch(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let state_owner: Rc<RefCell<Option<Entity<CommandState>>>> = Rc::new(RefCell::new(None));
    let action_events = events.clone();
    let action_state_owner = state_owner.clone();
    cx.update(|cx| {
        cx.on_action(move |_: &RemovePaletteTestItem, _| {
            action_events.borrow_mut().push("action".into());
            action_state_owner.borrow_mut().take();
        });
    });
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let confirm_events = events.clone();
        let state = cx.new(|cx| {
            let mut state = CommandState::new(window, cx);
            state.install_model(
                CommandModel {
                    entries: vec![CommandEntry::Item(
                        CommandItem::new()
                            .label("removed")
                            .action(Box::new(RemovePaletteTestItem)),
                    )],
                    searchable: false,
                    on_confirm: Some(Rc::new(move |index, _, _| {
                        confirm_events
                            .borrow_mut()
                            .push(format!("confirm:{}:{}", index.section, index.row));
                    })),
                    ..CommandModel::default()
                },
                cx,
            );
            state
        });
        *state_owner.borrow_mut() = Some(state.clone());
        state.update(cx, |state, cx| state.confirm(0, window, cx));
    });
    cx.run_until_parked();

    assert!(state_owner.borrow().is_none());
    assert_eq!(events.borrow().as_slice(), ["action", "confirm:0:0"]);
}

#[gpui::test]
fn command_actions_and_callbacks_follow_defined_order(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        cx.bind_keys([
            KeyBinding::new("ctrl-o", OpenTestItem, Some(CONTEXT)),
            KeyBinding::new("ctrl-g", GlobalTestItem, None),
        ]);
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    let (harness, cx) = cx.add_window_view(|window, cx| CommandActionsHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        events: events.clone(),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
        state.update(cx, |state, cx| state.focus(window, cx));
        _ = window.draw(cx);
    });

    let action_width = Rc::new(Cell::new(None));
    let plain_width = Rc::new(Cell::new(None));
    let global_width = Rc::new(Cell::new(None));
    let (action_probe, plain_probe, global_probe) = cx.update(|_, cx| {
        (
            cx.new(|_| CommandItemWidthHarness {
                state: state.clone(),
                matched_ix: 0,
                width: action_width.clone(),
            }),
            cx.new(|_| CommandItemWidthHarness {
                state: state.clone(),
                matched_ix: 1,
                width: plain_width.clone(),
            }),
            cx.new(|_| CommandItemWidthHarness {
                state: state.clone(),
                matched_ix: 2,
                width: global_width.clone(),
            }),
        )
    });
    cx.draw(
        point(px(0.), px(0.)),
        AvailableSpace::min_size(),
        move |_, _| action_probe.into_any_element(),
    );
    cx.draw(
        point(px(0.), px(0.)),
        AvailableSpace::min_size(),
        move |_, _| plain_probe.into_any_element(),
    );
    cx.draw(
        point(px(0.), px(0.)),
        AvailableSpace::min_size(),
        move |_, _| global_probe.into_any_element(),
    );
    let action_width = action_width.get().unwrap();
    let plain_width = plain_width.get().unwrap();
    let global_width = global_width.get().unwrap();
    assert!(
        action_width > plain_width,
        "the scoped Action binding should add a visible KeyHint ({action_width:?} vs {plain_width:?})",
    );
    assert!(
        global_width > plain_width,
        "the app-level fallback binding should add a visible KeyHint ({global_width:?} vs {plain_width:?})",
    );

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_query("needle", window, cx);
            state.set_query("needle", window, cx);
            state.set_query("", window, cx);
        });
        window.dispatch_action(Box::new(SelectDown), cx);
        window.dispatch_action(Box::new(crate::actions::SelectUp), cx);
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
    });
    cx.run_until_parked();

    assert_eq!(
        events.borrow().as_slice(),
        [
            "query:needle",
            "query:",
            "select:0:1",
            "select:0:0",
            "action",
            "confirm:0:0",
        ]
    );

    cx.simulate_click(point(px(20.), px(52.)), Modifiers::default());
    cx.run_until_parked();
    cx.update(|window, cx| window.dispatch_action(Box::new(Cancel), cx));
    cx.run_until_parked();

    assert_eq!(
        events.borrow().as_slice(),
        [
            "query:needle",
            "query:",
            "select:0:1",
            "select:0:0",
            "action",
            "confirm:0:0",
            "action",
            "confirm:0:0",
            "cancel",
            "propagated_cancel",
        ]
    );
}

#[gpui::test]
fn keywords_match_when_the_label_does_not(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let state = cx.new(|cx| {
            command_state(
                window,
                cx,
                [CommandEntry::Item(
                    CommandItem::new().label("Profile").keywords(["account"]),
                )],
            )
        });

        state.update(cx, |state, cx| {
            state.set_query("account", window, cx);
            state.update_matches(cx);

            assert_eq!(state.matched_count(), 1);
        });
    });
}

#[gpui::test]
fn non_searchable_command_uses_frame_focus(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let confirmed = Rc::new(RefCell::new(None));
    let confirmed_for_render = confirmed.clone();
    let (harness, cx) = cx.add_window_view(move |window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(move |state| {
            let confirmed = confirmed_for_render.clone();
            Command::new(state)
                .searchable(false)
                .item(CommandItem::new().label("alpha"))
                .item(CommandItem::new().label("beta"))
                .on_confirm(move |index_path, _, _| {
                    *confirmed.borrow_mut() = Some(index_path);
                })
        }),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.focus(window, cx));
        assert!(state.read(cx).focus_handle.is_focused(window));
        window.dispatch_action(Box::new(SelectDown), cx);
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
    });

    assert_eq!(*confirmed.borrow(), Some(IndexPath::new(1).section(0)));
}

#[gpui::test]
fn the_highlight_is_read_out_once_the_arrow_keys_move_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (state, cx) = cx.add_window_view(|window, cx| {
        command_state(
            window,
            cx,
            [
                CommandEntry::Item(CommandItem::new().label("alpha")),
                CommandEntry::Item(CommandItem::new().label("beta")),
            ],
        )
    });
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            // Opening highlights the first row but stays on the field.
            assert_eq!(state.selected_index, Some(0));
            assert!(!state.navigated);
            assert_eq!(state.status(), None);

            state.select_by(1, window, cx);
            assert!(state.navigated);

            // Typing returns to the field, and says what was found.
            state.set_query("alp", window, cx);
            assert!(!state.navigated);
            assert_eq!(state.status(), Some("1 result".into()));

            // The only row is read out though the highlight stays on it.
            state.select_by(1, window, cx);
            assert_eq!(state.selected_index, Some(0));
            assert!(state.navigated);

            state.set_query("a", window, cx);
            assert_eq!(state.status(), Some("2 results".into()));
            state.set_query("nothing", window, cx);
            assert_eq!(state.status(), Some("No results found.".into()));
            state.set_loading(true, window, cx);
            assert_eq!(state.status(), None);
        })
    });
}

#[gpui::test]
fn owner_can_set_and_clear_selection_by_original_index_path(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let initially_empty = cx.new(|cx| CommandState::new(window, cx));
        initially_empty.update(cx, |state, cx| {
            state.set_selected_index(None, window, cx);
            state.install_model(
                CommandModel {
                    entries: suggestion_entries().into_iter().collect(),
                    ..CommandModel::default()
                },
                cx,
            );
            assert_eq!(state.selected_index(), None);
        });

        let state = cx.new(|cx| command_state(window, cx, suggestion_entries()));

        state.update(cx, |state, cx| {
            let target = IndexPath::new(1).section(1);
            state.set_selected_index(Some(target), window, cx);
            assert_eq!(state.selected_index(), Some(target));

            state.set_selected_index(None, window, cx);
            assert_eq!(state.selected_index(), None);

            state.install_model(
                CommandModel {
                    entries: suggestion_entries().into_iter().collect(),
                    ..CommandModel::default()
                },
                cx,
            );
            assert_eq!(state.selected_index(), None);

            state.set_query("calendar", window, cx);
            state.set_selected_index(Some(target), window, cx);
            assert_eq!(state.selected_index(), None);
        });
    });
}

#[gpui::test]
fn reinstalling_a_model_preserves_selection_by_index_path_and_remeasures_rows(
    cx: &mut TestAppContext,
) {
    cx.update(crate::init);
    let reversed = Rc::new(Cell::new(false));
    let reversed_for_render = reversed.clone();
    let (harness, cx) = cx.add_window_view(|window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(move |state| {
            if reversed_for_render.get() {
                Command::new(state)
                    .item(
                        CommandItem::new()
                            .label("beta")
                            .child(|_, _| div().h(px(72.))),
                    )
                    .item(
                        CommandItem::new()
                            .label("alpha")
                            .child(|_, _| div().h(px(32.))),
                    )
            } else {
                Command::new(state)
                    .item(
                        CommandItem::new()
                            .label("alpha")
                            .child(|_, _| div().h(px(32.))),
                    )
                    .item(
                        CommandItem::new()
                            .label("beta")
                            .child(|_, _| div().h(px(72.))),
                    )
            }
        }),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.select_by(1, window, cx));
    });
    assert_eq!(
        state.read_with(cx, |state, _| state.selected_index()),
        Some(IndexPath::new(1).section(0)),
    );

    reversed.set(true);
    cx.update(|window, cx| {
        harness.update(cx, |_, cx| cx.notify());
        _ = window.draw(cx);
    });

    let (selected_matched_index, selected_index, row_sizes) = state.read_with(cx, |state, _| {
        (
            state.selected_index,
            state.selected_index(),
            state.row_sizes.clone(),
        )
    });
    assert_eq!(selected_matched_index, Some(1));
    assert_eq!(selected_index, Some(IndexPath::new(1).section(0)));
    assert_eq!(row_sizes[0].height, px(84.));
    assert_eq!(row_sizes[1].height, px(44.));
}
