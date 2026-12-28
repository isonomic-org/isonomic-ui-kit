use super::*;

pub(super) fn custom_block_selection(
    bounds: Bounds<Pixels>,
    start: Point<Pixels>,
    end: Point<Pixels>,
) -> Option<BlockSelection> {
    if bounds.size.width <= Pixels::ZERO
        || bounds.size.height <= Pixels::ZERO
        || bounds.bottom() <= start.y.min(end.y)
        || bounds.top() > start.y.max(end.y)
    {
        return None;
    }
    Some(if custom_block_is_selected(bounds, start, end) {
        BlockSelection::Full
    } else {
        BlockSelection::Empty
    })
}

/// A block is atomic: the selection takes it whole once it crosses the block's
/// edge, and never from a gesture that stays inside it. A press and release
/// within one block is a click on its content — often an interactive card —
/// and the pointer commonly travels a few pixels during a quick click, so
/// counting that travel as a drag would paint the whole block as selected.
pub(super) fn custom_block_is_selected(
    bounds: Bounds<Pixels>,
    start: Point<Pixels>,
    end: Point<Pixels>,
) -> bool {
    let (start_inside, end_inside) = (bounds.contains(&start), bounds.contains(&end));
    start != end
        && !(start_inside && end_inside)
        && (start_inside
            || end_inside
            || point_in_text_selection(
                bounds.origin,
                bounds.size.width,
                start,
                end,
                bounds.size.height,
            ))
}

/// The source of an image that is not loaded: it fails at once, so the
/// image takes no room and nothing is fetched.
pub(super) fn blocked_image() -> ImageSource {
    ImageSource::Custom(Arc::new(|_, _| {
        Some(Err(gpui::ImageCacheError::Other(Arc::new(
            anyhow::anyhow!("images at an address are not loaded; see TextView::remote_images"),
        ))))
    }))
}

/// The Markdown source for an inline image, e.g. `![alt](url "title")`.
pub(super) fn image_markdown(image: &ImageNode) -> String {
    let alt = image.alt.clone().unwrap_or_default();
    let title = image
        .title
        .clone()
        .map_or(String::new(), |title| format!(" \"{}\"", title));
    format!("![{}]({}{})", alt, image.url, title)
}

/// Reconstruct the Markdown source for the `selection` sub-range of a text run
/// carrying `marks`.
///
/// `selection` is a byte range into `text`. For each mark that overlaps the
/// selection, the overlapping slice is wrapped in the mark's Markdown syntax
/// (see [`wrap_with_mark`]); slices not covered by any mark are emitted
/// verbatim. This lets a rendered-offset selection be copied back as Markdown
/// source (e.g. selecting inside a `**bold**` run yields `**bold**`).
#[cfg(test)]
pub(crate) fn reconstruct_markdown(
    text: &str,
    marks: &[(Range<usize>, TextMark)],
    selection: Range<usize>,
) -> String {
    let mut source = MarkdownSource::default();
    source.push_text(text, marks, selection);
    source.finish()
}

/// Reconstruct the Markdown source of the selected cells of `table`.
///
/// Cells emit their own selected source; rows are piped (`| a | b |`) and the
/// delimiter/alignment row is inserted after the first row, so a selected
/// table round-trips as a Markdown table. A selection in one cell (a drag that
/// started in a cell stays in it) is that cell's source alone. Returns an empty
/// string when no cell is selected.
pub(super) fn table_selected_source(table: &Table) -> String {
    let cell_source = |cell: &TableCell| cell.children.selected_source().replace('\n', " ");

    let mut selected = table
        .children
        .iter()
        .flat_map(|row| row.children.iter())
        .map(cell_source)
        .filter(|source| !source.trim().is_empty());
    match (selected.next(), selected.next()) {
        (None, _) => return String::new(),
        (Some(only), None) => return only.trim().to_string(),
        _ => {}
    }

    let mut lines: Vec<String> = Vec::new();
    for (row_ix, row) in table.children.iter().enumerate() {
        let cells: Vec<String> = row
            .children
            .iter()
            .map(|cell| cell_source(cell).trim().to_string())
            .collect();
        lines.push(format!("| {} |", cells.join(" | ")));

        // The Markdown delimiter row carries the column alignments and must
        // follow the header row.
        if row_ix == 0 {
            let aligns: Vec<String> = (0..row.children.len())
                .map(|ix| {
                    match table.column_align(ix) {
                        ColumnumnAlign::None | ColumnumnAlign::Left => ":--",
                        ColumnumnAlign::Center => ":-:",
                        ColumnumnAlign::Right => "--:",
                    }
                    .to_string()
                })
                .collect();
            lines.push(format!("| {} |", aligns.join(" | ")));
        }
    }

    lines.join("\n")
}

