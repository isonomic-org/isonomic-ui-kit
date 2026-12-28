use super::*;

#[gpui::test]
fn rendered_text_is_the_plain_copy_text(cx: &mut TestAppContext) {
    let state = state(
        "# Title\n\nhello **world** \\*\n\n- item\n\n| a | b |\n|---|---|\n| c | d |\n\n```\nlet x\n```",
        cx,
    );
    state.read_with(cx, |state, _| {
        assert_eq!(
            state.rendered_text().as_str(),
            "Title\nhello world *\nitem\na b\nc d\n\nlet x\n"
        );
    });
}

#[gpui::test]
fn a_match_across_marks_paints_in_its_paragraph(cx: &mut TestAppContext) {
    let state = state("hello **world**", cx);
    set(&state, [0.."hello world".len()], cx).unwrap();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..11]);
}

#[gpui::test]
fn repeated_text_maps_to_the_occurrence_addressed(cx: &mut TestAppContext) {
    let state = state("foo\n\nfoo", cx);
    let second = state.read_with(cx, |state, _| {
        state.rendered_text().as_str().rfind("foo").unwrap()
    });
    set(&state, [second..second + 3], cx).unwrap();
    assert!(painted(&state, TextLeafKey::block(0), cx).is_empty());
    assert_eq!(painted(&state, TextLeafKey::block(5), cx), [0..3]);
}

#[gpui::test]
fn a_range_across_blocks_skips_the_separator(cx: &mut TestAppContext) {
    let state = state("ab\n\ncd", cx);
    // "ab\ncd\n": 1..4 is "b\nc".
    set(&state, [1..4], cx).unwrap();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [1..2]);
    assert_eq!(painted(&state, TextLeafKey::block(4), cx), [0..1]);
}

#[gpui::test]
fn table_cells_and_code_blocks_are_leaves(cx: &mut TestAppContext) {
    let state = state("| a | b |\n|---|---|\n| c | d |\n\n```\nlet x\n```", cx);
    // "a b\nc d\n\nlet x\n"
    set(&state, [0..3, 6..7, 9..12], cx).unwrap();
    assert_eq!(painted(&state, TextLeafKey::table_cell(0, 0), cx), [0..1]);
    assert_eq!(painted(&state, TextLeafKey::table_cell(0, 1), cx), [0..1]);
    assert_eq!(painted(&state, TextLeafKey::table_cell(0, 3), cx), [0..1]);
    let code_start = "| a | b |\n|---|---|\n| c | d |\n\n".len();
    assert_eq!(painted(&state, TextLeafKey::block(code_start), cx), [0..3]);
}

#[gpui::test]
fn invalid_ranges_reject_the_whole_set(cx: &mut TestAppContext) {
    let state = state("中文\n\nab", cx);
    // "中文\nab\n"
    set(&state, [0.."中".len()], cx).unwrap();
    let invalid = [Range { start: 6, end: 3 }, 0..1, 0..100];
    for range in invalid {
        assert_eq!(
            set(&state, [0..3, range.clone()], cx),
            Err(RangeHighlightError::InvalidRange(1)),
            "{range:?}"
        );
    }
    // The rejected sets left the earlier highlight in place.
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..3]);
}

#[gpui::test]
fn text_outside_every_block_is_left_unpainted(cx: &mut TestAppContext) {
    let source = "foo one\n\n<div>foo two</div>\n\n| foo | x |\n|---|---|\n\nfoo three";
    let state = state(source, cx);
    let text = state.read_with(cx, |state, _| state.rendered_text().as_str().to_string());
    // Every "foo" and " ", an empty range, and the separator after the
    // first block: the HTML block's text and the separators are not
    // any block's text, so they paint nothing, but nothing fails.
    let ranges = text
        .match_indices("foo")
        .chain(text.match_indices(' '))
        .map(|(start, found)| start..start + found.len())
        .chain([3..3, 7..8])
        .collect::<Vec<_>>();
    set(&state, ranges, cx).unwrap();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..3, 3..4]);
    let table = source.find("| foo").unwrap();
    assert_eq!(
        painted(&state, TextLeafKey::table_cell(table, 0), cx),
        [0..3]
    );
    let last = source.find("foo three").unwrap();
    assert_eq!(painted(&state, TextLeafKey::block(last), cx), [0..3, 3..4]);
}

