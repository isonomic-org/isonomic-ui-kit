use super::*;

#[gpui::test]
fn render_local_foregrounds_keep_reused_leaf_geometry(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let out = Geometries::default();
    let (host, vcx) = cx.add_window_view({
        let out = out.clone();
        move |_, cx| {
            let mut mixed = plain("a中😀").with_leaf_key(2);
            mixed.push(atom());
            mixed.push(InlineNode::new("tail"));
            Host {
                blocks: vec![
                    BlockNode::Paragraph(plain("a中😀").with_leaf_key(1)),
                    BlockNode::Paragraph(mixed),
                ],
                extensions: atom_plugin(),
                decorations: HashMap::new(),
                out,
                width: px(300.),
                sink: None,
                render_context: Some(
                    RenderContext::from_app(cx)
                        .with_foreground_ranges(1, vec![(0..8, gpui::red())])
                        .with_foreground_ranges(2, vec![(0..15, gpui::red())]),
                ),
            }
        }
    });
    settle(vcx);
    let before = out.borrow().clone();
    for color in [Some(gpui::blue()), None] {
        host.update(vcx, |host, cx| {
            let ranges: Vec<_> = color.map(|color| (0..15, color)).into_iter().collect();
            host.render_context = Some(
                RenderContext::from_app(cx)
                    .with_foreground_ranges(1, vec![(0..15, gpui::red())])
                    .with_foreground_ranges(1, ranges.clone())
                    .with_foreground_ranges(2, ranges.clone()),
            );
            assert_eq!(
                host.render_context
                    .as_ref()
                    .unwrap()
                    .node
                    .foregrounds
                    .as_ref()
                    .unwrap()[&1],
                ranges
            );
            cx.notify();
        });
        settle(vcx);
        let after = out.borrow();
        for key in [1, 2] {
            assert_eq!(after[&key].bounds(), before[&key].bounds());
            assert_eq!(after[&key].len(), before[&key].len());
            for at in [0, 1, 4, 8] {
                assert_eq!(
                    after[&key].position_for_index(at),
                    before[&key].position_for_index(at)
                );
            }
        }
    }
}

#[gpui::test]
fn keyed_leaves_report_geometry_and_unkeyed_leaves_do_not(cx: &mut TestAppContext) {
    let blocks = vec![
        BlockNode::Heading {
            level: 1,
            children: plain("Title").with_leaf_key(1),
            span: None,
        },
        BlockNode::Paragraph(plain("first").with_leaf_key(2)),
        BlockNode::Paragraph(plain("not an editor leaf")),
        BlockNode::CodeBlock(
            CodeBlock::new("let x = 1;".into(), Some("rust".into()), None::<Span>).with_leaf_key(3),
        ),
        BlockNode::Table(Table::new(
            vec![
                vec![plain("a").with_leaf_key(4), plain("b").with_leaf_key(5)],
                vec![plain("c").with_leaf_key(6), plain("d").with_leaf_key(7)],
            ],
            vec![ColumnAlign::None, ColumnAlign::Right],
        )),
        BlockNode::List {
            children: vec![BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(plain("item").with_leaf_key(8))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            }],
            ordered: false,
            start: None,
            span: None,
        },
    ];
    let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(300.));
    let mut keys: Vec<u64> = geometries.keys().copied().collect();
    keys.sort_unstable();
    assert_eq!(keys, (1..=8).collect::<Vec<_>>());
    for key in [1, 2, 3, 8] {
        assert!(geometries[&key].bounds().size.height > px(0.), "leaf {key}");
    }
    assert_eq!(geometries[&1].len(), "Title".len());
    assert_eq!(geometries[&3].len(), "let x = 1;".len());
    // Document order is top to bottom.
    let top = |key: u64| geometries[&key].bounds().top();
    assert!(top(1) < top(2) && top(2) < top(3) && top(3) < top(4) && top(7) < top(8));
    // Cells of one row share a line; the second column sits to the right.
    assert_eq!(top(4), top(5));
    assert!(geometries[&5].bounds().left() > geometries[&4].bounds().right() - px(1.));
}

#[gpui::test]
fn atom_decorations_are_painted_for_custom_nodes_and_images(cx: &mut TestAppContext) {
    let color: Hsla = rgba(0x12345680).into();
    let mut custom = Paragraph::default();
    custom.push(atom());
    let mut image = Paragraph::default();
    image.push(InlineNode::image(ImageNode {
        url: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'/>".into(),
        width: Some(px(20.).into()), height: Some(px(20.).into()),
        ..Default::default()
    }));
    let blocks = vec![
        BlockNode::Paragraph(custom.with_leaf_key(1)),
        BlockNode::Paragraph(image.with_leaf_key(2)),
    ];
    let decorations = HashMap::from([
        (1, vec![(0..3, color), (1..1, color)]),
        (2, vec![(0..3, color), (3..6, color)]),
    ]);
    let (_, painted) =
        draw_and_inspect(cx, blocks, decorations, atom_plugin(), px(300.), |window| {
            let background: gpui::Background = color.into();
            window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.background == background)
                .count()
        });
    assert_eq!(
        painted, 2,
        "one overlay per atom; empty and adjacent ranges paint nothing"
    );
}

