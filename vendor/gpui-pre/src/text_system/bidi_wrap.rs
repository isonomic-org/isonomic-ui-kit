// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: Apache-2.0

//! Wrapping a line that holds right-to-left text in reading order.
//!
//! Shaping lays a whole line out in drawn order, where a right-to-left run
//! goes from its last character to its first. Cutting that layout from the
//! left would cut a right-to-left paragraph from its end. Here the line is
//! cut on its characters as they are read (rule L1's input), and each row is
//! then put in drawn order by itself (rules L1 and L2 of the Unicode
//! bidirectional algorithm), reusing the shaped glyphs and their advances.
//!
//! The result is one layout holding the rows one after another, each row's
//! glyphs in drawn order with x growing across the rows, and a wrap boundary
//! at the first glyph of every row after the first: the shape a wrapped
//! layout already has. Lines without right-to-left text are left alone,
//! unless a host set the paragraph to read right to left.

use std::ops::Range;

use smallvec::SmallVec;
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

use crate::{LineLayout, LineWrapper, Pixels, ShapedGlyph, ShapedRun, WrapBoundary, px};

/// `layout` (the shaped `text`) wrapped to `wrap_width` in reading order,
/// or `None` when `text` holds no right-to-left character.
pub(crate) fn wrap_in_reading_order(
    layout: &LineLayout,
    text: &str,
    wrap_width: Pixels,
    max_lines: Option<usize>,
    base_rtl: Option<bool>,
) -> Option<(LineLayout, SmallVec<[WrapBoundary; 1]>)> {
    if text.is_empty() || text.len() != layout.len || text.contains('\n') {
        return None;
    }
    let level = base_rtl.map(|rtl| if rtl { Level::rtl() } else { Level::ltr() });
    let info = BidiInfo::new(text, level);
    if (!info.has_rtl() && base_rtl != Some(true)) || info.paragraphs.len() != 1 {
        return None;
    }
    let glyphs = drawn_glyphs(layout);
    // The advance each byte offset draws.
    let mut widths = vec![px(0.); text.len()];
    for glyph in &glyphs {
        if let Some(width) = widths.get_mut(glyph.glyph.index) {
            *width += glyph.advance;
        }
    }
    let rows = cut_rows(text, &widths, wrap_width, max_lines);
    // The glyphs each byte offset draws, in drawn order.
    let mut by_byte: Vec<SmallVec<[usize; 1]>> = vec![SmallVec::new(); text.len()];
    for (ix, glyph) in glyphs.iter().enumerate() {
        if let Some(slot) = by_byte.get_mut(glyph.glyph.index) {
            slot.push(ix);
        }
    }
    let paragraph = &info.paragraphs[0];

    let mut runs: Vec<ShapedRun> = Vec::new();
    let mut boundaries = SmallVec::new();
    let mut x = px(0.);
    for (row_ix, row) in rows.iter().enumerate() {
        let mut row_start = true;
        let (levels, level_runs) = info.visual_runs(paragraph, row.clone());
        for run in level_runs {
            // The run's characters in the order they are drawn: each keeps
            // the shape its glyphs were given, but the order comes from the
            // levels, which the shaper may have resolved differently.
            let mut clusters: Vec<Range<usize>> = text[run.clone()]
                .grapheme_indices(true)
                .map(|(ix, grapheme)| run.start + ix..run.start + ix + grapheme.len())
                .collect();
            if levels.get(run.start).is_some_and(|level| level.is_rtl()) {
                clusters.reverse();
            }
            for cluster in clusters {
                let mut order: Vec<usize> = by_byte[cluster].iter().flatten().copied().collect();
                order.sort_unstable();
                let picked: Vec<&DrawnGlyph> = order.iter().map(|ix| &glyphs[*ix]).collect();
                let Some(left) = picked
                    .iter()
                    .map(|g| g.glyph.position.x)
                    .reduce(Pixels::min)
                else {
                    continue;
                };
                for glyph in &picked {
                    let mut placed = glyph.glyph.clone();
                    placed.position.x = x + (glyph.glyph.position.x - left);
                    let continues = !row_start
                        && runs
                            .last()
                            .is_some_and(|last| last.font_id == glyph.font_id);
                    if continues {
                        if let Some(last) = runs.last_mut() {
                            last.glyphs.push(placed);
                        }
                    } else {
                        if row_start && row_ix > 0 {
                            boundaries.push(WrapBoundary {
                                run_ix: runs.len(),
                                glyph_ix: 0,
                            });
                        }
                        runs.push(ShapedRun {
                            font_id: glyph.font_id,
                            glyphs: vec![placed],
                        });
                    }
                    row_start = false;
                }
                x += picked.iter().map(|g| g.advance).fold(px(0.), |a, b| a + b);
            }
        }
    }
    Some((
        LineLayout {
            font_size: layout.font_size,
            width: x,
            ascent: layout.ascent,
            descent: layout.descent,
            runs,
            len: layout.len,
        },
        boundaries,
    ))
}

struct DrawnGlyph {
    font_id: crate::FontId,
    glyph: ShapedGlyph,
    /// How far the next glyph drawn starts from this one.
    advance: Pixels,
}

