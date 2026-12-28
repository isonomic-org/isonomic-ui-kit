use super::*;

#[test]
fn a_right_to_left_list_number_has_its_full_stop_at_the_left() {
    assert_eq!(drawn_marker("1.", true), ".1");
    assert_eq!(drawn_marker("12.", true), ".12");
    assert_eq!(drawn_marker("B.", true), ".B");
    assert_eq!(drawn_marker("1.", false), "1.");
    assert_eq!(drawn_marker("•", true), "•");
}

#[test]
fn host_foregrounds_override_mixed_links_and_preserve_atom_byte_coordinates() {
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
            (1..12, TextMark::default().link(link.clone())),
            (4..8, TextMark::default().code()),
        ]));
        paragraph.push(
            InlineNode::custom(MarkdownNode::new("atom", ()).text("long fallback"))
                .marks(vec![(0..13, TextMark::default().link(link.clone()))]),
        );
        paragraph.push(InlineNode::new("尾"));
        paragraph.push(InlineNode::image(ImageNode::default()));
        paragraph.push(InlineNode::new("z"));
        let context = NodeContext {
            foregrounds: Some(Arc::new(HashMap::from([(
                7,
                vec![
                    (0..22, gpui::red()),
                    (15..18, gpui::blue()),
                    (21..22, gpui::blue()),
                ],
            )]))),
            ..Default::default()
        };
        let items = paragraph.inline_flow_items(None, &[], &[], &context, cx);
        assert_eq!(items.len(), 5);
        let InlineFlowItem::Text {
            text,
            highlights,
            links,
            ..
        } = &items[0]
        else {
            panic!("text");
        };
        assert_eq!(text.as_ref(), "a中😀link");
        assert_eq!(links, &vec![(1..12, link.clone())]);
        assert!(
            highlights
                .iter()
                .all(|(_, h)| h.style.color == Some(gpui::red()))
        );
        assert!(
            highlights
                .iter()
                .any(|(r, h)| r.start == 4 && h.code_style.is_some())
        );
        let InlineFlowItem::Object {
            style,
            link: actual_link,
            ..
        } = &items[1]
        else {
            panic!("object");
        };
        assert_eq!(style.color, Some(gpui::red()));
        assert_eq!(actual_link.as_ref(), Some(&link));
        assert!(style.underline.is_some());
        for ix in [2, 4] {
            let InlineFlowItem::Text { highlights, .. } = &items[ix] else {
                panic!("trailing text");
            };
            assert!(
                highlights
                    .iter()
                    .all(|(_, h)| h.style.color == Some(gpui::blue()))
            );
            assert!(!highlights.is_empty());
        }
    });
}

#[test]
fn mark_sets_a_readable_text_color_with_its_background() {
    use gpui::{Empty, TestApp};
    let mut app = TestApp::new();
    let mut window = app.open_window(|_, _| Empty);
    window.update(|_, _, cx| {
        cx.set_global(crate::Theme::default());
        let node_cx = NodeContext::default();

        // The default `<mark>` yellow needs dark text, whatever the theme's
        // text color is (light in a dark theme).
        let yellow: Hsla = gpui::rgb(0xfef08a).into();
        let style = mark_highlight(&TextMark::default().highlight(yellow), &node_cx, cx).style;
        assert_eq!(style.background_color, Some(yellow));
        assert_eq!(style.color, Some(gpui::black()));

        // A dark custom highlight gets light text instead.
        let navy: Hsla = gpui::rgb(0x1e3a8a).into();
        let style = mark_highlight(&TextMark::default().highlight(navy), &node_cx, cx).style;
        assert_eq!(style.color, Some(gpui::white()));

        // A translucent mark is composited with the theme surface before
        // choosing the text color. Fully transparent marks keep inherited ink.
        let translucent_black: Hsla = gpui::rgba(0x00000080).into();
        let translucent_white: Hsla = gpui::rgba(0xffffff4d).into();
        assert_eq!(
            mark_text_color(translucent_black, gpui::white()),
            gpui::black()
        );
        assert_eq!(
            mark_text_color(translucent_white, gpui::black()),
            gpui::white()
        );
        let transparent: Hsla = gpui::rgba(0x00000000).into();
        let style = mark_highlight(&TextMark::default().highlight(transparent), &node_cx, cx).style;
        assert_eq!(style.color, None);

        // Text that is not marked keeps the inherited color.
        let style = mark_highlight(&TextMark::default().bold(), &node_cx, cx).style;
        assert_eq!(style.color, None);
    });
}

#[test]
fn translucent_mark_cache_tracks_theme_background() {
    use gpui::{Empty, TestApp};
    let mut app = TestApp::new();
    let mut window = app.open_window(|_, _| Empty);
    window.update(|_, _, cx| {
        cx.set_global(crate::Theme::default());
        let paragraph = Paragraph {
            children: vec![InlineNode::new("mark").marks(vec![(
                0..4,
                TextMark::default().highlight(gpui::rgba(0x00000033).into()),
            )])],
            ..Default::default()
        };
        let context = NodeContext::default();
        crate::Theme::global_mut(cx).tokens.colors.background = gpui::white();
        let (_, light, _) = paragraph.plain_render(&context, cx);
        assert_eq!(light[0].1.style.color, Some(gpui::black()));
        crate::Theme::global_mut(cx).tokens.colors.background = gpui::black();
        let (_, dark, _) = paragraph.plain_render(&context, cx);
        assert_eq!(dark[0].1.style.color, Some(gpui::white()));
    });
}

