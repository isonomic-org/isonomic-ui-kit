// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Paragraph alignment: where each laid-out row of a paragraph sits in the
//! paragraph's width, and how far justified rows stretch their spaces.
//!
//! Shaping lays every row out from its own left edge. [`AlignedRows`] maps a
//! row's shaped x to where it is drawn and back, so painting, carets, hit
//! testing and selection all read the same rows.

use std::{ops::Range, sync::Arc};

use gpui::{
    App, DecorationRun, LineLayout, Pixels, Point, ShapedGlyph, ShapedRun, TextAlign, TextLayout,
    TextRun, Window, WrappedLineLayout, point,
};

use crate::LayoutDirection;

/// How the rows of a paragraph sit in its width.
///
/// `Start` and `End` follow the paragraph's direction: in a right-to-left
/// paragraph the start is the right edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ParagraphAlign {
    /// Rows begin at the start edge.
    #[default]
    Start,
    /// Rows are centered.
    Center,
    /// Rows end at the end edge.
    End,
    /// Rows fill the width by widening the spaces between words. The last
    /// row of a paragraph and a row that ends with a hard line break sit at
    /// the start edge.
    Justify,
}

impl ParagraphAlign {
    /// The physical alignment of the rows of a paragraph read in `direction`.
    pub(crate) fn resolve(self, direction: LayoutDirection) -> RowAlign {
        let rtl = direction.is_rtl();
        match self {
            Self::Start if rtl => RowAlign::Right,
            Self::Start => RowAlign::Left,
            Self::Center => RowAlign::Center,
            Self::End if rtl => RowAlign::Left,
            Self::End => RowAlign::Right,
            Self::Justify => RowAlign::Justify { rest_right: rtl },
        }
    }
}

/// A paragraph alignment resolved to physical edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RowAlign {
    #[default]
    Left,
    Center,
    Right,
    /// Rows that end at a soft wrap fill the width; the others sit on the
    /// right edge when `rest_right`, else on the left.
    Justify {
        rest_right: bool,
    },
}

impl From<TextAlign> for RowAlign {
    fn from(align: TextAlign) -> Self {
        match align {
            TextAlign::Left => Self::Left,
            TextAlign::Center => Self::Center,
            TextAlign::Right => Self::Right,
        }
    }
}

/// Where one row is drawn: shaped row x `rx` (from the row's own left edge)
/// is drawn at `offset + rx`, plus `extra` for every stretched space before
/// it. A stretched space is drawn `extra` wider than it was shaped.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RowShift {
    offset: Pixels,
    extra: Pixels,
    /// The shaped left edge and width of each stretched space, by x.
    gaps: Vec<(Pixels, Pixels)>,
    /// What is drawn is kept between these: spaces hanging past the edge a
    /// row is aligned to are drawn at that edge, as is a caret after them.
    min: Pixels,
    max: Pixels,
}

impl Default for RowShift {
    fn default() -> Self {
        Self {
            offset: Pixels::ZERO,
            extra: Pixels::ZERO,
            gaps: Vec::new(),
            min: gpui::px(f32::NEG_INFINITY),
            max: gpui::px(f32::INFINITY),
        }
    }
}

impl RowShift {
    /// Keeps the hanging spaces of a row whose ink spans `ink` (shaped) at
    /// the edges of `width`.
    fn hang(mut self, ink: (Pixels, Pixels), width: Pixels) -> Self {
        let (left, right) = (self.x(ink.0), self.x(ink.1));
        self.min = left.min(Pixels::ZERO);
        self.max = right.max(width);
        self
    }

    fn is_identity(&self) -> bool {
        self.offset == Pixels::ZERO && (self.extra == Pixels::ZERO || self.gaps.is_empty())
    }

    /// Where shaped row x `rx` is drawn, past the text's left edge.
    pub(crate) fn x(&self, rx: Pixels) -> Pixels {
        self.unclamped_x(rx).clamp(self.min, self.max)
    }