/// Lists the glyphs of `layout`, the shaped `text`, from the left, as the
/// rest of the framework reads them. A shaper may list a right-to-left line
/// from its right, in reading order, and a line split by paragraph
/// separators one paragraph after another, each its own way. Reversing such
/// a listing, rather than sorting it, keeps a glyph drawn at its
/// neighbour's place (a mark, or a zero-width control) before the glyph
/// whose width it shares no part of.
pub(crate) fn list_from_the_left(layout: &mut LineLayout, text: &str) {
    // The piece of the line each glyph is shaped in: the paragraphs and,
    // between them, each separator by itself.
    let separators: Vec<usize> = text
        .char_indices()
        .filter(|(_, c)| matches!(c, '\r' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2029}'))
        .map(|(ix, _)| ix)
        .collect();
    let paragraph = |index: usize| {
        let before = separators.partition_point(|at| *at < index);
        2 * before + usize::from(separators.get(before) == Some(&index))
    };
    let mut glyphs: Vec<(crate::FontId, ShapedGlyph)> = layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(move |g| (run.font_id, g.clone())))
        .collect();
    let mut reversed = false;
    let mut start = 0;
    while start < glyphs.len() {
        let of = paragraph(glyphs[start].1.index);
        let end = glyphs[start..]
            .iter()
            .position(|(_, g)| paragraph(g.index) != of)
            .map_or(glyphs.len(), |len| start + len);
        let piece = &mut glyphs[start..end];
        if let (Some(first), Some(last)) = (piece.first(), piece.last())
            && first.1.position.x > last.1.position.x
        {
            piece.reverse();
            reversed = true;
        }
        start = end;
    }
    if !reversed {
        return;
    }
    let mut runs: Vec<ShapedRun> = Vec::new();
    for (font_id, glyph) in glyphs {
        match runs.last_mut() {
            Some(run) if run.font_id == font_id => run.glyphs.push(glyph),
            _ => runs.push(ShapedRun {
                font_id,
                glyphs: vec![glyph],
            }),
        }
    }
    layout.runs = runs;
}

/// Every glyph of `layout` in drawn order, from the left, with its advance.
/// A shaper may list a right-to-left line from its right, so the glyphs are
/// put in order by where they are drawn; glyphs drawn at one place, such as
/// a mark on its base, keep the order they were listed in.
fn drawn_glyphs(layout: &LineLayout) -> Vec<DrawnGlyph> {
    let mut flat: Vec<(crate::FontId, &ShapedGlyph)> = layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(move |g| (run.font_id, g)))
        .collect();
    flat.sort_by(|a, b| a.1.position.x.0.total_cmp(&b.1.position.x.0));
    flat.iter()
        .enumerate()
        .map(|(ix, (font_id, glyph))| {
            let next = flat
                .get(ix + 1)
                .map_or(layout.width, |(_, next)| next.position.x);
            DrawnGlyph {
                font_id: *font_id,
                glyph: (*glyph).clone(),
                advance: (next - glyph.position.x).max(px(0.)),
            }
        })
        .collect()
}

/// The rows `text` is cut into, in reading order: at line break
/// opportunities, else between characters for a word wider than the row.
/// Spaces that end a row count toward its width.
fn cut_rows(
    text: &str,
    widths: &[Pixels],
    wrap_width: Pixels,
    max_lines: Option<usize>,
) -> Vec<Range<usize>> {
    // Prefix sums: the width of bytes `a..b` is `sums[b] - sums[a]`.
    let mut sums = Vec::with_capacity(widths.len() + 1);
    sums.push(px(0.));
    for width in widths {
        let last = *sums.last().unwrap_or(&px(0.));
        sums.push(last + *width);
    }
    let width_of = |range: Range<usize>| sums[range.end] - sums[range.start];
    let mut breaks: Vec<usize> = LineWrapper::break_indices(text)
        .filter(|ix| *ix > 0 && *ix < text.len())
        .collect();
    breaks.push(text.len());

    let mut rows = Vec::new();
    let mut row_start = 0;
    let mut segment_start = 0;
    for segment_end in breaks {
        let full = |rows: &Vec<Range<usize>>| max_lines.is_some_and(|max| rows.len() + 1 >= max);
        // Spaces ending a row count toward its width, as they do when a
        // line is wrapped in drawn order, so a paragraph wraps the same
        // whichever wrapping it takes.
        let fits = |start: usize| width_of(start..segment_end) <= wrap_width;
        if !fits(row_start) && row_start < segment_start && !full(&rows) {
            rows.push(row_start..segment_start);
            row_start = segment_start;
        }
        // A word wider than a row is cut between its characters.
        while !fits(row_start) && !full(&rows) {
            let mut cut = row_start;
            for (ix, _) in text[row_start..segment_end].grapheme_indices(true) {
                let at = row_start + ix;
                if at > row_start && width_of(row_start..at) > wrap_width {
                    break;
                }
                cut = at;
            }
            if cut <= row_start {
                // Not even one character fits: it takes a row of its own.
                cut = text[row_start..]
                    .grapheme_indices(true)
                    .nth(1)
                    .map_or(segment_end, |(ix, _)| row_start + ix);
            }
            if cut >= segment_end {
                break;
            }
            rows.push(row_start..cut);
            row_start = cut;
        }
        segment_start = segment_end;
    }
    rows.push(row_start..text.len());
    rows
}

