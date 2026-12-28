use super::*;

#[gpui::test]
fn a_query_that_matches_nothing_leaves_no_rows(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let state = cx.new(|cx| command_state(window, cx, suggestion_entries()));

        state.update(cx, |state, cx| {
            state.set_query("zzz", window, cx);
            state.update_matches(cx);

            assert_eq!(state.matched_count(), 0);
            assert!(state.rows.is_empty());
            assert_eq!(state.selected_index(), None);
        });
    });
}

#[gpui::test]
fn non_searchable_command_keeps_every_item(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let state = cx.new(|cx| {
            command_state_with_options(
                window,
                cx,
                [
                    CommandEntry::Item(CommandItem::new().label("alpha")),
                    CommandEntry::Item(CommandItem::new().label("beta")),
                ],
                false,
            )
        });
        state.update(cx, |state, cx| {
            state.set_query("missing", window, cx);
            assert_eq!(state.matched_count(), 2);
        });
    });
}

#[gpui::test]
fn filtered_ungrouped_item_keeps_its_input_row(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let confirmed = Rc::new(RefCell::new(None));
    let confirmed_for_render = confirmed.clone();
    let (harness, cx) = cx.add_window_view(move |window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(move |state| {
            let confirmed = confirmed_for_render.clone();
            Command::new(state)
                .items([
                    CommandItem::new().label("alpha"),
                    CommandItem::new().label("beta"),
                    CommandItem::new().label("gamma"),
                ])
                .on_confirm(move |index_path, _, _| {
                    *confirmed.borrow_mut() = Some(index_path);
                })
        }),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_query("gamma", window, cx);
            state.focus(window, cx);
        });
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
    });

    assert_eq!(*confirmed.borrow(), Some(IndexPath::new(2).section(0)));
}

#[gpui::test]
fn initially_rendered_disabled_first_item_selects_and_confirms_the_first_enabled_item(
    cx: &mut TestAppContext,
) {
    cx.update(crate::init);
    let confirmed = Rc::new(RefCell::new(None));
    let confirmed_for_render = confirmed.clone();
    let (harness, cx) = cx.add_window_view(move |window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(move |state| {
            let confirmed = confirmed_for_render.clone();
            Command::new(state)
                .item(CommandItem::new().label("disabled").disabled(true))
                .item(CommandItem::new().label("enabled"))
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
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
    });

    assert_eq!(
        state.read_with(cx, |state, _| state.selected_index()),
        Some(IndexPath::new(1).section(0))
    );
    assert_eq!(*confirmed.borrow(), Some(IndexPath::new(1).section(0)));
}

#[gpui::test]
fn initially_rendered_all_disabled_items_have_no_selected_index_and_ignore_enter(
    cx: &mut TestAppContext,
) {
    cx.update(crate::init);
    let confirmed = Rc::new(RefCell::new(None));
    let confirmed_for_render = confirmed.clone();
    let (harness, cx) = cx.add_window_view(move |window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(move |state| {
            let confirmed = confirmed_for_render.clone();
            Command::new(state)
                .item(CommandItem::new().label("one").disabled(true))
                .item(CommandItem::new().label("two").disabled(true))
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
        window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
    });

    assert_eq!(state.read_with(cx, |state, _| state.selected_index()), None);
    assert_eq!(*confirmed.borrow(), None);
}

#[gpui::test]
fn non_searchable_command_cancels_without_clearing_a_hidden_query(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cancelled = Rc::new(Cell::new(false));
    let cancelled_for_render = cancelled.clone();
    let query_calls = Rc::new(Cell::new(0));
    let query_calls_for_render = query_calls.clone();
    let (harness, cx) = cx.add_window_view(move |window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(move |state| {
            let cancelled = cancelled_for_render.clone();
            let query_calls = query_calls_for_render.clone();
            Command::new(state)
                .searchable(false)
                .item(CommandItem::new().label("alpha"))
                .on_query(move |_, _, _| query_calls.set(query_calls.get() + 1))
                .on_cancel(move |_, _| cancelled.set(true))
        }),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_query("hidden query", window, cx);
            state.focus(window, cx);
        });
        window.dispatch_action(Box::new(Cancel), cx);
    });

    assert!(cancelled.get());
    assert_eq!(query_calls.get(), 0);
    assert_eq!(
        state.read_with(cx, |state, cx| state.query(cx)),
        "hidden query"
    );
}

#[gpui::test]
fn a_checked_item_uses_an_xsmall_trailing_check_icon(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();
    let unchecked_width = Rc::new(Cell::new(None));
    let checked_width = Rc::new(Cell::new(None));
    let (unchecked, checked) = cx.update(|window, cx| {
        let unchecked_state = cx.new(|cx| {
            command_state(
                window,
                cx,
                [CommandEntry::Item(CommandItem::new().label("theme"))],
            )
        });
        let checked_state = cx.new(|cx| {
            command_state(
                window,
                cx,
                [CommandEntry::Item(
                    CommandItem::new().label("theme").checked(true),
                )],
            )
        });
        let unchecked_width = unchecked_width.clone();
        let checked_width = checked_width.clone();
        (
            cx.new(|_| CheckIconWidthHarness {
                state: unchecked_state,
                width: unchecked_width,
            }),
            cx.new(|_| CheckIconWidthHarness {
                state: checked_state,
                width: checked_width,
            }),
        )
    });

    cx.draw(
        gpui::point(px(0.), px(0.)),
        gpui::AvailableSpace::min_size(),
        move |_, _| unchecked.into_any_element(),
    );

    cx.draw(
        gpui::point(px(0.), px(0.)),
        gpui::AvailableSpace::min_size(),
        move |_, _| checked.into_any_element(),
    );

    assert_eq!(
        checked_width.get().unwrap() - unchecked_width.get().unwrap(),
        px(20.)
    );
}

