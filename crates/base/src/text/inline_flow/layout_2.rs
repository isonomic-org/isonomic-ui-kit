use super::*;

/// Places one line of `fragments`, `width` wide, in `wrap_width` by `align`.
/// Spaces ending the line hang past the edge it is aligned to; spaces
/// starting a hard line (`starts_line`) are kept and never widened.
pub(super) fn place_line(
    fragments: &[LineFragmentLayout],
    width: Pixels,
    wrap_width: Option<Pixels>,
    align: RowAlign,
    wraps: bool,
    starts_line: bool,
) -> LinePlacement {
    let left = LinePlacement {
        offset: Pixels::ZERO,
        hangs: Vec::new(),
        stretch: None,
    };
    let Some(wrap_width) = wrap_width else {
        return left;
    };
    if align == RowAlign::Left {
        return left;
    }
    // Per fragment: the bytes whose spaces may be widened.
    let mut pieces = fragments
        .iter()
        .map(|fragment| match fragment.trim {
            Some(trim) if !trim.is_code => 0..fragment.source_range.len(),
            _ => 0..0,
        })
        .collect::<Vec<_>>();
    let mut hang = Pixels::ZERO;
    let mut hangs = vec![Pixels::ZERO; fragments.len()];
    for (ix, fragment) in fragments.iter().enumerate().rev() {
        let Some(trim) = fragment.trim else {
            break;
        };
        hang += trim.trailing;
        hangs[ix] = trim.trailing;
        pieces[ix].end = pieces[ix].end.min(trim.end);
        if trim.end > 0 {
            break;
        }
    }
    if starts_line {
        for (ix, fragment) in fragments.iter().enumerate() {
            let Some(trim) = fragment.trim else {
                break;
            };
            pieces[ix].start = trim.lead.min(pieces[ix].end);
            if trim.lead < fragment.source_range.len() {
                break;
            }
        }
    }
    let ink = width - hang;
    // A line wider than the width starts at the left edge, as unaligned.
    let at = |offset: Pixels| LinePlacement {
        offset: offset.max(Pixels::ZERO),
        hangs: hangs.clone(),
        stretch: None,
    };
    match align {
        RowAlign::Left => left,
        RowAlign::Right => at(wrap_width - ink),
        RowAlign::Center => at((wrap_width - ink) / 2.),
        RowAlign::Justify { rest_right } => {
            let counted = fragments
                .iter()
                .zip(pieces)
                .map(|(fragment, piece)| {
                    let count = match &fragment.kind {
                        LineFragmentKind::Text { text, .. } => text
                            .get(piece.clone())
                            .map_or(0, |text| text.chars().filter(|&c| is_gap(c)).count()),
                        _ => 0,
                    };
                    (piece, count)
                })
                .collect::<Vec<_>>();
            let gaps = counted.iter().map(|(_, count)| count).sum::<usize>();
            let slack = wrap_width - ink;
            if !wraps || gaps == 0 || slack <= Pixels::ZERO {
                return if rest_right {
                    at(wrap_width - ink)
                } else {
                    left
                };
            }
            LinePlacement {
                offset: Pixels::ZERO,
                hangs,
                stretch: Some((slack / gaps as f32, counted)),
            }
        }
    }
}

