use super::*;
use super::{
    test_draw::in_prepaint,
    test_fonts::{BODY, WideMonoTextSystem},
};
use gpui::{AvailableSpace, TestApp, size};

#[test]
fn a_justified_row_that_starts_with_a_space_is_drawn_as_shaped() {
    // A word that fits only without its space leaves that space to start
    // the next row; a left-to-right row keeps it where it was shaped.
    let text = "bbbbbbbbbbbb cc";
    let rest = RowAlign::Justify { rest_right: false };
    assert_eq!(boxes(text, 96., rest, 13..15), vec![(px(8.), px(24.), 1)]);
}

/// Lays `text` out at `wrap_width` and returns the highlight boxes of
/// `range` with rows aligned by `align`: the left and right edges past
/// the text's origin, and the row.
fn boxes(
    text: &'static str,
    wrap_width: f32,
    align: impl Into<RowAlign>,
    range: Range<usize>,
) -> Vec<(Pixels, Pixels, usize)> {
    let align = align.into();
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: px(16.).into(),
            ..Default::default()
        };
        let styled =
            StyledText::new(SharedString::from(text)).with_runs(text_runs(text.len(), &style, &[]));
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
        let origin = point(px(7.), px(11.));
        element.prepaint_at(origin, window, cx);
        let rows = Arc::new(AlignedRows::new(
            &layout.line_layouts(),
            text,
            align,
            layout.bounds().size.width,
            false,
        ));
        let glyphs = glyph_boxes(&layout, &rows);
        let expected = range_boxes(&glyphs, range.clone());
        let mut selection_boxes = Vec::new();
        selection_paint::visit(&layout, &rows, range, layout.bounds(), &mut None, |rect| {
            let row = ((rect.top() - origin.y) / layout.line_height()).round() as usize;
            selection_boxes.push((row, rect.left() - origin.x, rect.right() - origin.x));
        });
        assert_eq!(selection_boxes, expected);
        expected
            .into_iter()
            .map(|(row, left, right)| (left, right, row))
            .collect()
    })
}

/// The selection fast paths decide a whole inline from this extent, so it
/// must start exactly at the first row the per-character walk tests and
/// reach at least the bottom of the last one. It may reach further: a
/// trailing empty line, or a last row whose only character the walk
/// places at the end of the row before it, holds no row the walk tests.
#[test]
fn text_rows_extent_matches_the_character_walk() {
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, |window, cx| {
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: px(16.).into(),
            ..Default::default()
        };
        let origin = point(px(7.), px(11.3));
        for text in [
            "one row",
            "a long paragraph that wraps onto several rows of eight pixel glyphs",
            "first line\nsecond line that also wraps around\n\nfourth",
            "中文与 English 混排的一段文字也会换行",
            "trailing newline\n",
        ] {
            for wrap_width in [40., 100., 1000.] {
                let runs = text_runs(text.len(), &style, &[]);
                let styled = StyledText::new(SharedString::from(text.to_string())).with_runs(runs);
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
                element.prepaint_at(origin, window, cx);
                // Taller than the layout's rows, as a window line height
                // may be.
                let line_height = layout.line_height() + px(3.);
                let rows_y = text
                    .char_indices()
                    .filter_map(|(offset, _)| layout.position_for_index(offset))
                    .map(|position| position.y);
                let top = rows_y.clone().fold(Pixels::MAX, Pixels::min);
                let bottom = rows_y.fold(Pixels::MIN, Pixels::max) + line_height;

                let (rows_top, rows_bottom) = text_rows_extent(&layout, line_height);
                let context = format!("{text:?} at {wrap_width}px");
                assert_eq!(rows_top, top, "top of {context}");
                assert!(rows_bottom >= bottom, "bottom of {context}");
            }
        }
    });
}

#[test]
fn a_highlight_starting_a_wrapped_row_paints_only_that_row() {
    // Three rows of "aaaa ", "bbbb ", "cccc".
    let text = "aaaa bbbb cccc";
    let rows = boxes(text, 45., TextAlign::Left, 0..text.len());
    assert_eq!(rows.len(), 3, "{rows:?}");

    let bbbb = text.find("bbbb").unwrap();
    let highlight = boxes(text, 45., TextAlign::Left, bbbb..bbbb + 4);
    assert_eq!(highlight.len(), 1, "{highlight:?}");
    assert_eq!(highlight[0].0, px(0.));
    assert_eq!(highlight[0].2, 1);

    // Across the wrap, each row only as far as its text.
    let across = boxes(text, 45., TextAlign::Left, 2..7);
    assert_eq!(across.len(), 2, "{across:?}");
    assert_eq!(across[0].1, rows[0].1);
    assert_eq!((across[1].0, across[1].2), (px(0.), 1));
}

