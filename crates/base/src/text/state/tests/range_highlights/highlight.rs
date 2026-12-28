use super::*;

#[gpui::test]
fn push_str_drops_highlights_of_a_leaf_that_is_gone(cx: &mut TestAppContext) {
    let state = state("first\n\n| a |", cx);
    set(&state, [0..5, 6..11], cx).unwrap();
    // A delimiter row turns the paragraph into a table, whose text
    // lives in cells instead.
    state.update(cx, |state, cx| state.push_str("\n|---|", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..5]);
    assert!(painted(&state, TextLeafKey::block(7), cx).is_empty());
    assert!(painted(&state, TextLeafKey::table_cell(7, 0), cx).is_empty());
}

#[gpui::test]
fn replacing_text_drops_highlights_only_where_it_changed(cx: &mut TestAppContext) {
    let state = state("first\n\nsecond", cx);
    set(&state, [0..5, 6..12], cx).unwrap();
    state.update(cx, |state, cx| state.set_text("first\n\nchanged", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..5]);
    assert!(painted(&state, TextLeafKey::block(7), cx).is_empty());

    let large = "x".repeat(MAX_SYNC_FULL_REPLACE_BYTES + 1);
    state.update(cx, |state, cx| state.set_text(&large, cx));
    cx.run_until_parked();
    assert!(!has_highlights(&state, cx));
}

#[gpui::test]
fn a_highlight_follows_its_block_past_an_earlier_edit(cx: &mut TestAppContext) {
    let state = state("foo\n\nbar\n\nbar", cx);
    // "foo\nbar\nbar\n": the first "bar", in the block at source 5.
    set(&state, [4..7], cx).unwrap();
    // Deleting "foo" moves that "bar" to 0, and the second one to 5.
    state.update(cx, |state, cx| state.set_text("bar\n\nbar", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..3]);
    assert!(painted(&state, TextLeafKey::block(5), cx).is_empty());

    let state = super::state("ERROR a\n\nERROR b\n\nERROR c", cx);
    set(&state, [8..15], cx).unwrap();
    state.update(cx, |state, cx| state.set_text("ERROR b\n\nERROR c", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..7]);
    assert!(painted(&state, TextLeafKey::block(9), cx).is_empty());
}

#[gpui::test]
fn appending_a_copy_of_the_last_block_keeps_the_highlight_on_it(cx: &mut TestAppContext) {
    let state = state("a\n\nfoo", cx);
    // "a\nfoo\n"
    set(&state, [2..5], cx).unwrap();
    state.update(cx, |state, cx| state.set_text("a\n\nfoo\n\nfoo", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(3), cx), [0..3]);
    assert!(painted(&state, TextLeafKey::block(8), cx).is_empty());
}

#[gpui::test]
fn deleting_a_table_row_drops_highlights_in_the_rows_it_moves(cx: &mut TestAppContext) {
    let table = "| a | b |\n|---|---|\n| x | 1 |\n| x | 2 |";
    let without_middle_row = "| a | b |\n|---|---|\n| x | 2 |";
    // "a b\nx 1\nx 2\n\n": the last row's cells, then the middle
    // row's "x".
    for ranges in [vec![8..9, 10..11], vec![4..5]] {
        let state = state(table, cx);
        set(&state, [0..1].into_iter().chain(ranges), cx).unwrap();
        state.update(cx, |state, cx| state.set_text(without_middle_row, cx));
        cx.run_until_parked();
        assert_eq!(painted(&state, TextLeafKey::table_cell(0, 0), cx), [0..1]);
        for cell in 1..4 {
            assert!(
                painted(&state, TextLeafKey::table_cell(0, cell), cx).is_empty(),
                "cell {cell}"
            );
        }
    }
}

#[gpui::test]
fn streaming_table_rows_keeps_the_highlights_of_earlier_rows(cx: &mut TestAppContext) {
    let state = state("| a | b |\n|---|---|\n| x | 1 |", cx);
    // "a b\nx 1\n\n"
    set(&state, [0..1, 4..5], cx).unwrap();
    state.update(cx, |state, cx| {
        state.set_text("| a | b |\n|---|---|\n| x | 1 |\n| y | 2 |", cx)
    });
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::table_cell(0, 0), cx), [0..1]);
    assert_eq!(painted(&state, TextLeafKey::table_cell(0, 2), cx), [0..1]);
}

