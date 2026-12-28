use super::*;

/// Table columns are sized from shaped text, so a column of inline code
/// has to be measured in the code family. Measured in the body font, the
/// wide-mono test font makes `col_w` come out at half the rendered width.
#[test]
fn table_column_of_inline_code_cells_fits_the_mono_width() {
    use crate::text::inline::test_fonts::{MONO, WideMonoTextSystem};
    use gpui::{Empty, TestApp};

    let code = "method_name()";
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::new(code).marks(vec![(0..code.len(), TextMark::default().code())]));
    let table = Table {
        children: vec![TableRow {
            children: vec![TableCell {
                children: paragraph,
                width: None,
            }],
        }],
        column_aligns: vec![],
        span: None,
        table_data_cache: TableDataCache::default(),
        column_widths_cache: TableColumnWidthsCache::default(),
    };
    let node_cx = NodeContext::default();

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);
    let (col_w, font_size) = window.update(|_, window, cx| {
        let mut theme = crate::Theme::default();
        theme.tokens.typography.mono = MONO.into();
        cx.set_global(theme);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        (
            measure_table_columns(&table, 1, &node_cx, window, cx),
            font_size,
        )
    });

    let mono_w = f32::from(WideMonoTextSystem::width_of(code, MONO, font_size * 0.875));
    assert!(
        (col_w[0] - (mono_w + CELL_PAD_PX + crate::text::inline_flow::INLINE_CODE_PADDING * 2.))
            .abs()
            < 0.01,
        "col_w {} must fit the mono width {} plus padding {}",
        col_w[0],
        mono_w,
        CELL_PAD_PX
    );
}

/// A column must fit the images in its cells, as a browser's column fits
/// its `<img>`: an image adds no text, so its cell is measured again
/// outside the cache, where its explicit size counts. Measured at a
/// fixed 100x50 so the test needs no image to load.
#[test]
fn table_column_of_an_image_cell_fits_the_image_width() {
    use crate::text::inline::test_draw::in_prepaint;
    use crate::text::inline::test_fonts::{BODY, WideMonoTextSystem};
    use gpui::{Refineable as _, TestApp, TextStyle};

    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::image(ImageNode {
        url: "https://example.com/photo.png".into(),
        width: Some(px(100.).into()),
        height: Some(px(50.).into()),
        ..Default::default()
    }));
    let table = Table {
        children: vec![TableRow {
            children: vec![TableCell {
                children: paragraph,
                width: None,
            }],
        }],
        column_aligns: vec![],
        span: None,
        table_data_cache: TableDataCache::default(),
        column_widths_cache: TableColumnWidthsCache::default(),
    };
    let node_cx = NodeContext::default();

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: px(20.).into(),
            ..Default::default()
        };
        window.with_text_style(Some(style.subtract(&Default::default())), |window| {
            assert_eq!(
                measure_table_columns(&table, 1, &node_cx, window, cx),
                vec![100. + CELL_PAD_PX]
            );
        });
    });
}

#[test]
fn reconstruct_markdown_wraps_marked_runs() {
    // "bold" fully covered by a bold mark.
    let marks = vec![(0..4, TextMark::default().bold())];
    assert_eq!(reconstruct_markdown("bold", &marks, 0..4), "**bold**");
    // Partial selection inside the bold run still wraps the slice.
    assert_eq!(reconstruct_markdown("bold", &marks, 1..3), "**ol**");
}

#[test]
fn source_across_styles_keeps_the_source_of_an_inline_object() {
    let formula = InlineNode::custom(MarkdownNode::new("math", ()).text("x").markdown("$x$"));
    *formula.custom_selection.lock().unwrap() = true;
    let paragraph = Paragraph {
        children: vec![formula],
        ..Default::default()
    };
    assert_eq!(
        copy_across_styles(vec![BlockNode::Paragraph(paragraph)]),
        "$x$"
    );
}

#[test]
fn table_to_markdown_pipes_cells_with_alignment_row() {
    let table = table_of(
        vec![
            vec![plain_cell("Name"), plain_cell("Age"), plain_cell("Score")],
            vec![plain_cell("Alice"), plain_cell("30"), plain_cell("9.5")],
        ],
        vec![
            ColumnumnAlign::Left,
            ColumnumnAlign::Center,
            ColumnumnAlign::Right,
        ],
    );

    assert_eq!(
        table.to_markdown(),
        "| Name | Age | Score |\n| :-- | :-: | --: |\n| Alice | 30 | 9.5 |"
    );
    // The block arm delegates to it.
    assert_eq!(
        BlockNode::Table(table.clone()).to_markdown(),
        table.to_markdown()
    );
}

#[test]
fn table_to_markdown_keeps_outer_pipes_for_a_single_column() {
    let table = table_of(
        vec![vec![plain_cell("Symbol")], vec![plain_cell("TSLA.US")]],
        vec![ColumnumnAlign::Left],
    );

    assert_eq!(table.to_markdown(), "| Symbol |\n| :-- |\n| TSLA.US |");
}

#[test]
fn table_to_markdown_escapes_pipes_and_keeps_inline_marks() {
    let bold = TableCell {
        children: paragraph_with_children(vec![
            InlineNode::new("bold").marks(vec![(0..4, TextMark::default().bold())]),
        ]),
        width: None,
    };
    let table = table_of(
        vec![
            vec![plain_cell("a | b"), plain_cell("plain")],
            vec![plain_cell("c"), bold],
        ],
        vec![ColumnumnAlign::Left, ColumnumnAlign::Left],
    );

    assert_eq!(
        table.to_markdown(),
        "| a \\| b | plain |\n| :-- | :-- |\n| c | **bold** |"
    );
}

#[test]
fn table_data_handles_tables_without_rows() {
    // Header only: still a valid table, with no data rows.
    let header_only = table_of(
        vec![vec![plain_cell("Name"), plain_cell("Age")]],
        vec![ColumnumnAlign::Left, ColumnumnAlign::Left],
    );
    let data = header_only.table_data();
    assert_eq!(data.headers, vec!["Name", "Age"]);
    assert!(data.rows.is_empty());
    assert_eq!(data.markdown, "| Name | Age |\n| :-- | :-- |");

    // No rows at all (a table still streaming in): an empty snapshot.
    assert_eq!(Table::default().table_data(), TableData::default());
}

/// Images with nothing between them share a line, as a browser draws
/// `<img>` inline; the plain image path stacked them one per row.
#[test]
fn a_paragraph_of_several_images_is_an_inline_flow() {
    use crate::text::format::markdown;

    let mut node_cx = NodeContext::default();
    for (source, expected) in [
        ("![a](a.png)", false),
        ("![a](a.png)![b](b.png)", true),
        (
            "[![a](a.png)](https://a.com)[![b](b.png)](https://b.com)",
            true,
        ),
        ("![a](a.png) ![b](b.png)", true),
    ] {
        let document = markdown::parse(source, &mut node_cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected a paragraph for {source}");
        };
        assert_eq!(paragraph.should_render_inline_flow(), expected, "{source}");
    }
}
