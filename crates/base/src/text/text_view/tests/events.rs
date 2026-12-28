use super::*;

#[gpui::test]
fn inline_hover_card_is_lazy_and_retains_atomic_copy(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let builds = Arc::new(AtomicUsize::new(0));
    let source = "[@member](mention:member)";
    let (root, cx) = cx.add_window_view(|_, cx| InlineHoverTestRoot {
        view: cx.new(|cx| TextViewState::markdown(source, cx)),
        builds: builds.clone(),
        format: crate::text::SelectionFormat::Plain,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(builds.load(Ordering::Relaxed), 0);
    let view = root.read_with(cx, |root, _| root.view.clone());
    let bounds = view.read_with(cx, |view, _| view.selection_adapter.text_bounds()[0]);
    cx.update(|window, cx| {
        window.simulate_mouse_move(point(bounds.right() - px(1.), bounds.center().y), cx)
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        builds.load(Ordering::Relaxed) > 0,
        "hover did not build the card"
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let card = cx
        .debug_bounds("inline-test-card")
        .expect("hover card should be painted");
    assert!(
        (card.center().x - bounds.center().x).abs() < px(1.),
        "card {card:?} must be centered on mention {bounds:?}"
    );
    assert!(
        card.top() >= bounds.bottom(),
        "card should be below the mention"
    );
    for (format, expected) in [
        (crate::text::SelectionFormat::Plain, "@member"),
        (crate::text::SelectionFormat::Source, source),
    ] {
        root.update(cx, |root, cx| {
            root.format = format;
            cx.notify();
        });
        view.update(cx, |view, cx| {
            view.set_selection_format(format, cx);
            view.select_all(cx);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            view.read_with(cx, |view, _| view.selected_text()).trim(),
            expected
        );
    }
}

#[gpui::test]
fn inline_plugins_drag_and_copy_across_formulas_in_both_directions(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| InlinePluginTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown("中文 $x$ $y$ English", cx)),
        width: px(420.),
        font_size: px(16.),
        source_format: false,
        prepared_size: None,
    });
    let cx: &mut VisualTestContext = cx;
    for font_size in [16., 24., 32.] {
        for width in [60., 160., 420.] {
            for prepared in [None, Some(32)] {
                for source_format in [false, true] {
                    root.update(cx, |root, cx| {
                        root.source_format = source_format;
                        root.width = px(width);
                        root.font_size = px(font_size);
                        root.prepared_size =
                            prepared.map(|value| Arc::new(AtomicUsize::new(value)));
                        cx.notify();
                    });
                    cx.run_until_parked();
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    let bounds = root.read_with(cx, |root, cx| root.text_view.read(cx).bounds());
                    let text_bounds = root.read_with(cx, |root, cx| {
                        root.text_view.read(cx).selection_adapter.text_bounds()
                    });
                    let first = text_bounds.first().unwrap();
                    let last = text_bounds.last().unwrap();
                    let left = point(first.left() + px(0.1), first.top() + first.size.height / 2.);
                    let right = point(last.right() - px(0.1), last.top() + last.size.height / 2.);
                    for (start, end) in [(left, right), (right, left)] {
                        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
                        cx.update(|window, cx| window.draw(cx).clear(cx));
                        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
                        cx.update(|window, cx| window.draw(cx).clear(cx));
                        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
                        cx.update(|window, cx| window.draw(cx).clear(cx));
                        let selected =
                            root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
                        assert_eq!(
                            selected.trim(),
                            if source_format {
                                "中文 $x$ $y$ English"
                            } else {
                                "中文 x² y² English"
                            },
                            "start={start:?} end={end:?} bounds={bounds:?} width={width} font_size={font_size} prepared={prepared:?}"
                        );
                    }
                }
            }
        }
    }
}

#[gpui::test]
fn triple_click_on_formula_selects_its_entire_mixed_line(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| InlinePluginTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown("before $x$ after", cx)),
        width: px(420.),
        font_size: px(16.),
        source_format: false,
        prepared_size: None,
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let regions = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    let formula = regions[1];
    let position = formula.center();
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 3,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 3,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim(),
        "before x² after"
    );
    root.update(cx, |root, cx| {
        root.source_format = true;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim(),
        "before $x$ after"
    );
}

#[gpui::test]
fn triple_click_selects_a_wrapped_paragraph_with_inline_code(cx: &mut TestAppContext) {
    assert_eq!(
        triple_click_second_row(
            "Call `foo` now, then keep typing until this paragraph wraps onto a few rows.\n\nNext paragraph.",
            cx,
        ),
        "Call foo now, then keep typing until this paragraph wraps onto a few rows."
    );
}

#[gpui::test]
fn triple_click_selects_a_wrapped_paragraph_with_several_inline_nodes(cx: &mut TestAppContext) {
    assert_eq!(
        triple_click_second_row(
            "Call `foo` and **bold** then `bar` with $x$ until this paragraph wraps onto rows.\n\nNext paragraph.",
            cx,
        ),
        "Call foo and bold then bar with x² until this paragraph wraps onto rows."
    );
}

#[gpui::test]
fn triple_click_selects_a_wrapped_plain_paragraph(cx: &mut TestAppContext) {
    assert_eq!(
        triple_click_second_row(
            "Plain words keep going until this paragraph wraps onto a few rows.\n\nNext paragraph.",
            cx,
        ),
        "Plain words keep going until this paragraph wraps onto a few rows."
    );
}

#[gpui::test]
fn double_click_on_formula_selects_only_that_object(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| InlinePluginTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown("before $x$ after", cx)),
        width: px(420.),
        font_size: px(16.),
        source_format: false,
        prepared_size: None,
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let regions = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    let position = regions[1].center();
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Two clicks stop at the object; only three take the whole line.
    assert_eq!(
        root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim(),
        "x²"
    );
}