    fn unclamped_x(&self, rx: Pixels) -> Pixels {
        let mut added = Pixels::ZERO;
        for (k, &(left, width)) in self.gaps.iter().enumerate() {
            if rx <= left {
                break;
            }
            if rx < left + width {
                let within = (rx - left) / width;
                return self.offset + rx + self.extra * (k as f32 + within);
            }
            added = self.extra * (k + 1) as f32;
        }
        self.offset + rx + added
    }

    /// The shaped row x drawn at `x` past the text's left edge: the inverse
    /// of [`Self::x`], a point inside a stretched space landing in the space
    /// in proportion.
    pub(crate) fn layout_x(&self, x: Pixels) -> Pixels {
        let x = x - self.offset;
        for (k, &(left, width)) in self.gaps.iter().enumerate() {
            let start = left + self.extra * k as f32;
            let end = left + width + self.extra * (k + 1) as f32;
            if x < start {
                return x - self.extra * k as f32;
            }
            if x <= end {
                return if end > start {
                    left + width * ((x - start) / (end - start))
                } else {
                    left
                };
            }
        }
        x - self.extra * self.gaps.len() as f32
    }
}

/// The rows of one laid-out text, in row order, and where each is drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AlignedRows {
    rows: Vec<RowShift>,
    identity: bool,
}

/// One row of a wrapped line: its glyphs, in the order they paint, and its
/// shaped extent.
pub(crate) struct LineRow<'a> {
    pub(crate) glyphs: Vec<(&'a ShapedRun, &'a ShapedGlyph)>,
    pub(crate) start_x: Pixels,
    pub(crate) end_x: Pixels,
    /// Whether a soft wrap ends the row.
    pub(crate) wraps: bool,
    /// Whether the row starts its hard line.
    first: bool,
}

pub(crate) fn line_rows(line: &WrappedLineLayout) -> Vec<LineRow<'_>> {
    let layout = &line.unwrapped_layout;
    let glyphs = layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(move |glyph| (run, glyph)))
        .collect::<Vec<_>>();
    let mut run_offsets = Vec::with_capacity(layout.runs.len());
    let mut offset = 0;
    for run in &layout.runs {
        run_offsets.push(offset);
        offset += run.glyphs.len();
    }
    let starts = line
        .wrap_boundaries
        .iter()
        .map(|boundary| run_offsets[boundary.run_ix] + boundary.glyph_ix)
        .collect::<Vec<_>>();
    let mut rows = Vec::with_capacity(starts.len() + 1);
    let mut from = 0;
    for (ix, to) in starts.iter().copied().chain([glyphs.len()]).enumerate() {
        let start_x = if ix == 0 {
            Pixels::ZERO
        } else {
            glyphs[from].1.position.x
        };
        let end_x = glyphs
            .get(to)
            .map_or(layout.width, |glyph| glyph.1.position.x);
        rows.push(LineRow {
            glyphs: glyphs[from..to.max(from)].to_vec(),
            start_x,
            end_x,
            wraps: ix < starts.len(),
            first: ix == 0,
        });
        from = to.max(from);
    }
    rows
}

/// Whether a space is widened on a justified row.
pub(crate) fn is_gap(ch: char) -> bool {
    ch.is_whitespace() && ch != '\n'
}

impl AlignedRows {
    /// Every row drawn where it was shaped.
    pub(crate) fn identity() -> Self {
        Self {
            rows: Vec::new(),
            identity: true,
        }
    }

