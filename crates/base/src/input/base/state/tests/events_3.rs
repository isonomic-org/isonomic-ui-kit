use super::*;

/// A single undo restores the exact original text and a single redo
/// re-applies all edits, verifying the back-to-front application ordering.
#[gpui::test]
fn test_replace_text_in_ranges_multi_edit_transaction(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value("aaa bbb ccc"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            // Two edits at different positions, given in pre-edit
            // coordinates and in arbitrary (non-sorted) order.
            s.replace_text_in_ranges(
                &[(0..3, "X".to_string()), (8..11, "Y".to_string())],
                window,
                cx,
            );
            assert_eq!(s.value(), "X bbb Y");

            // One collapsed cursor per edit, at the end of each inserted text.
            let cursors: Vec<usize> = s.selections.iter().map(|sel| sel.cursor_offset()).collect();
            assert_eq!(cursors, vec![1, 7]);

            // The whole batch is a single undo transaction.
            assert_eq!(s.undo_manager.undo_count(), 1);

            // One undo restores the exact original text.
            s.undo(&Undo, window, cx);
            assert_eq!(s.value(), "aaa bbb ccc");

            // One redo re-applies all edits.
            s.redo(&Redo, window, cx);
            assert_eq!(s.value(), "X bbb Y");
        });
    });
}

#[gpui::test]
fn input_edits_events_preserve_queued_changes_and_undo(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| state.default_value("hello"));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;
    let observed = Rc::new(std::cell::RefCell::new(Vec::<InputEditsEvent>::new()));
    let seen = observed.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&input, move |_, event: &InputEditsEvent, _| {
            seen.borrow_mut().push(event.clone());
        })
    });
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_ranges(&[(5..5, "!".into())], window, cx);
            state.replace_text_in_ranges(&[(6..6, "?".into())], window, cx);
            state.undo(&Undo, window, cx);
        });
    });
    let events = observed.borrow();
    assert!(events.len() >= 3);
    let mut text = "hello".to_string();
    for event in events.iter() {
        replay_input_edits(&mut text, event);
    }
    assert_eq!(
        text,
        input.read_with(&cx, |state, _| state.value().to_string())
    );
    assert_eq!(events[0].edits()[0].1.to_string(), "hello!");
    assert_eq!(events[1].edits()[0].1.to_string(), "hello!?");
}

#[gpui::test]
fn input_edits_event_replays_ime_commit(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| state.default_value(""));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;
    let observed = Rc::new(std::cell::RefCell::new(Vec::<InputEditsEvent>::new()));
    let seen = observed.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&input, move |_, event: &InputEditsEvent, _| {
            seen.borrow_mut().push(event.clone());
        })
    });
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
            state.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx);
            state.replace_text_in_range(None, "你", window, cx);
        });
    });
    let events = observed.borrow();
    assert_eq!(events.len(), 1);
    let mut text = String::new();
    replay_input_edits(&mut text, &events[0]);
    assert_eq!(text, "你");
}

#[gpui::test]
fn input_edits_event_replays_after_cancelled_composition(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| state.default_value(""));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;
    let observed = Rc::new(std::cell::RefCell::new(Vec::<InputEditsEvent>::new()));
    let seen = observed.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&input, move |_, event: &InputEditsEvent, _| {
            seen.borrow_mut().push(event.clone());
        })
    });
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
            state.replace_and_mark_text_in_range(None, "", None, window, cx);
            state.replace_text_in_range(None, "x", window, cx);
        });
    });
    let events = observed.borrow();
    assert_eq!(events.len(), 1);
    let mut text = String::new();
    replay_input_edits(&mut text, &events[0]);
    assert_eq!(text, "x");
}

#[gpui::test]
fn input_edits_event_replays_mask_rewrite(cx: &mut TestAppContext) {
    let view = InputView::build(cx, |state| {
        state
            .mask_pattern(MaskPattern::Number {
                separator: Some(','),
                fraction: None,
            })
            .default_value("999")
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;
    let observed = Rc::new(std::cell::RefCell::new(Vec::<InputEditsEvent>::new()));
    let seen = observed.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&input, move |_, event: &InputEditsEvent, _| {
            seen.borrow_mut().push(event.clone());
        })
    });
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_cursor_to(3);
            state.replace_text_in_range(None, "9", window, cx)
        });
    });
    let events = observed.borrow();
    assert_eq!(events.len(), 1);
    let mut text = "999".to_string();
    replay_input_edits(&mut text, &events[0]);
    assert_eq!(text, "9,999");
}

/// Losing focus hides the hover popover but keeps the decorations.
///
/// Both used to be dropped by one call, so clicking away threw away
/// decorations the application had installed and never asked to remove.
#[gpui::test]
fn test_blur_keeps_decorations(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("select 1", window, cx);
            let _collection = state.create_decorations_collection(
                vec![crate::input::TextDecoration::new(
                    0..6,
                    gpui::HighlightStyle {
                        font_weight: Some(gpui::FontWeight::BOLD),
                        ..Default::default()
                    },
                )],
                cx,
            );
            state.present_hover(
                0..6,
                lsp_types::Hover {
                    contents: lsp_types::HoverContents::Scalar(lsp_types::MarkedString::String(
                        "docs".into(),
                    )),
                    range: None,
                },
                cx,
            );
            assert!(state.hover_popover().is_some());

            state.on_blur(window, cx);

            assert!(
                state.hover_popover().is_none(),
                "blur should hide the hover popover"
            );
            let decorations = state.extras.decoration_layers();
            assert!(
                decorations.iter().any(|layer| !layer.is_empty()),
                "blur must not discard decorations"
            );
        });
    });
}