pub(super) fn line_ranges(
    items: &[MeasureItem],
    image_sizes: &[Option<Size<Pixels>>],
    objects: &[Option<MeasuredInlineObject>],
    text_style: &TextStyle,
    wrap_width: Option<Pixels>,
    window: &mut Window,
) -> Vec<Range<usize>> {
    let total_len = items.iter().map(MeasureItem::len).sum::<usize>();
    let mut hard_lines = Vec::new();
    let mut line_start = 0;
    let mut item_start = 0;

    for item in items {
        if let MeasureItem::Text { text, .. } = item {
            for (newline, _) in text.match_indices('\n') {
                let newline = item_start + newline;
                hard_lines.push(line_start..newline);
                line_start = newline + 1;
            }
        }
        item_start += item.len();
    }
    hard_lines.push(line_start..total_len);

    let Some(wrap_width) = wrap_width else {
        return hard_lines;
    };
    let rem_size = window.rem_size();
    let font_size = text_style.font_size.to_pixels(rem_size);
    let mut wrapper = window
        .text_system()
        .line_wrapper(text_style.font(), font_size);
    let mut ranges = Vec::new();

    for hard_line in hard_lines {
        if hard_line.is_empty() {
            ranges.push(hard_line);
            continue;
        }
        let mut item_start = 0;
        let mut wrap_fragments = Vec::new();
        for (ix, item) in items.iter().enumerate() {
            let item_end = item_start + item.len();
            if item_end > hard_line.start && item_start < hard_line.end {
                match item {
                    MeasureItem::Text {
                        text, highlights, ..
                    } => {
                        let start = hard_line.start.max(item_start) - item_start;
                        let end = hard_line.end.min(item_end) - item_start;
                        if start < end {
                            push_text_wrap_fragments(
                                &mut wrap_fragments,
                                text,
                                highlights,
                                start..end,
                                text_style,
                                wrap_width,
                                window,
                            );
                        }
                    }
                    MeasureItem::Object { .. } => {
                        wrap_fragments.push(WrapLineFragment::element(
                            objects[ix].as_ref().unwrap().metrics.size.width,
                            IMAGE_LEN,
                        ));
                    }
                    MeasureItem::Image { .. } => {
                        if hard_line.start <= item_start && item_end <= hard_line.end {
                            wrap_fragments.push(WrapLineFragment::element(
                                image_sizes[ix]
                                    .expect("image size should be measured before wrapping")
                                    .width,
                                IMAGE_LEN,
                            ));
                        }
                    }
                }
            }
            item_start = item_end;
        }

        // The wrapper sums per-character widths, which can be narrower than the
        // shaped run (CoreText sets an isolated full-width `，` at half width).
        // Check each line against the shaped spans and re-wrap it tighter when
        // it overflows, so the painted line never exceeds `wrap_width`.
        let spans = shaped_spans(items, image_sizes, objects, text_style, &hard_line, window);
        let mut start = hard_line.start;
        while start < hard_line.end {
            let rest = fragments_from(&wrap_fragments, start - hard_line.start);
            let mut budget = wrap_width;
            let mut end = next_wrap(&mut wrapper, &rest, budget, start, hard_line.end);
            let mut overflow = spans_width(&spans, start..end) - wrap_width;
            // Shrink the wrapper's budget by the overflow until it breaks earlier,
            // doubling the step while the break stays put. A single glyph wider
            // than the line keeps its line and overflows as before.
            let mut step = overflow;
            while overflow > Pixels::ZERO {
                budget -= step.max(px(0.5));
                if budget <= Pixels::ZERO {
                    break;
                }
                let tighter = next_wrap(&mut wrapper, &rest, budget, start, hard_line.end);
                if tighter < end {
                    end = tighter;
                    overflow = spans_width(&spans, start..end) - wrap_width;
                    step = overflow;
                } else {
                    step = step * 2.;
                }
            }
            // The wrapper can also break a rest that fits: kerning makes a
            // shaped run narrower than its summed characters. A table column
            // sized to its measured text would drop its last character.
            if end < hard_line.end && spans_width(&spans, start..hard_line.end) <= wrap_width {
                end = hard_line.end;
            }
            ranges.push(start..end);
            start = end;
        }

        if hard_line.is_empty() {
            ranges.push(hard_line.clone());
        }
    }

    ranges
}

/// Where the first line of `fragments` (which start at byte `start`) wraps at
/// `wrap_width`; `end` when it all fits.
pub(super) fn next_wrap(
    wrapper: &mut gpui::LineWrapperHandle,
    fragments: &[WrapLineFragment],
    wrap_width: Pixels,
    start: usize,
    end: usize,
) -> usize {
    wrapper
        .wrap_line(fragments, wrap_width, gpui::IndentAdjustment::SameIndent)
        .next()
        .map_or(end, |boundary| (start + boundary.ix).min(end))
}

/// Painted width of `range`: in-context glyph advances of the shaped spans it
/// covers, plus the fixed spans that lie inside it.
pub(super) fn spans_width(spans: &[ShapedSpan], range: Range<usize>) -> Pixels {
    spans
        .iter()
        .map(|span| match span {
            ShapedSpan::Text {
                range: span_range,
                line,
                padding,
            } => {
                let start = range.start.max(span_range.start);
                let end = range.end.min(span_range.end);
                if start >= end {
                    return Pixels::ZERO;
                }
                line.x_for_index(end - span_range.start)
                    - line.x_for_index(start - span_range.start)
                    + *padding
            }
            ShapedSpan::Fixed {
                range: span_range,
                width,
            } => {
                if range.start <= span_range.start && span_range.end <= range.end {
                    *width
                } else {
                    Pixels::ZERO
                }
            }
        })
        .sum()
}