/// `text` as the source of a blockquote, each line prefixed with `> ` so it
/// round-trips as Markdown, under a block surface's `[!marker]` line when it has
/// one.
pub(super) fn quoted_source(marker: Option<&SharedString>, text: &str) -> String {
    marker
        .map(|name| format!("[!{name}]"))
        .into_iter()
        .chain(text.trim_end_matches('\n').lines().map(str::to_string))
        .map(|line| {
            if line.is_empty() {
                ">".to_string()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Reconstruct the Markdown source of the selected items of a list.
///
/// Restores the list marker (`- ` / `N. `) and task-list checkbox (`[x] ` /
/// `[ ] `) of each item, and recurses into nested lists with a deeper `indent`
/// so nesting is preserved. `indent` is the leading whitespace for this level;
/// nested levels are indented by the width of the parent marker so continuation
/// and sub-list lines align under the item text. Items with no selected content
/// are skipped but still consume an ordered number, so the remaining items keep
/// their original numbering.
pub(super) fn list_selected_source(
    children: &[BlockNode],
    ordered: bool,
    start: Option<u32>,
    indent: &str,
) -> String {
    let mut out = String::new();
    let mut item_ix = 0usize;

    for child in children {
        let BlockNode::ListItem {
            children: item_children,
            checked,
            ..
        } = child
        else {
            continue;
        };

        let marker = if ordered {
            format!("{}. ", ordered_list_ordinal(start, item_ix))
        } else {
            "- ".to_string()
        };
        let checkbox = match checked {
            Some(true) => "[x] ",
            Some(false) => "[ ] ",
            None => "",
        };
        let child_indent = format!("{}{}", indent, " ".repeat(marker.len()));

        // Split the item into its own content and any nested lists, so the
        // nested lists can be indented under the content.
        let mut content = String::new();
        let mut nested = String::new();
        for sub in item_children {
            if let BlockNode::List {
                children: sub_children,
                ordered: sub_ordered,
                start: sub_start,
                ..
            } = sub
            {
                nested.push_str(&list_selected_source(
                    sub_children,
                    *sub_ordered,
                    *sub_start,
                    &child_indent,
                ));
            } else {
                content.push_str(&sub.text_by_kind(BlockTextKind::SelectedSource));
            }
        }
        let content = content.trim_end_matches('\n');

        if content.is_empty() && nested.is_empty() {
            item_ix += 1;
            continue;
        }

        if content.is_empty() {
            // An item whose only selected content is a nested list.
            out.push_str(indent);
            out.push_str(&marker);
            out.push_str(checkbox.trim_end());
            out.push('\n');
        } else {
            // The first line carries the marker and checkbox; continuation
            // lines are indented to align under the item text.
            let mut lines = content.lines();
            if let Some(first) = lines.next() {
                out.push_str(indent);
                out.push_str(&marker);
                out.push_str(checkbox);
                out.push_str(first);
                out.push('\n');
            }
            for line in lines {
                out.push_str(&child_indent);
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push_str(&nested);
        item_ix += 1;
    }

    out
}

pub(super) fn text_system_id(window: &Window) -> usize {
    std::rc::Rc::as_ptr(window.text_system()) as usize
}

impl Paragraph {
    /// Marks this paragraph as a leaf of an external editor: while a
    /// [`collect_leaf_geometry`](super::editor_host::collect_leaf_geometry)
    /// scope is active, it reports its geometry under `key` and paints the
    /// decorations given for `key`. Rekeying detaches runtime state from clones.
    pub fn with_leaf_key(mut self, key: u64) -> Self {
        set_leaf_key(&mut self.state, key);
        self
    }
}

impl CodeBlock {
    /// Marks this code block as a leaf of an external editor, like
    /// [`Paragraph::with_leaf_key`]. Rekeying detaches runtime state from clones.
    pub fn with_leaf_key(mut self, key: u64) -> Self {
        set_leaf_key(&mut self.state, key);
        self
    }
}

/// The text color with more contrast against a highlight composited over the
/// theme background (WCAG relative luminance).
pub(super) fn mark_text_color(highlight: Hsla, background: Hsla) -> Hsla {
    fn channel(value: f32) -> f32 {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    let rgb = background.to_rgb().blend(highlight.to_rgb());
    let luminance = 0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b);
    // Contrast with black is (L + 0.05) / 0.05 and with white 1.05 / (L + 0.05);
    // they are equal where (L + 0.05)^2 = 0.0525.
    if (luminance + 0.05) * (luminance + 0.05) > 0.0525 {
        gpui::black()
    } else {
        gpui::white()
    }
}

/// The element id of a block that needs one, from `kind` and the block's
/// source start, which is unique across a parsed Markdown document. The HTML
/// parser records no spans, so its blocks fall back to their index among
/// their siblings: unique among them, though not across nesting levels.
pub(super) fn block_element_id(kind: &'static str, span: Option<Span>, ix: usize) -> ElementId {
    (kind, span.map_or(ix, |span| span.start)).into()
}

impl Paragraph {
    /// The key an external editor gave this leaf, if any.
    pub(super) fn leaf_key(&self) -> Option<u64> {
        self.state.lock().ok().and_then(|state| state.editor_key)
    }
}

/// A heading's `(size scale, line height, section gap)`, the size relative to
/// the body text and the gap above it relative to the heading itself.
/// Hierarchy comes from weight rather than size: every level is semibold and
/// the sizes step down gently from the body.
pub(super) fn heading_metrics(level: u8) -> (f32, f32, f32) {
    match level {
        1 => (1.8, 1.25, 1.1),
        2 => (4. / 3., 1.35, 1.6),
        3 => (17. / 15., 1.35, 1.4),
        4 => (1., 1.35, 1.4),
        5 => (14. / 15., 1.35, 1.4),
        _ => (13. / 15., 1.35, 1.4),
    }
}

/// The room above and below a horizontal rule.
pub(super) fn rule_space(body_font_size: Pixels) -> Pixels {
    body_font_size * 1.6
}

/// The gap below a block: a paragraph gap, unless nothing follows it.
pub(super) fn block_gap(options: &NodeRenderOptions, style: &TextViewStyle) -> Rems {
    if options.in_list || options.is_last {
        rems(0.)
    } else {
        style.paragraph_gap()
    }
}

/// `block` with `gap` below it. The box only exists to hold the padding,
/// so a block with no gap below it is returned as is.
pub(super) fn gapped(block: AnyElement, gap: Rems) -> AnyElement {
    if gap.is_zero() {
        block
    } else {
        div().pb(gap).child(block).into_any_element()
    }
}

/// The fade ranges overlapping `start..end`, rebased to start at `start`.
pub(super) fn slice_fades(
    fades: &[(Range<usize>, f32)],
    start: usize,
    end: usize,
) -> Vec<(Range<usize>, f32)> {
    slice_ranges(fades, start, end, |range, fade_out| (range, *fade_out))
}

/// The range highlight backgrounds overlapping `start..end`, rebased to
/// start at `start`.
pub(super) fn slice_backgrounds(
    backgrounds: &[(Range<usize>, Hsla)],
    start: usize,
    end: usize,
) -> Vec<(Range<usize>, Hsla)> {
    slice_ranges(backgrounds, start, end, |range, color| (range, *color))
}

/// Horizontal padding of a table cell: `px_3` unless `style.table_cell`
/// sets it.
pub(super) fn table_cell_padding_x(style: &TextViewStyle, rem_size: Pixels) -> f32 {
    let padding = &style.table_cell().padding;
    let side = |length: Option<DefiniteLength>| match length {
        Some(DefiniteLength::Absolute(length)) => f32::from(length.to_pixels(rem_size)),
        _ => CELL_PAD_PX / 2.,
    };
    side(padding.left) + side(padding.right)
}

/// A list marker as it is drawn: read right to left, a number's full stop
/// stands at its left (".1"). The marker is plain text laid out left to
/// right (a number or a Latin letter, with no right-to-left base), so it is
/// written in the order it is drawn.
pub(super) fn drawn_marker(marker: &str, rtl: bool) -> String {
    match marker.strip_suffix('.') {
        Some(label) if rtl => format!(".{label}"),
        _ => marker.to_string(),
    }
}

/// The direction a block's content starts in: that of its first
/// paragraph, else the application's.
pub(super) fn start_direction(children: &[BlockNode], cx: &App) -> crate::LayoutDirection {
    children
        .iter()
        .find_map(|child| match child {
            BlockNode::Paragraph(paragraph) => Some(paragraph.direction),
            _ => None,
        })
        .flatten()
        .unwrap_or_else(|| crate::LayoutDirection::global(cx))
}

/// Pads `div` by `amount` on its start side.
pub(super) fn start_pad(div: Div, rtl: bool, amount: Pixels) -> Div {
    if rtl { div.pr(amount) } else { div.pl(amount) }
}
