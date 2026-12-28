use super::*;

/// Merges two highlight lists over one text into non-overlapping ranges,
/// cutting at every endpoint of every input range. Same sweep as
/// [`gpui::combine_highlights`], for [`InlineHighlight`] payloads.
pub(in super::super) fn combine_highlights(
    a: impl IntoIterator<Item = (Range<usize>, InlineHighlight)>,
    b: impl IntoIterator<Item = (Range<usize>, InlineHighlight)>,
) -> Vec<(Range<usize>, InlineHighlight)> {
    let mut endpoints = Vec::new();
    let mut highlights = Vec::new();
    for (range, highlight) in a.into_iter().chain(b) {
        #[cfg(test)]
        COMBINED_HIGHLIGHT_INPUTS.with(|inputs| inputs.set(inputs.get() + 1));
        if !range.is_empty() {
            let id = highlights.len();
            endpoints.push((range.start, id, true));
            endpoints.push((range.end, id, false));
            highlights.push(highlight);
        }
    }
    endpoints.sort_unstable_by_key(|(position, _, _)| *position);

    let mut combined = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    let mut ix = 0;
    for (position, id, is_start) in endpoints {
        if position > ix && !active.is_empty() {
            let style = active.iter().fold(InlineHighlight::default(), |acc, id| {
                acc.highlight(&highlights[*id])
            });
            combined.push((ix..position, style));
        }
        ix = position;
        if is_start {
            active.push(id);
        } else {
            active.retain(|active_id| *active_id != id);
        }
    }
    combined
}

/// Layers host foregrounds after mark/link styling, independent of where a
/// mark starts. `combine_highlights` folds active spans in start order, so a
/// mark beginning inside an already active foreground must not win its color.
pub(in super::super) fn foreground_highlights(
    highlights: Vec<(Range<usize>, InlineHighlight)>,
    text: &str,
    offset: usize,
    foregrounds: &[(Range<usize>, Hsla)],
) -> Vec<(Range<usize>, InlineHighlight)> {
    let ranges: Vec<_> = foregrounds
        .iter()
        .filter_map(|(range, color)| {
            let start = range.start.saturating_sub(offset).min(text.len());
            let end = range.end.saturating_sub(offset).min(text.len());
            (start < end && text.is_char_boundary(start) && text.is_char_boundary(end))
                .then_some((start..end, *color))
        })
        .collect();
    if ranges.is_empty() {
        return highlights;
    }
    let mut highlights = combine_highlights(
        highlights,
        ranges.iter().map(|(range, color)| {
            (
                range.clone(),
                HighlightStyle {
                    color: Some(*color),
                    ..Default::default()
                }
                .into(),
            )
        }),
    );
    for (range, highlight) in &mut highlights {
        if let Some((_, color)) = ranges.iter().rev().find(|(r, _)| r.contains(&range.start)) {
            highlight.style.color = Some(*color);
        }
    }
    highlights
}

/// Layers a streamed fade-in over `highlights`: text inside each fade range
/// loses that share of its color, and a highlight background or decoration
/// color fades with it so an inline code chip or a link underline does not
/// appear before its text.
pub(in super::super) fn fade_highlights(
    highlights: Vec<(Range<usize>, InlineHighlight)>,
    fades: &[(Range<usize>, f32)],
) -> Vec<(Range<usize>, InlineHighlight)> {
    if fades.is_empty() {
        return highlights;
    }
    let fade_highlights = fades.iter().map(|(range, fade_out)| {
        (
            range.clone(),
            InlineHighlight::from(HighlightStyle {
                fade_out: Some(*fade_out),
                ..Default::default()
            }),
        )
    });
    let mut combined = combine_highlights(highlights, fade_highlights);
    // GPUI fades only the glyph color, so explicit decoration colors fade
    // here too, or a link underline would show before its text does.
    for (_, highlight) in &mut combined {
        let Some(fade_out) = highlight.style.fade_out else {
            continue;
        };
        if let Some(code) = &mut highlight.code_style {
            if let Some(background) = code.background.as_ref().and_then(gpui::Fill::color) {
                code.background = Some(background.opacity(1. - fade_out).into());
            }
            if let Some(border) = &mut code.border_color {
                border.fade_out(fade_out);
            }
        }
        let style = &mut highlight.style;
        for color in [
            style.background_color.as_mut(),
            style.underline.as_mut().and_then(|u| u.color.as_mut()),
            style.strikethrough.as_mut().and_then(|s| s.color.as_mut()),
        ]
        .into_iter()
        .flatten()
        {
            color.fade_out(fade_out);
        }
    }
    combined
}