#[gpui::test]
fn cursor_on_text_view_replaces_hover_ibeam(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("state", cx)));

    assert_eq!(TextView::new(&state).style.mouse_cursor, None);
    assert_eq!(
        TextView::new(&state).cursor_default().style.mouse_cursor,
        Some(CursorStyle::Arrow)
    );

    state.update(cx, |state, _| {
        assert!(state.shows_text_cursor());
        state.hover_cursor = Some(CursorStyle::Arrow);
        assert!(!state.shows_text_cursor());
        state.is_selecting = true;
        assert!(state.shows_text_cursor());
    });
}

#[gpui::test]
fn table_drag_selection_settles_without_requesting_idle_frames(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, cx| TableSelectionTestRoot {
        text_view: cx.new(|cx| {
            TextViewState::markdown(
                "| Header 1 | Header 2 |\n| --- | --- |\n| Cell A | Cell B |\n| Cell C | Cell D |",
                cx,
            )
        }),
    });
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    let bounds = cx
        .debug_bounds("table-selection-root")
        .expect("table bounds");
    let start = point(bounds.left() + px(24.), bounds.top() + px(16.));
    let end = point(bounds.right() - px(24.), bounds.bottom() - px(16.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());

    assert!(cx.update(|window, cx| crate::TextSelection::has_selection(window, cx)));
    assert_eq!(
        cx.update(|window, cx| window.simulate_next_frame(cx)),
        0,
        "finished table selection must not continuously request frames"
    );
}

/// A drag that starts in a table cell selects only in that cell, also when
/// the pointer leaves the cell. A drag that starts outside the table still
/// selects through it.
#[gpui::test]
fn table_drag_from_a_cell_stays_in_that_cell(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| TableSelectionTestRoot {
        text_view: cx.new(|cx| {
            TextViewState::markdown(
                "Intro\n\n| Header 1 | Header 2 |\n| --- | --- |\n| Cell A | Cell B |\n| Cell C | Cell D |",
                cx,
            )
        }),
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let text_bounds = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    assert_eq!(text_bounds.len(), 7, "{text_bounds:?}");
    let [intro, _, _, cell_a, cell_b, _, cell_d] = text_bounds[..] else {
        unreachable!()
    };
    let table = cx
        .debug_bounds("table-selection-root")
        .expect("table bounds");
    let start_of = |bounds: Bounds<Pixels>| point(bounds.left() + px(0.1), bounds.center().y);
    let end_of = |bounds: Bounds<Pixels>| point(bounds.right() - px(0.1), bounds.center().y);

    let mut drag = |start, end| {
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let selected = root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
        let copied = cx.update(|window, cx| crate::TextSelection::selected_text(window, cx));
        (selected.trim().to_string(), copied.trim().to_string())
    };

    // Down and right, out of the table: the rest of the cell, nothing else.
    let below = point(table.right() - px(2.), table.bottom() - px(1.));
    let expected = ("Cell A".to_string(), "Cell A".to_string());
    assert_eq!(drag(start_of(cell_a), below), expected);

    // Back along its line into the cell before it, and up and out of the
    // table: the start of the cell, nothing else.
    let expected = ("Cell B".to_string(), "Cell B".to_string());
    let left = point(cell_a.center().x, cell_b.center().y);
    assert_eq!(drag(end_of(cell_b), left), expected);
    let above = point(table.left() + px(2.), intro.top());
    assert_eq!(drag(end_of(cell_b), above), expected);

    // From the paragraph before the table, the selection goes through it.
    let (selected, copied) = drag(start_of(intro), end_of(cell_d));
    for text in ["Intro", "Header 1", "Cell A", "Cell B", "Cell C", "Cell D"] {
        assert!(selected.contains(text), "{text} not in {selected:?}");
        assert!(copied.contains(text), "{text} not in {copied:?}");
    }

    // Copy before the frame that paints the last move: Copy projects the
    // selection itself and keeps it in the cell too.
    cx.simulate_mouse_down(start_of(cell_a), MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(end_of(cell_a), MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(below, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(below, MouseButton::Left, Modifiers::default());
    let copied = cx.update(|window, cx| crate::TextSelection::selected_text(window, cx));
    assert_eq!(copied.trim(), "Cell A");
}

#[gpui::test]
fn task_checkbox_click_reports_its_new_state_item_and_marker(cx: &mut TestAppContext) {
    let toggles = TaskToggles::default();
    let container_clicks = click_task_list(Some(toggles.clone()), cx);

    let reported: Vec<_> = toggles
        .lock()
        .unwrap()
        .iter()
        .map(|event| (event.checked(), event.item_range(), event.marker_range()))
        .collect();
    let task = |checked, item: &str, marker: &str| {
        let item_start = TASK_LIST.find(item).unwrap();
        let marker_start = item_start + item.find(marker).unwrap();
        (
            checked,
            item_start..item_start + item.len(),
            marker_start..marker_start + marker.len(),
        )
    };
    assert_eq!(
        reported,
        vec![
            task(true, "- [ ] Open\n  - [x] Nested", "[ ]"),
            task(false, "- [x] Nested", "[x]"),
            task(false, "* [X] Star", "[X]"),
            task(true, "+ [ ] Plus", "[ ]"),
            task(false, "1. [x] One", "[x]"),
            task(true, "2) [ ] Two", "[ ]"),
        ],
        "each checkbox reports the flipped state, its item with any nested \
             list and exactly its `[ ]` / `[x]`, and a click on the item text \
             toggles nothing",
    );
    assert_eq!(
        container_clicks, 1,
        "only the click on the text reaches the container"
    );
}
