use super::*;

#[test]
fn paragraph_highlights_preserve_overlaps_and_utf8_boundaries() {
    let mut app = gpui::TestApp::new();
    let mut window = app.open_window(|_, _| gpui::Empty);
    window.update(|_, _, cx| {
        cx.set_global(crate::Theme::default());
        let context = NodeContext::default();
        let link = LinkMark {
            url: "https://example.com".into(),
            ..Default::default()
        };
        let paragraph = Paragraph {
            children: vec![
                InlineNode::new("a中😀").marks(vec![
                    (0..8, TextMark::default().bold()),
                    (1..8, TextMark::default().italic()),
                    (4..8, TextMark::default().code()),
                ]),
                InlineNode::new("文b").marks(vec![
                    (0..4, TextMark::default().link(link.clone())),
                    (0..3, TextMark::default().bold()),
                ]),
            ],
            ..Default::default()
        };
        let measured = paragraph.inline_highlights(&context, cx);
        let (text, highlights, links) = paragraph.plain_render(&context, cx);
        assert_eq!(text.as_ref(), "a中😀文b");
        assert_eq!(links, vec![(8..12, link)]);
        for spans in [&measured, &highlights] {
            assert_eq!(
                spans
                    .iter()
                    .map(|(range, _)| range.clone())
                    .collect::<Vec<_>>(),
                vec![0..1, 1..4, 4..8, 8..11, 11..12]
            );
            for ix in [1, 2] {
                assert_eq!(spans[ix].1.style.font_weight, Some(FontWeight::BOLD));
                assert_eq!(spans[ix].1.style.font_style, Some(FontStyle::Italic));
            }
            assert!(spans[2].1.code_style.is_some());
            assert_eq!(spans[2].1.font_size_scale, Some(0.875));
            assert_eq!(spans[3].1.style.font_weight, Some(FontWeight::BOLD));
            assert_eq!(spans[3].1.style.font_style, None);
            assert!(spans[3].1.code_style.is_none());
            assert_eq!(spans[4].1.style.font_weight, None);
        }
        assert!(highlights[3..].iter().all(|(_, highlight)| {
            highlight.style.color == Some(context.style.link())
                && highlight.style.underline.is_some()
        }));
        let items = paragraph.inline_flow_items(None, &[], &[], &context, cx);
        let [
            InlineFlowItem::Text {
                text: flow_text,
                highlights: flow_highlights,
                links: flow_links,
                ..
            },
        ] = items.as_slice()
        else {
            panic!("one text item");
        };
        assert_eq!(flow_text, &text);
        assert_eq!(flow_highlights, &highlights);
        assert_eq!(flow_links, &links);

        // Public callers can supply marks extending into the next node.
        let paragraph = Paragraph {
            children: vec![
                InlineNode::new("a").marks(vec![(0..2, TextMark::default().bold())]),
                InlineNode::new("bc").marks(vec![(0..2, TextMark::default().italic())]),
            ],
            ..Default::default()
        };
        let highlights = paragraph.inline_highlights(&context, cx);
        assert_eq!(
            highlights
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![0..1, 1..2, 2..3]
        );
        assert_eq!(highlights[1].1.style.font_weight, Some(FontWeight::BOLD));
        assert_eq!(highlights[1].1.style.font_style, Some(FontStyle::Italic));
        assert_eq!(highlights[2].1.style.font_weight, None);
    });
}

#[test]
fn paragraph_highlight_builders_merge_each_mark_once() {
    use super::super::super::inline::COMBINED_HIGHLIGHT_INPUTS;

    let mut app = gpui::TestApp::new();
    let mut window = app.open_window(|_, _| gpui::Empty);
    window.update(|_, _, cx| {
        cx.set_global(crate::Theme::default());
        let context = NodeContext::default();
        let inputs = || COMBINED_HIGHLIGHT_INPUTS.with(|inputs| inputs.get());
        for node_count in [64, 128] {
            let paragraph = Paragraph {
                children: (0..node_count)
                    .map(|_| {
                        InlineNode::new("a中😀").marks(vec![
                            (0..8, TextMark::default().bold()),
                            (1..8, TextMark::default().italic()),
                            (4..8, TextMark::default().code()),
                        ])
                    })
                    .collect(),
                ..Default::default()
            };
            let before = inputs();
            paragraph.inline_highlights(&context, cx);
            assert_eq!(inputs() - before, 3 * node_count);
            let before = inputs();
            paragraph.plain_render(&context, cx);
            assert_eq!(inputs() - before, 3 * node_count);
            let before = inputs();
            paragraph.inline_flow_items(None, &[], &[], &context, cx);
            assert_eq!(inputs() - before, 3 * node_count);
        }
    });
}