    /// The rows of `lines` (the hard lines of `text`, in order) aligned by
    /// `align` in `width`. Rows the host set right to left (`rtl`) may
    /// start with spaces that hang past the left edge, so they are measured
    /// even when aligned left.
    pub(crate) fn new(
        lines: &[Arc<WrappedLineLayout>],
        text: &str,
        align: RowAlign,
        width: Pixels,
        rtl: bool,
    ) -> Self {
        if align == RowAlign::Left && !rtl {
            return Self::identity();
        }
        let mut rows = Vec::new();
        let mut line_start = 0;
        for line in lines {
            let char_at = |index: usize| {
                text.get(line_start + index..)
                    .and_then(|rest| rest.chars().next())
            };
            // Only a line wrapped in reading order has right-to-left rows.
            let line_rtl = rtl
                && text
                    .get(line_start..line_start + line.len())
                    .is_some_and(super::bidi_caret::one_paragraph);
            for row in line_rows(line) {
                rows.push(align_row(&row, align, width, line_rtl, &char_at));
            }
            line_start += line.len() + 1;
        }
        let identity = rows.iter().all(RowShift::is_identity);
        Self { rows, identity }
    }

    /// One row with the spaces in bytes `gaps` widened by `extra`, drawn no
    /// further right than `max`: a piece of an aligned row laid out by an
    /// inline flow.
    pub(crate) fn stretched(
        lines: &[Arc<WrappedLineLayout>],
        text: &str,
        extra: Pixels,
        gaps_in: Range<usize>,
        max: Option<Pixels>,
    ) -> Self {
        let Some(line) = lines.first() else {
            return Self::identity();
        };
        let mut gaps = Vec::new();
        for row in line_rows(line) {
            for (ix, (_, glyph)) in row.glyphs.iter().enumerate() {
                let right = row
                    .glyphs
                    .get(ix + 1)
                    .map_or(row.end_x, |next| next.1.position.x);
                let ch = text.get(glyph.index..).and_then(|rest| rest.chars().next());
                if gaps_in.contains(&glyph.index) && ch.is_some_and(is_gap) {
                    gaps.push((glyph.position.x - row.start_x, right - glyph.position.x));
                }
            }
        }
        gaps.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut row = RowShift {
            extra,
            gaps,
            ..RowShift::default()
        };
        if let Some(max) = max {
            row.max = max;
        }
        let identity = row.is_identity() && max.is_none();
        Self {
            rows: vec![row],
            identity,
        }
    }

    /// Whether every row is drawn where it was shaped.
    pub(crate) fn is_identity(&self) -> bool {
        self.identity
    }

    /// Where shaped x `rx` of row `row` is drawn, past the text's left edge.
    pub(crate) fn x(&self, row: usize, rx: Pixels) -> Pixels {
        match self.rows.get(row) {
            Some(shift) if !self.identity => shift.x(rx),
            _ => rx,
        }
    }

    /// The shaped x of row `row` drawn at `x` past the text's left edge.
    pub(crate) fn layout_x(&self, row: usize, x: Pixels) -> Pixels {
        match self.rows.get(row) {
            Some(shift) if !self.identity => shift.layout_x(x),
            _ => x,
        }
    }

    /// The row a window y falls in, for text laid out from `top`: the
    /// first above the text, the last below it.
    fn row_at(&self, top: Pixels, line_height: Pixels, y: Pixels) -> usize {
        if line_height <= Pixels::ZERO {
            return 0;
        }
        let row = ((y - top) / line_height).floor().max(0.) as usize;
        row.min(self.rows.len().saturating_sub(1))
    }

    /// Maps a window position from `TextLayout`, which places every row at
    /// the text's left edge, to where the row is drawn.
    pub(crate) fn to_drawn(
        &self,
        origin: Point<Pixels>,
        line_height: Pixels,
        position: Point<Pixels>,
    ) -> Point<Pixels> {
        if self.identity {
            return position;
        }
        // Half a row down: a position is the top of its row.
        let row = self.row_at(origin.y, line_height, position.y + line_height / 2.);
        point(origin.x + self.x(row, position.x - origin.x), position.y)
    }

