use super::*;

/// `text` shaped and wrapped in the direction the host gave, when there is
/// one and the patched framework that reads it is in use.
#[cfg(all(feature = "bidi-direction", not(feature = "gpui-fast")))]
pub(super) fn with_base_direction(text: StyledText, base_rtl: Option<bool>) -> StyledText {
    match base_rtl {
        Some(rtl) => text.with_base_direction(rtl),
        None => text,
    }
}

#[cfg(not(all(feature = "bidi-direction", not(feature = "gpui-fast"))))]
pub(super) fn with_base_direction(text: StyledText, _: Option<bool>) -> StyledText {
    text
}

pub(super) fn paint_text_line(
    window: &mut Window,
    origin: Point<Pixels>,
    width: Pixels,
    line: TextLine,
) {
    if width <= Pixels::ZERO {
        return;
    }
    let thickness = TEXT_LINE_THICKNESS;
    match line.kind {
        TextLineKind::Underline | TextLineKind::WavyUnderline => window.paint_underline(
            origin,
            width,
            &gpui::UnderlineStyle {
                thickness,
                color: Some(line.color),
                wavy: line.kind == TextLineKind::WavyUnderline,
            },
        ),
        TextLineKind::Strike => window.paint_strikethrough(
            origin,
            width,
            &gpui::StrikethroughStyle {
                thickness,
                color: Some(line.color),
            },
        ),
        TextLineKind::DottedUnderline => {
            for x in dot_offsets(width, thickness) {
                window.paint_quad(gpui::fill(
                    Bounds::new(point(origin.x + x, origin.y), size(thickness, thickness)),
                    line.color,
                ));
            }
        }
    }
}

/// The carets at the two ends of `range` in `text_layout`, spanning the
/// laid-out `row` when the text is one piece of a row.
pub(super) fn range_carets(
    text_layout: &AlignedLayout,
    range: &Range<usize>,
    row: Option<Bounds<Pixels>>,
) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    let caret = |index| {
        let position = text_layout.position_for_index(index)?;
        Some(match row {
            Some(row) => crate::touch_selection::caret_line_box(
                point(position.x, row.top()),
                row.size.height,
            ),
            None => crate::touch_selection::caret_line_box(position, text_layout.line_height()),
        })
    };
    Some((caret(range.start)?, caret(range.end)?))
}

/// Shared by paint and Copy: project the current gesture onto the same shaped
/// UTF-8 text, including rendered inline-code spacing.
pub(super) fn project_selection(
    text: &str,
    text_layout: &impl SelectionGeometry,
    selection_bounds: Option<Bounds<Pixels>>,
    selection_start: Point<Pixels>,
    selection_end: Point<Pixels>,
) -> Option<Selection> {
    if text.is_empty() {
        return None;
    }
    let line_height = text_layout.line_height();
    let (rows_top, rows_bottom) = match selection_bounds {
        Some(bounds) => (bounds.top(), bounds.bottom()),
        None => text_layout.rows_extent(),
    };
    let band_top = selection_start.y.min(selection_end.y);
    let band_bottom = selection_start.y.max(selection_end.y);
    if rows_bottom <= band_top || rows_top > band_bottom {
        return None;
    }
    if band_top < rows_top && band_bottom >= rows_bottom && text_layout.len() >= text.len() {
        return Some((0..text.len()).into());
    }

    let mut selection: Option<Selection> = None;
    for (offset, c) in text.char_indices() {
        let Some(pos) = text_layout.position_for_index(offset) else {
            continue;
        };
        let next_offset = offset + c.len_utf8();
        let mut char_width = line_height.half();
        if let Some(next_pos) = text_layout.position_for_index(next_offset)
            && next_pos.y == pos.y
        {
            char_width = next_pos.x - pos.x;
        }
        let selection_pos = selection_bounds.map_or(pos, |bounds| point(pos.x, bounds.top()));
        let selection_height = selection_bounds.map_or(line_height, |bounds| bounds.size.height);
        if point_in_text_selection(
            selection_pos,
            char_width,
            selection_start,
            selection_end,
            selection_height,
        ) {
            selection
                .get_or_insert_with(|| Selection::new(offset, offset))
                .end = next_offset;
        }
    }
    selection
}

/// Check if a `pos` is within a `bounds`, considering multi-line selections.
pub(in super::super) fn point_in_text_selection(
    pos: Point<Pixels>,
    char_width: Pixels,
    selection_start: Point<Pixels>,
    selection_end: Point<Pixels>,
    line_height: Pixels,
) -> bool {
    let point_in_line = |point: Point<Pixels>| point.y >= pos.y && point.y < pos.y + line_height;
    let top = selection_start.y.min(selection_end.y);
    let bottom = selection_start.y.max(selection_end.y);
    let x = pos.x + char_width.half();

    // Out of the vertical bounds
    if pos.y + line_height <= top || pos.y > bottom {
        return false;
    }

    // Treat the selection as single-line when both drag points fall within the
    // same rendered line, even if their y coordinates differ inside that line.
    if point_in_line(selection_start) && point_in_line(selection_end) {
        let left = selection_start.x.min(selection_end.x);
        let right = selection_start.x.max(selection_end.x);
        return x >= left && x <= right;
    }

    let (top_point, bottom_point) = if selection_start.y < selection_end.y {
        (selection_start, selection_end)
    } else {
        (selection_end, selection_start)
    };
    let is_top_line = point_in_line(top_point);
    let is_bottom_line = point_in_line(bottom_point);

    if is_top_line {
        return x >= top_point.x;
    } else if is_bottom_line {
        return x <= bottom_point.x;
    } else {
        return true;
    }
}
