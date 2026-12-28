use super::*;

pub(super) fn diagnostic_highlight_style(
    severity: crate::input::DiagnosticSeverity,
    colors: crate::input::DiagnosticColors,
) -> HighlightStyle {
    let color = match severity {
        crate::input::DiagnosticSeverity::Error => colors.error,
        crate::input::DiagnosticSeverity::Warning => colors.warning,
        crate::input::DiagnosticSeverity::Info => colors.info,
        crate::input::DiagnosticSeverity::Hint => colors.hint,
    };
    HighlightStyle {
        underline: Some(UnderlineStyle {
            color: Some(color),
            thickness: px(1.),
            wavy: true,
        }),
        ..Default::default()
    }
}

/// The space a gutter keeps between its numbers and the text.
pub(super) fn gutter_gap(gutter: &crate::input::GutterStyle) -> Pixels {
    gutter.gap.unwrap_or(LINE_NUMBER_RIGHT_MARGIN).max(px(0.))
}

/// The editor's font with the gutter's family put in, when it sets one.
pub(super) fn gutter_font(mut font: gpui::Font, gutter: &crate::input::GutterStyle) -> gpui::Font {
    if let Some(family) = gutter.font_family.clone() {
        font.family = family;
    }
    font
}

/// The buffer bytes behind the visible rows, folded text included, so a query
/// finds every decoration that can paint in them. The end is the start of the
/// first line below the viewport, so it also takes a fold whose row is the last
/// one shown.
pub(super) fn visible_buffer_span(
    text: &Rope,
    display_map: &DisplayMap,
    visible_range: &Range<usize>,
) -> Range<usize> {
    if visible_range.is_empty() {
        return 0..0;
    }
    let last_row = display_map.buffer_line_to_display_row(visible_range.end - 1);
    let end = if last_row + 1 < display_map.display_row_count() {
        text.line_start_offset(display_map.display_row_to_buffer_line(last_row + 1))
    } else {
        text.len()
    };
    text.line_start_offset(visible_range.start)..end
}

/// `height` rounded up to a whole device pixel.
pub(super) fn ceil_to_device_pixel(height: Pixels, scale_factor: f32) -> Pixels {
    px((f32::from(height) * scale_factor).ceil() / scale_factor)
}

impl<M: InputModeKind> TextElement<M> {
    pub(super) fn layout_hover_highlight(
        &self,
        last_layout: &LastLayout,
        bounds: &Bounds<Pixels>,
        cx: &mut App,
    ) -> Option<Path<Pixels>> {
        let state = self.state.read(cx);
        let Some(symbol_range) = state.extras.hover_symbol_range() else {
            return None;
        };

        Self::layout_match_range(symbol_range, last_layout, bounds)
    }
}

/// Snap run boundaries to char boundaries of `text` and cap them at its
/// length. Style ranges are byte offsets that can drift off char boundaries
/// (a stale syntax tree, a range in the wrong coordinate space) and the
/// platform text system panics when a run splits a multi-byte character.
///
/// Returns `None` when the runs are already aligned (the common case).
pub(in super::super) fn align_runs_to_char_boundaries(
    text: &str,
    runs: &[TextRun],
) -> Option<Vec<TextRun>> {
    let mut end = 0;
    let aligned = runs.iter().all(|run| {
        end += run.len;
        end <= text.len() && text.is_char_boundary(end)
    });
    if aligned {
        return None;
    }

    let mut result = Vec::with_capacity(runs.len());
    let mut cursor = 0;
    let mut raw_end = 0;
    for run in runs {
        raw_end = (raw_end + run.len).min(text.len());
        let mut end = raw_end;
        while !text.is_char_boundary(end) {
            end += 1;
        }
        if end > cursor {
            result.push(TextRun {
                len: end - cursor,
                ..run.clone()
            });
            cursor = end;
        }
    }

    Some(result)
}

pub(super) fn split_runs_by_bg_segments(
    start_offset: usize,
    runs: &[TextRun],
    bg_segments: &[(Range<usize>, Hsla)],
) -> Vec<TextRun> {
    let mut result = vec![];

    let mut cursor = start_offset;
    for run in runs {
        let mut run_start = cursor;
        let run_end = cursor + run.len;

        for (bg_range, bg_color) in bg_segments {
            if run_end <= bg_range.start || run_start >= bg_range.end {
                continue;
            }

            // Overlap exists
            if run_start < bg_range.start {
                // Add the part before the background range
                result.push(TextRun {
                    len: bg_range.start - run_start,
                    ..run.clone()
                });
            }

            // Add the overlapping part with background color
            let overlap_start = run_start.max(bg_range.start);
            let overlap_end = run_end.min(bg_range.end);
            let text_color = if bg_color.l >= 0.5 {
                gpui::black()
            } else {
                gpui::white()
            };

            let run_len = overlap_end.saturating_sub(overlap_start);
            if run_len > 0 {
                result.push(TextRun {
                    len: run_len,
                    color: text_color,
                    ..run.clone()
                });

                cursor = bg_range.end;
                run_start = cursor;
            }
        }

        if run_end > cursor {
            // Add the part after the background range
            result.push(TextRun {
                len: run_end - cursor,
                ..run.clone()
            });
        }

        cursor = run_end;
    }

    result
}