    /// Maps a window position over drawn rows back to where `TextLayout`
    /// placed it.
    pub(crate) fn to_shaped(
        &self,
        origin: Point<Pixels>,
        line_height: Pixels,
        position: Point<Pixels>,
    ) -> Point<Pixels> {
        if self.identity {
            return position;
        }
        let row = self.row_at(origin.y, line_height, position.y);
        point(
            origin.x + self.layout_x(row, position.x - origin.x),
            position.y,
        )
    }

    /// [`TextLayout::position_for_index`], where the row is drawn.
    pub(crate) fn position_for_index(
        &self,
        layout: &TextLayout,
        index: usize,
    ) -> Option<Point<Pixels>> {
        let position = layout.position_for_index(index)?;
        Some(self.to_drawn(layout.bounds().origin, layout.line_height(), position))
    }

    /// [`TextLayout::index_for_position`] for a point over the drawn rows.
    pub(crate) fn index_for_position(
        &self,
        layout: &TextLayout,
        position: Point<Pixels>,
    ) -> Result<usize, usize> {
        let shaped = self.to_shaped(layout.bounds().origin, layout.line_height(), position);
        layout.index_for_position(shaped)
    }
}

/// A laid-out text with the rows where they are drawn: carets, hit tests
/// and selection read this, never the bare `TextLayout`.
#[derive(Clone)]
pub(crate) struct AlignedLayout {
    pub(crate) layout: TextLayout,
    pub(crate) rows: Arc<AlignedRows>,
    /// The direction the text was shaped in, right-to-left when `true`;
    /// `None` when its first strong character decided.
    pub(crate) base_rtl: Option<bool>,
}

impl AlignedLayout {
    pub(crate) fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        self.rows.position_for_index(&self.layout, index)
    }

    pub(crate) fn index_for_position(&self, position: Point<Pixels>) -> Result<usize, usize> {
        self.rows.index_for_position(&self.layout, position)
    }

    pub(crate) fn line_height(&self) -> Pixels {
        self.layout.line_height()
    }

    pub(crate) fn len(&self) -> usize {
        self.layout.len()
    }
}

fn align_row(
    row: &LineRow<'_>,
    align: RowAlign,
    width: Pixels,
    rtl: bool,
    char_at: &dyn Fn(usize) -> Option<char>,
) -> RowShift {
    // The row's ink: spaces at either end hang past the edge it is aligned
    // to, so a row ending in the space before a wrap still meets the edge.
    // Spaces starting a hard line are part of it, not hung: only a soft
    // wrap leaves spaces at a row's edge. They are found by where they
    // stand in the text, since a right-to-left row draws them at its right.
    let lead = if row.first {
        row.glyphs
            .iter()
            .filter(|(_, glyph)| !char_at(glyph.index).is_some_and(is_gap))
            .map(|(_, glyph)| glyph.index)
            .min()
            .unwrap_or(usize::MAX)
    } else {
        0
    };
    let mut ink: Option<(Pixels, Pixels)> = None;
    let mut spaces = Vec::new();
    for (ix, (_, glyph)) in row.glyphs.iter().enumerate() {
        let left = glyph.position.x - row.start_x;
        let right = row
            .glyphs
            .get(ix + 1)
            .map_or(row.end_x, |next| next.1.position.x)
            - row.start_x;
        if char_at(glyph.index).is_some_and(is_gap) && glyph.index >= lead {
            spaces.push((left, right - left));
        } else {
            ink = Some(match ink {
                Some((lo, hi)) => (lo.min(left), hi.max(right)),
                None => (left, right),
            });
        }
    }
    let (ink_left, ink_right) = ink.unwrap_or_default();
    let word_left = ink_left;
    let ink_width = ink_right - ink_left;
    // A row wider than the width starts at the left edge, as unaligned.
    let fit = |offset: Pixels| offset.max(-ink_left);
    let ink = (ink_left, ink_right);
    // Spaces a right-to-left row ends with are drawn at its left, and hang
    // past the left edge. A left-to-right row is drawn as shaped.
    let left = if rtl {
        RowShift {
            offset: -ink_left,
            ..RowShift::default()
        }
        .hang(ink, width)
    } else {
        RowShift::default()
    };
    let right = RowShift {
        offset: fit(width - ink_right),
        ..RowShift::default()
    }
    .hang(ink, width);
    match align {
        RowAlign::Left => left,
        RowAlign::Right => right,
        RowAlign::Center => RowShift {
            offset: fit((width - ink_width) / 2. - ink_left),
            ..RowShift::default()
        }
        .hang(ink, width),
        RowAlign::Justify { rest_right } => {
            let mut gaps = spaces
                .into_iter()
                .filter(|&(left, w)| left >= word_left && left + w <= ink_right)
                .collect::<Vec<_>>();
            let slack = width - ink_width;
            if !row.wraps || gaps.is_empty() || slack <= Pixels::ZERO {
                return if rest_right { right } else { left };
            }
            gaps.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            RowShift {
                offset: -ink_left,
                extra: slack / gaps.len() as f32,
                gaps,
                ..RowShift::default()
            }
            .hang(ink, width)
        }
    }
}

