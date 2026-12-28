use super::*;

#[gpui::test]
fn command_owns_entries_and_lazy_item_content(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (harness, cx) = cx.add_window_view(|window, cx| CommandOwnedEntriesHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));

    let (labels, rows, row_sizes) = cx.update(|_, cx| {
        let state = harness.read(cx).state.read(cx);
        (
            (0..state.matched_count())
                .map(|matched_ix| {
                    state
                        .item_at(matched_ix)
                        .unwrap()
                        .label_text()
                        .unwrap()
                        .clone()
                })
                .collect::<Vec<_>>(),
            state.rows.clone(),
            state.row_sizes.clone(),
        )
    });

    assert_eq!(labels, ["alpha", "beta", "custom"]);
    assert!(matches!(
        rows.as_slice(),
        [
            CommandRow::Item(_),
            CommandRow::Heading(heading),
            CommandRow::Item(_),
            CommandRow::Separator,
            CommandRow::Item(_),
        ] if heading == "Settings"
    ));
    assert_eq!(row_sizes[4].height, px(84.));
}

#[gpui::test]
fn query_hides_the_groups_that_have_no_match(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let state = cx.new(|cx| command_state(window, cx, suggestion_entries()));

        state.update(cx, |state, cx| {
            state.update_matches(cx);
            assert_eq!(state.matched_count(), 5);
            assert_eq!(
                state
                    .rows
                    .iter()
                    .filter(|row| matches!(row, CommandRow::Heading(_)))
                    .count(),
                2,
            );
            assert_eq!(
                state
                    .rows
                    .iter()
                    .filter(|row| matches!(row, CommandRow::Separator))
                    .count(),
                1,
            );

            // "Bil" only matches an item of the second group, so the first
            // group's heading and the separator between them both go.
            state.set_query("Bil", window, cx);
            state.update_matches(cx);

            assert_eq!(state.matched_count(), 1);
            assert_eq!(state.selected_index(), Some(IndexPath::new(1).section(1)));
            assert_eq!(
                state
                    .rows
                    .iter()
                    .filter(|row| matches!(row, CommandRow::Separator))
                    .count(),
                0,
            );
            assert!(matches!(state.rows.first(), Some(CommandRow::Heading(_))));
        });
    });
}

#[gpui::test]
fn rows_highlight_the_query_the_palette_filtered_by(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let plain = cx.new(|cx| command_state(window, cx, suggestion_entries()));
        plain.update(cx, |state, cx| {
            state.set_query("cal", window, cx);
            assert_eq!(state.highlighted_query(), "");
        });

        let state = cx.new(|cx| {
            let mut state = CommandState::new(window, cx);
            state.install_model(
                CommandModel {
                    entries: suggestion_entries(),
                    highlight_matches: true,
                    ..CommandModel::default()
                },
                cx,
            );
            state
        });
        state.update(cx, |state, cx| {
            assert_eq!(state.highlighted_query(), "");
            state.set_query(" cal ", window, cx);
            assert_eq!(state.highlighted_query(), "cal");
        });

        let host_filtered = cx.new(|cx| {
            let mut state = CommandState::new(window, cx);
            state.install_model(
                CommandModel {
                    entries: suggestion_entries(),
                    filterable: false,
                    highlight_matches: true,
                    ..CommandModel::default()
                },
                cx,
            );
            state
        });
        host_filtered.update(cx, |state, cx| {
            state.set_query("cal", window, cx);
            assert_eq!(state.highlighted_query(), "");
        });
    });
}

#[gpui::test]
fn reinstalling_an_unchanged_model_keeps_the_measured_rows(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let state = cx.new(|cx| command_state(window, cx, suggestion_entries()));

        state.update(cx, |state, cx| {
            // A host re-render rebuilds an equal model: nothing to lay out again.
            state.needs_measure = false;
            state.install_model(
                CommandModel {
                    entries: suggestion_entries(),
                    ..CommandModel::default()
                },
                cx,
            );
            assert!(!state.needs_measure);
            assert_eq!(state.matched_count(), 5);

            // A custom child can read state outside the item, so it is
            // always measured again.
            state.install_model(
                CommandModel {
                    entries: custom_entries(),
                    ..CommandModel::default()
                },
                cx,
            );
            assert!(state.needs_measure);
            assert_eq!(state.matched_count(), 1);

            // Even when the host clones entries it built once, which
            // keeps the same closure.
            state.needs_measure = false;
            let entries = state.model.entries.clone();
            state.install_model(
                CommandModel {
                    entries,
                    ..CommandModel::default()
                },
                cx,
            );
            assert!(state.needs_measure);

            // A changed label or icon style changes how the label wraps,
            // and a changed disabled flag changes what can be highlighted.
            let item = || CommandItem::new().label("Renamed");
            let icon = || Icon::new(IconName::Check);
            for entries in [
                vec![CommandEntry::Item(item())],
                vec![CommandEntry::Item(item().icon(icon()))],
                vec![CommandEntry::Item(item().icon(icon().ml_2()))],
                vec![CommandEntry::Item(
                    item().icon(icon().ml_2()).disabled(true),
                )],
            ] {
                state.needs_measure = false;
                state.install_model(
                    CommandModel {
                        entries,
                        ..CommandModel::default()
                    },
                    cx,
                );
                assert!(state.needs_measure);
            }
            assert_eq!(state.selected_index(), None);
        });
    });
}