/// Builds the [`TextRun`]s for `text_len` bytes of inline text: each
/// highlight refines `default_style` over its range, and a highlight that
/// names a font family shapes its run in that family.
pub(in super::super) fn text_runs(
    text_len: usize,
    default_style: &TextStyle,
    highlights: &[(Range<usize>, InlineHighlight)],
) -> Vec<TextRun> {
    let mut runs = Vec::with_capacity(highlights.len() * 2 + 1);
    let mut ix = 0;
    for (range, highlight) in highlights {
        if ix < range.start {
            runs.push(default_style.clone().to_run(range.start - ix));
        }
        let mut style = default_style.clone().highlight(highlight.style);
        if let Some(code) = &highlight.code_style {
            // Font size is handled by the shaped fragment, not by a TextRun.
            style.font_features = code
                .text
                .font_features
                .clone()
                .unwrap_or(style.font_features);
            style.font_fallbacks = code.text.font_fallbacks.clone().or(style.font_fallbacks);
        }
        let mut run = style.to_run(range.len());
        if let Some(family) = &highlight.font_family {
            run.font.family = family.clone();
        }
        runs.push(run);
        ix = range.end;
    }
    if ix < text_len {
        runs.push(default_style.to_run(text_len - ix));
    }
    runs
}

pub(in super::super) fn code_insets(
    highlights: &[(Range<usize>, InlineHighlight)],
    font_size: Pixels,
    rem_size: Pixels,
) -> Edges<Pixels> {
    highlights
        .iter()
        .find(|(_, highlight)| highlight.font_size_scale.is_some())
        .map(|(_, highlight)| highlight.code_insets(font_size, rem_size))
        .unwrap_or_default()
}

/// Splits text into contiguous ranges sharing one font size. GPUI runs can
/// vary the font but not its size, so each range needs its own shaped line.
pub(in super::super) fn text_size_ranges(
    text_len: usize,
    highlights: &[(Range<usize>, InlineHighlight)],
    font_size: Pixels,
    rem_size: Pixels,
) -> Vec<(Range<usize>, f32)> {
    let mut ranges: Vec<(Range<usize>, f32, bool)> = Vec::new();
    let mut push = |range: Range<usize>, scale: f32, code: bool| {
        if range.is_empty() {
            return;
        }
        if let Some((last, last_scale, last_code)) = ranges.last_mut()
            && *last_scale == scale
            && *last_code == code
            && last.end == range.start
        {
            last.end = range.end;
        } else {
            ranges.push((range, scale, code));
        }
    };
    let mut cursor = 0;
    for (range, highlight) in highlights {
        push(cursor..range.start, 1., false);
        push(
            range.clone(),
            highlight.font_size(font_size, rem_size) / font_size,
            highlight.font_size_scale.is_some(),
        );
        cursor = range.end;
    }
    push(cursor..text_len, 1., false);
    ranges
        .into_iter()
        .map(|(range, scale, _)| (range, scale))
        .collect()
}

pub(in super::super) fn init(cx: &mut App) {
    if cx.has_global::<RetainedLayoutCleanup>() {
        return;
    }
    sweep_retained_layouts();

    // One pending notification is enough to sweep every dead entry. In
    // particular, closing a document must not require another Inline to draw.
    let (sender, receiver) = bounded(1);
    let task = cx.foreground_executor().spawn(async move {
        while receiver.recv().await.is_ok() {
            sweep_retained_layouts();
        }
    });
    cx.set_global(RetainedLayoutCleanup {
        sender,
        _task: task,
        _executor: cx.foreground_executor().clone(),
    });
}

pub(super) fn state_key(state: &Arc<Mutex<InlineState>>) -> usize {
    Arc::as_ptr(state) as usize
}

