use super::*;

#[test]
fn block_plugin_selection_copies_both_formats_and_clears_synchronously() {
    let source = "$$\nx\n$$";
    let mut node = MarkdownNode::new("math", ()).text("x").markdown(source);
    node.set_span(Some(Span {
        start: 0,
        end: source.len(),
    }));
    let state = BlockState::default();
    let same_content = BlockNode::Custom {
        node: node.clone(),
        state: BlockState::default(),
    };
    let block = BlockNode::Custom {
        node,
        state: state.clone(),
    };
    let document = crate::text::document::ParsedDocument {
        source: source.into(),
        blocks: Arc::new(vec![block.clone()]),
    };
    assert!(!block.has_selection());
    state.set_selection(Some(BlockSelection::Full));
    // Runtime selection does not affect parsed content equality.
    assert_eq!(block, same_content);
    for blocks in [None, Some(0..=0)] {
        assert_eq!(
            document.selected_text(SelectionFormat::Plain, blocks.clone()),
            "x\n"
        );
        assert_eq!(
            document.selected_text(SelectionFormat::Source, blocks),
            source
        );
    }
    assert_eq!(document.selected_source_range(), Some(0..source.len()));

    // A clone shares the retained state, including clearing before repaint.
    block.clear_selection();
    assert!(!document.blocks[0].has_selection());
    assert_eq!(
        document.selected_text(SelectionFormat::Plain, Some(0..=0)),
        ""
    );
    assert_eq!(document.selected_source_range(), None);
}

#[test]
fn selected_inline_objects_coalesce_surrounding_emphasis() {
    for (object_mark, expected) in [
        (TextMark::default().italic(), "*fore $x$ aft*"),
        (TextMark::default().italic().bold(), "*fore **$x$** aft*"),
    ] {
        let italic = TextMark::default().italic();
        let before = InlineNode::new("before ").marks(vec![(0..7, italic.clone())]);
        let formula = InlineNode::custom(MarkdownNode::new("math", ()).text("x").markdown("$x$"))
            .marks(vec![(0..1, object_mark)]);
        let after = InlineNode::new(" after").marks(vec![(0..6, italic)]);
        {
            let mut state = formula.state.lock().unwrap();
            state.text = "before ".into();
            state.selection = Some((2..7).into());
        }
        *formula.custom_selection.lock().unwrap() = true;
        let paragraph = Paragraph {
            children: vec![before, formula, after],
            ..Default::default()
        };
        {
            let mut state = paragraph.state.lock().unwrap();
            state.text = " after".into();
            state.selection = Some((0..4).into());
        }
        assert_eq!(paragraph.selected_source(), expected);
    }
}

#[test]
fn selected_inline_object_interleaves_runs_and_preserves_enclosing_mark() {
    let before = InlineNode::new("中文 ");
    let formula = InlineNode::custom(MarkdownNode::new("math", ()).text("x²").markdown("$x^2$"))
        .marks(vec![(0..3, TextMark::default().bold())]);
    let after = InlineNode::new(" English");
    {
        let mut preceding = formula.state.lock().unwrap();
        preceding.text = "中文 ".into();
        preceding.selection = Some((3..7).into());
    }
    *formula.custom_selection.lock().unwrap() = true;
    let paragraph = Paragraph {
        children: vec![before, formula, after],
        ..Default::default()
    };
    {
        let mut trailing = paragraph.state.lock().unwrap();
        trailing.text = " English".into();
        trailing.selection = Some((0..4).into());
    }
    assert_eq!(paragraph.selected_text(), "文 x² Eng");
    assert_eq!(paragraph.selected_source(), "文 **$x^2$** Eng");
}

#[test]
fn paragraph_selected_source_maps_partial_selection_across_runs() {
    // "This has **bold** text." rendered as ["This has ", "bold", " text."].
    let children = vec![
        InlineNode::new("This has ").marks(vec![(0..9, TextMark::default())]),
        InlineNode::new("bold").marks(vec![(0..4, TextMark::default().bold())]),
        InlineNode::new(" text.").marks(vec![(0..6, TextMark::default())]),
    ];
    let paragraph = paragraph_with_children(children);

    // Select the whole paragraph: "This has bold text." -> source with **.
    set_paragraph_selection(&paragraph, 0..(9 + 4 + 6));
    assert_eq!(paragraph.selected_source(), "This has **bold** text.");

    // Select only across the boundary "has **bold** te".
    // Rendered offsets: "has " starts at 5, "bold" at 9..13, " te" 13..16.
    set_paragraph_selection(&paragraph, 5..16);
    assert_eq!(paragraph.selected_source(), "has **bold** te");

    // Select entirely inside the bold run -> still wrapped.
    set_paragraph_selection(&paragraph, 10..12);
    assert_eq!(paragraph.selected_source(), "**ol**");
}