#[gpui::test]
fn filterable_off_keeps_every_item_and_resets_the_highlight(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let state = cx.new(|cx| {
            let mut state = CommandState::new(window, cx);
            state.install_model(
                CommandModel {
                    entries: suggestion_entries(),
                    filterable: false,
                    ..CommandModel::default()
                },
                cx,
            );
            state
        });

        state.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::new(1).section(1)), window, cx);

            // "Bil" would locally match only "Billing"; an unfiltered
            // palette keeps every row and hands the highlight back to the
            // first item instead of the textual match.
            state.set_query("Bil", window, cx);

            assert_eq!(state.matched_count(), 5);
            assert_eq!(state.selected_index(), Some(IndexPath::new(0).section(0)));
        });
    });
}

#[gpui::test]
fn moving_the_highlight_skips_disabled_items_and_wraps(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let state = cx.new(|cx| command_state(window, cx, suggestion_entries()));

        state.update(cx, |state, cx| {
            state.update_matches(cx);
            state.reset_selection();
            assert_eq!(state.selected_index(), Some(IndexPath::new(0).section(0)));

            state.select_by(1, window, cx);
            assert_eq!(state.selected_index(), Some(IndexPath::new(1).section(0)));

            // "Calculator" is disabled, so it is stepped over.
            state.select_by(1, window, cx);
            assert_eq!(state.selected_index(), Some(IndexPath::new(0).section(1)));

            state.select_by(-1, window, cx);
            assert_eq!(state.selected_index(), Some(IndexPath::new(1).section(0)));

            // Wraps around the end, skipping the disabled item again.
            state.select_by(-1, window, cx);
            assert_eq!(state.selected_index(), Some(IndexPath::new(0).section(0)));
            state.select_by(-1, window, cx);
            assert_eq!(state.selected_index(), Some(IndexPath::new(1).section(1)));
        });
    });
}

#[gpui::test]
fn confirming_a_disabled_item_does_nothing(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let cx = cx.add_empty_window();

    cx.update(|window, cx| {
        let state = cx.new(|cx| {
            command_state(
                window,
                cx,
                [
                    CommandEntry::Item(CommandItem::new().label("enabled")),
                    CommandEntry::Item(CommandItem::new().label("disabled").disabled(true)),
                ],
            )
        });

        state.update(cx, |state, cx| {
            state.update_matches(cx);

            assert_eq!(state.matched_count(), 2);
            // Reaching the disabled row is only possible with the mouse or
            // an explicit index; confirming it must be a no-op.
            state.confirm(1, window, cx);
            assert_eq!(state.selected_index, Some(0));
        });
    });
}

#[gpui::test]
fn wrapping_rows_remeasure_for_the_list_content_width(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (harness, cx) = cx.add_window_view(|window, cx| WrappingHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        width: px(360.),
        no_wrap: false,
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));

    let wide = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes[0].height);

    cx.update(|_, cx| {
        harness.update(cx, |harness, cx| {
            harness.width = px(120.);
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    let narrow = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes[0].height);

    assert!(
        narrow > wide,
        "the narrow list should cache a taller wrapped row ({narrow:?} vs {wide:?})",
    );
}

#[gpui::test]
fn wrapping_rows_remeasure_when_rem_size_changes(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (harness, cx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(px(20.));
        WrappingHarness {
            state: cx.new(|cx| CommandState::new(window, cx)),
            width: px(160.),
            no_wrap: false,
        }
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    let smaller_rem = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes[0].height);

    cx.update(|window, cx| {
        window.set_rem_size(px(28.));
        _ = window.draw(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    let larger_rem = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes[0].height);

    assert!(
        larger_rem > smaller_rem,
        "a larger rem should remeasure the fixed-width wrapped row ({larger_rem:?} vs {smaller_rem:?})",
    );
}

#[gpui::test]
fn wrapping_rows_remeasure_when_inherited_typography_changes(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (harness, cx) = cx.add_window_view(|window, cx| WrappingHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        width: px(160.),
        no_wrap: false,
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    let wrapped_height = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes[0].height);

    cx.update(|window, cx| {
        harness.update(cx, |harness, cx| {
            harness.no_wrap = true;
            cx.notify();
        });
        _ = window.draw(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    let no_wrap_height = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes[0].height);
    assert!(
        no_wrap_height < wrapped_height,
        "a changed inherited typography should remeasure the fixed-width row ({no_wrap_height:?} vs {wrapped_height:?})",
    );
}

#[gpui::test]
fn outer_command_padding_does_not_inflate_measured_row_heights(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (harness, cx) = cx.add_window_view(|window, cx| PaddedHarness {
        state: cx.new(|cx| CommandState::new(window, cx)),
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    let height = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes[0].height);

    assert_eq!(height, px(44.));
}

#[gpui::test]
fn custom_rows_keep_independent_heights(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (harness, cx) = cx.add_window_view(|window, cx| Harness {
        state: cx.new(|cx| CommandState::new(window, cx)),
        command: Rc::new(|state| {
            Command::new(state)
                .group(
                    CommandGroup::new().label("Short").item(
                        CommandItem::new()
                            .label("short")
                            .child(|_, _| div().h(px(32.))),
                    ),
                )
                .separator()
                .group(
                    CommandGroup::new().label("Tall").item(
                        CommandItem::new()
                            .label("tall")
                            .child(|_, _| div().h(px(72.))),
                    ),
                )
        }),
    });

    cx.run_until_parked();
    cx.update(|window, cx| _ = window.draw(cx));
    let row_sizes = cx.update(|_, cx| harness.read(cx).state.read(cx).row_sizes.clone());

    assert_eq!(row_sizes.len(), 5);
    assert!(row_sizes[0].height > px(0.));
    assert_eq!(row_sizes[1].height, px(44.));
    assert_eq!(row_sizes[2].height, px(SEPARATOR_ROW_HEIGHT));
    assert!(row_sizes[3].height > px(0.));
    assert_eq!(row_sizes[4].height, px(84.));
}
