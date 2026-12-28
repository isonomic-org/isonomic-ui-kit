use super::*;

pub(super) fn source_range_for_segments(
    segments: &[SourceSegment],
    selection: Range<usize>,
) -> Option<Range<usize>> {
    fn mapped_source_start(segment: &SourceSegment, rendered_start: usize) -> usize {
        if segment.linear {
            segment.source.start + rendered_start.saturating_sub(segment.rendered.start)
        } else {
            segment.source.start
        }
    }

    fn mapped_source_end(segment: &SourceSegment, rendered_end: usize) -> usize {
        if segment.linear {
            segment.source.start
                + rendered_end
                    .min(segment.rendered.end)
                    .saturating_sub(segment.rendered.start)
        } else {
            segment.source.end
        }
    }

    if selection.start >= selection.end {
        return None;
    }

    let mut overlapping = segments.iter().filter(|segment| {
        segment.rendered.start < selection.end && segment.rendered.end > selection.start
    });
    let first = overlapping.next()?;
    if first.rendered.start > selection.start {
        return None;
    }
    let mut rendered_end = first.rendered.end;
    let source_start = mapped_source_start(first, selection.start);
    let mut source_end = mapped_source_end(first, selection.end);
    for segment in overlapping {
        if segment.rendered.start > rendered_end {
            return None;
        }
        rendered_end = rendered_end.max(segment.rendered.end);
        source_end = mapped_source_end(segment, selection.end);
    }
    (rendered_end >= selection.end).then_some(source_start..source_end)
}

pub(super) fn set_leaf_key(state: &mut Arc<Mutex<InlineState>>, key: u64) {
    let text = state
        .lock()
        .map(|state| state.text.clone())
        .unwrap_or_default();
    // Rekeying creates a new rendered identity. Do not mutate the state of
    // another AST clone (or carry its transient selection into this instance).
    *state = Arc::new(Mutex::new(InlineState {
        text,
        editor_key: Some(key),
        selection_rows: None,
        aligned_rows: None,
        cleanup_senders: Vec::new(),
        ..Default::default()
    }));
}

/// Wrap `text` with the Markdown syntax implied by `mark`.
///
/// This mirrors the per-mark formatting in [`Paragraph::to_markdown`] but
/// operates on an already-sliced run, so it can reconstruct the Markdown
/// source for a *partial* text selection. Applied inside-out (innermost markup
/// first) so nested emphasis like `**_x_**` round-trips.
pub(crate) fn wrap_with_mark(text: &str, mark: &TextMark) -> String {
    if text.is_empty() {
        return String::new();
    }

    let mut out = text.to_string();
    if mark.code {
        out = format!("`{}`", out);
    }
    if mark.italic {
        out = format!("*{}*", out);
    }
    if mark.bold {
        out = format!("**{}**", out);
    }
    if mark.strikethrough {
        out = format!("~~{}~~", out);
    }
    if mark.underline {
        // Markdown has no underline syntax, and `__` reads as bold to most
        // parsers, so fall back to the inline HTML `<u>` parses from.
        out = format!("<u>{}</u>", out);
    }
    if mark.highlight.is_some() {
        out = format!("=={}==", out);
    }
    if let Some(link) = &mark.link {
        out = match &link.title {
            Some(title) => format!("[{}]({} \"{}\")", out, link.url, title),
            None => format!("[{}]({})", out, link.url),
        };
    }
    out
}

/// Emit the selected part of one rendered run, preceded by the images the
/// selection has run into. `run` holds the run's children with their offset
/// into the run's concatenated text.
pub(super) fn emit_run(
    state: &Arc<Mutex<InlineState>>,
    run: &[(usize, &InlineNode)],
    pending_images: &mut Vec<String>,
    out: &mut MarkdownSource,
) -> RunSelection {
    let mut selected = RunSelection::default();
    let Ok(state) = state.lock() else {
        return selected;
    };
    let Some(selection) = &state.selection else {
        return selected;
    };
    if selection.start >= selection.end {
        return selected;
    }

    selected.at_start = selection.start == 0;
    selected.at_end = selection.end >= state.text.len();

    for (start, child) in run {
        let end = start + child.text.len();
        let lo = selection.start.max(*start);
        let hi = selection.end.min(end);
        if lo >= hi {
            continue;
        }

        if !selected.emitted {
            if selected.at_start {
                out.push_images(pending_images);
            }
            pending_images.clear();
        }
        selected.emitted = true;

        out.push_text(&child.text, &child.marks, (lo - start)..(hi - start));
    }

    selected
}