/// The decorations of the text in `range`, from the runs of the whole text.
fn line_decorations(runs: &[TextRun], range: Range<usize>) -> Vec<DecorationRun> {
    let mut decorations = Vec::new();
    let mut start = 0;
    for run in runs {
        let end = start + run.len;
        let (lo, hi) = (start.max(range.start), end.min(range.end));
        if lo < hi {
            decorations.push(DecorationRun {
                len: (hi - lo) as u32,
                color: run.color,
                background_color: run.background_color,
                underline: run.underline,
                strikethrough: run.strikethrough,
            });
        }
        start = end;
    }
    decorations
}

/// Paints the backgrounds (`background`) or the glyphs and decorations of
/// `layout` with its rows where `rows` draws them, the way GPUI paints them
/// from each row's left edge.
pub(crate) fn paint_rows(
    layout: &TextLayout,
    rows: &AlignedRows,
    runs: &[TextRun],
    background: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let origin = layout.bounds().origin;
    let line_height = layout.line_height();
    let mut row_ix = 0;
    let mut y = origin.y;
    let mut line_start = 0;
    for line in layout.line_layouts() {
        let decorations = line_decorations(runs, line_start..line_start + line.len());
        let shaped = &line.unwrapped_layout;
        for row in line_rows(&line) {
            let base = rows.x(row_ix, Pixels::ZERO);
            let mut runs: Vec<ShapedRun> = Vec::new();
            for (run, glyph) in &row.glyphs {
                let x = rows.x(row_ix, glyph.position.x - row.start_x) - base;
                let glyph = ShapedGlyph {
                    position: point(x, glyph.position.y),
                    ..(*glyph).clone()
                };
                match runs.last_mut() {
                    Some(last) if last.font_id == run.font_id => last.glyphs.push(glyph),
                    _ => runs.push(ShapedRun {
                        font_id: run.font_id,
                        glyphs: vec![glyph],
                    }),
                }
            }
            if !runs.is_empty() {
                let row_layout = LineLayout {
                    font_size: shaped.font_size,
                    width: rows.x(row_ix, row.end_x - row.start_x) - base,
                    ascent: shaped.ascent,
                    descent: shaped.descent,
                    runs,
                    len: shaped.len,
                };
                let at = point(origin.x + base, y);
                let painted = if background {
                    row_layout.paint_background(
                        at,
                        line_height,
                        TextAlign::Left,
                        None,
                        &decorations,
                        window,
                        cx,
                    )
                } else {
                    row_layout.paint(
                        at,
                        line_height,
                        TextAlign::Left,
                        None,
                        &decorations,
                        window,
                        cx,
                    )
                };
                _ = painted;
            }
            row_ix += 1;
            y += line_height;
        }
        line_start += line.len() + 1;
    }
}

#[cfg(test)]
mod tests;
