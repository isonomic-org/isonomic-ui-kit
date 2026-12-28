use super::*;

fn cached_column_widths(table: &Table) -> Arc<TableColumnWidths> {
    table.column_widths_cache.0.lock().unwrap().clone().unwrap()
}

/// Build a paragraph whose combined `state.text` is the concatenation of
/// its children (mirroring `Paragraph::render`), then set the paragraph
/// selection so `selected_source` can be exercised without a real paint.
fn paragraph_with_children(children: Vec<InlineNode>) -> Paragraph {
    let combined: String = children.iter().map(|c| c.text.to_string()).collect();
    let paragraph = Paragraph {
        span: None,
        children,
        link_refs: HashMap::new(),
        align: None,
        direction: None,
        state: Arc::new(Mutex::new(InlineState::default())),
        render_cache: ParagraphRenderCache::default(),
    };
    if let Ok(mut state) = paragraph.state.lock() {
        state.set_text(combined.into());
    }
    paragraph
}

fn set_paragraph_selection(paragraph: &Paragraph, range: Range<usize>) {
    if let Ok(mut state) = paragraph.state.lock() {
        state.selection = Some(range.into());
    }
}

/// Copy `blocks` the way a view in [`SelectionFormat::SourceAcrossStyles`]
/// does, with every block painted.
fn copy_across_styles(blocks: Vec<BlockNode>) -> String {
    let document = crate::text::document::ParsedDocument {
        blocks: blocks.into(),
        ..Default::default()
    };
    document.selected_text(SelectionFormat::SourceAcrossStyles, None)
}

fn selected_paragraph(text: &str) -> Paragraph {
    let len = text.len();
    let paragraph = paragraph_with_children(vec![
        InlineNode::new(text).marks(vec![(0..len, TextMark::default())]),
    ]);
    set_paragraph_selection(&paragraph, 0..len);
    paragraph
}

/// A cell holding plain text, as `Table::to_markdown` and
/// `Table::table_data` see it (neither needs a selection).
fn plain_cell(text: &str) -> TableCell {
    TableCell {
        children: Paragraph::new(text.to_string()),
        width: None,
    }
}

fn table_of(rows: Vec<Vec<TableCell>>, column_aligns: Vec<ColumnumnAlign>) -> Table {
    Table {
        children: rows
            .into_iter()
            .map(|children| TableRow { children })
            .collect(),
        column_aligns,
        span: None,
        table_data_cache: TableDataCache::default(),
        column_widths_cache: TableColumnWidthsCache::default(),
    }
}

fn image_paragraph(alt: &str, url: &str) -> Paragraph {
    let image = ImageNode {
        url: url.into(),
        alt: Some(alt.into()),
        ..Default::default()
    };
    Paragraph {
        span: None,
        children: vec![InlineNode::image(image)],
        link_refs: HashMap::new(),
        align: None,
        direction: None,
        state: Arc::new(Mutex::new(InlineState::default())),
        render_cache: ParagraphRenderCache::default(),
    }
}

fn selected_code_block(code: &str, lang: Option<&str>) -> BlockNode {
    let block = CodeBlock::new(
        code.to_string().into(),
        lang.map(|l| l.to_string().into()),
        None::<Span>,
    );
    if let Ok(mut state) = block.state.lock() {
        let len = state.text.len();
        state.selection = Some((0..len).into());
    }
    BlockNode::CodeBlock(block)
}

mod cases;
mod editing;
mod highlight;
mod layout;
mod layout_2;
mod selection;
