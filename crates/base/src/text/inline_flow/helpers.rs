use super::*;

/// The union of the flow's rows, in window coordinates, spanning the flow's
/// width, with the heights of its first and last rows.
pub(super) fn paragraph_rows(
    fragments: &[PositionedFragment],
    bounds: Bounds<Pixels>,
) -> ParagraphRows {
    let rows = fragments.iter().filter_map(|fragment| match fragment {
        PositionedFragment::Object {
            selection_bounds, ..
        }
        | PositionedFragment::Text {
            selection_bounds, ..
        } => Some(*selection_bounds),
        PositionedFragment::Image { .. } => None,
    });
    let mut first: Option<Bounds<Pixels>> = None;
    let mut last: Option<Bounds<Pixels>> = None;
    for row in rows {
        if first.is_none_or(|first| row.top() < first.top()) {
            first = Some(row);
        }
        if last.is_none_or(|last| row.bottom() > last.bottom()) {
            last = Some(row);
        }
    }
    let (Some(first), Some(last)) = (first, last) else {
        return ParagraphRows::single(bounds);
    };
    ParagraphRows {
        bounds: Bounds::from_corners(
            point(bounds.left(), bounds.top() + first.top()),
            point(bounds.right(), bounds.top() + last.bottom()),
        ),
        first_row_height: first.size.height,
        last_row_height: last.size.height,
    }
}