#[gpui::test]
fn a_later_highlight_paints_over_an_earlier_one(cx: &mut TestAppContext) {
    let state = state("abcdef", cx);
    set(&state, [0..6, 2..3], cx).unwrap();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..6, 2..3]);
}

#[gpui::test]
fn html_text_is_unsupported(cx: &mut TestAppContext) {
    let html = cx.update(|cx| cx.new(|cx| TextViewState::html("<p>one</p>", cx)));
    cx.run_until_parked();
    html.update(cx, |html, cx| {
        assert_eq!(
            html.set_range_highlights([highlight(0..3)], cx),
            Err(RangeHighlightError::Unsupported)
        );
    });
}

#[gpui::test]
fn inline_objects_are_skipped(cx: &mut TestAppContext) {
    let state = state("x $a$ y", cx);
    state.update(cx, |state, cx| {
        let extensions = MarkdownExtensions::default().plugin(
            crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(|node, _| {
                let markdown::mdast::Node::InlineMath(math) = node else {
                    return None;
                };
                Some(crate::text::MarkdownNode::new("formula", ()).text(math.value.clone()))
            }),
        );
        state.set_markdown_extensions(Arc::new(extensions), cx);
    });
    cx.run_until_parked();
    // "x a y\n", where "a" is the formula.
    set(&state, [2..3], cx).unwrap();
    assert!(painted(&state, TextLeafKey::block(0), cx).is_empty());
    set(&state, [0..5], cx).unwrap();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..2, 3..5]);
}

#[gpui::test]
fn push_str_keeps_earlier_blocks_and_clips_the_changed_tail(cx: &mut TestAppContext) {
    let state = state("first\n\na **b", cx);
    // "first\na **b\n"
    set(&state, [0..5, 6..11], cx).unwrap();

    // Closing the emphasis renders the tail as "a bc".
    state.update(cx, |state, cx| state.push_str("c**", cx));
    cx.run_until_parked();

    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..5]);
    assert_eq!(painted(&state, TextLeafKey::block(7), cx), [0..2]);
}

#[gpui::test]
fn push_str_keeps_a_block_whose_text_is_unchanged(cx: &mut TestAppContext) {
    let state = state("first\n\nsecond", cx);
    set(&state, [6..12], cx).unwrap();
    // A setext underline turns the paragraph into a heading at the
    // same source start, rendering the same text.
    state.update(cx, |state, cx| state.push_str("\n===", cx));
    cx.run_until_parked();
    assert_eq!(painted(&state, TextLeafKey::block(7), cx), [0..6]);
}

#[gpui::test]
fn an_append_after_a_full_update_compares_every_block(cx: &mut TestAppContext) {
    let state = state("first\n\nsecond", cx);
    set(&state, [0..5], cx).unwrap();
    // An append result whose baseline was a full update that has not
    // been committed: its earlier blocks are not the current ones.
    let options = UpdateOptions {
        revision: 0,
        pending_text: "FIRST\n\nsecond".to_string(),
        append: false,
        mode: ParseMode::Replace,
        markdown_extensions: Arc::default(),
    };
    let new = parse_content(TextViewFormat::Markdown, ParsedContent::default(), &options)
        .unwrap()
        .document;
    state.update(cx, |state, _| {
        state.full_update_revision = state.committed_revision + 1;
        let revision = state.committed_revision + 2;
        state.reconcile_range_highlights(&new, revision, true);
    });
    assert!(!has_highlights(&state, cx));
}

#[gpui::test]
fn a_full_parse_merged_with_an_append_compares_every_block(cx: &mut TestAppContext) {
    let state = state("", cx);
    // The small text is committed at once, and its background parse
    // merges with the append into one full parse, in which the
    // definition turns the earlier `[foo]` into the link text `foo`.
    state.update(cx, |state, cx| {
        state.set_text("[foo] and some text\n\nmore", cx);
        let text = state.rendered_text();
        let some = text.as_str().find("some").unwrap();
        state
            .set_range_highlights([highlight(some..some + 4)], cx)
            .unwrap();
        state.push_str("\n\n[foo]: https://example.com", cx);
    });
    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        assert!(state.rendered_text().as_str().starts_with("foo and some"));
    });
    assert!(painted(&state, TextLeafKey::block(0), cx).is_empty());
}

