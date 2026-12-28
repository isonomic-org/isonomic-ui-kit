use super::*;

/// Issue 702: a list item opening a code fence, then an ordered item,
/// panics inside the Markdown parser. The text view must show the text
/// instead of crashing the app.
/// Issue 627: HTML the view does not draw is shown as the text it is
/// written in, not left out; HTML it draws is drawn as before.
#[test]
fn html_that_is_not_drawn_is_shown_as_text() {
    for (source, shown) in [
        ("<script>alert(1)</script>", "<script>alert(1)</script>"),
        (
            "Use <script>alert(1)</script> here",
            "Use <script>alert(1)</script> here",
        ),
        ("<iframe src=\"x\"></iframe>", "<iframe src=\"x\"></iframe>"),
        ("<style>p{}</style>", "<style>p{}</style>"),
        ("x <custom-tag> y", "x <custom-tag> y"),
        (
            "<div>hi <video src=\"a\"></video></div>",
            "<div>hi <video src=\"a\"></video></div>",
        ),
        ("<b>bold</b> and <i>it</i>", "bold and it"),
        ("a <kbd>x</kbd> b", "a x b"),
        ("<div>hi</div>", "hi"),
        ("x <!-- note --> y", "x y"),
    ] {
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let text: Vec<String> = document.blocks.iter().map(BlockNode::text).collect();
        assert_eq!(text.join("\n").trim(), shown, "{source:?}");
    }
    // Inside a code block nothing changes.
    let document = parse("```\n<script>x</script>\n```", &mut NodeContext::default()).unwrap();
    assert!(first_code_block(&document.blocks[0]).is_some());
}

#[test]
fn source_alignment_preserves_multiline_code_and_final_newline() {
    let raw = "x\n".repeat(16_384);
    let rendered = &raw[..raw.len() - 1];
    assert_eq!(
        aligned_source_segments(&raw, rendered, 4, false, false),
        vec![SourceSegment {
            rendered: 0..rendered.len(),
            source: 4..4 + rendered.len(),
            linear: true,
        }]
    );
    assert_eq!(
        aligned_source_segments("a\n> \n", "a\n\n", 0, false, false),
        vec![
            SourceSegment {
                rendered: 0..2,
                source: 0..2,
                linear: true,
            },
            SourceSegment {
                rendered: 2..3,
                source: 2..5,
                linear: false,
            },
        ]
    );
}

#[test]
fn selected_source_range_maps_mdx_text_expression_body() {
    let source = "before {value + 1} after";
    assert_eq!(selected_mdx_rendered_range(source, 7..16), Some(8..17));
    assert_eq!(selected_mdx_rendered_range(source, 4..19), Some(4..21));
}

#[test]
fn selected_source_range_maps_mdx_flow_expression_body() {
    let source = "{\n  value + 1\n}";
    assert_eq!(selected_mdx_code(source, "value + 1"), Some(4..13));
    assert_eq!(selected_mdx_code(source, "lue +"), Some(6..11));
}

/// A CommonMark hard break — two trailing spaces or a trailing backslash —
/// renders as a newline, instead of joining the two lines.
#[test]
fn test_hard_break_renders_newline() {
    for source in [
        "Owner: Jane  \nPersona: assistant",
        "Owner: Jane\\\nPersona: assistant",
    ] {
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();

        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };

        assert_eq!(paragraph.children.len(), 3, "source: {source:?}");
        assert_eq!(paragraph.children[0].text.as_ref(), "Owner: Jane");
        assert_eq!(paragraph.children[1].text.as_ref(), "\n");
        assert_eq!(paragraph.children[2].text.as_ref(), "Persona: assistant");
    }
}

#[test]
fn custom_block_parser_converts_ticker_syntax_to_custom_node() {
    let extensions = MarkdownExtensions::default().block_parser(parse_ticker_block);

    let mut cx = NodeContext {
        markdown_extensions: extensions.into(),
        ..NodeContext::default()
    };
    let document = parse("$TSLA.US", &mut cx).unwrap();

    let BlockNode::Custom { node, .. } = &document.blocks[0] else {
        panic!("expected custom markdown node");
    };
    assert_eq!(node.name(), "ticker");
    assert_eq!(node.as_text(), "$TSLA.US");
    assert_eq!(node.as_markdown(), "$TSLA.US");
    assert_eq!(
        node.data::<Ticker>(),
        Some(&Ticker {
            symbol: "TSLA.US".to_string()
        })
    );
    assert_eq!(document.text(), "$TSLA.US\n");
    assert_eq!(document.to_markdown(), "$TSLA.US");
}

/// Inline `<mark>` is paired like `<strong>` and keeps the same color
/// rules as the block HTML path: default yellow, `color`, then
/// `style="background-color"`.
#[test]
fn inline_html_mark_applies_highlight_colors() {
    let source = concat!(
        r#"Plain <mark>highlighted</mark> text and "#,
        r##"<mark data_id="1" color="#ff000059">red</mark> and "##,
        r#"<mark style="background-color: #336699">hex</mark>."#
    );
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    assert_eq!(document.text(), "Plain highlighted text and red and hex.\n");
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!()
    };
    assert_eq!(
        highlight_runs(paragraph),
        [
            ("highlighted".into(), gpui::rgb(0xfef08a).into()),
            (
                "red".into(),
                gpui::Rgba::try_from("#ff000059").unwrap().into()
            ),
            (
                "hex".into(),
                gpui::Rgba::try_from("#336699").unwrap().into()
            ),
        ]
    );
}

impl TickerPlugin {
    pub(super) fn new(name: &'static str) -> Self {
        Self { name }
    }
}

impl MarkdownPlugin for TickerPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        self.name
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        parse_ticker_block(node, cx)
    }

    fn render(
        &self,
        node: &MarkdownNode,
        _window: &mut gpui::Window,
        _cx: &mut gpui::App,
    ) -> impl gpui::IntoElement {
        gpui::div().child(node.as_text().to_string())
    }
}

#[test]
fn custom_block_plugin_registers_parser_and_renderer() {
    let extensions = MarkdownExtensions::default().plugin(TickerPlugin::new("ticker"));

    let mut cx = NodeContext {
        markdown_extensions: extensions.into(),
        ..NodeContext::default()
    };
    let document = parse("$TSLA.US", &mut cx).unwrap();

    let BlockNode::Custom { node, .. } = &document.blocks[0] else {
        panic!("expected custom markdown node");
    };
    assert_eq!(node.name(), "ticker");
    assert_eq!(
        node.data::<Ticker>(),
        Some(&Ticker {
            symbol: "TSLA.US".to_string()
        })
    );
}