/// Intrinsic width for table sizing, using the same objects and wrapping inputs as painting.
pub(in super::super) fn intrinsic_width(
    items: &[InlineFlowItem],
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let items = items.iter().map(MeasureItem::from).collect::<Vec<_>>();
    let line_height = window.line_height();
    let rem_size = window.rem_size();
    let images = items
        .iter()
        .enumerate()
        .map(|(ix, item)| match item {
            MeasureItem::Image {
                source,
                width,
                height,
            } => Some(measure_image_size(
                ix,
                source,
                *width,
                *height,
                line_height,
                rem_size,
                window,
                cx,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    layout_flow(&items, &images, &window.text_style(), None, window, cx)
        .size
        .width
}

pub(super) fn prepare_objects(
    items: &[MeasureItem],
    text_style: &TextStyle,
    window: &mut Window,
    cx: &mut App,
) -> Vec<Option<MeasuredInlineObject>> {
    items
        .iter()
        .map(|item| match item {
            MeasureItem::Object {
                text,
                id,
                renderer,
                style,
            } => {
                let style = text_style.clone().highlight(*style);
                let context = super::super::InlineRenderContext::new(
                    style.clone(),
                    style.font_size.to_pixels(window.rem_size()),
                    style.line_height_in_pixels(window.rem_size()),
                    window.rem_size(),
                );
                // Must be the id `InlineObject` paints under: GPUI asserts a
                // stateful child (a plugin's HoverCard) sees the same id path
                // in request_layout as in prepaint, and the element is laid
                // out here but painted inside `InlineObject`.
                Some(window.with_id(("inline-object", *id), |window| {
                    let element = window
                        .with_text_style(Some(style.subtract(&Default::default())), |window| {
                            renderer(&context, window, cx)
                        });
                    MeasuredInlineObject::measure(text, element, &style, window, cx)
                }))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn layout_flow(
    items: &[MeasureItem],
    image_sizes: &[Option<Size<Pixels>>],
    text_style: &TextStyle,
    wrap_width: Option<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> InlineFlowLayout {
    let objects = prepare_objects(items, text_style, window, cx);
    layout_measured_flow(
        items,
        image_sizes,
        &objects,
        text_style,
        wrap_width,
        RowAlign::Left,
        window,
    )
}

/// The character at byte `offset` of the flow's text, `None` past its end or
/// on an image or custom node.
pub(super) fn byte_at(items: &[MeasureItem], offset: usize) -> Option<char> {
    let mut start = 0;
    for item in items {
        let end = start + item.len();
        if offset < end {
            return match item {
                MeasureItem::Text { text, .. } => text.get(offset - start..)?.chars().next(),
                _ => None,
            };
        }
        start = end;
    }
    None
}

/// The rounded box behind a code span, relative to the fragment: centered on
/// the capital-height body of the text, with the descender room shared
/// between both sides instead of added only below. Takes the background
/// color out of `highlights`, so the text does not paint it a second time
/// at the full line height.
pub(super) fn code_background(
    shaped_line: &ShapedLine,
    runs: &[TextRun],
    font_size: Pixels,
    highlights: &mut [(Range<usize>, InlineHighlight)],
    fragment_size: Size<Pixels>,
    baseline: Pixels,
    window: &Window,
) -> Option<CodeBox> {
    let cap_height = runs
        .iter()
        .map(|run| {
            let font = window.text_system().resolve_font(&run.font);
            window.text_system().cap_height(font, font_size)
        })
        .fold(Pixels::ZERO, Pixels::max);
    let vertical_padding = font_size * 0.125 + shaped_line.descent / 2.;
    let color = highlights
        .iter()
        .find_map(|(_, h)| h.style.background_color);
    let mut style = highlights
        .iter()
        .find_map(|(_, h)| h.code_style.clone())
        .unwrap_or_default();
    if style.background.is_none() {
        style.background = color.map(Into::into);
    }
    for (_, highlight) in highlights.iter_mut() {
        highlight.style.background_color = None;
    }
    let insets = code_insets(highlights, font_size, window.rem_size());
    let top = if style.padding.top.is_some() {
        shaped_line.ascent - cap_height + insets.top
    } else {
        vertical_padding
            + style
                .border_widths
                .top
                .map(|width| width.to_pixels(window.rem_size()))
                .unwrap_or_default()
    };
    let bottom = if style.padding.bottom.is_some() {
        shaped_line.descent + insets.bottom
    } else {
        vertical_padding
            + style
                .border_widths
                .bottom
                .map(|width| width.to_pixels(window.rem_size()))
                .unwrap_or_default()
    };
    Some(CodeBox {
        bounds: Bounds::new(
            point(Pixels::ZERO, baseline - cap_height - top),
            size(fragment_size.width, cap_height + top + bottom),
        ),
        style: Arc::new(style),
    })
}

/// `fragments` with their first `skip` bytes dropped. Wrap boundaries fall on
/// character or element starts, so a text fragment is split on a char boundary.
pub(super) fn fragments_from<'a>(
    fragments: &[WrapLineFragment<'a>],
    skip: usize,
) -> Vec<WrapLineFragment<'a>> {
    let mut offset = 0;
    let mut out = Vec::with_capacity(fragments.len());
    for fragment in fragments {
        let len = match fragment {
            WrapLineFragment::Text { text } => text.len(),
            WrapLineFragment::Element { len_utf8, .. } => *len_utf8,
        };
        if offset + len <= skip {
            offset += len;
            continue;
        }
        out.push(match fragment {
            WrapLineFragment::Text { text } => {
                WrapLineFragment::text(&text[skip.saturating_sub(offset)..])
            }
            WrapLineFragment::Element { width, len_utf8 } => {
                WrapLineFragment::element(*width, *len_utf8)
            }
        });
        offset += len;
    }
    out
}

pub(super) fn shaped_spans(
    items: &[MeasureItem],
    image_sizes: &[Option<Size<Pixels>>],
    objects: &[Option<MeasuredInlineObject>],
    text_style: &TextStyle,
    hard_line: &Range<usize>,
    window: &mut Window,
) -> Vec<ShapedSpan> {
    let font_size = text_style.font_size.to_pixels(window.rem_size());
    let mut spans = Vec::new();
    let mut item_start = 0;
    for (ix, item) in items.iter().enumerate() {
        let item_end = item_start + item.len();
        if item_end > hard_line.start && item_start < hard_line.end {
            match item {
                MeasureItem::Text {
                    text, highlights, ..
                } => {
                    let local_start = hard_line.start.max(item_start) - item_start;
                    let local_end = hard_line.end.min(item_end) - item_start;
                    for (segment, scale) in
                        text_size_ranges(text.len(), highlights, font_size, window.rem_size())
                    {
                        let start = local_start.max(segment.start);
                        let end = local_end.min(segment.end);
                        if start >= end {
                            continue;
                        }
                        let highlights = slice_ranges(highlights, start, end, |range, style| {
                            (range, style.clone())
                        });
                        let runs = text_runs(end - start, text_style, &highlights);
                        let line = Box::new(shape_line(
                            SharedString::from(text[start..end].to_string()),
                            font_size * scale,
                            &runs,
                            window,
                        ));
                        let insets = code_insets(&highlights, font_size * scale, window.rem_size());
                        let padding = insets.left + insets.right;
                        spans.push(ShapedSpan::Text {
                            range: item_start + start..item_start + end,
                            line,
                            padding,
                        });
                    }
                }
                MeasureItem::Object { .. } => spans.push(ShapedSpan::Fixed {
                    range: item_start..item_end,
                    width: objects[ix].as_ref().unwrap().metrics.size.width,
                }),
                MeasureItem::Image { .. } => {
                    if let Some(size) = image_sizes[ix] {
                        spans.push(ShapedSpan::Fixed {
                            range: item_start..item_end,
                            width: size.width,
                        });
                    }
                }
            }
        }
        item_start = item_end;
    }
    spans
}

/// Returns where GPUI text painting puts the baseline of `shaped_line` in a
/// box `line_height` tall: centered, even when the glyphs overflow the box.
/// `ShapedLine::descent` is positive; do not substitute the signed
/// `FontMetrics::descent` exposed by `TextSystem::baseline_offset` here.
pub(super) fn centered_baseline(shaped_line: &ShapedLine, line_height: Pixels) -> Pixels {
    (line_height - shaped_line.ascent - shaped_line.descent) / 2. + shaped_line.ascent
}

pub(in super::super) fn slice_ranges<T, U>(
    ranges: &[(Range<usize>, T)],
    start: usize,
    end: usize,
    map: impl Fn(Range<usize>, &T) -> U,
) -> Vec<U> {
    ranges
        .iter()
        .filter_map(|(range, value)| {
            let clipped_start = range.start.max(start);
            let clipped_end = range.end.min(end);
            (clipped_start < clipped_end)
                .then(|| map((clipped_start - start)..(clipped_end - start), value))
        })
        .collect()
}