#[gpui::test]
fn test_alt_drag_selects_a_block_and_replaces_each_row(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    for modifiers in [
        gpui::Modifiers {
            alt: true,
            ..Default::default()
        },
        gpui::Modifiers {
            alt: true,
            shift: true,
            ..Default::default()
        },
        #[cfg(target_os = "linux")]
        gpui::Modifiers {
            alt: true,
            control: true,
            ..Default::default()
        },
    ] {
        setup_cursors(&mut cx, &view.input, "|abcd\nabcd\nabcd");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| state.focus(window, cx));
        });
        let (start, end) = view.input.read_with(&cx, |state, _| {
            let layout = state.last_layout.as_ref().unwrap();
            let origin = state.last_bounds.unwrap().origin;
            let position = |row: usize, col| {
                let local = layout.lines[row]
                    .position_for_index(col, layout, false)
                    .unwrap();
                origin
                    + point(
                        layout.line_number_width + local.x,
                        layout.line_height * (row as f32 + 0.5),
                    )
            };
            (position(0, 1), position(2, 3))
        });
        // Land inside the third column instead of exactly on its trailing
        // glyph boundary, where pixel rounding can select the next column.
        let end = point(end.x - px(0.5), end.y);
        // A cached Ctrl-hover definition must not steal a column gesture.
        cx.update(|_, cx| {
            view.input.update(cx, |state, _| {
                state.extras.hover_definition.update(
                    0..4,
                    vec![lsp_types::LocationLink {
                        origin_selection_range: None,
                        target_uri: "file:///tmp/column-selection.rs".parse().unwrap(),
                        target_range: Default::default(),
                        target_selection_range: Default::default(),
                    }],
                );
            });
        });
        cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
        cx.simulate_mouse_move(end, MouseButton::Left, modifiers);
        cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
        view.input.read_with(&cx, |state, _| {
            let ranges: Vec<_> = state
                .selections
                .iter()
                .map(|sel| sel.start..sel.end)
                .collect();
            assert_eq!(ranges, vec![1..3, 6..8, 11..13]);
        });
        // Moving after release must leave the block intact.
        cx.simulate_mouse_move(start, None, modifiers);
        cx.simulate_keystrokes("x");
        assert_cursors(&mut cx, &view.input, "ax|d\nax|d\nax|d");
    }
}

#[gpui::test]
fn test_alt_drag_extends_upward_from_an_existing_cursor(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "abcd\nabcd\na|bcd");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| state.focus(window, cx));
    });
    let (start, end) = view.input.read_with(&cx, |state, _| {
        let layout = state.last_layout.as_ref().unwrap();
        let origin = state.last_bounds.unwrap().origin;
        let local = layout.lines[0]
            .position_for_index(1, layout, false)
            .unwrap();
        let x = layout.line_number_width + local.x;
        (
            origin + point(x, layout.line_height * 2.5),
            origin + point(x, layout.line_height * 0.5),
        )
    });
    let modifiers = gpui::Modifiers {
        alt: true,
        ..Default::default()
    };
    cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
    cx.simulate_mouse_move(end, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
    assert_cursors(&mut cx, &view.input, "a|bcd\na|bcd\na|bcd");
}

#[gpui::test]
fn test_alt_drag_over_a_short_row_keeps_the_block_width(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "abcdef\nab\nabcdef");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| state.focus(window, cx));
    });
    // Drag from row 0 column 1 down to row 1, at the x of row 0's column 5. Row 1
    // only has two characters, so the pointer ends past its end.
    let (start, end) = view.input.read_with(&cx, |state, _| {
        let layout = state.last_layout.as_ref().unwrap();
        let origin = state.last_bounds.unwrap().origin;
        let x_of = |index| {
            layout.line_number_width
                + layout.lines[0]
                    .position_for_index(index, layout, false)
                    .unwrap()
                    .x
        };
        (
            origin + point(x_of(1), layout.line_height * 0.5),
            origin + point(x_of(5), layout.line_height * 1.5),
        )
    });
    let modifiers = gpui::Modifiers {
        alt: true,
        shift: true,
        ..Default::default()
    };
    cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
    cx.simulate_mouse_move(end, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(end, MouseButton::Left, modifiers);

    // The short row is clipped to its own end; the long row keeps the full span.
    view.input.read_with(&cx, |state, _| {
        let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
        assert_eq!(ranges, vec![(1, 5), (8, 9)]);
    });
}

#[gpui::test]
fn test_alt_mouse_release_outside_editor_ends_column_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|abcd\nabcd");
    let position = view.input.read_with(&cx, |state, _| {
        let layout = state.last_layout.as_ref().unwrap();
        state.last_bounds.unwrap().origin
            + point(layout.line_number_width + px(2.), layout.line_height * 0.5)
    });
    let modifiers = gpui::Modifiers {
        alt: true,
        ..Default::default()
    };
    cx.simulate_mouse_down(position, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(point(px(-100.), px(-100.)), MouseButton::Left, modifiers);
    view.input.read_with(&cx, |state, _| {
        assert!(!state.selecting);
        assert!(state.column_select_start.is_none());
    });
}

#[gpui::test]
fn test_consumed_keystrokes_keep_cursor_visible(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "a|b");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.pause_blink_cursor(cx);
        });
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    view.input.read_with(&cx, |state, cx| {
        assert!(!state.blink_cursor.read(cx).visible());
    });
    // Copy consumes its shortcut without editing text or moving selections.
    for _ in 0..5 {
        #[cfg(target_os = "macos")]
        cx.simulate_keystrokes("cmd-c");
        #[cfg(not(target_os = "macos"))]
        cx.simulate_keystrokes("ctrl-c");
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
        view.input.read_with(&cx, |state, cx| {
            assert!(state.blink_cursor.read(cx).visible());
        });
    }
}