#[gpui::test]
fn header_and_footer_render_with_current_state(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let header_calls = Rc::new(Cell::new(0));
    let footer_calls = Rc::new(Cell::new(0));
    let header_matched_count = Rc::new(Cell::new(None));
    let footer_matched_count = Rc::new(Cell::new(None));

    let (harness, cx) = cx.add_window_view(|window, cx| HeaderFooterHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        header_calls,
        footer_calls,
        header_matched_count,
        footer_matched_count,
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));

    let (header_calls, footer_calls, header_matched_count, footer_matched_count) =
        cx.update(|_, cx| {
            let harness = harness.read(cx);
            (
                harness.header_calls.get(),
                harness.footer_calls.get(),
                harness.header_matched_count.get(),
                harness.footer_matched_count.get(),
            )
        });
    assert!(header_calls > 0);
    assert!(footer_calls > 0);
    assert_eq!(header_matched_count, Some(2));
    assert_eq!(footer_matched_count, Some(2));
}

#[gpui::test]
fn custom_empty_slot_renders_with_current_state(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let empty_calls = Rc::new(Cell::new(0));
    let empty_matched_count = Rc::new(Cell::new(None));
    let calls = empty_calls.clone();
    let matched_count = empty_matched_count.clone();
    let (_harness, cx) = cx.add_window_view(move |window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(move |state| {
            let calls = calls.clone();
            let matched_count = matched_count.clone();
            Command::new(state).empty(
                move |state: &CommandState, _: &mut Window, _: &mut gpui::App| {
                    calls.set(calls.get() + 1);
                    matched_count.set(Some(state.matched_count()));
                    div().child("Custom empty")
                },
            )
        }),
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));

    assert!(empty_calls.get() > 0);
    assert_eq!(empty_matched_count.get(), Some(0));
}

#[gpui::test]
fn first_enabled_selection_resets_scroll_to_its_late_row(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (harness, cx) = cx.add_window_view(|window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(|state| {
            command_with_entries(state, entries_with_late_first_enabled_item())
        }),
    });
    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    assert_first_enabled_row_is_scrolled_into_view(&state, cx);

    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.set_query("match", window, cx));
        _ = window.draw(cx);
    });
    assert_first_enabled_row_is_scrolled_into_view(&state, cx);

    cx.update(|window, cx| {
        harness.update(cx, |_, cx| {
            cx.notify();
        });
        _ = window.draw(cx);
    });
    assert_first_enabled_row_is_scrolled_into_view(&state, cx);
}

#[gpui::test]
fn a_state_redraw_reuses_the_installed_custom_row_measurement(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let renders = Rc::new(Cell::new(0));
    let count = renders.clone();
    let cx = cx.add_empty_window();
    let state = cx.update(|window, cx| {
        cx.new(|cx| {
            command_state(
                window,
                cx,
                [CommandEntry::Item(
                    CommandItem::new().label("custom").child(move |_, _| {
                        count.set(count.get() + 1);
                        div().child("Custom")
                    }),
                )],
            )
        })
    });

    let first_state = state.clone();
    cx.draw(
        gpui::point(px(0.), px(0.)),
        gpui::AvailableSpace::min_size(),
        move |_, _| first_state.into_any_element(),
    );
    let settled_state = state.clone();
    cx.draw(
        gpui::point(px(0.), px(0.)),
        gpui::AvailableSpace::min_size(),
        move |_, _| settled_state.into_any_element(),
    );
    let after_first_draw = renders.get();
    cx.draw(
        gpui::point(px(0.), px(0.)),
        gpui::AvailableSpace::min_size(),
        move |_, _| state.into_any_element(),
    );

    assert_eq!(renders.get() - after_first_draw, 2);
}

#[gpui::test]
fn moving_past_the_visible_rows_scrolls_the_list(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (harness, cx) = cx.add_window_view(|window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(|state| {
            Command::new(state)
                .items((0..50).map(|ix| CommandItem::new().label(format!("Item {ix}"))))
        }),
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));

    let state = cx.update(|_, cx| harness.read(cx).state.clone());
    assert_eq!(
        state.read_with(cx, |state, _| state.scroll_handle.base_handle().offset().y),
        px(0.),
    );

    // The list is capped well below 50 rows, so walking to the last one has
    // to bring the viewport with it.
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            for _ in 0..49 {
                state.select_by(1, window, cx);
            }
        })
    });
    cx.update(|window, cx| _ = window.draw(cx));

    assert_eq!(
        state.read_with(cx, |state, _| state.selected_index()),
        Some(IndexPath::new(49).section(0))
    );
    assert!(
        state.read_with(cx, |state, _| state.scroll_handle.base_handle().offset().y) < px(0.),
        "selecting the last row should have scrolled the list",
    );
}

#[gpui::test]
fn a_reinstalled_model_does_not_scroll_a_preserved_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (harness, cx) = cx.add_window_view(|window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(|state| {
            Command::new(state)
                .items((0..50).map(|ix| CommandItem::new().label(format!("Item {ix}"))))
        }),
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));

    let state = cx.update(|_, cx| harness.read(cx).state.clone());

    // Hover selection does not scroll, and the host re-render it notifies
    // reinstalls the model with the selection preserved. That reinstall
    // must not scroll either, or the hover still moves the list one frame
    // later.
    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.select(10, window, cx));
    });
    cx.update(|window, cx| _ = window.draw(cx));

    assert_eq!(
        state.read_with(cx, |state, _| state.scroll_handle.base_handle().offset().y),
        px(0.),
        "reinstalling the model must keep the scroll position",
    );
}
