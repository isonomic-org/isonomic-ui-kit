use super::*;

#[gpui::test]
fn held_text_view_drag_auto_scroll_extends_selection(cx: &mut TestAppContext) {
    let source = (0..100)
        .map(|ix| format!("Paragraph {ix} with enough text to select"))
        .collect::<Vec<_>>()
        .join("\n\n");
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| AutoScrollTextViewTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
    });
    let text_view = root.read_with(cx, |root, cx| {
        root.view()
            .clone()
            .downcast::<AutoScrollTextViewTest>()
            .unwrap()
            .read(cx)
            .text_view
            .clone()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let bounds = cx
        .debug_bounds("scrollable-text-view")
        .expect("scrollable TextView bounds");
    // On the first paragraph's line: a drag that neither starts nor
    // lands on text selects nothing, and the edge may sit in a gap.
    let start = point(bounds.left() + px(30.), bounds.top() + px(10.));
    let edge = point(bounds.left() + px(60.), bounds.bottom() - px(2.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(edge, Some(MouseButton::Left), Modifiers::default());
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let before = window_selected_text(cx);
    assert!(!before.is_empty(), "the drag must start a text selection");
    // Each tick paints the newly scrolled blocks, with no further mouse moves.
    for _ in 0..12 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }
    let after = window_selected_text(cx);
    cx.simulate_mouse_up(edge, MouseButton::Left, Modifiers::default());
    assert!(
        after.len() > before.len(),
        "holding at edge must expand selection: before={before:?}, after={after:?}"
    );
    let stopped_at = list_scroll_px(&text_view, cx);
    cx.executor().advance_clock(Duration::from_millis(64));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    assert_eq!(list_scroll_px(&text_view, cx), stopped_at);
    assert_eq!(window_selected_text(cx), after);
}

#[gpui::test]
fn compatibility_text_view_drag_selection_auto_scrolls_both_directions(cx: &mut TestAppContext) {
    use gpui::ListOffset;

    let source = (0..100)
        .map(|ix| format!("Paragraph {ix} with enough text to select"))
        .collect::<Vec<_>>()
        .join("\n\n");
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| AutoScrollTextViewTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
    });
    let view = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<AutoScrollTextViewTest>()
            .unwrap()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let bounds = cx
        .debug_bounds("scrollable-text-view")
        .expect("scrollable TextView bounds");
    // The TextView fills the viewport, so the per-frame delta the drag
    // requests is the one measured against the viewport edge.
    const TICKS: u32 = 4;
    let start = point(bounds.left() + px(30.), bounds.top() + px(30.));
    let edge = point(bounds.left() + px(60.), bounds.bottom() - px(2.));
    let per_tick = AutoScroll::compute_delta(edge.y, bounds).expect("edge zone");
    let text_view = view.read_with(cx, |view, _| view.text_view.clone());
    let moved = drag_and_hold(&text_view, start, edge, TICKS, cx);
    assert_auto_scroll_magnitude(moved, per_tick, TICKS, "downward");

    let list_state = text_view.read_with(cx, |state, _| state.list_state().clone());
    list_state.scroll_to(ListOffset {
        item_ix: 99,
        offset_in_item: px(0.),
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let start = point(bounds.left() + px(30.), bounds.bottom() - px(30.));
    let edge = point(bounds.left() + px(60.), bounds.top() + px(2.));
    let per_tick = AutoScroll::compute_delta(edge.y, bounds).expect("edge zone");
    let moved = drag_and_hold(&text_view, start, edge, TICKS, cx);
    assert_auto_scroll_magnitude(moved, per_tick, TICKS, "upward");
}

/// A multi-click selection has to come back as source too. The click stores
/// the plain word it selected as a shortcut, which has lost its markup.
#[gpui::test]
fn source_multi_click_selection_keeps_its_markup(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| SourceTextViewTest {
            text_view: cx.new(|cx| TextViewState::markdown("**Hello** world", cx)),
        });
        Root::new(view, window, cx)
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let position = point(px(10.), px(10.));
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
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let text = window_selected_text(cx);
    assert_eq!(text.trim(), "**Hello**", "got: {text:?}");
}

#[gpui::test]
fn shift_click_extends_from_previous_plain_click(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    click(cx, point(px(0.), px(15.)), Modifiers::default());
    click(cx, point(px(300.), px(15.)), shift_modifiers());

    assert_eq!(window_selected_text(cx).trim(), "Hello world");
}

#[gpui::test]
fn shift_click_reuses_anchor_for_repeated_extension(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);
    let anchor = point(px(0.), px(15.));

    click(cx, anchor, Modifiers::default());
    click(cx, point(px(300.), px(15.)), shift_modifiers());
    assert_eq!(window_selected_text(cx).trim(), "Hello world");

    click(cx, anchor, shift_modifiers());
    assert_eq!(window_selected_text(cx), "");
}