#[test]
fn selection_preserves_spaces_and_skips_empty_rows() {
    let text = "aa  \n\nbbbbb";
    let rows = boxes(text, 200., TextAlign::Left, 0..text.len());
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].2, 2);
    let letters = boxes(text, 200., TextAlign::Left, 0..2);
    assert_eq!(rows[0].1, letters[0].1 * 2.);
    assert!(boxes(text, 200., TextAlign::Left, 4..6).is_empty());
}

#[test]
fn highlights_after_a_hard_line_break_start_on_its_row() {
    // Rows "aa", "bbb cc": the break is one byte of the text, not a glyph.
    let text = "aa\nbbb cc";
    let bbb = text.find("bbb").unwrap();
    let aa = boxes(text, 1000., TextAlign::Left, 0..2);
    let highlight = boxes(text, 1000., TextAlign::Left, bbb..bbb + 3);
    assert_eq!(highlight.len(), 1, "{highlight:?}");
    assert_eq!(highlight[0].0, px(0.));
    assert_eq!(highlight[0].2, 1);
    // Three glyphs as wide as the two of "aa" and a half.
    assert_eq!(highlight[0].1, (aa[0].1 - aa[0].0) * 1.5);
}

#[test]
fn highlights_follow_centered_and_right_aligned_rows() {
    // Rows "aaaa ", "bbbb ", "cc": the last is narrower than the text, so
    // alignment moves it.
    let text = "aaaa bbbb cc";
    let cc = text.find("cc").unwrap()..text.len();
    let widest = boxes(text, 45., TextAlign::Left, 0..5)[0].1;
    let left = boxes(text, 45., TextAlign::Left, cc.clone())[0];
    let center = boxes(text, 45., TextAlign::Center, cc.clone())[0];
    let right = boxes(text, 45., TextAlign::Right, cc)[0];
    let width = left.1 - left.0;
    assert!(width > px(0.) && width < widest, "{left:?} in {widest:?}");
    // GPUI aligns each row in the width of the laid-out text, the wrap
    // width here.
    let align_width = px(45.);
    assert_eq!(left.0, px(0.));
    assert_eq!(
        center,
        (
            (align_width - width) / 2.,
            (align_width + width) / 2.,
            left.2
        )
    );
    assert_eq!(right, (align_width - width, align_width, left.2));
}

#[test]
fn justified_rows_widen_their_spaces_but_not_the_last() {
    // Glyphs are 8 wide, so at a 60 wrap the rows are "aa bb ", "cc dd "
    // and "ee".
    let text = "aa bb cc dd ee";
    let justify = RowAlign::Justify { rest_right: false };
    // "aa bb" fills the row: its one space takes the 20 left over, and
    // the space ending the row hangs past the edge.
    assert_eq!(boxes(text, 60., justify, 0..2), vec![(px(0.), px(16.), 0)]);
    assert_eq!(boxes(text, 60., justify, 2..3), vec![(px(16.), px(44.), 0)]);
    assert_eq!(boxes(text, 60., justify, 3..5), vec![(px(44.), px(60.), 0)]);
    assert_eq!(boxes(text, 60., justify, 6..11), vec![(px(0.), px(60.), 1)]);
    // The last row keeps its start: the left, or the right when the
    // paragraph reads right to left.
    assert_eq!(
        boxes(text, 60., justify, 12..14),
        vec![(px(0.), px(16.), 2)]
    );
    let rtl = RowAlign::Justify { rest_right: true };
    assert_eq!(boxes(text, 60., rtl, 12..14), vec![(px(44.), px(60.), 2)]);
    assert_eq!(boxes(text, 60., rtl, 0..2), vec![(px(0.), px(16.), 0)]);
}

#[test]
fn aligned_rows_hang_the_space_before_a_wrap() {
    // "aa bb " ends at 48 with its space, 40 without: right aligned, its
    // ink meets the edge.
    let text = "aa bb cc dd ee";
    assert_eq!(
        boxes(text, 60., RowAlign::Right, 0..5),
        vec![(px(20.), px(60.), 0)]
    );
    assert_eq!(
        boxes(text, 60., RowAlign::Center, 0..5),
        vec![(px(10.), px(50.), 0)]
    );
    assert_eq!(
        boxes(text, 60., RowAlign::Right, 12..14),
        vec![(px(44.), px(60.), 2)]
    );
}