#[gpui::test]
fn highlights_paint_across_inline_code_tables_and_code_blocks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let markdown = "wrapping text with `inline code` and a [link](https://x.y) \
                            that wraps\n\n| a | b |\n|---|---|\n| c | d |\n\n```\nlet x = 1;\n```";
    let (root, cx) = cx.add_window_view(|_, cx| Root {
        state: cx.new(|cx| TextViewState::markdown(markdown, cx)),
    });
    cx.run_until_parked();
    let state = root.read_with(cx, |root, _| root.state.clone());
    let text = state.read_with(cx, |state, _| state.rendered_text().as_str().to_string());
    let code = text.find("code").unwrap();
    let len = text.len();
    // Part of the inline code, every character, and the whole text.
    let ranges = [code..code + 2]
        .into_iter()
        .chain(text.char_indices().map(|(ix, c)| ix..ix + c.len_utf8()))
        .chain([0..len])
        .filter(|range| !text[range.clone()].trim().is_empty());
    state.update(cx, |state, cx| {
        state
            .set_range_highlights(ranges.map(highlight), cx)
            .unwrap();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        painted(&state, TextLeafKey::block(0), cx)[0],
        code..code + 2
    );
}

#[gpui::test]
fn source_ranges_highlight_the_text_rendered_from_them(cx: &mut TestAppContext) {
    let markdown =
        "In Rust, we use `u128` to handle **larger** numbers\n\n| a | **b** |\n|---|---|";
    let state = state(markdown, cx);
    state.update(cx, |state, cx| {
        let text = state.rendered_text();
        assert_eq!(text.source(), markdown);
        let highlights = ["`u128` to handle **larger**", "**b**"]
            .into_iter()
            .map(|needle| text.range_for_source(find(markdown, needle)).unwrap())
            .map(highlight)
            .collect::<Vec<_>>();
        state.set_range_highlights(highlights, cx).unwrap();
    });
    let rendered = "In Rust, we use u128 to handle larger numbers";
    assert_eq!(
        painted(&state, TextLeafKey::block(0), cx),
        [find(rendered, "u128 to handle larger")]
    );
    let table = markdown.find("| a").unwrap();
    assert_eq!(
        painted(&state, TextLeafKey::table_cell(table, 1), cx),
        [0..1]
    );
}

#[gpui::test]
fn select_all_converts_to_every_rendered_character(cx: &mut TestAppContext) {
    let markdown = "# Title\n\nhello **world**\n\n- item";
    let state = state(markdown, cx);
    state.update(cx, |state, cx| state.select_all(cx));
    state.read_with(cx, |state, _| {
        let text = state.rendered_text();
        assert_eq!(text.as_str(), "Title\nhello world\nitem\n");
        let source = state.selected_source_range().unwrap();
        // All but the separator after the last block.
        assert_eq!(text.range_for_source(source), Some(0..text.len() - 1));
    });
}

#[gpui::test]
fn a_snapshot_converts_against_its_own_source(cx: &mut TestAppContext) {
    let state = state("first", cx);
    let before = state.read_with(cx, |state, _| state.rendered_text());
    state.update(cx, |state, cx| state.push_str("\n\nsecond **part**", cx));
    let source = "first\n\nsecond **part**";
    let second = find(source, "second **part**");

    // The append is parsed in the background, so until it lands the
    // view renders the source it had.
    state.read_with(cx, |state, _| {
        let text = state.rendered_text();
        assert_eq!(text, before);
        assert_eq!(text.source(), "first");
        assert_eq!(text.range_for_source(second.clone()), None);
    });
    cx.run_until_parked();

    assert_eq!(
        converted(&state, [second.clone(), 0..5], cx),
        [Some(6..17), Some(0..5)]
    );
    state.read_with(cx, |state, _| {
        let text = state.rendered_text();
        assert_ne!(text, before);
        assert_eq!(text.source(), source);
        assert_eq!(&text.as_str()[6..17], "second part");
    });
    // An earlier snapshot keeps converting against its own source.
    assert_eq!(before.source(), "first");
    assert_eq!(before.range_for_source(0..5), Some(0..5));
    assert_eq!(before.range_for_source(second), None);
}