#[gpui::test]
fn shift_click_keeps_anchor_when_cursor_crosses_it(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);
    let anchor = point(px(20.), px(15.));

    click(cx, anchor, Modifiers::default());
    click(cx, point(px(300.), px(15.)), shift_modifiers());
    assert_eq!(window_selected_text(cx).trim(), "llo world");

    click(cx, point(px(0.), px(15.)), shift_modifiers());
    assert_eq!(window_selected_text(cx).trim(), "He");
}

#[gpui::test]
fn shift_drag_keeps_previous_plain_click_as_anchor(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);
    let modifiers = shift_modifiers();

    click(cx, point(px(0.), px(15.)), Modifiers::default());
    cx.simulate_mouse_down(point(px(20.), px(15.)), MouseButton::Left, modifiers);
    cx.simulate_mouse_move(point(px(300.), px(70.)), Some(MouseButton::Left), modifiers);
    cx.simulate_mouse_up(point(px(300.), px(70.)), MouseButton::Left, modifiers);
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    assert_eq!(
        window_selected_text(cx).trim(),
        "Hello world\nSecond message"
    );
}

#[gpui::test]
fn shift_click_uses_anchor_established_by_latest_plain_click(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);
    let start = point(px(0.), px(15.));
    let end = point(px(300.), px(15.));
    let new_anchor = point(px(20.), px(15.));

    click(cx, start, Modifiers::default());
    click(cx, end, shift_modifiers());
    assert_eq!(window_selected_text(cx).trim(), "Hello world");

    click(cx, new_anchor, Modifiers::default());
    click(cx, start, shift_modifiers());
    assert_eq!(window_selected_text(cx).trim(), "He");
}

#[gpui::test]
fn shift_click_without_anchor_falls_back_to_plain_click(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    click(cx, point(px(20.), px(15.)), shift_modifiers());

    assert_eq!(window_selected_text(cx), "");
}

#[gpui::test]
fn shift_click_extends_across_text_views(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);

    click(cx, point(px(0.), px(15.)), Modifiers::default());
    click(cx, point(px(300.), px(70.)), shift_modifiers());

    let text = window_selected_text(cx);
    assert!(text.contains("Hello world"), "got: {text:?}");
    assert!(text.contains("Second message"), "got: {text:?}");
    let (first_selecting, second_selecting) = cx.update(|_, cx| {
        let chat = chat.read(cx);
        (
            chat.first.read(cx).is_selecting(),
            chat.second.read(cx).is_selecting(),
        )
    });
    assert!(!first_selecting);
    assert!(!second_selecting);
}

#[gpui::test]
fn shift_click_focuses_the_new_endpoint_view(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);

    click(cx, point(px(0.), px(15.)), Modifiers::default());
    click(cx, point(px(300.), px(70.)), shift_modifiers());

    let second_is_focused = cx.update(|window, cx| {
        chat.read(cx)
            .second
            .read(cx)
            .focus_handle()
            .is_focused(window)
    });
    assert!(
        second_is_focused,
        "Shift-click left focus on the anchor view"
    );
}