/// The highlight a text mark renders with. The link decoration is applied by
/// the caller, which also has to record the link range.
pub(super) fn mark_highlight(mark: &TextMark, node_cx: &NodeContext, cx: &App) -> InlineHighlight {
    let mut highlight = HighlightStyle::default();
    if mark.bold {
        highlight.font_weight = Some(FontWeight::BOLD);
    }
    if mark.italic {
        highlight.font_style = Some(FontStyle::Italic);
    }
    if mark.strikethrough {
        highlight.strikethrough = Some(gpui::StrikethroughStyle {
            thickness: gpui::px(1.),
            ..Default::default()
        });
    }
    if mark.underline {
        highlight.underline = Some(gpui::UnderlineStyle {
            thickness: gpui::px(1.),
            ..Default::default()
        });
    }
    let mut font_family = None;
    if mark.code {
        highlight = highlight.highlight(node_cx.style.inline_code_highlight());
        let style = node_cx.style.inline_code_style();
        highlight = highlight.highlight(HighlightStyle {
            color: style.text.color,
            font_weight: style.text.font_weight,
            font_style: style.text.font_style,
            underline: style.text.underline,
            strikethrough: style.text.strikethrough,
            ..Default::default()
        });
        font_family = Some(
            style
                .text
                .font_family
                .clone()
                .unwrap_or_else(|| cx.theme().tokens.typography.mono),
        );
    }
    if let Some(color) = mark.highlight {
        highlight.background_color = Some(color);
        // Set the text color with the background, as the HTML standard's
        // `mark { background: yellow; color: black }` does, so a light
        // highlight stays readable in a dark theme.
        // A transparent mark leaves the underlying surface unchanged. Keep
        // its inherited foreground, including on custom-colored surfaces.
        if color.a > 0.0 {
            highlight.color = Some(mark_text_color(color, cx.theme().tokens.colors.background));
        }
    }
    InlineHighlight {
        style: highlight,
        font_family,
        font_size_scale: mark.code.then_some(0.875),
        code_style: mark.code.then(|| node_cx.style.inline_code_style().clone()),
    }
}

pub(super) fn append_node_highlights(
    highlights: &mut Vec<(Range<usize>, InlineHighlight)>,
    node_highlights: Vec<(Range<usize>, InlineHighlight)>,
) {
    // Nodes occupy disjoint byte ranges, so normally only their own marks
    // overlap. Preserve merging for caller-provided marks extending past a node.
    if highlights.last().is_some_and(|(last, _)| {
        node_highlights
            .iter()
            .any(|(range, _)| !range.is_empty() && range.start < last.end)
    }) {
        *highlights = combine_highlights(std::mem::take(highlights), node_highlights);
    } else {
        highlights.extend(combine_highlights([], node_highlights));
    }
}

/// A link's underline: a hairline in a translucent link color, so a run of
/// links reads as text first and as links second.
pub(super) fn link_underline(style: &TextViewStyle) -> gpui::UnderlineStyle {
    gpui::UnderlineStyle {
        thickness: px(1.),
        color: Some(style.link().opacity(0.4)),
        ..Default::default()
    }
}

/// The font size the blocks inherit, which heading sizes and the spacing of
/// lists, tables and rules are proportional to (like CSS `em`), so a compact
/// 14px view and a 16px document keep the same rhythm.
///
/// Resolved once per frame into the context; a context built without it
/// (as in tests) resolves it from the window.
pub(super) fn body_font_size(node_cx: &NodeContext, window: &Window) -> Pixels {
    if node_cx.body_font_size > Pixels::ZERO {
        node_cx.body_font_size
    } else {
        window.text_style().font_size.to_pixels(window.rem_size())
    }
}

/// The size a heading renders at, including one a caller's heading
/// refinement pins, which its gaps follow.
pub(super) fn heading_size(level: u8, node_cx: &NodeContext, window: &Window) -> Pixels {
    node_cx.style.heading(level).text.font_size.map_or_else(
        || body_font_size(node_cx, window) * heading_metrics(level).0,
        |size| size.to_pixels(window.rem_size()),
    )
}

/// The max-content width of every table column: the widest cell line,
/// shaped with the runs the cell renders with, plus the cell's padding and
/// border. Never capped: a cap would clip overflowing text *and* leave it
/// outside the scrollable width, making it unreachable.
#[cfg(test)]
pub(super) fn measure_table_columns(
    table: &Table,
    col_count: usize,
    node_cx: &NodeContext,
    window: &mut Window,
    cx: &mut App,
) -> Vec<f32> {
    measure_table_columns_and_words(table, col_count, node_cx, window, cx).0
}