#[test]
fn paragraph_selected_source_matches_text_when_no_marks() {
    let children = vec![InlineNode::new("plain words").marks(vec![(0..11, TextMark::default())])];
    let paragraph = paragraph_with_children(children);
    set_paragraph_selection(&paragraph, 0..11);
    assert_eq!(paragraph.selected_source(), "plain words");
    assert_eq!(paragraph.selected_text(), "plain words");
}

#[test]
fn source_across_styles_drops_the_url_of_a_link_selected_alone() {
    let link = TextMark::default().link(LinkMark {
        url: "https://example.com".into(),
        ..Default::default()
    });
    let paragraph = paragraph_with_children(vec![
        InlineNode::new("see ").marks(vec![(0..4, TextMark::default())]),
        InlineNode::new("the docs").marks(vec![(0..8, link)]),
    ]);

    set_paragraph_selection(&paragraph, 4..12);
    assert_eq!(
        copy_across_styles(vec![BlockNode::Paragraph(paragraph.clone())]),
        "the docs\n"
    );

    set_paragraph_selection(&paragraph, 0..12);
    assert_eq!(
        copy_across_styles(vec![BlockNode::Paragraph(paragraph)]),
        "see [the docs](https://example.com)"
    );
}

#[test]
fn heading_selected_source_prefixes_hashes() {
    let heading = BlockNode::Heading {
        level: 2,
        children: selected_paragraph("Title"),
        span: None,
    };
    assert_eq!(heading.selected_text(SelectionFormat::Source), "## Title\n");
    // Rendered text keeps no marker.
    assert_eq!(heading.selected_text(SelectionFormat::Plain), "Title\n");
}

#[test]
fn unordered_list_selected_source_prefixes_dash() {
    let list = BlockNode::List {
        ordered: false,
        start: None,
        span: None,
        children: vec![
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("one"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("two"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
        ],
    };
    assert_eq!(
        list.selected_text(SelectionFormat::Source),
        "- one\n- two\n"
    );
}

#[test]
fn ordered_list_selected_source_preserves_start() {
    let list = BlockNode::List {
        ordered: true,
        start: Some(3),
        span: None,
        children: vec![
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("three"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("four"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
        ],
    };
    assert_eq!(list.to_markdown(), "3. three\n4. four");
    assert_eq!(
        list.selected_text(SelectionFormat::Source),
        "3. three\n4. four\n"
    );
}

#[test]
fn ordered_list_selected_source_preserves_nested_starts_and_continuations() {
    let nested = BlockNode::List {
        ordered: true,
        start: Some(4),
        span: None,
        children: vec![
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("nested"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("again"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
        ],
    };
    let nested_list = BlockNode::List {
        ordered: true,
        start: Some(3),
        span: None,
        children: vec![
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("three")), nested],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("four"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
        ],
    };
    assert_eq!(
        nested_list.selected_text(SelectionFormat::Source),
        "3. three\n   4. nested\n   5. again\n4. four\n"
    );

    let loose_list = BlockNode::List {
        ordered: true,
        start: Some(3),
        span: None,
        children: vec![
            BlockNode::ListItem {
                children: vec![
                    BlockNode::Paragraph(selected_paragraph("loose")),
                    BlockNode::Paragraph(selected_paragraph("continuation")),
                ],
                spread: true,
                checked: None,
                task_marker: None,
                span: None,
            },
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("four"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
        ],
    };
    assert_eq!(
        loose_list.selected_text(SelectionFormat::Source),
        "3. loose\n   continuation\n4. four\n"
    );
}

#[test]
fn nested_list_selected_source_indents_sublists() {
    // - one
    //   - nested
    // - two
    let nested = BlockNode::List {
        ordered: false,
        start: None,
        span: None,
        children: vec![BlockNode::ListItem {
            children: vec![BlockNode::Paragraph(selected_paragraph("nested"))],
            spread: false,
            checked: None,
            task_marker: None,
            span: None,
        }],
    };
    let list = BlockNode::List {
        ordered: false,
        start: None,
        span: None,
        children: vec![
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("one")), nested],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("two"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            },
        ],
    };
    assert_eq!(
        list.selected_text(SelectionFormat::Source),
        "- one\n  - nested\n- two\n"
    );
}

#[test]
fn task_list_selected_source_restores_checkboxes() {
    let list = BlockNode::List {
        ordered: false,
        start: None,
        span: None,
        children: vec![
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("done"))],
                spread: false,
                checked: Some(true),
                task_marker: None,
                span: None,
            },
            BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("todo"))],
                spread: false,
                checked: Some(false),
                task_marker: None,
                span: None,
            },
        ],
    };
    assert_eq!(
        list.selected_text(SelectionFormat::Source),
        "- [x] done\n- [ ] todo\n"
    );
}