#[gpui::test]
fn active_drag_replacement_invalidates_after_mouse_up(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);
    let first = chat.read_with(cx, |chat, _| chat.first.clone());

    cx.simulate_mouse_down(
        point(px(0.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(300.), px(15.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|_, cx| {
        first.update(cx, |state, cx| state.set_text("Other words", cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_up(
        point(px(300.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    assert_eq!(window_selected_text(cx), "");
}

#[gpui::test]
fn active_drag_append_keeps_compatible_selection(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);
    let first = chat.read_with(cx, |chat, _| chat.first.clone());

    cx.simulate_mouse_down(
        point(px(0.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(300.), px(15.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|_, cx| {
        first.update(cx, |state, cx| state.push_str(" again", cx));
    });
    cx.run_until_parked();
    cx.simulate_mouse_up(
        point(px(300.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let selected = window_selected_text(cx);
    assert!(selected.contains("Hello world"), "selected={selected:?}");
}

#[gpui::test]
fn shift_click_on_suppressing_control_clears_text_view_selection(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    drag(cx, point(px(0.), px(15.)), point(px(300.), px(70.)));
    assert!(!window_selected_text(cx).is_empty());

    click(cx, point(px(20.), px(100.)), shift_modifiers());

    assert_eq!(window_selected_text(cx), "");
}

#[gpui::test]
fn cross_view_drag_merges_text_top_to_bottom(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    // From the very start of the first view down into the second view.
    drag(cx, point(px(0.), px(15.)), point(px(300.), px(70.)));

    let text = window_selected_text(cx);
    let first = text.find("Hello world").expect("first view text missing");
    let second = text
        .find("Second message")
        .expect("second view text missing");
    assert!(first < second, "wrong order: {text:?}");
    assert!(text.contains('\n'), "expected newline separator: {text:?}");
}

#[gpui::test]
fn drag_from_blank_space_selects_views_below(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    // Start in the blank padding above the first view, enter the second
    // view's rendered text, then drag past its end.
    drag_through(
        cx,
        &[
            point(px(5.), px(2.)),
            point(px(20.), px(70.)),
            point(px(300.), px(70.)),
        ],
    );

    let text = window_selected_text(cx);
    assert!(text.contains("Hello world"), "got: {text:?}");
    assert!(text.contains("Second message"), "got: {text:?}");
}

#[gpui::test]
fn drag_entirely_in_blank_gap_selects_nothing(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);

    // Layout: first [10,50], gap [50,110], second [110,150].
    chat.update(cx, |chat, cx| {
        chat.mid_gap = px(60.);
        cx.notify();
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    // Drag only inside the gap. The selection never enters either TextView.
    drag(cx, point(px(5.), px(70.)), point(px(300.), px(90.)));

    let text = window_selected_text(cx);
    assert_eq!(text, "", "blank-only drag selected text: {text:?}");
}

#[gpui::test]
fn drag_down_the_right_gutter_selects_the_lines_it_passes(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    // x=300 is far to the right of the rendered text. A drag straight down
    // that blank gutter selects every line it passes, as a page does.
    drag(cx, point(px(300.), px(2.)), point(px(300.), px(70.)));
    assert_eq!(window_selected_text(cx), "Hello world\nSecond message\n");

    // One that passes no whole line still selects nothing.
    drag(cx, point(px(300.), px(2.)), point(px(300.), px(8.)));
    assert_eq!(window_selected_text(cx), "");
}

#[gpui::test]
fn suppressed_mouse_down_does_not_start_selection(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    // The suppress selection sits below the two views (root pt=10, two 40px
    // view rows -> y in [90, 110)). Pressing inside it makes its bubble
    // handler set the suppress flag, so dragging up across both views must
    // not produce any window selection.
    drag(cx, point(px(20.), px(100.)), point(px(20.), px(15.)));

    let text = window_selected_text(cx);
    assert!(text.is_empty(), "expected no selection, got: {text:?}");
}

#[gpui::test]
fn drag_within_single_view_excludes_others(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    // Entirely inside the first view.
    drag(cx, point(px(5.), px(15.)), point(px(60.), px(15.)));

    let text = window_selected_text(cx);
    assert!(!text.contains("Second message"), "got: {text:?}");
    assert!(!text.trim().is_empty(), "expected some selection");
}

#[gpui::test]
fn mouse_down_clears_previous_selection(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    drag(cx, point(px(5.), px(15.)), point(px(300.), px(70.)));
    assert!(!window_selected_text(cx).is_empty());

    // A plain click clears the selection.
    cx.simulate_click(point(px(300.), px(100.)), Modifiers::default());
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    assert_eq!(window_selected_text(cx), "");
}

#[gpui::test]
fn double_click_selects_word_under_root(cx: &mut TestAppContext) {
    let (_, cx) = setup(true, cx);

    // Double-click inside the first view: must trigger the per-view word
    // selection (Inline), not a window-level drag selection.
    let position = point(px(10.), px(15.));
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
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let text = window_selected_text(cx);
    assert_eq!(text.trim(), "Hello", "expected word selection: {text:?}");
    assert!(!text.contains("Second message"), "got: {text:?}");
}
