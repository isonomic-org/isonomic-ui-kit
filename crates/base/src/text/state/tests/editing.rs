use super::*;

#[gpui::test]
fn small_full_replace_parses_before_background_executor_runs(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let markdown = "# ready";
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown(markdown, cx)));

    state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), markdown);
        assert_eq!(state.parsed_content.document.blocks.len(), 1);
    });
}

#[gpui::test]
fn large_markdown_and_html_full_replacements_wait_for_background_executor(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let markdown = "# x\n\n".repeat(MAX_SYNC_FULL_REPLACE_BYTES / 5 + 1);
    let html = format!("<p>{}</p>", "x".repeat(MAX_SYNC_FULL_REPLACE_BYTES + 1));
    assert!(markdown.len() > MAX_SYNC_FULL_REPLACE_BYTES);
    assert!(html.len() > MAX_SYNC_FULL_REPLACE_BYTES);

    let (markdown_state, html_state) = cx.update(|cx| {
        (
            cx.new(|cx| TextViewState::markdown(&markdown, cx)),
            cx.new(|cx| TextViewState::html(&html, cx)),
        )
    });

    markdown_state.read_with(cx, |state, _| {
        assert_eq!(state.text.as_str(), markdown.as_str());
        assert!(state.source().as_str().is_empty());
        assert!(state.parsed_content.document.blocks.is_empty());
    });
    html_state.read_with(cx, |state, _| {
        assert_eq!(state.text.as_str(), html.as_str());
        assert!(state.source().as_str().is_empty());
        assert!(state.parsed_content.document.blocks.is_empty());
    });

    cx.run_until_parked();

    markdown_state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), markdown.as_str());
        assert!(!state.parsed_content.document.blocks.is_empty());
    });
    html_state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), html.as_str());
        assert!(!state.parsed_content.document.blocks.is_empty());
    });
}

#[gpui::test]
fn inline_source_ranges_follow_streamed_tail_reparsing(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("中文 $a$\n\n尾 $x", cx)));
    state.update(cx, |state, cx| {
        let extensions = MarkdownExtensions::default().plugin(
            crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(|node, _| {
                let markdown::mdast::Node::InlineMath(math) = node else {
                    return None;
                };
                Some(super::super::super::MarkdownNode::new("formula", ()).text(math.value.clone()))
            }),
        );
        state.set_markdown_extensions(Arc::new(extensions), cx);
    });
    cx.run_until_parked();
    state.update(cx, |state, cx| state.push_str("^2$ 后", cx));
    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        let source = "中文 $a$\n\n尾 $x^2$ 后";
        assert_eq!(state.source().as_str(), source);
        let objects: Vec<_> = state
            .parsed_content
            .document
            .blocks
            .iter()
            .flat_map(|block| {
                let super::super::super::node::BlockNode::Paragraph(paragraph) = block else {
                    panic!()
                };
                paragraph
                    .children
                    .iter()
                    .filter_map(|node| node.custom.as_ref())
            })
            .collect();
        assert_eq!(objects.len(), 2);
        for (object, markdown) in objects.iter().zip(["$a$", "$x^2$"]) {
            let start = source.find(markdown).unwrap();
            assert_eq!(object.source_range(), Some(start..start + markdown.len()));
            assert_eq!(object.as_markdown(), markdown);
        }
    });
}

#[gpui::test]
fn async_full_replace_then_push_str_preserves_complete_source(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("old", cx)));
    cx.run_until_parked();

    let replacement = "x".repeat(MAX_SYNC_FULL_REPLACE_BYTES + 1);
    let expected = format!("{replacement} tail");
    state.update(cx, |state, cx| {
        state.set_text(&replacement, cx);
        state.push_str(" tail", cx);
    });
    cx.run_until_parked();

    state.read_with(cx, |state, _| {
        assert_eq!(state.text.as_str(), expected.as_str());
        assert_eq!(state.source().as_str(), expected.as_str());
    });
}

#[gpui::test]
fn stream_commits_a_parse_that_a_newer_chunk_overtook(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("# Answer\n\n", cx)));
    cx.run_until_parked();

    // Chunks arriving faster than they parse always push the next chunk
    // before the previous parse lands.
    let parsed = push_and_parse(&state, "Streaming", cx);
    state.update(cx, |state, cx| {
        state.push_str(" tokens", cx);
        state.commit_parsed_update(parsed, cx);
        assert_eq!(state.source().as_str(), "# Answer\n\nStreaming");
    });

    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), "# Answer\n\nStreaming tokens");
    });
}