#[gpui::test]
fn empty_keyed_leaf_has_a_line_box_and_empty_unkeyed_leaf_stays_empty(cx: &mut TestAppContext) {
    let blocks = vec![
        BlockNode::Paragraph(Paragraph::default()),
        BlockNode::Paragraph(Paragraph::default().with_leaf_key(9)),
    ];
    let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(300.));
    assert_eq!(geometries.len(), 1);
    let leaf = &geometries[&9];
    assert!(leaf.is_empty());
    assert!(leaf.bounds().size.height > px(0.));
    assert_eq!(leaf.position_for_index(0).x, leaf.bounds().left());
    assert_eq!(
        leaf.index_for_position(point(px(50.), leaf.bounds().top())),
        0
    );
}

impl EditorSink for Recorder {
    fn report(&self, _: u64, _: &AlignedLayout) {}
    fn begin_pieces(&self, _: u64) {}
    fn report_text_piece(&self, _: u64, _: usize, _: &AlignedLayout) {}
    fn report_box_piece(&self, _: u64, _: Range<usize>, _: Bounds<Pixels>) {}
    fn report_empty_piece(&self, _: u64, _: usize, _: Bounds<Pixels>) {}
    fn backgrounds(&self, key: u64) -> Vec<(Range<usize>, Hsla)> {
        self.asked.borrow_mut().push(key);
        vec![(0..1, rgb(0xff0000).into())]
    }
}

#[gpui::test]
fn decorations_are_requested_per_keyed_leaf(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let recorder = Rc::new(Recorder::default());
    let mut mixed = Paragraph::default();
    mixed.push(InlineNode::new("ab"));
    mixed.push(atom());
    let blocks = vec![
        BlockNode::Paragraph(plain("one").with_leaf_key(1)),
        BlockNode::Paragraph(plain("unkeyed")),
        BlockNode::Paragraph(mixed.with_leaf_key(2)),
    ];
    let (_, vcx) = cx.add_window_view({
        let sink: Rc<dyn EditorSink> = recorder.clone();
        move |_, _| Host {
            blocks,
            extensions: atom_plugin(),
            decorations: HashMap::new(),
            out: Geometries::default(),
            width: px(300.),
            sink: Some(sink),
            render_context: None,
        }
    });
    settle(vcx);
    let asked = recorder.asked.borrow();
    assert!(asked.contains(&1) && asked.contains(&2), "{asked:?}");
    assert!(asked.iter().all(|key| *key == 1 || *key == 2), "{asked:?}");
}

#[test]
fn parse_markdown_reads_what_an_editor_round_trips() {
    let source = "```rust title=\"x\"\nfn main() {}\n```\n\n\
                      | a | b | c | d |\n|---|:--|:-:|--:|\n| 1 | 2 | 3 | 4 |\n\n\
                      [ref]: https://example.com \"Title\"\n";
    let blocks = parse_markdown(source, Default::default()).unwrap();
    let code = blocks
        .iter()
        .find_map(|block| match block {
            BlockNode::CodeBlock(code) => Some(code),
            _ => None,
        })
        .expect("code block");
    assert_eq!(code.lang().as_deref(), Some("rust"));
    assert_eq!(code.meta().as_deref(), Some("title=\"x\""));
    let table = blocks
        .iter()
        .find_map(|block| match block {
            BlockNode::Table(table) => Some(table),
            _ => None,
        })
        .expect("table");
    assert_eq!(
        table.column_aligns(),
        [
            ColumnAlign::None,
            ColumnAlign::Left,
            ColumnAlign::Center,
            ColumnAlign::Right
        ]
    );
    let cells: Vec<Vec<String>> = table
        .rows()
        .map(|row| {
            row.map(|cell| cell.children().iter().map(|c| c.text()).collect())
                .collect()
        })
        .collect();
    assert_eq!(cells, [["a", "b", "c", "d"], ["1", "2", "3", "4"]]);
    assert!(blocks.iter().any(|block| matches!(
        block,
        BlockNode::Definition { identifier, .. } if identifier.as_ref() == "ref"
    )));
    assert!(
        blocks
            .iter()
            .all(|block| block.span().is_some() || matches!(block, BlockNode::Unknown))
    );
}

#[test]
fn parse_markdown_matches_text_view_parse() {
    let source = "# Title\n\nSome **bold** and `code` and ==mark==.\n\n- one\n- two\n";
    let mut cx = NodeContext::default();
    let expected = markdown::parse(source, &mut cx).unwrap();
    let blocks = parse_markdown(source, Default::default()).unwrap();
    assert_eq!(blocks, *expected.blocks);
}

#[test]
fn right_to_left_carets_and_clicks_round_trip() {
    for (text, cuts) in [
        ("אבג abc דהו", vec![]),
        ("abc אבג def", vec!["abc ".len()]),
        ("مَرْحَبًا 12 بالعالم", vec!["مَرْحَبًا ".len()]),
    ] {
        let leaf = shaped_leaf(text, &cuts, point(px(100.), px(50.)));
        let mut offsets: Vec<usize> = text.grapheme_indices(true).map(|(i, _)| i).collect();
        offsets.push(text.len());
        for index in offsets {
            for caret in [Caret::new(index), Caret::upstream(index)] {
                let at = leaf.position_for_caret(caret);
                let back = leaf.caret_for_position(at + point(px(0.), px(5.)));
                assert_eq!(
                    leaf.position_for_caret(back),
                    at,
                    "{text:?}: {caret:?} came back as {back:?}"
                );
                assert_eq!(
                    leaf.index_for_position(at + point(px(0.), px(5.))),
                    back.index
                );
            }
        }
        // A Hebrew or Arabic start is drawn at the right of its row.
        if !text.starts_with('a') {
            let start = leaf.position_for_index(0);
            assert!(start.x > px(100.) + px(30.), "{text:?} starts at {start:?}");
        }
    }
}