/// Like [`measure_table_columns`], with the widest word of each column as
/// well: the width below which a column would break a word apart.
pub(super) fn measure_table_columns_and_words(
    table: &Table,
    col_count: usize,
    node_cx: &NodeContext,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<f32>, Vec<f32>) {
    let text_styles = TableTextStyles::new(&node_cx.style, window);
    let rem_size = window.rem_size();
    let mono_family = cx.theme().tokens.typography.mono;
    let inline_code = node_cx.style.inline_code_highlight();
    let cached = table.column_widths_cache.0.lock().ok().and_then(|cache| {
        cache
            .as_ref()
            .filter(|cached| {
                cached.widths.len() == col_count
                    && cached.text_styles == text_styles
                    && cached.rem_size == rem_size
                    && cached.mono_family == mono_family
                    && cached.inline_code == inline_code
                    && cached.text_system == text_system_id(window)
            })
            .cloned()
    });
    let measured = cached.unwrap_or_else(|| {
        let (widths, word_widths, custom_cells) =
            measure_table_text_columns(table, col_count, &text_styles, node_cx, window, cx);
        let measured = Arc::new(TableColumnWidths {
            text_system: text_system_id(window),
            text_styles: text_styles.clone(),
            rem_size,
            mono_family,
            inline_code,
            widths,
            word_widths,
            custom_cells,
        });
        if let Ok(mut cache) = table.column_widths_cache.0.lock() {
            *cache = Some(measured.clone());
        }
        measured
    });

    // Resource-backed cells must be measured again, even when their text is
    // unchanged. Keep callbacks outside the cache lock and do not retain their
    // widths: a loaded image or a plugin can get narrower as well as wider.
    let mut col_w = measured.widths.clone();
    for &(row_ix, ix) in &measured.custom_cells {
        let cell = &table.children[row_ix].children[ix];
        let items = cell.children.inline_flow_items(None, &[], &[], node_cx, cx);
        let style = text_styles.cell_refinement(row_ix, ix).clone();
        let width = window.with_text_style(Some(style), |window| {
            super::super::inline_flow::intrinsic_width(&items, window, cx)
        });
        let border = if ix + 1 < col_count {
            CELL_BORDER_PX
        } else {
            0.
        };
        col_w[ix] = col_w[ix].max(f32::from(width) + CELL_PAD_PX + border);
    }
    (col_w, measured.word_widths.clone())
}

// The first measurement still visits all ordinary cells. This cache avoids
// repeating that work; it is not a budget for the initial table layout.
pub(super) fn measure_table_text_columns(
    table: &Table,
    col_count: usize,
    text_styles: &TableTextStyles,
    node_cx: &NodeContext,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<f32>, Vec<f32>, Vec<(usize, usize)>) {
    let mut col_w = vec![CELL_MIN_PX; col_count];
    let mut word_w = vec![0.0_f32; col_count];
    let mut custom_cells = Vec::new();
    for (row_ix, row) in table.children.iter().enumerate() {
        for (ix, cell) in row.children.iter().enumerate() {
            let text_style = text_styles.cell(row_ix, ix);
            let font_size = text_style.font_size.to_pixels(window.rem_size());
            let Some(slot) = col_w.get_mut(ix) else {
                continue;
            };
            if cell
                .children
                .children
                .iter()
                .any(|node| node.custom.is_some() || node.image.is_some())
            {
                custom_cells.push((row_ix, ix));
                continue;
            }
            let text = cell.children.text();
            let highlights = cell.children.inline_highlights(node_cx, cx);
            let mut w = 0.0_f32;
            let mut line_start = 0;
            for line in text.split('\n') {
                let start = line_start + (line.len() - line.trim_start().len());
                let line_end = line_start + line.len();
                line_start = line_end + 1;
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let end = start + line.len();
                let line_highlights = highlights
                    .iter()
                    .filter_map(|(range, highlight)| {
                        let clipped = range.start.max(start)..range.end.min(end);
                        (clipped.start < clipped.end).then(|| {
                            (
                                clipped.start - start..clipped.end - start,
                                highlight.clone(),
                            )
                        })
                    })
                    .collect::<Vec<_>>();
                // The widest word, so a narrow column wraps between words and
                // never inside one.
                let plain_runs = |len: usize| text_runs(len, text_style, &[]);
                for word in line.split_whitespace() {
                    let width = window
                        .text_system()
                        .layout_line(word, font_size, &plain_runs(word.len()), None)
                        .width;
                    if let Some(widest) = word_w.get_mut(ix) {
                        *widest = widest.max(f32::from(width));
                    }
                }
                let mut line_w = gpui::Pixels::ZERO;
                for (range, scale) in
                    text_size_ranges(line.len(), &line_highlights, font_size, window.rem_size())
                {
                    let highlights = slice_ranges(
                        &line_highlights,
                        range.start,
                        range.end,
                        |range, highlight| (range, highlight.clone()),
                    );
                    let insets = code_insets(&highlights, font_size * scale, window.rem_size());
                    line_w += insets.left + insets.right;
                    let runs = text_runs(range.len(), text_style, &highlights);
                    line_w += window
                        .text_system()
                        .layout_line(&line[range], font_size * scale, &runs, None)
                        .width;
                }
                w = w.max(f32::from(line_w));
            }
            // Border-box widths, so the padding and border the cell draws
            // must leave the measured text its full width.
            let border = if ix + 1 < col_count {
                CELL_BORDER_PX
            } else {
                0.
            };
            *slot = slot.max(w + CELL_PAD_PX + border);
        }
    }
    for (ix, word) in word_w.iter_mut().enumerate() {
        let border = if ix + 1 < col_count {
            CELL_BORDER_PX
        } else {
            0.
        };
        // A column of words still fits within its own content width.
        *word = (*word + CELL_PAD_PX + border).min(col_w[ix]);
    }
    (col_w, word_w, custom_cells)
}
