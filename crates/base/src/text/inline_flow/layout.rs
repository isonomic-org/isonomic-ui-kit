use super::*;

pub(super) fn layout_measured_flow(
    items: &[MeasureItem],
    image_sizes: &[Option<Size<Pixels>>],
    prepared_objects: &[Option<MeasuredInlineObject>],
    text_style: &TextStyle,
    wrap_width: Option<Pixels>,
    align: RowAlign,
    window: &mut Window,
) -> InlineFlowLayout {
    #[cfg(test)]
    FLOW_LAYOUTS.with(|layouts| layouts.set(layouts.get() + 1));
    let rem_size = window.rem_size();
    let line_height = plain_line_height(text_style, rem_size, window);
    let total_len = items.iter().map(MeasureItem::len).sum::<usize>();
    if total_len == 0 {
        return InlineFlowLayout::default();
    }

    let objects = prepared_objects
        .iter()
        .map(|object| object.clone().map(|object| object.fit_text(wrap_width)))
        .collect::<Vec<_>>();
    // An image wider than the wrap is narrowed to it, in its ratio, the way
    // the image-alone path narrows with `max_w(relative(1.))`; text objects
    // already fit above. The measured sizes stay cached: this makes a
    // per-layout copy, as `fit_text` does for objects.
    let image_sizes = image_sizes
        .iter()
        .map(|image_size| {
            image_size.map(|mut size| {
                if let Some(wrap_width) = wrap_width
                    && size.width > wrap_width
                {
                    size.height *= wrap_width / size.width;
                    size.width = wrap_width;
                }
                size
            })
        })
        .collect::<Vec<_>>();
    let line_ranges = line_ranges(
        items,
        &image_sizes,
        &objects,
        text_style,
        wrap_width,
        window,
    );
    let font_size = text_style.font_size.to_pixels(rem_size);
    let mut fragments = Vec::new();
    let mut empty_lines = Vec::new();
    let mut max_width = Pixels::ZERO;
    let mut y = Pixels::ZERO;

    for line_range in line_ranges {
        let mut line_fragments = Vec::new();
        let mut line_width = Pixels::ZERO;
        // `LineLayout` is the metric source used by the text paint path. Its
        // descent is normalized positive by native backends, whereas
        // `FontMetrics::descent` remains signed. Start with the same shaped
        // body metrics used below for every text fragment rather than mixing
        // those two conventions through `TextSystem::baseline_offset`.
        let body_runs = text_runs(1, text_style, &[]);
        let body_line = shape_line(" ".into(), font_size, &body_runs, window);
        let body_baseline = centered_baseline(&body_line, line_height);
        // Like a plain text line, the body line box is the line height even
        // when the font's glyphs are taller; runs may overflow it as far as
        // body glyphs do.
        let body_overflow_above = (body_line.ascent - body_baseline).max(Pixels::ZERO);
        let body_overflow_below =
            (body_line.descent - (line_height - body_baseline)).max(Pixels::ZERO);
        let mut line_ascent = body_baseline;
        let mut line_descent = line_height - body_baseline;
        let mut item_start = 0;

        for (item_ix, item) in items.iter().enumerate() {
            let item_end = item_start + item.len();
            if item_end <= line_range.start {
                item_start = item_end;
                continue;
            }
            if item_start >= line_range.end {
                break;
            }

            match item {
                MeasureItem::Text {
                    text,
                    links,
                    highlights,
                } => {
                    let local_start = line_range.start.max(item_start) - item_start;
                    let local_end = line_range.end.min(item_end) - item_start;
                    for (segment, scale) in
                        text_size_ranges(text.len(), highlights, font_size, window.rem_size())
                    {
                        let start = local_start.max(segment.start);
                        let end = local_end.min(segment.end);
                        if start >= end {
                            continue;
                        }
                        let subtext = SharedString::from(text[start..end].to_string());
                        let mut highlights =
                            slice_ranges(highlights, start, end, |range, style| {
                                (range, style.clone())
                            });
                        let links =
                            slice_ranges(links, start, end, |range, link| (range, link.clone()));
                        let runs = text_runs(subtext.len(), text_style, &highlights);
                        let segment_font_size = font_size * scale;
                        let shaped_line =
                            shape_line(subtext.clone(), segment_font_size, &runs, window);
                        let is_code = highlights.iter().any(|(_, h)| h.font_size_scale.is_some());
                        let insets = code_insets(&highlights, segment_font_size, window.rem_size());
                        let width = shaped_line.width() + insets.left + insets.right;
                        let trim_end = subtext.trim_end_matches(is_gap).len();
                        let trim = FragmentTrim {
                            lead: subtext.len() - subtext.trim_start_matches(is_gap).len(),
                            end: trim_end,
                            trailing: shaped_line.width() - shaped_line.x_for_index(trim_end),
                            is_code,
                        };
                        // Measure the run by its glyph box. The body strut already
                        // carries the line's leading, so a run only has to fit its
                        // glyphs: leading of its own would make a smaller or
                        // differently proportioned run, such as inline code, push
                        // its line taller than a plain one. Positioning grows the
                        // box back to the line. The compact code background is
                        // painted independently.
                        let glyph_size = size(
                            width,
                            shaped_line.ascent + shaped_line.descent + insets.top + insets.bottom,
                        );
                        let baseline = shaped_line.ascent + insets.top;
                        let code_background = is_code
                            .then(|| {
                                code_background(
                                    &shaped_line,
                                    &runs,
                                    segment_font_size,
                                    &mut highlights,
                                    glyph_size,
                                    baseline,
                                    window,
                                )
                            })
                            .flatten();
                        line_ascent = line_ascent.max(baseline - body_overflow_above);
                        line_descent =
                            line_descent.max(glyph_size.height - baseline - body_overflow_below);
                        line_width += width;
                        line_fragments.push(LineFragmentLayout {
                            item_ix,
                            kind: LineFragmentKind::Text {
                                font_size: segment_font_size,
                                text: subtext,
                                links,
                                highlights,
                                code_background,
                            },
                            size: glyph_size,
                            source_range: start..end,
                            baseline: baseline,
                            trim: Some(trim),
                        });
                    }
                }
                MeasureItem::Object { .. } => {
                    let object = objects[item_ix].as_ref().unwrap().clone();
                    let metrics = object.metrics;
                    line_ascent = line_ascent.max(metrics.baseline);
                    line_descent = line_descent.max(metrics.size.height - metrics.baseline);
                    line_width += metrics.size.width;
                    line_fragments.push(LineFragmentLayout {
                        item_ix,
                        kind: LineFragmentKind::Object(Box::new(object)),
                        size: metrics.size,
                        source_range: 0..IMAGE_LEN,
                        baseline: metrics.baseline,
                        trim: None,
                    });
                }
                MeasureItem::Image { .. } => {
                    if line_range.start <= item_start && item_end <= line_range.end {
                        let size = image_sizes[item_ix]
                            .expect("image size should be measured before layout");
                        line_width += size.width;
                        let baseline = (size.height / 2. + body_baseline - line_height / 2.)
                            .max(Pixels::ZERO)
                            .min(size.height);
                        line_ascent = line_ascent.max(baseline);
                        line_descent = line_descent.max(size.height - baseline);
                        line_fragments.push(LineFragmentLayout {
                            item_ix,
                            kind: LineFragmentKind::Image,
                            size,
                            source_range: 0..IMAGE_LEN,
                            baseline: baseline,
                            trim: None,
                        });
                    }
                }
            }

            item_start = item_end;
        }

        let wraps = line_range.end < total_len && byte_at(items, line_range.end) != Some('\n');
        let starts_line = line_range.start == 0
            || line_range
                .start
                .checked_sub(1)
                .is_some_and(|before| byte_at(items, before) == Some('\n'));
        let placement = place_line(
            &line_fragments,
            line_width,
            wrap_width,
            align,
            wraps,
            starts_line,
        );
        if line_range.is_empty() {
            empty_lines.push((
                line_range.start,
                Bounds::new(
                    point(placement.offset, y),
                    size(Pixels::ZERO, line_ascent + line_descent),
                ),
            ));
        }
        let mut x = placement.offset;
        for (fragment_ix, mut fragment) in line_fragments.into_iter().enumerate() {
            let mut stretch = placement.stretch.as_ref().and_then(|(extra, pieces)| {
                let (gaps, count) = pieces[fragment_ix].clone();
                (count > 0).then(|| {
                    fragment.size.width += *extra * count as f32;
                    FlowPiece {
                        extra: *extra,
                        gaps,
                        clamp: false,
                    }
                })
            });
            // Spaces hanging past the edge are cut at it, as is a caret
            // after them.
            let hang = placement
                .hangs
                .get(fragment_ix)
                .copied()
                .unwrap_or_default();
            if let Some(wrap_width) = wrap_width
                && hang > Pixels::ZERO
                && matches!(fragment.kind, LineFragmentKind::Text { .. })
            {
                let over = (x + fragment.size.width - wrap_width).min(hang);
                if over > Pixels::ZERO {
                    fragment.size.width -= over;
                    let piece = stretch.get_or_insert(FlowPiece {
                        extra: Pixels::ZERO,
                        gaps: 0..0,
                        clamp: true,
                    });
                    piece.clamp = true;
                }
            }
            // Give a text run's glyph box equal leading on both sides, as
            // much as the line allows: its glyphs are painted centered in the
            // box, so this keeps them on the line's baseline, and a body run
            // gets exactly the line box. The leading is negative where the
            // glyphs overflow the line, as a plain text line's do.
            let leading = match fragment.kind {
                LineFragmentKind::Text { .. } => (line_ascent - fragment.baseline)
                    .min(line_descent - (fragment.size.height - fragment.baseline))
                    .max(-fragment.size.height / 2.),
                _ => Pixels::ZERO,
            };
            fragment.size.height += leading * 2.;
            fragment.baseline += leading;
            let origin = point(x, y + line_ascent - fragment.baseline);
            let selection_bounds = Bounds::new(
                point(x, y),
                size(fragment.size.width, line_ascent + line_descent),
            );
            let positioned = match fragment.kind {
                LineFragmentKind::Object(object) => PositionedFragment::Object {
                    item_ix: fragment.item_ix,
                    origin,
                    object,
                    selection_bounds,
                },
                LineFragmentKind::Text {
                    font_size,
                    text,
                    links,
                    highlights,
                    code_background,
                } => PositionedFragment::Text {
                    item_ix: fragment.item_ix,
                    origin,
                    size: fragment.size,
                    source_range: fragment.source_range,
                    selection_bounds,
                    font_size,
                    text,
                    links,
                    highlights,
                    code_background: code_background
                        .map(|code| code.offset(origin + point(Pixels::ZERO, leading))),
                    stretch,
                },
                LineFragmentKind::Image => PositionedFragment::Image {
                    item_ix: fragment.item_ix,
                    origin,
                    size: fragment.size,
                },
            };
            x += fragment.size.width;
            fragments.push(positioned);
        }

        max_width = max_width.max(line_width).max(x);
        y += line_ascent + line_descent;
    }

    InlineFlowLayout {
        fragments,
        empty_lines,
        size: size(max_width, y),
        wrap_width,
    }
}
