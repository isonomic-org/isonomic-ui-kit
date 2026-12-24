// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Caret geometry for one hard line that holds right-to-left text.
//!
//! Shaping draws a right-to-left run from its last character to its first, so
//! a character's byte offset no longer grows with its x. Here each row of the
//! line is read as the characters it draws, in the order they are drawn, each
//! with its extent and the direction it reads in. An offset is then placed at
//! the edge of the character beside it, and a point is mapped to the nearer
//! edge of the character under it:
//!
//! - [`CaretAffinity::Downstream`] is the leading edge of the character after
//!   the offset, [`CaretAffinity::Upstream`] the trailing edge of the
//!   character before it. In a right-to-left character the leading edge is
//!   the right one.
//! - Where both name the same place, a hit answers `Downstream`.
//!
//! A line with no right-to-left character keeps the plain geometry.

use std::{collections::HashMap, ops::Range};

use gpui::{Pixels, WrappedLineLayout};
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

use super::align::line_rows;
use super::editor_host::CaretAffinity;

/// One drawn character (a grapheme) of a row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cluster {
    /// Its bytes in the hard line.
    pub(crate) range: Range<usize>,
    /// Its drawn extent, from the row's left edge.
    pub(crate) left: Pixels,
    pub(crate) right: Pixels,
    /// Whether it reads right to left.
    pub(crate) rtl: bool,
    /// Whether it is a space ending a row at a soft wrap, which hangs past
    /// the row's edge rather than standing beside its text.
    pub(crate) hangs: bool,
}

impl Cluster {
    fn leading(&self) -> Pixels {
        if self.rtl { self.right } else { self.left }
    }

    fn trailing(&self) -> Pixels {
        if self.rtl { self.left } else { self.right }
    }
}

/// The rows of one hard line, each with its characters in drawn order.
#[derive(Clone, Debug, Default)]
pub(crate) struct BidiRows {
    pub(crate) rows: Vec<Vec<Cluster>>,
}

/// Whether hard line `line` is one bidirectional paragraph, as the
/// framework copy asks before it wraps a line set right to left in reading
/// order. A paragraph separator inside it starts another.
pub(crate) fn one_paragraph(line: &str) -> bool {
    BidiInfo::new(line, Some(Level::rtl())).paragraphs.len() <= 1
}