#[gpui::test]
fn appended_blocks_convert_at_their_place_in_the_whole_source(cx: &mut TestAppContext) {
    let state = state("first\n\nsecond", cx);
    // The tail parse reparses from the last block, whose positions
    // must still count from the start of the whole source.
    state.update(cx, |state, cx| state.push_str(" more\n\n**écho** end", cx));
    cx.run_until_parked();
    let source = "first\n\nsecond more\n\n**écho** end";
    let converted = converted(
        &state,
        [
            find(source, "second more"),
            find(source, "**écho**"),
            find(source, "end"),
        ],
        cx,
    );
    state.read_with(cx, |state, _| {
        let text = state.rendered_text();
        assert_eq!(text.source(), source);
        let texts = converted
            .into_iter()
            .map(|range| &text.as_str()[range.unwrap()])
            .collect::<Vec<_>>();
        assert_eq!(texts, ["second more", "écho", "end"]);
    });
}

#[gpui::test]
fn a_background_parse_converts_once_it_lands(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let markdown = format!(
        "{}\n\n**tail**",
        "word ".repeat(MAX_SYNC_FULL_REPLACE_BYTES / 4)
    );
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown(&markdown, cx)));
    let tail = find(&markdown, "**tail**");
    state.read_with(cx, |state, _| {
        let text = state.rendered_text();
        assert!(text.source().is_empty());
        assert!(text.is_empty());
        assert_eq!(text.range_for_source(tail.clone()), None);
    });
    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        let text = state.rendered_text();
        assert_eq!(text.source(), markdown);
        let range = text.range_for_source(tail).unwrap();
        assert_eq!(&text.as_str()[range], "tail");
    });
}

#[gpui::test]
fn inline_objects_convert_whole_and_stay_unpainted(cx: &mut TestAppContext) {
    let markdown = "x $ab$ y";
    let state = state(markdown, cx);
    state.update(cx, |state, cx| {
        let extensions = MarkdownExtensions::default().plugin(
            crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(|node, _| {
                let markdown::mdast::Node::InlineMath(math) = node else {
                    return None;
                };
                Some(crate::text::MarkdownNode::new("formula", ()).text(math.value.clone()))
            }),
        );
        state.set_markdown_extensions(Arc::new(extensions), cx);
    });
    cx.run_until_parked();
    // "x ab y\n", where "ab" is the formula.
    let formula = find(markdown, "$ab$");
    assert_eq!(
        converted(
            &state,
            [
                formula.clone(),
                formula.start + 1..formula.start + 2,
                0..markdown.len(),
                find(markdown, "ab$ y"),
            ],
            cx
        ),
        [Some(2..4), Some(2..4), Some(0..6), Some(2..6)]
    );
    let ranges = converted(&state, [formula, 0..markdown.len()], cx);
    set(&state, [ranges[0].clone().unwrap()], cx).unwrap();
    assert!(painted(&state, TextLeafKey::block(0), cx).is_empty());
    set(&state, [ranges[1].clone().unwrap()], cx).unwrap();
    assert_eq!(painted(&state, TextLeafKey::block(0), cx), [0..2, 4..6]);
}

#[gpui::test]
fn html_views_convert_no_source(cx: &mut TestAppContext) {
    let html = cx.update(|cx| cx.new(|cx| TextViewState::html("<p>one</p>", cx)));
    cx.run_until_parked();
    html.read_with(cx, |html, _| {
        let text = html.rendered_text();
        assert_eq!(text.source(), "<p>one</p>");
        assert_eq!(text.range_for_source(0..10), None);
        assert_eq!(text.range_for_source(3..6), None);
    });
}
