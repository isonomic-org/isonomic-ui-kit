// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wrapping right-to-left paragraphs in reading order, through a shaper that
//! draws each line the way a platform shaper does: reordered as a whole.

use std::{borrow::Cow, sync::Arc};

use gpui::{
    AvailableSpace, Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, IntoElement,
    LineLayout, Pixels, PlatformTextSystem, RenderGlyphParams, ShapedGlyph, ShapedRun,
    SharedString, Size, StyledText, TestApp, TextAlign, TextRenderingMode, TextRun, TextStyle,
    UnderlineStyle, WrappedLineLayout, point, px, size,
};
use unicode_bidi::BidiInfo;

use super::bidi_caret::BidiRows;
use super::editor_host::CaretAffinity;
use super::inline::{
    test_draw::{in_paint, in_prepaint},
    test_fonts::{BODY, WideMonoTextSystem},
};

/// The test fonts, with every line drawn in bidirectional order.
struct Reordering(WideMonoTextSystem);

impl PlatformTextSystem for Reordering {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
        self.0.add_fonts(fonts)
    }
    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }
    fn font_id(&self, descriptor: &Font) -> anyhow::Result<FontId> {
        self.0.font_id(descriptor)
    }
    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.0.font_metrics(font_id)
    }
    fn typographic_bounds(
        &self,
        font_id: FontId,
        glyph_id: GlyphId,
    ) -> anyhow::Result<Bounds<f32>> {
        self.0.typographic_bounds(font_id, glyph_id)
    }
    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> anyhow::Result<Size<f32>> {
        self.0.advance(font_id, glyph_id)
    }
    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.0.glyph_for_char(font_id, ch)
    }
    fn glyph_raster_bounds(
        &self,
        params: &RenderGlyphParams,
    ) -> anyhow::Result<Bounds<DevicePixels>> {
        self.0.glyph_raster_bounds(params)
    }
    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> anyhow::Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.rasterize_glyph(params, raster_bounds)
    }
    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font_id, font_size)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let logical = self.0.layout_line(text, font_size, runs);
        let info = BidiInfo::new(text, None);
        let Some(paragraph) = info.paragraphs.first() else {
            return logical;
        };
        let mut glyphs: Vec<(FontId, ShapedGlyph, Pixels)> = Vec::new();
        let flat: Vec<(FontId, &ShapedGlyph)> = logical
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(move |g| (run.font_id, g)))
            .collect();
        for (ix, (font_id, glyph)) in flat.iter().enumerate() {
            let next = flat.get(ix + 1).map_or(logical.width, |g| g.1.position.x);
            glyphs.push((*font_id, (*glyph).clone(), next - glyph.position.x));
        }
        let (levels, level_runs) = info.visual_runs(paragraph, paragraph.range.clone());
        let mut x = px(0.);
        let mut out: Vec<ShapedRun> = Vec::new();
        for run in level_runs {
            let mut picked: Vec<&(FontId, ShapedGlyph, Pixels)> =
                glyphs.iter().filter(|g| run.contains(&g.1.index)).collect();
            if levels[run.start].is_rtl() {
                picked.reverse();
            }
            for (font_id, glyph, advance) in picked {
                let mut glyph = glyph.clone();
                glyph.position.x = x;
                x += *advance;
                match out.last_mut() {
                    Some(last) if last.font_id == *font_id => last.glyphs.push(glyph),
                    _ => out.push(ShapedRun {
                        font_id: *font_id,
                        glyphs: vec![glyph],
                    }),
                }
            }
        }
        LineLayout {
            runs: out,
            width: x,
            ..logical
        }
    }
}

/// The test fonts drawn as `Reordering` draws them, but listed from the
/// right, as some platform shapers list a right-to-left line.
struct ListedFromRight(Reordering);