impl BidiRows {
    /// The rows of `line`, whose text is `text` read in the direction
    /// `base_rtl` gives (`None`: its first strong character), or `None`
    /// when the line holds no right-to-left level and the plain geometry
    /// applies.
    pub(crate) fn new(
        line: &WrappedLineLayout,
        text: &str,
        base_rtl: Option<bool>,
    ) -> Option<Self> {
        if text.len() != line.len() {
            return None;
        }
        let level = base_rtl.map(|rtl| if rtl { Level::rtl() } else { Level::ltr() });
        let info = BidiInfo::new(text, level);
        // Right to left by the host's word, the line is wrapped in reading order
        // only when it holds one paragraph.
        let host_rtl = base_rtl == Some(true) && one_paragraph(text);
        if !info.has_rtl() && !host_rtl {
            return None;
        }
        let starts: Vec<usize> = text.grapheme_indices(true).map(|(ix, _)| ix).collect();
        let grapheme = |index: usize| {
            let ix = starts
                .partition_point(|start| *start <= index)
                .checked_sub(1)?;
            let end = starts.get(ix + 1).copied().unwrap_or(text.len());
            Some(starts[ix]..end)
        };
        let para_rtl = info
            .paragraphs
            .first()
            .is_some_and(|para| para.level.is_rtl());
        let rows = line_rows(line)
            .into_iter()
            .map(|row| {
                let mut clusters: Vec<Cluster> = Vec::new();
                // Where each grapheme's cluster sits in `clusters`.
                let mut at: HashMap<usize, usize> = HashMap::new();
                for (ix, (_, glyph)) in row.glyphs.iter().enumerate() {
                    let Some(range) = grapheme(glyph.index) else {
                        continue;
                    };
                    let left = glyph.position.x - row.start_x;
                    let right = row
                        .glyphs
                        .get(ix + 1)
                        .map_or(row.end_x, |next| next.1.position.x)
                        - row.start_x;
                    let (left, right) = (left.min(right), left.max(right));
                    match at.get(&range.start) {
                        Some(&cluster) => {
                            let cluster = &mut clusters[cluster];
                            cluster.left = cluster.left.min(left);
                            cluster.right = cluster.right.max(right);
                        }
                        None => {
                            at.insert(range.start, clusters.len());
                            clusters.push(Cluster {
                                rtl: info.levels.get(range.start).is_some_and(|l| l.is_rtl()),
                                range,
                                left,
                                right,
                                hangs: false,
                            });
                        }
                    }
                }
                // Spaces that end a row read in the paragraph's direction
                // (rule L1).
                let blank = |c: &Cluster| text[c.range.clone()].chars().all(char::is_whitespace);
                let ink_end = clusters
                    .iter()
                    .filter(|c| !blank(c))
                    .map(|c| c.range.end)
                    .max()
                    .unwrap_or(0);
                for cluster in &mut clusters {
                    if cluster.range.start >= ink_end && blank(cluster) {
                        cluster.rtl = para_rtl;
                        cluster.hangs = row.wraps;
                    }
                }
                clusters.sort_by(|a, b| {
                    a.left
                        .partial_cmp(&b.left)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                clusters
            })
            .collect();
        Some(Self { rows })
    }

    fn find(&self, mut hit: impl FnMut(&Cluster) -> bool) -> Option<(usize, &Cluster)> {
        self.rows
            .iter()
            .enumerate()
            .find_map(|(row, clusters)| clusters.iter().find(|c| hit(c)).map(|c| (row, c)))
    }

    /// The row and x (from the row's left edge) of the caret at `offset`.
    pub(crate) fn position(
        &self,
        offset: usize,
        affinity: CaretAffinity,
    ) -> Option<(usize, Pixels)> {
        // A space hanging past a row's edge is not beside the text before
        // it, so the caret before it stays with that text.
        let after = || {
            self.find(|c| c.range.start == offset && !c.hangs)
                .map(|(row, c)| (row, c.leading()))
        };
        let hanging = || {
            self.find(|c| c.range.start == offset && c.hangs)
                .map(|(row, c)| (row, c.leading()))
        };
        let before = || {
            self.find(|c| c.range.end == offset)
                .map(|(row, c)| (row, c.trailing()))
        };
        let inside = || {
            self.find(|c| c.range.start < offset && offset < c.range.end)
                .map(|(row, c)| (row, c.leading()))
        };
        match affinity {
            CaretAffinity::Downstream => after().or_else(before),
            CaretAffinity::Upstream => before().or_else(after),
        }
        .or_else(hanging)
        .or_else(inside)
    }

    /// The caret nearest to `x` (from the row's left edge) on row `row`.
    pub(crate) fn hit(&self, row: usize, x: Pixels) -> Option<(usize, CaretAffinity)> {
        let clusters = self.rows.get(row.min(self.rows.len().saturating_sub(1)))?;
        let mut cluster = clusters.iter().find(|c| x < c.right).or(clusters.last())?;
        // The half of a hanging space next to the row's text would give the
        // offset before the space, whose caret stands beside the text before
        // it, which may be drawn anywhere on the row. The click goes to the
        // text nearest it instead.
        // Only the first of a row's hanging spaces stands next to its text;
        // the offset before a later one is drawn at the space before it.
        if cluster.hangs
            && (x < (cluster.left + cluster.right) / 2.) != cluster.rtl
            && !clusters
                .iter()
                .any(|c| c.hangs && c.range.end == cluster.range.start)
        {
            let text = || clusters.iter().filter(|c| !c.hangs);
            if let Some(nearest) = text().find(|c| x < c.right).or(text().next_back()) {
                cluster = nearest;
            }
        }
        let left_half = x < (cluster.left + cluster.right) / 2.;
        let (offset, affinity) = if left_half != cluster.rtl {
            (cluster.range.start, CaretAffinity::Downstream)
        } else {
            (cluster.range.end, CaretAffinity::Upstream)
        };
        if affinity == CaretAffinity::Upstream
            && self.position(offset, CaretAffinity::Downstream)
                == self.position(offset, CaretAffinity::Upstream)
        {
            return Some((offset, CaretAffinity::Downstream));
        }
        Some((offset, affinity))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use gpui::{
        FontId, GlyphId, LineLayout, ShapedGlyph, ShapedRun, WrapBoundary, WrappedLineLayout,
        point, px,
    };
    use unicode_bidi::BidiInfo;

    use super::*;

    const ADVANCE: f32 = 10.;

    /// `text` laid out the way a shaper draws it, rows cut after the bytes
    /// in `cuts`: each row reordered by itself, each character `ADVANCE` wide
    /// except combining marks, which draw on their base.
    pub(crate) fn shaped(text: &str, cuts: &[usize]) -> WrappedLineLayout {
        let info = BidiInfo::new(text, None);
        let para = &info.paragraphs[0];
        let mut glyphs = Vec::new();
        let mut boundaries = Vec::new();
        let mut x = px(0.);
        let mut from = 0;
        for to in cuts.iter().copied().chain([text.len()]) {
            if from > 0 {
                boundaries.push(WrapBoundary {
                    run_ix: 0,
                    glyph_ix: glyphs.len(),
                });
            }
            let (levels, runs) = info.visual_runs(para, from..to);
            for run in runs {
                let mut chars: Vec<(usize, char)> = text[run.clone()]
                    .char_indices()
                    .map(|(ix, ch)| (run.start + ix, ch))
                    .collect();
                if levels[run.start].is_rtl() {
                    // Marks still follow their base in drawn order.
                    let mut clusters: Vec<Vec<(usize, char)>> = Vec::new();
                    for c in chars {
                        if is_mark(c.1) && !clusters.is_empty() {
                            clusters.last_mut().unwrap().push(c);
                        } else {
                            clusters.push(vec![c]);
                        }
                    }
                    chars = clusters.into_iter().rev().flatten().collect();
                }
                for (index, ch) in chars {
                    let at = if is_mark(ch) { x - px(ADVANCE) } else { x };
                    glyphs.push(ShapedGlyph {
                        id: GlyphId(ch as u32),
                        position: point(at, px(0.)),
                        index,
                        is_emoji: false,
                    });
                    if !is_mark(ch) {
                        x += px(ADVANCE);
                    }
                }
            }
            from = to;
        }
        WrappedLineLayout {
            unwrapped_layout: Arc::new(LineLayout {
                font_size: px(10.),
                width: x,
                ascent: px(8.),
                descent: px(2.),
                runs: vec![ShapedRun {
                    font_id: FontId(0),
                    glyphs,
                }],
                len: text.len(),
            }),
            wrap_boundaries: boundaries.into(),
            wrap_width: None,
        }
    }

    fn is_mark(ch: char) -> bool {
        ('\u{064B}'..='\u{065F}').contains(&ch) || ('\u{05B0}'..='\u{05C7}').contains(&ch)
    }

    fn rows(text: &str, cuts: &[usize]) -> BidiRows {
        BidiRows::new(&shaped(text, cuts), text, None).expect("right-to-left text")
    }

    /// Every caret maps to a place that a hit maps back to: the same caret,
    /// or one drawn at the same place.
    fn assert_round_trip(text: &str, cuts: &[usize]) {
        let rows = rows(text, cuts);
        let mut boundaries: Vec<usize> = text.grapheme_indices(true).map(|(ix, _)| ix).collect();
        boundaries.push(text.len());
        for offset in boundaries {
            for affinity in [CaretAffinity::Downstream, CaretAffinity::Upstream] {
                let (row, x) = rows.position(offset, affinity).expect("placed");
                let (back, back_affinity) = rows.hit(row, x).expect("hit");
                assert_eq!(
                    rows.position(back, back_affinity),
                    Some((row, x)),
                    "{text:?} at {offset} {affinity:?} came back as {back} {back_affinity:?}"
                );
                if !(offset == 0 || offset == text.len()) && back != offset {
                    // A different caret only where two directions meet.
                    let edge = rows.find(|c| c.range.start == offset || c.range.end == offset);
                    assert!(edge.is_some(), "{text:?} at {offset} moved to {back}");
                }
            }
        }
    }

    #[test]
    fn left_to_right_lines_keep_the_plain_geometry() {
        assert!(BidiRows::new(&shaped("abc def", &[]), "abc def", None).is_none());
    }

    #[test]
    fn hebrew_carets_sit_beside_their_letters() {
        // אבג is drawn ג ב א from the left.
        let text = "אבג";
        let rows = rows(text, &[]);
        assert_eq!(
            rows.position(0, CaretAffinity::Downstream),
            Some((0, px(30.)))
        );
        assert_eq!(
            rows.position(2, CaretAffinity::Downstream),
            Some((0, px(20.)))
        );
        assert_eq!(rows.position(6, CaretAffinity::Upstream), Some((0, px(0.))));
        // A click on the right half of א lands before it, the left half after.
        assert_eq!(rows.hit(0, px(28.)), Some((0, CaretAffinity::Downstream)));
        assert_eq!(rows.hit(0, px(22.)), Some((2, CaretAffinity::Downstream)));
        assert_round_trip(text, &[]);
    }

    #[test]
    fn where_directions_meet_one_offset_has_two_places() {
        // abc אבג def: the offset after "abc " is the right edge of the space
        // upstream and the right edge of א downstream.
        let text = "abc אבג def";
        let rows = rows(text, &[]);
        assert_eq!(
            rows.position(4, CaretAffinity::Upstream),
            Some((0, px(40.)))
        );
        assert_eq!(
            rows.position(4, CaretAffinity::Downstream),
            Some((0, px(70.)))
        );
        assert_eq!(rows.hit(0, px(68.)), Some((4, CaretAffinity::Downstream)));
        assert_round_trip(text, &[]);
    }

    #[test]
    fn both_nestings_digits_and_vowel_marks_round_trip() {
        for text in [
            "abc אבג def",
            "אבג abc דהו",
            "שנת 2026 היא",
            "مَرْحَبًا بالعالم",
            "abc مَرْحَبًا 12 def",
        ] {
            assert_round_trip(text, &[]);
            // And wrapped after its first space.
            let cut = text.find(' ').unwrap() + 1;
            assert_round_trip(text, &[cut]);
        }
    }

    #[test]
    fn a_wrap_names_two_rows_by_affinity() {
        let text = "אבג דהו";
        let cut = "אבג ".len();
        let rows = rows(text, &[cut]);
        assert_eq!(
            rows.position(cut, CaretAffinity::Upstream).map(|p| p.0),
            Some(0)
        );
        assert_eq!(
            rows.position(cut, CaretAffinity::Downstream).map(|p| p.0),
            Some(1)
        );
    }

    #[test]
    fn a_vowel_mark_is_inside_its_letter() {
        let text = "مَر";
        let rows = rows(text, &[]);
        // م and its mark are one character, drawn at the right.
        assert_eq!(rows.rows[0].len(), 2);
        assert_eq!(
            rows.position(0, CaretAffinity::Downstream),
            Some((0, px(20.)))
        );
        assert_eq!(
            rows.position("مَ".len(), CaretAffinity::Downstream),
            Some((0, px(10.)))
        );
    }

    #[test]
    fn a_separator_inside_a_line_starts_another_paragraph() {
        assert!(one_paragraph("abc def"));
        assert!(one_paragraph("abc def\u{2029}"));
        assert!(!one_paragraph("abc\u{2029}def"));
        assert!(!one_paragraph("abc\rdef"));
        assert!(!one_paragraph("abc\u{85}def"));
    }

    #[test]
    fn a_click_on_a_later_hanging_space_stays_between_spaces() {
        // "abc גבא" then three spaces hanging at 70..100: the leading half
        // of the second and third gives the place between spaces.
        let text = "abc אבג   def";
        let rows = BidiRows::new(&shaped(text, &[13]), text, None).expect("right-to-left");
        let at = |x: f32| {
            let (offset, affinity) = rows.hit(0, px(x)).expect("a caret");
            rows.position(offset, affinity).expect("a place")
        };
        assert_eq!(at(72.), (0, px(70.)));
        assert_eq!(at(82.), (0, px(80.)));
        assert_eq!(at(92.), (0, px(90.)));
        // Read right to left, the spaces hang at 0..30, the first at the right.
        let text = "אבג abc   דהו";
        let rows = BidiRows::new(&shaped(text, &[13]), text, None).expect("right-to-left");
        let at = |x: f32| {
            let (offset, affinity) = rows.hit(0, px(x)).expect("a caret");
            rows.position(offset, affinity).expect("a place")
        };
        assert_eq!(at(28.), (0, px(30.)));
        assert_eq!(at(17.), (0, px(20.)));
        assert_eq!(at(7.), (0, px(10.)));
    }
}