#[gpui::test]
fn a_parse_from_before_a_replacement_is_discarded(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("old", cx)));
    cx.run_until_parked();

    let parsed = push_and_parse(&state, " text", cx);
    // Large enough to parse in the background, so the replacement is not
    // committed yet when the older parse lands.
    let replacement = "x".repeat(MAX_SYNC_FULL_REPLACE_BYTES + 1);
    state.update(cx, |state, cx| {
        state.set_text(&replacement, cx);
        state.commit_parsed_update(parsed, cx);
        assert_eq!(state.source().as_str(), "old");
    });

    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), replacement.as_str());
    });
}

#[gpui::test]
fn html_push_str_keeps_earlier_blocks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::html("<p>first</p>", cx)));
    cx.run_until_parked();

    state.update(cx, |state, cx| {
        state.push_str("<p>second</p>", cx);
    });
    cx.run_until_parked();

    state.read_with(cx, |state, _| {
        assert_eq!(state.source().as_str(), "<p>first</p><p>second</p>");
        let text = state
            .parsed_content
            .document
            .blocks
            .iter()
            .map(|block| block.text())
            .collect::<String>();
        assert!(text.contains("first"), "lost the first block: {text:?}");
        assert!(text.contains("second"), "lost the appended block: {text:?}");
    });
}

#[gpui::test]
fn set_text_then_push_str_appends_to_replaced_content(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("old", cx)));
    cx.run_until_parked();

    state.update(cx, |state, cx| {
        state.set_text("", cx);
        state.push_str("new", cx);
        state.push_str(" text", cx);
    });
    cx.run_until_parked();

    state.read_with(cx, |state, _| {
        assert_eq!(state.text.as_str(), "new text");
        assert_eq!(state.source().as_str(), "new text");
    });

    state.update(cx, |state, cx| {
        state.set_text("", cx);
    });
    cx.run_until_parked();

    state.read_with(cx, |state, _| {
        assert_eq!(state.text.as_str(), "");
        assert_eq!(state.source().as_str(), "");
    });
}

#[gpui::test]
fn set_text_streaming_markdown_matches_a_full_parse(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let streamed = cx.update(|cx| cx.new(|cx| TextViewState::markdown("# Title", cx)));
    cx.run_until_parked();

    // Chunks continue a heading, a paragraph, an inline code span, a list
    // and a fenced code block, and the text grows past the synchronous
    // parse limit.
    let filler = "word ".repeat(MAX_SYNC_FULL_REPLACE_BYTES / 5 + 1);
    let chunks = [
        "\n\nfirst para",
        "graph with `co",
        "de`\n\n- one\n",
        "- two\n\n```rust\nfn main() {",
        "}\n```\n\n",
        filler.as_str(),
        "\n\nlast",
    ];
    let full_update_revision = streamed.read_with(cx, |state, _| state.full_update_revision);
    let mut text = "# Title".to_string();
    for chunk in chunks {
        text.push_str(chunk);
        streamed.update(cx, |state, cx| state.set_text(&text, cx));
        cx.run_until_parked();
    }
    assert_eq!(
        streamed.read_with(cx, |state, _| state.full_update_revision),
        full_update_revision
    );

    let parsed = cx.update(|cx| cx.new(|cx| TextViewState::markdown(&text, cx)));
    cx.run_until_parked();

    assert_eq!(
        streamed.read_with(cx, |state, _| state.source()),
        parsed.read_with(cx, |state, _| state.source())
    );
    assert_eq!(parsed_blocks(&streamed, cx), parsed_blocks(&parsed, cx));
}

#[gpui::test]
fn set_text_extending_html_parses_it_again(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let streamed = cx.update(|cx| cx.new(|cx| TextViewState::html("<ul><li>a</li>", cx)));
    cx.run_until_parked();

    let text = "<ul><li>a</li><li>b</li></ul>";
    streamed.update(cx, |state, cx| state.set_text(text, cx));
    cx.run_until_parked();
    assert_ne!(
        streamed.read_with(cx, |state, _| state.full_update_revision),
        0
    );

    let parsed = cx.update(|cx| cx.new(|cx| TextViewState::html(text, cx)));
    cx.run_until_parked();
    assert_eq!(parsed_blocks(&streamed, cx), parsed_blocks(&parsed, cx));
}

#[gpui::test]
fn set_text_extending_after_a_parse_error_parses_it_again(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("hello", cx)));
    cx.run_until_parked();

    let full_update_revision = state.read_with(cx, |state, _| state.full_update_revision);

    state.update(cx, |state, cx| {
        state.parsed_error = Some("failed".into());
        state.set_text("hello world", cx);
    });
    cx.run_until_parked();

    state.read_with(cx, |state, _| {
        assert!(state.parsed_error.is_none());
        assert_ne!(state.full_update_revision, full_update_revision);
        assert_eq!(state.source().as_str(), "hello world");
    });
}