impl PlatformTextSystem for ListedFromRight {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
        self.0.add_fonts(fonts)
    }
    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }
    fn font_id(&self, descriptor: &Font) -> anyhow::Result<FontId> {
        self.0.font_id(descriptor)
    }
    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.0.font_metrics(font_id)
    }
    fn typographic_bounds(
        &self,
        font_id: FontId,
        glyph_id: GlyphId,
    ) -> anyhow::Result<Bounds<f32>> {
        self.0.typographic_bounds(font_id, glyph_id)
    }
    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> anyhow::Result<Size<f32>> {
        self.0.advance(font_id, glyph_id)
    }
    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.0.glyph_for_char(font_id, ch)
    }
    fn glyph_raster_bounds(
        &self,
        params: &RenderGlyphParams,
    ) -> anyhow::Result<Bounds<DevicePixels>> {
        self.0.glyph_raster_bounds(params)
    }
    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> anyhow::Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.rasterize_glyph(params, raster_bounds)
    }
    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font_id, font_size)
    }

    /// Shapes each paragraph of the line by itself and places them one
    /// after another, as a separator splits a line.
    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let mut ranges = Vec::new();
        let mut from = 0;
        for (ix, c) in text.char_indices() {
            if matches!(c, '\r' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2029}') {
                ranges.push(from..ix);
                ranges.push(ix..ix + c.len_utf8());
                from = ix + c.len_utf8();
            }
        }
        ranges.push(from..text.len());
        let mut line = LineLayout {
            font_size,
            len: text.len(),
            ..Default::default()
        };
        for range in ranges.into_iter().filter(|range| !range.is_empty()) {
            let mut clipped = Vec::new();
            let mut at = 0;
            for run in runs {
                let (start, end) = (at.max(range.start), (at + run.len).min(range.end));
                if start < end {
                    clipped.push(FontRun {
                        len: end - start,
                        font_id: run.font_id,
                    });
                }
                at += run.len;
            }
            let piece = self.paragraph(&text[range.clone()], font_size, &clipped);
            for mut run in piece.runs {
                for glyph in &mut run.glyphs {
                    glyph.index += range.start;
                    glyph.position.x += line.width;
                }
                line.runs.push(run);
            }
            line.width += piece.width;
            line.ascent = line.ascent.max(piece.ascent);
            line.descent = line.descent.max(piece.descent);
        }
        line
    }
}

impl ListedFromRight {
    /// Lays out a paragraph that reads right to left from its right edge,
    /// in reading order: each glyph steps left by its advance and is placed
    /// there, and a zero-width control takes no width, so it stands where
    /// the glyph before it in reading order does. Any other paragraph is
    /// listed from the left.
    fn paragraph(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let layout = self.0.layout_line(text, font_size, runs);
        let rtl = BidiInfo::new(text, None)
            .paragraphs
            .first()
            .is_some_and(|paragraph| paragraph.level.is_rtl());
        if !rtl {
            return layout;
        }
        let mut drawn: Vec<(FontId, ShapedGlyph, Pixels)> = Vec::new();
        let flat: Vec<(FontId, &ShapedGlyph)> = layout
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(move |g| (run.font_id, g)))
            .collect();
        for (ix, (font_id, glyph)) in flat.iter().enumerate() {
            let next = flat.get(ix + 1).map_or(layout.width, |g| g.1.position.x);
            let zero_width = text[glyph.index..]
                .chars()
                .next()
                .is_some_and(|c| matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}'));
            let advance = if zero_width {
                px(0.)
            } else {
                next - glyph.position.x
            };
            drawn.push((*font_id, (*glyph).clone(), advance));
        }
        let width: Pixels = drawn.iter().map(|g| g.2).fold(px(0.), |a, b| a + b);
        let mut x = width;
        let mut out: Vec<ShapedRun> = Vec::new();
        for (font_id, mut glyph, advance) in drawn.into_iter().rev() {
            x -= advance;
            glyph.position.x = x;
            match out.last_mut() {
                Some(last) if last.font_id == font_id => last.glyphs.push(glyph),
                _ => out.push(ShapedRun {
                    font_id,
                    glyphs: vec![glyph],
                }),
            }
        }
        LineLayout {
            runs: out,
            width,
            ..layout
        }
    }
}

/// `text` laid out at `wrap_width`: its first hard line.
fn wrapped(text: &'static str, wrap_width: f32) -> Arc<WrappedLineLayout> {
    wrapped_in(text, wrap_width, None)
}

