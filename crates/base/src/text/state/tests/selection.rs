use super::*;

#[gpui::test]
fn element_text_of_the_same_string_is_not_compared_again(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("", cx)));
    let revision = |cx: &mut TestAppContext| state.read_with(cx, |state, _| state.revision);
    let text = SharedString::from("hello");

    state.update(cx, |state, cx| state.set_element_text(&text, cx));
    let parsed = revision(cx);
    assert!(parsed > 0);

    // The same allocation again, and equal bytes in another allocation,
    // both leave the parsed text alone.
    state.update(cx, |state, cx| state.set_element_text(&text, cx));
    assert_eq!(revision(cx), parsed);
    let equal = SharedString::from("hello".to_string());
    state.update(cx, |state, cx| state.set_element_text(&equal, cx));
    assert_eq!(revision(cx), parsed);

    // Once the state's text moved on, the element's string is set again.
    state.update(cx, |state, cx| {
        state.push_str(" world", cx);
        state.set_element_text(&equal, cx);
    });
    state.read_with(cx, |state, _| assert_eq!(state.text.as_str(), "hello"));
}

#[gpui::test]
fn full_parse_coalesced_with_append_preserves_new_select_all(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("old", cx)));
    cx.run_until_parked();

    state.update(cx, |state, cx| {
        state.set_text("new", cx);
        state.push_str(" text", cx);
        state.select_all(cx);
    });
    cx.run_until_parked();

    state.read_with(cx, |state, _| {
        assert!(state.select_all);
        assert_eq!(state.selected_text().trim(), "new text");
    });
}

#[gpui::test]
fn set_text_extending_markdown_appends_and_keeps_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("hello", cx)));
    cx.run_until_parked();
    let revisions = |state: &TextViewState| (state.selection_revision, state.full_update_revision);
    let initial = state.read_with(cx, |state, _| revisions(state));

    state.update(cx, |state, cx| state.set_text("hello world", cx));
    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), "hello world");
        assert_eq!(revisions(state), initial);
    });

    state.update(cx, |state, cx| state.set_text("hello", cx));
    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), "hello");
        assert_ne!(state.selection_revision, initial.0);
        assert_ne!(state.full_update_revision, initial.1);
    });
}

#[gpui::test]
fn select_all_returns_rendered_text(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("**quick** value", cx)));
    cx.run_until_parked();

    state.update(cx, |state, cx| {
        state.select_all(cx);
    });

    state.read_with(cx, |state, _| {
        assert!(state.has_view_selection());
        assert_eq!(state.selected_text().trim(), "quick value");
    });

    state.update(cx, |state, cx| {
        state.clear_selection(cx);
    });

    state.read_with(cx, |state, _| {
        assert!(!state.has_view_selection());
        assert_eq!(state.selected_text(), "");
    });
}

#[gpui::test]
fn select_all_in_source_format_returns_source(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let markdown = "**quick** value";
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown(markdown, cx)));
    cx.run_until_parked();

    state.update(cx, |state, cx| state.select_all(cx));

    // The default (plain) mode strips the markup.
    state.read_with(cx, |state, _| {
        assert_eq!(state.selected_text().trim(), "quick value");
    });

    state.update(cx, |state, cx| {
        state.set_selection_format(SelectionFormat::Source, cx)
    });

    // Source mode yields the whole source verbatim.
    state.read_with(cx, |state, _| {
        assert_eq!(state.selected_text().trim(), markdown);
    });
}

#[gpui::test]
fn selected_source_range_returns_full_markdown_source_for_select_all(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let markdown = "**quick** value";
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown(markdown, cx)));
    cx.run_until_parked();

    state.update(cx, |state, cx| state.select_all(cx));

    state.read_with(cx, |state, _| {
        assert_eq!(state.selected_source_range(), Some(0..markdown.len()));
    });
}

#[gpui::test]
fn selected_source_range_returns_none_for_html(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::html("<b>quick</b>", cx)));
    cx.run_until_parked();

    state.update(cx, |state, cx| state.select_all(cx));

    state.read_with(cx, |state, _| {
        assert_eq!(state.selected_source_range(), None);
    });
}

#[test]
fn selected_source_range_keeps_global_offsets_after_incremental_tail_parse() {
    let options = UpdateOptions {
        revision: 1,
        pending_text: "first\n\nsecond".to_string(),
        append: false,
        mode: ParseMode::Replace,
        markdown_extensions: Arc::default(),
    };
    let content = parse_content(TextViewFormat::Markdown, ParsedContent::default(), &options)
        .expect("initial parse");
    let content = parse_content(
        TextViewFormat::Markdown,
        content,
        &UpdateOptions {
            revision: 2,
            pending_text: "\n\n**écho**".to_string(),
            append: true,
            mode: ParseMode::Compatible,
            markdown_extensions: Arc::default(),
        },
    )
    .expect("incremental parse");
    let BlockNode::Paragraph(paragraph) = &content.document.blocks[2] else {
        panic!("expected appended paragraph");
    };
    let mut state = paragraph.state.lock().unwrap();
    state.set_text(paragraph.text().into());
    state.selection = Some((0.."écho".len()).into());
    drop(state);

    assert_eq!(content.document.selected_source_range(), Some(17..22));
}

#[gpui::test]
fn set_markdown_extensions_reparses_existing_text(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("$TSLA.US", cx)));
    cx.run_until_parked();

    let extensions = MarkdownExtensions::default().block_parser(|node, cx| {
        let markdown::mdast::Node::Paragraph(paragraph) = node else {
            return None;
        };
        let [markdown::mdast::Node::Text(text)] = paragraph.children.as_slice() else {
            return None;
        };
        let symbol = text.value.strip_prefix('$')?.to_string();
        let node_text = format!("${symbol}");

        Some(
            MarkdownNode::new("ticker", symbol)
                .text(node_text)
                .markdown(cx.node_source(node).unwrap_or_default()),
        )
    });

    state.update(cx, |state, cx| {
        state.set_markdown_extensions(Arc::new(extensions), cx);
    });
    cx.run_until_parked();

    state.read_with(cx, |state, _| {
        let node::BlockNode::Custom { node, .. } = &state.parsed_content.document.blocks[0] else {
            panic!("expected custom markdown node");
        };
        assert_eq!(node.name(), "ticker");
        assert_eq!(node.data::<String>().map(String::as_str), Some("TSLA.US"));
    });
}