#[test]
fn blockquote_selected_source_prefixes_gt() {
    let quote = BlockNode::Blockquote {
        span: None,
        children: vec![BlockNode::Paragraph(selected_paragraph("quoted text"))],
    };
    assert_eq!(
        quote.selected_text(SelectionFormat::Source),
        "> quoted text\n"
    );
}

#[test]
fn table_selected_source_pipes_cells_with_alignment_row() {
    let cell = |text: &str| TableCell {
        children: selected_paragraph(text),
        width: None,
    };
    let table = Table {
        children: vec![
            TableRow {
                children: vec![cell("Name"), cell("Age")],
            },
            TableRow {
                children: vec![cell("Alice"), cell("30")],
            },
        ],
        column_aligns: vec![ColumnumnAlign::Left, ColumnumnAlign::Right],
        span: None,
        table_data_cache: TableDataCache::default(),
        column_widths_cache: TableColumnWidthsCache::default(),
    };
    let block = BlockNode::Table(table);
    assert_eq!(
        block.selected_text(SelectionFormat::Source),
        "| Name | Age |\n| :-- | --: |\n| Alice | 30 |\n"
    );
}

/// A drag that starts in a table cell stays in it, so the copy is the
/// cell's text alone: no pipes, no delimiter row, no other cells or rows.
#[test]
fn a_selection_in_one_table_cell_copies_only_that_cell() {
    let table = table_of(
        vec![
            vec![plain_cell("Name"), plain_cell("Age")],
            vec![
                TableCell {
                    children: selected_paragraph("Alice"),
                    width: None,
                },
                plain_cell("30"),
            ],
        ],
        vec![ColumnumnAlign::Left, ColumnumnAlign::Right],
    );
    let block = BlockNode::Table(table);
    assert_eq!(block.selected_text(SelectionFormat::Plain).trim(), "Alice");
    assert_eq!(block.selected_text(SelectionFormat::Source), "Alice\n");
}

/// A block the selection covers whole comes straight from the source, so it
/// keeps what the author wrote instead of a normalized reconstruction.
#[test]
fn document_selected_source_slices_covered_blocks_from_the_source() {
    use crate::text::document::ParsedDocument;

    // `_italic_`, the `3.` start and the column padding all survive only
    // because the block is copied, not rebuilt.
    let source = "start\n\n3. _one_\n4. two\n\n---\n\nend";
    let list = "3. _one_\n4. two";
    let list_start = source.find(list).unwrap();
    let rule_start = source.find("---").unwrap();

    let document = ParsedDocument {
        source: source.into(),
        blocks: vec![
            BlockNode::Paragraph(selected_paragraph("start")),
            BlockNode::List {
                ordered: true,
                start: Some(3),
                children: vec![],
                span: Some(Span {
                    start: list_start,
                    end: list_start + list.len(),
                }),
            },
            BlockNode::HorizontalRule {
                span: Some(Span {
                    start: rule_start,
                    end: rule_start + 3,
                }),
            },
            BlockNode::Paragraph(selected_paragraph("end")),
        ]
        .into(),
    };

    assert_eq!(
        document.selected_text(SelectionFormat::Source, None),
        "start\n\n3. _one_\n4. two\n\n---\n\nend"
    );
}