#[test]
fn reconstruct_markdown_handles_code_italic_strike_link() {
    assert_eq!(
        reconstruct_markdown("x", &[(0..1, TextMark::default().code())], 0..1),
        "`x`"
    );
    assert_eq!(
        reconstruct_markdown("x", &[(0..1, TextMark::default().italic())], 0..1),
        "*x*"
    );
    assert_eq!(
        reconstruct_markdown("x", &[(0..1, TextMark::default().strikethrough())], 0..1),
        "~~x~~"
    );
    let link = TextMark::default().link(LinkMark {
        url: "https://example.com".into(),
        ..Default::default()
    });
    assert_eq!(
        reconstruct_markdown("x", &[(0..1, link)], 0..1),
        "[x](https://example.com)"
    );
}

#[test]
fn reconstruct_markdown_nested_bold_italic() {
    // A single run marked both bold and italic (as produced by `**_x_**`).
    let mark = TextMark::default().bold().italic();
    // Inner (italic) is applied first, then bold: `***x***`.
    assert_eq!(reconstruct_markdown("x", &[(0..1, mark)], 0..1), "***x***");
}

#[test]
fn source_across_styles_copies_plain_text_within_one_style() {
    // "This has **bold** text." rendered as ["This has ", "bold", " text."].
    let paragraph = || {
        paragraph_with_children(vec![
            InlineNode::new("This has ").marks(vec![(0..9, TextMark::default())]),
            InlineNode::new("bold").marks(vec![(0..4, TextMark::default().bold())]),
            InlineNode::new(" text.").marks(vec![(0..6, TextMark::default())]),
        ])
    };
    let copy = |range: Range<usize>| {
        let paragraph = paragraph();
        set_paragraph_selection(&paragraph, range);
        copy_across_styles(vec![BlockNode::Paragraph(paragraph)])
    };

    // Inside the bold run, and up to both of its boundaries.
    assert_eq!(copy(10..12), "ol\n");
    assert_eq!(copy(9..13), "bold\n");
    // Inside the plain text before it, up to the boundary.
    assert_eq!(copy(0..9), "This has \n");
    // Across the boundary, the selection takes in two styles.
    assert_eq!(copy(5..16), "has **bold** te");
    assert_eq!(copy(8..10), " **b**");
}

#[test]
fn source_across_styles_drops_the_markup_of_a_single_block() {
    let heading = BlockNode::Heading {
        level: 2,
        children: selected_paragraph("Title"),
        span: None,
    };
    assert_eq!(copy_across_styles(vec![heading]), "Title\n");

    let code = CodeBlock::from_code("let a = 1;\nlet b = 2;", Some("rust"));
    code.set_selection(0..10);
    assert_eq!(
        copy_across_styles(vec![BlockNode::CodeBlock(code)]),
        "let a = 1;\n"
    );

    let item = |text: &str| BlockNode::ListItem {
        children: vec![BlockNode::Paragraph(selected_paragraph(text))],
        spread: false,
        checked: None,
        task_marker: None,
        span: None,
    };
    let unselected_item = BlockNode::ListItem {
        children: vec![BlockNode::Paragraph(paragraph_with_children(vec![
            InlineNode::new("two"),
        ]))],
        spread: false,
        checked: None,
        task_marker: None,
        span: None,
    };
    let list = BlockNode::List {
        ordered: false,
        start: None,
        span: None,
        children: vec![item("one"), unselected_item],
    };
    assert_eq!(copy_across_styles(vec![list]), "one\n");
}

#[test]
fn source_across_styles_keeps_the_source_across_blocks() {
    let item = |text: &str| BlockNode::ListItem {
        children: vec![BlockNode::Paragraph(selected_paragraph(text))],
        spread: false,
        checked: None,
        task_marker: None,
        span: None,
    };
    let list = BlockNode::List {
        ordered: false,
        start: None,
        span: None,
        children: vec![item("one"), item("two")],
    };
    assert_eq!(copy_across_styles(vec![list]), "- one\n- two");

    assert_eq!(
        copy_across_styles(vec![
            BlockNode::Paragraph(selected_paragraph("start")),
            BlockNode::Paragraph(selected_paragraph("end")),
        ]),
        "start\n\nend"
    );
}