/// `text` laid out at `wrap_width` in the direction `base_rtl` gives, as
/// a host sets it: its first hard line.
fn wrapped_in(
    text: &'static str,
    wrap_width: f32,
    base_rtl: Option<bool>,
) -> Arc<WrappedLineLayout> {
    wrapped_by(
        Arc::new(Reordering(WideMonoTextSystem)),
        text,
        wrap_width,
        base_rtl,
    )
}

/// `text` laid out by `system` at `wrap_width` in the direction `base_rtl`
/// gives: its first hard line.
fn wrapped_by(
    system: Arc<dyn PlatformTextSystem>,
    text: &'static str,
    wrap_width: f32,
    base_rtl: Option<bool>,
) -> Arc<WrappedLineLayout> {
    let mut app = TestApp::with_text_system(system);
    in_prepaint(&mut app, move |window, cx| {
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: px(16.).into(),
            ..Default::default()
        };
        let runs = vec![style.to_run(text.len())];
        let styled = StyledText::new(SharedString::from(text)).with_runs(runs);
        #[cfg(all(feature = "bidi-direction", not(feature = "gpui-fast")))]
        let styled = match base_rtl {
            Some(rtl) => styled.with_base_direction(rtl),
            None => styled,
        };
        #[cfg(not(all(feature = "bidi-direction", not(feature = "gpui-fast"))))]
        let _ = base_rtl;
        let layout = styled.layout().clone();
        let mut element = styled.into_any_element();
        element.layout_as_root(
            size(
                AvailableSpace::Definite(px(wrap_width)),
                AvailableSpace::MinContent,
            ),
            window,
            cx,
        );
        element.prepaint_at(point(px(0.), px(0.)), window, cx);
        layout.line_layouts()[0].clone()
    })
}

/// The characters of each row, left to right, without the spaces at its
/// ends.
fn rows(text: &'static str, wrap_width: f32) -> Vec<String> {
    rows_in(text, wrap_width, None)
}

/// The characters of each row, read in the direction `base_rtl` gives.
fn rows_in(text: &'static str, wrap_width: f32, base_rtl: Option<bool>) -> Vec<String> {
    row_text(text, &wrapped_in(text, wrap_width, base_rtl))
}