/// Takes the layout retained for `state`, if the previous frame left one.
pub(super) fn take_retained_layout(state: &Arc<Mutex<InlineState>>) -> Option<RetainedLayout> {
    RETAINED_LAYOUTS.with(|layouts| {
        let retained = layouts.borrow_mut().remove(&state_key(state))?;
        // The address may belong to a new state by now.
        retained
            .state
            .upgrade()
            .is_some_and(|live| Arc::ptr_eq(&live, state))
            .then_some(retained)
    })
}

/// Whether the table already holds a layout for `state`: every entry left
/// by the previous frame is taken at layout time, so one that is present
/// afterwards was put there this frame, by another element of the same state.
pub(super) fn has_retained_layout(state: &Arc<Mutex<InlineState>>) -> bool {
    RETAINED_LAYOUTS.with(|layouts| layouts.borrow().contains_key(&state_key(state)))
}

pub(super) fn sweep_retained_layouts() {
    RETAINED_LAYOUTS.with(|layouts| {
        let mut layouts = layouts.borrow_mut();
        // Read before sweeping: a state dropped during the sweep wakes another
        // cleanup and must not be acknowledged by this pass.
        let dropped = DROPPED_STATES.load(Ordering::Acquire);
        if dropped != SWEPT_AT_DROPS.get() || layouts.len() >= RETAINED_SWEEP_AT {
            layouts.retain(|_, retained| retained.state.strong_count() > 0);
            SWEPT_AT_DROPS.set(dropped);
        }
    });
}

pub(super) fn retain_layout(
    state: &Arc<Mutex<InlineState>>,
    retained: RetainedLayout,
    cleanup: Option<&Sender<()>>,
) {
    if let Some(cleanup) = cleanup
        && let Ok(mut state) = state.lock()
    {
        state.cleanup_senders.retain(|sender| !sender.is_closed());
        if !state
            .cleanup_senders
            .iter()
            .any(|sender| sender.same_channel(cleanup))
        {
            state.cleanup_senders.push(cleanup.clone());
        }
    }
    sweep_retained_layouts();
    RETAINED_LAYOUTS.with(|layouts| {
        layouts.borrow_mut().insert(state_key(state), retained);
    });
}

/// The ascent and descent of each visual row of `text_layout`, in row order.
pub(super) fn row_metrics(text_layout: &TextLayout) -> Vec<(Pixels, Pixels)> {
    let mut rows = Vec::new();
    for line in text_layout.line_layouts() {
        let layout = &line.unwrapped_layout;
        let metrics = (layout.ascent, layout.descent);
        rows.extend(std::iter::repeat_n(metrics, line.wrap_boundaries.len() + 1));
    }
    rows
}

/// How far below a row's top the line of `kind` is drawn.
pub(super) fn line_offset(
    kind: TextLineKind,
    line_height: Pixels,
    ascent: Pixels,
    descent: Pixels,
) -> Pixels {
    match kind {
        TextLineKind::Strike => {
            let padding_top = (line_height - ascent - descent) / 2.;
            ((ascent * 0.5) + padding_top + ascent) * 0.5
        }
        _ => gpui::underline_y_offset(line_height, ascent, descent),
    }
}

/// Where the dots of a dotted line of `width` start: one dot, one gap, and
/// no dot that would run past the end.
pub(super) fn dot_offsets(width: Pixels, dot: Pixels) -> impl Iterator<Item = Pixels> {
    let count = if dot > Pixels::ZERO && width >= dot {
        ((width - dot) / (dot * 2.)).floor() as usize + 1
    } else {
        0
    };
    (0..count).map(move |ix| dot * 2. * ix as f32)
}