#[test]
fn table_data_snapshots_plain_cells_and_markdown() {
    let mut table = table_of(
        vec![
            vec![plain_cell("  Name  "), plain_cell("Age")],
            vec![plain_cell("Alice"), plain_cell("30")],
        ],
        vec![ColumnumnAlign::Left, ColumnumnAlign::Right],
    );
    table.span = Some(Span { start: 4, end: 42 });

    let data = table.table_data();
    assert_eq!(data.headers, vec!["Name", "Age"]);
    assert_eq!(data.rows, vec![vec!["Alice", "30"]]);
    assert_eq!(data.markdown, table.to_markdown());
    assert_eq!(data.span, Some(4..42));
}

#[test]
fn cloned_table_keeps_cached_table_data() {
    // Streaming appends deep-clone every block; the clone must reuse the
    // cached snapshot instead of rebuilding it.
    let table = table_of(
        vec![vec![plain_cell("Name")], vec![plain_cell("Alice")]],
        vec![ColumnumnAlign::Left],
    );
    let data = table.cached_table_data();

    #[expect(
        clippy::redundant_clone,
        reason = "This test verifies that cloning a table shares its cached snapshot"
    )]
    let cloned = table.clone();
    assert!(Arc::ptr_eq(&data, &cloned.cached_table_data()));
}

#[test]
fn test_image_node_source() {
    use gpui::{ImageFormat, ImageSource, Resource};

    fn image_node(url: &str) -> ImageNode {
        ImageNode {
            url: url.into(),
            ..Default::default()
        }
    }

    // Document-provided values stay URI-backed, including `file://` and
    // scheme-less strings, so the document never gets implicit
    // filesystem access through `Resource::Embedded`.
    fn assert_uri(url: &str) {
        match image_node(url).source() {
            ImageSource::Resource(Resource::Uri(uri)) => assert_eq!(uri.as_ref(), url),
            _ => panic!("expected Uri for {url:?}"),
        }
    }
    assert_uri("https://example.com/logo.png");
    assert_uri("http://example.com/logo.png");
    assert_uri("website/public/logo.svg");
    assert_uri("./images/a.png");
    assert_uri("../images/a.png");
    assert_uri("/absolute/path/logo.svg");
    assert_uri("file:///absolute/path/logo.svg");
    assert_uri(r"C:\images\logo.png");
    assert_uri("docs/a:b.png");
    assert_uri("data:text/plain;base64,aGVsbG8=");

    // A `data:` image is decoded once and the same decoded image is
    // handed to every render.
    let node = image_node("data:image/png;base64,iVBORw0KGgo=");
    let ImageSource::Image(first) = node.source() else {
        panic!("expected an embedded image");
    };
    assert_eq!(first.format(), ImageFormat::Png);
    assert_eq!(first.bytes(), b"\x89PNG\r\n\x1a\n");
    let ImageSource::Image(second) = node.source() else {
        panic!("expected an embedded image");
    };
    assert!(Arc::ptr_eq(&first, &second));
}

#[test]
fn only_carried_images_load_unless_the_app_allows_more() {
    use gpui::{ImageSource, Resource};

    fn source(url: &str, remote_images: bool) -> ImageSource {
        let cx = NodeContext {
            remote_images,
            ..Default::default()
        };
        cx.image_source(&ImageNode {
            url: url.into(),
            ..Default::default()
        })
    }

    for url in [
        "https://example.invalid/a.png",
        "file:///etc/hosts",
        "./images/a.png",
    ] {
        assert!(
            matches!(source(url, false), ImageSource::Custom(_)),
            "{url} is not loaded by default"
        );
        assert!(
            matches!(source(url, true), ImageSource::Resource(Resource::Uri(_))),
            "{url} loads when the app allows it"
        );
    }
    assert!(matches!(
        source("data:image/png;base64,iVBORw0KGgo=", false),
        ImageSource::Image(_)
    ));
}

/// Every mark round-trips, including the two Markdown has no plain syntax
/// for.
#[test]
fn marks_round_trip_through_reconstruction() {
    let wrap = |mark: TextMark| reconstruct_markdown("x", &[(0..1, mark)], 0..1);

    assert_eq!(wrap(TextMark::default().bold()), "**x**");
    assert_eq!(wrap(TextMark::default().italic()), "*x*");
    assert_eq!(wrap(TextMark::default().code()), "`x`");
    assert_eq!(wrap(TextMark::default().strikethrough()), "~~x~~");
    assert_eq!(
        wrap(TextMark::default().highlight(gpui::rgb(0xfef08a).into())),
        "==x=="
    );
    // No Markdown syntax for underline, so it keeps the tag it came from.
    assert_eq!(wrap(TextMark::default().underline()), "<u>x</u>");

    // A link keeps its title, which Markdown carries after the URL.
    assert_eq!(
        wrap(TextMark::default().link(LinkMark {
            url: "https://example.com".into(),
            title: Some("Tip".into()),
            ..Default::default()
        })),
        "[x](https://example.com \"Tip\")"
    );
}

#[test]
fn code_block_equality_includes_code_content() {
    let first = CodeBlock::new("let value = 1;".into(), Some("rust".into()), None::<Span>);
    let second = CodeBlock::new("let value = 2;".into(), Some("rust".into()), None::<Span>);

    assert_ne!(first, second);
}