#[gpui::test]
fn an_edit_in_an_earlier_block_keeps_later_highlights(cx: &mut TestAppContext) {
    let state = state("one\n\ntwo", cx);
    set(&state, [0..3, 4..7], cx).unwrap();
    state.update(cx, |state, cx| state.set_text("one!\n\ntwo", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..3]);
    assert_eq!(painted(&state, TextLeafKey::block(6), cx), [0..3]);
}

#[gpui::test]
fn streaming_through_set_text_keeps_highlights(cx: &mut TestAppContext) {
    let state = state("first\n\nsec", cx);
    // "first\nsec\n"
    set(&state, [0..5, 6..9], cx).unwrap();
    state.update(cx, |state, cx| state.set_text("first\n\nsecond", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..5]);
    assert_eq!(painted(&state, TextLeafKey::block(7), cx), [0..3]);
}

#[gpui::test]
fn a_full_update_before_an_append_drops_replaced_highlights(cx: &mut TestAppContext) {
    let state = state("first", cx);
    set(&state, [0..5], cx).unwrap();
    let large = "x".repeat(MAX_SYNC_FULL_REPLACE_BYTES + 1);
    state.update(cx, |state, cx| {
        state.set_text(&large, cx);
        state.push_str(" tail", cx);
    });
    cx.run_until_parked();
    assert!(!has_highlights(&state, cx));
}

#[gpui::test]
fn reparsing_unchanged_text_keeps_highlights(cx: &mut TestAppContext) {
    let state = state("first", cx);
    set(&state, [0..5], cx).unwrap();
    state.update(cx, |state, cx| {
        state.set_markdown_extensions(
            Arc::new(MarkdownExtensions::default().parser_revision(1)),
            cx,
        )
    });
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..5]);
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
            .w(px(120.))
            .child(crate::text::TextView::new(&self.state).selectable(true))
    }
}

#[gpui::test]
fn a_dragged_selection_highlights_through_its_source_range(cx: &mut TestAppContext) {
    struct SelectionRoot {
        state: Entity<TextViewState>,
    }

    impl Render for SelectionRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            gpui::div()
                .w(px(160.))
                .child(crate::TextSelectionLayer)
                .child(crate::text::TextView::new(&self.state))
        }
    }

    cx.update(crate::init);
    let markdown = "hello **world** and `code` &amp; more";
    let (root, cx) = cx.add_window_view(|_, cx| SelectionRoot {
        state: cx.new(|cx| TextViewState::markdown(markdown, cx)),
    });
    cx.run_until_parked();
    let state = root.read_with(cx, |root, _| root.state.clone());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = state.read_with(cx, |state, _| state.bounds());
    assert!(bounds.size.height > px(30.), "the text wraps, {bounds:?}");
    let start = bounds.origin + gpui::point(px(2.), px(4.));
    let end = bounds.bottom_right() - gpui::point(px(2.), px(4.));
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(end, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_up(end, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let range = state.update(cx, |state, cx| {
        let selected = state.selected_text();
        let source = state
            .selected_source_range()
            .expect("selection maps to source");
        let text = state.rendered_text();
        let range = text.range_for_source(source).expect("source renders text");
        assert!(selected.contains("code &"), "selected {selected:?}");
        assert_eq!(
            &text.as_str()[range.clone()],
            selected.trim_end_matches('\n')
        );
        state.clear_selection(cx);
        state
            .set_range_highlights([highlight(range.clone())], cx)
            .unwrap();
        range
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [range]);
}

#[gpui::test]
fn clear_range_highlights_removes_them(cx: &mut TestAppContext) {
    let state = state("first", cx);
    set(&state, [0..5], cx).unwrap();
    state.update(cx, |state, cx| state.clear_range_highlights(cx));
    assert!(!has_highlights(&state, cx));
}