/// The glyphs of `text_layout`, sorted by the text they draw, each placed
/// where it is drawn: every row where `rows` puts it, and a glyph reaching
/// to the next one on its row, or to the row's end.
///
/// Glyphs are read in the order they paint, so right-to-left text, whose
/// glyphs paint in the reverse order of its text, is placed as it shows.
pub(super) fn glyph_boxes(text_layout: &TextLayout, rows: &AlignedRows) -> Vec<GlyphBox> {
    let mut boxes = Vec::new();
    let mut row = 0;
    let mut line_start = 0;
    for line in text_layout.line_layouts() {
        let layout = &line.unwrapped_layout;
        let glyphs = layout
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter())
            .collect::<Vec<_>>();
        // Each row starts at a wrap boundary glyph, and ends where the next
        // row starts, or at the end of the line.
        let run_offsets = layout
            .runs
            .iter()
            .scan(0, |offset, run| {
                let start = *offset;
                *offset += run.glyphs.len();
                Some(start)
            })
            .collect::<Vec<_>>();
        let row_starts = line
            .wrap_boundaries
            .iter()
            .map(|boundary| run_offsets[boundary.run_ix] + boundary.glyph_ix)
            .collect::<Vec<_>>();
        let line_boxes = boxes.len();
        let mut from = 0;
        for (row_in_line, to) in row_starts.iter().copied().chain([glyphs.len()]).enumerate() {
            let start_x = if row_in_line == 0 {
                Pixels::ZERO
            } else {
                glyphs[from].position.x
            };
            let end_x = glyphs
                .get(to)
                .map_or(layout.width, |glyph| glyph.position.x);
            let at = |x: Pixels| rows.x(row + row_in_line, x - start_x);
            for ix in from..to {
                let glyph = glyphs[ix];
                let right = if ix + 1 < to {
                    glyphs[ix + 1].position.x
                } else {
                    end_x
                };
                boxes.push(GlyphBox {
                    text: line_start + glyph.index..line_start + glyph.index,
                    row: row + row_in_line,
                    left: at(glyph.position.x),
                    right: at(right),
                });
            }
            from = to;
        }

        // A glyph draws its text up to where the next glyph's text starts.
        let line_boxes = &mut boxes[line_boxes..];
        line_boxes.sort_by_key(|glyph| glyph.text.start);
        let line_end = line_start + line.len();
        for ix in 0..line_boxes.len() {
            let start = line_boxes[ix].text.start;
            line_boxes[ix].text.end = line_boxes[ix + 1..]
                .iter()
                .map(|glyph| glyph.text.start)
                .find(|next| *next > start)
                .unwrap_or(line_end);
        }

        row += line.wrap_boundaries.len() + 1;
        line_start = line_end + 1;
    }
    boxes
}

/// The boxes behind the text of `range`, as a row and the horizontal extent
/// on it, from `glyphs` sorted by the text they draw: every glyph drawing
/// some of that text, joined where they touch on a row.
pub(super) fn range_boxes(
    glyphs: &[GlyphBox],
    range: Range<usize>,
) -> Vec<(usize, Pixels, Pixels)> {
    let first = glyphs.partition_point(|glyph| glyph.text.end <= range.start);
    let mut hits = glyphs[first..]
        .iter()
        .take_while(|glyph| glyph.text.start < range.end)
        .map(|glyph| (glyph.row, glyph.left, glyph.right))
        .collect::<Vec<_>>();
    hits.sort_by(|a, b| {
        (a.0, a.1)
            .partial_cmp(&(b.0, b.1))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut boxes: Vec<(usize, Pixels, Pixels)> = Vec::with_capacity(hits.len());
    for (row, left, right) in hits {
        match boxes.last_mut() {
            Some(last) if last.0 == row && left <= last.2 => last.2 = last.2.max(right),
            _ => boxes.push((row, left, right)),
        }
    }
    boxes
}

pub(super) fn selection_for_multi_click(
    text: &str,
    text_layout: &AlignedLayout,
    bounds: Bounds<Pixels>,
    pos: Point<Pixels>,
    kind: TextViewMultiClickKind,
) -> Option<std::ops::Range<usize>> {
    if !bounds.contains(&pos) {
        return None;
    }

    let offset = text_layout.index_for_position(pos).ok()?;

    match kind {
        TextViewMultiClickKind::Word => word_range_at(text, offset),
        // Known limitation: a paragraph maps to a single Inline run here. When a
        // paragraph embeds an inline image it is split into multiple Inline runs,
        // so triple-click only selects the run on the clicked side of the image.
        TextViewMultiClickKind::Paragraph | TextViewMultiClickKind::Line => {
            (!text.is_empty()).then_some(0..text.len())
        }
    }
}