/// The characters of each row of `line`, the laid-out `text`.
fn row_text(text: &str, line: &WrappedLineLayout) -> Vec<String> {
    super::align::line_rows(line)
        .into_iter()
        .map(|row| {
            let mut glyphs: Vec<_> = row.glyphs.iter().map(|g| g.1).collect();
            glyphs.sort_by(|a, b| a.position.x.partial_cmp(&b.position.x).unwrap());
            glyphs
                .iter()
                .filter_map(|g| text[g.index..].chars().next())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .collect()
}

// Each character of the body font is 8 pixels wide. A space ending a row
// counts toward its width.

#[test]
fn a_right_to_left_paragraph_starts_on_the_first_row() {
    // Drawn whole, "אבג דהו זחט" is "טחז והד גבא": cut from the left it
    // would put the paragraph's end first.
    assert_eq!(rows("אבג דהו זחט", 64.), ["והד גבא", "טחז"]);
    assert_eq!(rows("אבג דהו זחט", 32.), ["גבא", "והד", "טחז"]);
}

#[test]
fn each_row_is_ordered_by_itself() {
    assert_eq!(rows("אבג דהו abc זחט", 64.), ["והד גבא", "טחז abc"]);
    assert_eq!(rows("abc אבג דהו def", 64.), ["abc גבא", "והד def"]);
    assert_eq!(rows("שנת 2026 היא", 72.), ["2026 תנש", "איה"]);
    assert_eq!(rows("אבגדהוזח", 28.), ["גבא", "והד", "חז"]);
}

#[test]
fn left_to_right_paragraphs_wrap_as_before() {
    assert_eq!(rows("the quick brown fox", 80.), ["the quick", "brown fox"]);
    let line = wrapped("the quick brown fox", 80.);
    let indices: Vec<usize> = line
        .unwrapped_layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(|g| g.index))
        .collect();
    assert!(indices.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn carets_follow_the_rows_in_reading_order() {
    let text = "אבג דהו זחט";
    let line = wrapped(text, 64.);
    let bidi = BidiRows::new(&line, text, None).expect("right-to-left");
    // The paragraph starts at the right of the first row and ends at the
    // left of the last.
    let (row, x) = bidi.position(0, CaretAffinity::Downstream).unwrap();
    assert_eq!((row, x), (0, px(64.)));
    let (row, x) = bidi.position(text.len(), CaretAffinity::Upstream).unwrap();
    assert_eq!((row, x), (1, px(0.)));
    // At the wrap, upstream ends the first row and downstream starts the
    // second.
    let wrap = "אבג דהו ".len();
    assert_eq!(bidi.position(wrap, CaretAffinity::Upstream).unwrap().0, 0);
    assert_eq!(
        bidi.position(wrap, CaretAffinity::Downstream),
        Some((1, px(24.)))
    );
}

#[test]
fn rows_keep_their_bytes_after_reordering() {
    // The second row draws ט first, but its bytes start at ז.
    let text = "אבג דהו זחט";
    let line = wrapped(text, 64.);
    let line_height = px(20.);
    let row_of = |index: usize| line.position_for_index(index, line_height).map(|p| p.y);
    assert_eq!(row_of("אבג דהו ז".len()), Some(line_height));
    assert_eq!(row_of("אב".len()), Some(px(0.)));
}

#[test]
fn a_space_ending_a_row_reads_in_the_paragraph_direction() {
    // A left-to-right paragraph: the space after אבג ends the first row and
    // is drawn at its right end, so its trailing edge is the right one.
    let text = "abc אבג דהו def";
    let line = wrapped(text, 64.);
    let bidi = BidiRows::new(&line, text, None).expect("right-to-left");
    let wrap = "abc אבג ".len();
    assert_eq!(
        bidi.position(wrap, CaretAffinity::Upstream),
        Some((0, px(64.)))
    );
}

/// The underlines `text` paints, drawn whole with `runs` of `(bytes,
/// underline color)`: each stroke's bytes, left edge and width.
fn underlines(text: &'static str, runs: &'static [(usize, Option<u32>)]) -> Vec<Strokes> {
    let mut app = TestApp::with_text_system(Arc::new(Reordering(WideMonoTextSystem)));
    in_paint(&mut app, move |window, cx| {
        let runs: Vec<TextRun> = runs
            .iter()
            .map(|(len, underline)| TextRun {
                len: *len,
                font: gpui::font(BODY),
                color: gpui::black(),
                background_color: None,
                underline: underline.map(|color| UnderlineStyle {
                    thickness: px(1.),
                    color: Some(gpui::rgb(color).into()),
                    wavy: false,
                }),
                strikethrough: None,
            })
            .collect();
        let line = window
            .text_system()
            .shape_line(SharedString::from(text), px(16.), &runs, None);
        let mut strokes = Vec::new();
        line.paint_with_underline_handler(
            point(px(0.), px(0.)),
            px(20.),
            TextAlign::Left,
            None,
            window,
            cx,
            |range, origin, width, style, _| {
                strokes.push((range, origin.x, width, style.color));
            },
        )
        .expect("painted");
        strokes
    })
}

type Strokes = (std::ops::Range<usize>, Pixels, Pixels, Option<gpui::Hsla>);

fn red() -> Option<gpui::Hsla> {
    Some(gpui::rgb(0xff0000).into())
}

fn blue() -> Option<gpui::Hsla> {
    Some(gpui::rgb(0x0000ff).into())
}

#[test]
fn each_span_of_a_right_to_left_line_keeps_its_underline() {
    // "אבגדהו" is drawn "וההדגבא": its last two letters at the left.
    let strokes = underlines(
        "אבגדהו",
        &[
            (4, Some(0xff0000)),
            (4, Some(0x0000ff)),
            (4, Some(0xff0000)),
        ],
    );
    assert_eq!(
        strokes,
        [
            (8..12, px(0.), px(16.), red()),
            (4..8, px(16.), px(16.), blue()),
            (0..4, px(32.), px(16.), red()),
        ]
    );
    // Two spans with the same underline join, whichever comes first.
    let strokes = underlines("אבגד", &[(4, Some(0xff0000)), (4, Some(0xff0000))]);
    assert_eq!(strokes, [(0..8, px(0.), px(32.), red())]);
    // Left-to-right words inside a right-to-left line are drawn first, left
    // to right, so the runs are walked forward, then back. A red span joins
    // the red stroke only where the two meet in the text, and an empty span
    // between runs changes nothing.
    let strokes = underlines(
        "אבab",
        &[
            (4, Some(0xff0000)),
            (0, Some(0x0000ff)),
            (1, Some(0x0000ff)),
            (1, Some(0xff0000)),
        ],
    );
    assert_eq!(
        strokes,
        [
            (4..5, px(0.), px(8.), blue()),
            (5..6, px(8.), px(8.), red()),
            (0..4, px(16.), px(16.), red()),
        ]
    );
}

#[cfg(all(feature = "bidi-direction", not(feature = "gpui-fast")))]
#[test]
fn a_host_direction_orders_the_rows() {
    // Read right to left, the paragraph's first word is drawn at the right.
    assert_eq!(rows_in("abc אבג def", 400., Some(true)), ["def גבא abc"]);
    assert_eq!(rows_in("abc אבג def", 64., Some(true)), ["גבא abc", "def"]);
    // Read left to right, a paragraph that starts in Hebrew starts at the
    // left.
    assert_eq!(rows_in("אבג abc", 400., Some(false)), ["גבא abc"]);
    assert_eq!(rows_in("אבג abc", 400., None), ["abc גבא"]);
}

#[cfg(all(feature = "bidi-direction", not(feature = "gpui-fast")))]
#[test]
fn carets_follow_the_host_direction() {
    let text = "abc אבג def";
    let line = wrapped_in(text, 400., Some(true));
    let bidi = BidiRows::new(&line, text, Some(true)).expect("right-to-left");
    // The start of a right-to-left paragraph is its right edge, before "a".
    assert_eq!(
        bidi.position(0, CaretAffinity::Downstream),
        Some((0, px(64.)))
    );
    // Its end, after "f", is at the left of "def", which is drawn first.
    assert_eq!(
        bidi.position(text.len(), CaretAffinity::Upstream),
        Some((0, px(24.)))
    );
}

#[cfg(all(feature = "bidi-direction", not(feature = "gpui-fast")))]
#[test]
fn a_caret_before_a_hanging_space_stays_with_its_text() {
    // Read right to left, "abc def " is drawn with its space at the left, past
    // the row's edge; the caret after "def" stays at the right of "def".
    let text = "abc def ghi";
    let line = wrapped_in(text, 64., Some(true));
    let bidi = BidiRows::new(&line, text, Some(true)).expect("right to left");
    let before_space = "abc def".len();
    for affinity in [CaretAffinity::Downstream, CaretAffinity::Upstream] {
        assert_eq!(bidi.position(before_space, affinity), Some((0, px(64.))));
    }
}

#[test]
fn a_line_listed_from_its_right_wraps_like_one_listed_from_its_left() {
    // Each glyph's width is where the next one along the row is drawn, so the
    // framework puts a line listed from its right in order from the left.
    for (text, width) in [
        ("אבג דהו זחט", 64.),
        ("abc אבג דהו def", 64.),
        ("שנת 2026 היא", 72.),
        ("אבגדהוזח", 28.),
    ] {
        let from_right = wrapped_by(
            Arc::new(ListedFromRight(Reordering(WideMonoTextSystem))),
            text,
            width,
            None,
        );
        assert_eq!(row_text(text, &from_right), rows(text, width), "{text}");
        assert!(listed_from_the_left(&from_right), "{text}");
    }
}

#[test]
fn a_zero_width_control_takes_no_letter_s_place() {
    // Listed from the right, the mark stands where ב does; were it measured
    // after ב, ב would take no width and be drawn over א.
    let text = "אב\u{200f}ג דהו";
    let line = wrapped_by(
        Arc::new(ListedFromRight(Reordering(WideMonoTextSystem))),
        text,
        400.,
        None,
    );
    assert!(listed_from_the_left(&line));
    let mut letters: Vec<Pixels> = line
        .unwrapped_layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .filter(|g| !text[g.index..].starts_with('\u{200f}'))
        .map(|g| g.position.x)
        .collect();
    letters.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        letters.windows(2).all(|w| w[1] - w[0] == px(8.)),
        "{letters:?}"
    );
}

#[test]
fn a_line_shaped_without_wrapping_is_listed_from_the_left() {
    let mut app =
        TestApp::with_text_system(Arc::new(ListedFromRight(Reordering(WideMonoTextSystem))));
    let listed = in_prepaint(&mut app, |window, _| {
        let text = "אבג דהו";
        let run = TextRun {
            len: text.len(),
            font: gpui::font(BODY),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(SharedString::from(text), px(16.), &[run], None);
        let xs: Vec<Pixels> = line
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(|g| g.position.x))
            .collect();
        xs.windows(2).all(|w| w[0] <= w[1])
    });
    assert!(listed);
}

#[test]
fn a_line_ending_in_a_carriage_return_is_listed_from_the_left() {
    // Shaped by paragraph, the letters come from the right and the return
    // after them; each paragraph is put in order by itself.
    let text = "אב\u{200f}ג דהו\r";
    let line = wrapped_by(
        Arc::new(ListedFromRight(Reordering(WideMonoTextSystem))),
        text,
        400.,
        None,
    );
    assert!(listed_from_the_left(&line));
    let mut letters: Vec<Pixels> = line
        .unwrapped_layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .filter(|g| !text[g.index..].starts_with(['\u{200f}', '\r']))
        .map(|g| g.position.x)
        .collect();
    letters.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        letters.windows(2).all(|w| w[1] - w[0] == px(8.)),
        "{letters:?}"
    );
}

#[test]
fn paragraphs_listed_different_ways_are_each_put_in_order() {
    // A left-to-right paragraph, a separator, then one listed from its
    // right; and the same the other way round.
    for text in ["abc\u{2029}אבג דהו", "אבג דהו\u{2029}abc", "\u{2029}אבג"] {
        let line = wrapped_by(
            Arc::new(ListedFromRight(Reordering(WideMonoTextSystem))),
            text,
            400.,
            None,
        );
        assert!(listed_from_the_left(&line), "{text}");
    }
}

/// Whether `line`'s glyphs are listed from the left.
fn listed_from_the_left(line: &WrappedLineLayout) -> bool {
    let xs: Vec<Pixels> = line
        .unwrapped_layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(|g| g.position.x))
        .collect();
    xs.windows(2).all(|w| w[0] <= w[1])
}