#[test]
fn host_foregrounds_follow_the_render_context_without_entering_the_paragraph_cache() {
    let mut app = gpui::TestApp::new();
    let mut window = app.open_window(|_, _| gpui::Empty);
    window.update(|_, _, cx| {
        cx.set_global(crate::Theme::default());
        let link = LinkMark {
            url: "https://example.com".into(),
            ..Default::default()
        };
        let mut paragraph = Paragraph::default().with_leaf_key(7);
        paragraph.push(InlineNode::new("a中😀link").marks(vec![
            (0..12, TextMark::default().bold()),
            (1..12, TextMark::default().italic().link(link.clone())),
        ]));
        let original = paragraph.clone();
        let base = NodeContext::default();
        let (_, inherited, _) = paragraph.plain_render(&base, cx);
        let cached = paragraph.render_cache.0.lock().unwrap().clone().unwrap();
        for color in [gpui::red(), gpui::blue()] {
            let context = NodeContext {
                foregrounds: Some(Arc::new(HashMap::from([(7, vec![(0..12, color)])]))),
                ..base.clone()
            };
            let (text, highlights, links) = paragraph.plain_render(&context, cx);
            assert_eq!(text.as_ref(), "a中😀link");
            assert_eq!(links, vec![(1..12, link.clone())]);
            assert!(highlights.iter().all(|(_, h)| h.style.color == Some(color)));
            assert!(
                highlights
                    .iter()
                    .all(|(_, h)| h.style.font_weight == Some(FontWeight::BOLD))
            );
            assert!(
                highlights
                    .iter()
                    .filter(|(r, _)| r.start >= 1)
                    .all(|(_, h)| h.style.font_style == Some(FontStyle::Italic)
                        && h.style.underline.is_some())
            );
            assert!(Arc::ptr_eq(
                &cached,
                paragraph.render_cache.0.lock().unwrap().as_ref().unwrap()
            ));
        }
        // Clearing a context's ranges restores inherited mark/link colors,
        // even though the document and cached mark styles are unchanged.
        let context = NodeContext {
            foregrounds: Some(Arc::new(HashMap::from([(7, vec![])]))),
            ..base.clone()
        };
        assert_eq!(paragraph.plain_render(&context, cx).1, inherited);
        let invalid = NodeContext {
            foregrounds: Some(Arc::new(HashMap::from([(7, vec![(2..3, gpui::red())])]))),
            ..base.clone()
        };
        assert_eq!(paragraph.plain_render(&invalid, cx).1, inherited);
        let other_leaf = NodeContext {
            foregrounds: Some(Arc::new(HashMap::from([(8, vec![(0..12, gpui::red())])]))),
            ..base
        };
        assert_eq!(paragraph.plain_render(&other_leaf, cx).1, inherited);
        assert_eq!(paragraph, original);
    });
}

#[test]
fn code_block_highlights_are_cached_by_highlighter_identity() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let calls = Arc::new(AtomicUsize::new(0));
    let calls_for_highlighter = calls.clone();
    let highlighter: Arc<CodeBlockHighlighterFn> = Arc::new(move |_| {
        calls_for_highlighter.fetch_add(1, Ordering::Relaxed);
        Vec::new()
    });
    let block = CodeBlock::new("fn main() {}".into(), Some("rust".into()), None::<Span>);

    block.highlighted_styles(&highlighter);
    block.highlighted_styles(&highlighter);
    assert_eq!(calls.load(Ordering::Relaxed), 1);

    let replacement: Arc<CodeBlockHighlighterFn> = Arc::new(|_| Vec::new());
    block.highlighted_styles(&replacement);
    assert!(Arc::ptr_eq(
        &block
            .highlight_cache
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .highlighter,
        &replacement
    ));
}