#[test]
fn update_options_merge_keeps_latest_full_text() {
    let mut options = UpdateOptions {
        revision: 1,
        pending_text: "old".to_string(),
        append: true,
        mode: ParseMode::Compatible,
        markdown_extensions: Arc::default(),
    };

    options.merge(UpdateOptions {
        revision: 2,
        pending_text: "new".to_string(),
        append: false,
        mode: ParseMode::BaselineAck,
        markdown_extensions: Arc::default(),
    });
    options.merge(UpdateOptions {
        revision: 3,
        pending_text: " text".to_string(),
        append: true,
        mode: ParseMode::Compatible,
        markdown_extensions: Arc::default(),
    });

    assert_eq!(options.revision, 3);
    assert_eq!(options.pending_text, "new text");
    assert!(!options.append);
}

#[test]
fn append_merged_into_async_replace_remains_a_replacement() {
    let mut options = UpdateOptions {
        revision: 1,
        pending_text: "new".to_string(),
        append: false,
        mode: ParseMode::Replace,
        markdown_extensions: Arc::default(),
    };

    options.merge(UpdateOptions {
        revision: 2,
        pending_text: " text".to_string(),
        append: true,
        mode: ParseMode::Compatible,
        markdown_extensions: Arc::default(),
    });

    assert_eq!(options.revision, 2);
    assert_eq!(options.pending_text, "new text");
    assert!(!options.append);
    assert_eq!(options.mode, ParseMode::Replace);
}

#[test]
fn update_future_yields_before_coalescing_all_queued_updates() {
    let (tx, rx) = unbounded::<UpdateOptions>();
    let (tx_result, rx_result) = unbounded::<ParsedUpdate>();
    let total_updates = 128;

    for revision in 1..=total_updates {
        tx.try_send(UpdateOptions {
            revision,
            pending_text: format!("{revision}\n"),
            append: revision != 1,
            mode: if revision == 1 {
                ParseMode::BaselineAck
            } else {
                ParseMode::Compatible
            },
            markdown_extensions: Arc::default(),
        })
        .unwrap();
    }

    let mut future = Box::pin(UpdateFuture::new(TextViewFormat::Markdown, rx, tx_result));
    let waker = futures::task::noop_waker();
    let mut task_cx = std::task::Context::from_waker(&waker);

    assert!(matches!(
        std::future::Future::poll(future.as_mut(), &mut task_cx),
        Poll::Pending
    ));
    let parsed_update = rx_result.try_recv().expect("parse result");

    assert!(
        parsed_update.revision < total_updates,
        "single poll coalesced every queued update through revision {}",
        parsed_update.revision
    );

    assert!(matches!(
        std::future::Future::poll(future.as_mut(), &mut task_cx),
        Poll::Pending
    ));
    let parsed_update = rx_result.try_recv().expect("next parse result");
    assert_eq!(parsed_update.revision, total_updates);
}

#[test]
fn streamed_ordered_list_continuation_preserves_start() {
    let initial = parse_content(
        TextViewFormat::Markdown,
        ParsedContent::default(),
        &UpdateOptions {
            revision: 1,
            pending_text: "3. three".to_string(),
            append: false,
            mode: ParseMode::Replace,
            markdown_extensions: Arc::default(),
        },
    )
    .expect("initial list parse");
    let continued = parse_content(
        TextViewFormat::Markdown,
        initial,
        &UpdateOptions {
            revision: 2,
            pending_text: "\n4. four".to_string(),
            append: true,
            mode: ParseMode::Compatible,
            markdown_extensions: Arc::default(),
        },
    )
    .expect("streamed list continuation parse");

    let BlockNode::List {
        start, children, ..
    } = &continued.document.blocks[0]
    else {
        panic!("expected streamed ordered list");
    };
    assert_eq!(*start, Some(3));
    assert_eq!(children.len(), 2);
}

#[gpui::test]
fn parser_revision_reparses_same_name_inline_configuration(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("@member", cx)));
    for (revision, label) in [(1, "Alice"), (2, "Bob")] {
        let extensions = MarkdownExtensions::default()
            .parser_revision(revision)
            .plugin(
                crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(
                    move |node, _| {
                        matches!(node, markdown::mdast::Node::Text(_))
                            .then(|| MarkdownNode::new("mention", label).text(label))
                    },
                ),
            );
        state.update(cx, |state, cx| {
            state.set_markdown_extensions(Arc::new(extensions), cx)
        });
        cx.run_until_parked();
        state.read_with(cx, |state, _| {
            let node::BlockNode::Paragraph(paragraph) = &state.parsed_content.document.blocks[0]
            else {
                panic!()
            };
            assert_eq!(
                paragraph.children[0].custom.as_ref().unwrap().as_text(),
                label
            );
        });
    }
}