/// Appends the wrap fragments for `range` of `text`. The line wrapper
/// measures text fragments in the body font, so a span whose highlight sets
/// another family is shaped with the same run the renderer uses and enters
/// the wrapper as measured elements. Oversized spans retain word boundaries;
/// oversized words can break at grapheme boundaries without splitting Unicode.
pub(super) fn push_text_wrap_fragments<'a>(
    fragments: &mut Vec<WrapLineFragment<'a>>,
    text: &'a str,
    highlights: &[(Range<usize>, InlineHighlight)],
    range: Range<usize>,
    text_style: &TextStyle,
    wrap_width: Pixels,
    window: &mut Window,
) {
    let font_size = text_style.font_size.to_pixels(window.rem_size());
    let mut cursor = range.start;
    for (highlight_range, highlight) in highlights {
        if highlight.font_family.is_none() {
            continue;
        }
        let start = highlight_range.start.max(cursor);
        let end = highlight_range.end.min(range.end);
        if start >= end {
            continue;
        }
        if cursor < start {
            fragments.push(WrapLineFragment::text(&text[cursor..start]));
        }
        let span = &text[start..end];
        let rem_size = window.rem_size();
        let measured_font_size = highlight.font_size(font_size, rem_size);
        let measure = |text: &str| {
            let runs = text_runs(
                text.len(),
                text_style,
                &[(0..text.len(), highlight.clone())],
            );
            window
                .text_system()
                .layout_line(text, measured_font_size, &runs, None)
                .width
        };
        let insets = highlight.code_insets(measured_font_size, rem_size);
        let padding = insets.left + insets.right;
        let width = measure(span) + padding;
        if width <= wrap_width {
            fragments.push(WrapLineFragment::element(width, span.len()));
        } else {
            // The insets wrap each line of the span, not each piece of it, so
            // the pieces go in without them and `line_ranges` shrinks a line
            // that comes out too wide once its insets are added.
            for word in span.split_word_bounds() {
                let width = measure(word);
                if width + padding <= wrap_width {
                    fragments.push(WrapLineFragment::element(width, word.len()));
                } else {
                    for grapheme in word.graphemes(true) {
                        fragments
                            .push(WrapLineFragment::element(measure(grapheme), grapheme.len()));
                    }
                }
            }
        }
        cursor = end;
    }
    if cursor < range.end {
        fragments.push(WrapLineFragment::text(&text[cursor..range.end]));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn measure_image_size(
    ix: usize,
    source: &ImageSource,
    width: Option<DefiniteLength>,
    height: Option<DefiniteLength>,
    line_height: Pixels,
    rem_size: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Size<Pixels> {
    let intrinsic_size = if width.is_some() && height.is_some() {
        None
    } else {
        intrinsic_image_size(ix, source, width, height, window, cx)
    };
    image_size(width, height, intrinsic_size, line_height, rem_size)
}

pub(super) fn intrinsic_image_size(
    ix: usize,
    source: &ImageSource,
    width: Option<DefiniteLength>,
    height: Option<DefiniteLength>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Size<Pixels>> {
    let mut element = img(source.clone())
        .id(ix)
        .object_fit(ObjectFit::Contain)
        .max_w(relative(1.))
        .when_some(width, |this, width| this.w(width))
        .when_some(height, |this, height| this.h(height))
        .into_any_element();
    let measured_size = element.layout_as_root(AvailableSpace::min_size(), window, cx);

    if measured_size.width <= Pixels::ZERO || measured_size.height <= Pixels::ZERO {
        None
    } else {
        Some(measured_size)
    }
}

pub(super) fn image_size(
    width: Option<DefiniteLength>,
    height: Option<DefiniteLength>,
    intrinsic_size: Option<Size<Pixels>>,
    line_height: Pixels,
    rem_size: Pixels,
) -> Size<Pixels> {
    let base_size = AbsoluteLength::Pixels(line_height);
    match (width, height) {
        (Some(width), Some(height)) => size(
            width.to_pixels(base_size, rem_size),
            height.to_pixels(base_size, rem_size),
        ),
        (Some(width), None) => {
            let width = width.to_pixels(base_size, rem_size);
            let height = intrinsic_size
                .and_then(|intrinsic_size| {
                    (intrinsic_size.width > Pixels::ZERO && intrinsic_size.height > Pixels::ZERO)
                        .then(|| width * (intrinsic_size.height / intrinsic_size.width))
                })
                .unwrap_or(line_height);
            size(width, height)
        }
        (None, Some(height)) => {
            let height = height.to_pixels(base_size, rem_size);
            let width = intrinsic_size
                .and_then(|intrinsic_size| {
                    (intrinsic_size.width > Pixels::ZERO && intrinsic_size.height > Pixels::ZERO)
                        .then(|| height * (intrinsic_size.width / intrinsic_size.height))
                })
                .unwrap_or(height);
            size(width, height)
        }
        (None, None) => intrinsic_size.unwrap_or_else(|| inline_image_size_for_line(line_height)),
    }
}

/// The size an inline image without explicit dimensions holds while it has
/// not loaded: a compact square at three quarters of the line height, so the
/// line keeps its height until the image's own size is known.
pub(super) fn inline_image_size_for_line(line_height: Pixels) -> Size<Pixels> {
    let side = (line_height * 0.75).max(px(1.));
    size(side, side)
}

pub(super) fn shape_line(
    text: SharedString,
    font_size: Pixels,
    runs: &[TextRun],
    window: &mut Window,
) -> ShapedLine {
    window.text_system().shape_line(text, font_size, runs, None)
}

/// The line height GPUI's text layout gives a plain line in `text_style`.
/// Unlike `Window::line_height`, it is not first rounded to a whole logical
/// pixel, which would make a flow line taller than a plain one.
pub(super) fn plain_line_height(
    text_style: &TextStyle,
    rem_size: Pixels,
    window: &Window,
) -> Pixels {
    window.pixel_snap(
        text_style
            .line_height
            .to_pixels(text_style.font_size, rem_size),
    )
}