#[test]
fn a_click_on_a_hanging_space_puts_the_caret_where_it_was_clicked() {
    // A left-to-right paragraph whose first row ends in Hebrew: "abc גבא",
    // then the space before the wrap hanging past its right end. A click on
    // that space, either half, puts the caret at the row's right end, not
    // at the left of the Hebrew, where the offset before the space is drawn.
    let text = "abc אבג דהו def";
    let line = wrapped(text, 64.);
    let bidi = BidiRows::new(&line, text, None).expect("right-to-left");
    for x in [57., 63.] {
        let (offset, affinity) = bidi.hit(0, px(x)).expect("a caret");
        let (row, at) = bidi.position(offset, affinity).expect("a place");
        assert_eq!(row, 0, "x {x}");
        assert!(
            at >= px(56.),
            "x {x}: offset {offset} {affinity:?} at {at:?}"
        );
    }
}

#[cfg(all(feature = "bidi-direction", not(feature = "gpui-fast")))]
#[test]
fn a_click_on_a_right_to_left_row_s_hanging_space_stays_beside_its_text() {
    // Read right to left, "abc def " hangs its space at the left: a click on
    // the half of it next to "abc def" puts the caret at the left of "abc".
    let text = "abc def ghi";
    let line = wrapped_in(text, 64., Some(true));
    let bidi = BidiRows::new(&line, text, Some(true)).expect("right to left");
    let (offset, affinity) = bidi.hit(0, px(6.)).expect("a caret");
    assert_eq!(bidi.position(offset, affinity), Some((0, px(8.))));
}
