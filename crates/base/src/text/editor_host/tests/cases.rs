use super::*;

#[gpui::test]
fn wrapped_whole_leaf_carets_keep_their_line(cx: &mut TestAppContext) {
    let text = "the quick brown fox jumps over the lazy dog and keeps running far away";
    let blocks = vec![BlockNode::Paragraph(plain(text).with_leaf_key(1))];
    let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(120.));
    let leaf = &geometries[&1];
    assert!(leaf.whole().is_some());
    assert_carets_keep_their_line(leaf);
    // Away from wraps both affinities agree with `position_for_index`.
    for index in [0, 1, text.len()] {
        let at = leaf.position_for_index(index);
        assert_eq!(leaf.position_for_caret(Caret::new(index)), at);
        assert_eq!(leaf.position_for_caret(Caret::upstream(index)), at);
    }
}

#[gpui::test]
fn aligned_leaves_keep_carets_and_hits_together(cx: &mut TestAppContext) {
    for align in [
        ParagraphAlign::Start,
        ParagraphAlign::Center,
        ParagraphAlign::End,
        ParagraphAlign::Justify,
    ] {
        for direction in [crate::LayoutDirection::Ltr, crate::LayoutDirection::Rtl] {
            let paragraph = plain(ALIGNED_TEXT)
                .with_align(align)
                .with_direction(direction);
            let leaf = aligned_leaf(cx, paragraph, Default::default());
            assert_carets_round_trip(&leaf, ALIGNED_TEXT);
            // Shaped right to left, a row's spaces hang past its left
            // edge, so a click there need not land on the wrap.
            let shaped_rtl = cfg!(all(feature = "bidi-direction", not(feature = "gpui-fast")))
                && direction.is_rtl();
            assert_carets_keep_their_line_with(&leaf, !shaped_rtl);
        }
    }
}

#[gpui::test]
fn end_and_center_move_rows_and_their_carets(cx: &mut TestAppContext) {
    let text = ALIGNED_TEXT;
    let start = aligned_leaf(cx, plain(text), Default::default());
    let end = aligned_leaf(
        cx,
        plain(text).with_align(ParagraphAlign::End),
        Default::default(),
    );
    let center = aligned_leaf(
        cx,
        plain(text).with_align(ParagraphAlign::Center),
        Default::default(),
    );
    let right = end.bounds().right();
    let left = start.bounds().left();
    let (start_rows, end_rows) = (caret_rows(&start, text), caret_rows(&end, text));
    let center_rows = caret_rows(&center, text);
    assert!(start_rows.len() >= 3);
    assert_eq!(start_rows.len(), end_rows.len());
    for ((start_row, end_row), center_row) in start_rows.iter().zip(&end_rows).zip(&center_rows) {
        assert!(near(start_row[0].1.x, left), "start rows begin at the left");
        // Every end row's ink meets the right edge, the row keeping its width.
        assert!(near(ink_end(end_row, text), right), "{end_row:?}");
        let shift = end_row[0].1.x - start_row[0].1.x;
        for ((_, a), (_, b)) in start_row.iter().zip(end_row) {
            assert!(near(b.x - a.x, shift));
        }
        // A centered row has equal room on both sides of its ink.
        let ink_width = ink_end(start_row, text) - start_row[0].1.x;
        let room = (right - left - ink_width) / 2.;
        assert!(near(center_row[0].1.x, left + room), "{center_row:?}");
    }
    // A click right of a row's start lands on its first caret.
    let row = &end_rows[1];
    let y = row[0].1.y + end.line_height() / 2.;
    assert_eq!(end.index_for_position(point(left + px(1.), y)), row[0].0);
}

#[gpui::test]
fn right_to_left_paragraphs_start_at_the_right(cx: &mut TestAppContext) {
    let text = ALIGNED_TEXT;
    let ltr = aligned_leaf(
        cx,
        plain(text).with_align(ParagraphAlign::End),
        Default::default(),
    );
    let rtl = aligned_leaf(
        cx,
        plain(text).with_direction(crate::LayoutDirection::Rtl),
        Default::default(),
    );
    // Start in a right-to-left paragraph is end in a left-to-right one.
    for index in 0..=text.len() {
        let (at, mirrored) = (rtl.position_for_index(index), ltr.position_for_index(index));
        // Shaped right to left, a wrap's offset is the start of the row
        // after it, where the left-to-right geometry ends the row before.
        if cfg!(all(feature = "bidi-direction", not(feature = "gpui-fast"))) && at.y != mirrored.y {
            let next_row = ltr.position_for_caret(Caret::new(index));
            assert!(at.y == next_row.y && near(at.x, next_row.x), "{index}");
            continue;
        }
        assert_eq!(at, mirrored);
    }
    // And end is the left edge.
    let end = aligned_leaf(
        cx,
        plain(text)
            .with_align(ParagraphAlign::End)
            .with_direction(crate::LayoutDirection::Rtl),
        Default::default(),
    );
    let start = aligned_leaf(cx, plain(text), Default::default());
    for index in 0..=text.len() {
        let (at, mirrored) = (
            end.position_for_index(index),
            start.position_for_index(index),
        );
        if cfg!(all(feature = "bidi-direction", not(feature = "gpui-fast"))) && at.y != mirrored.y {
            let next_row = start.position_for_caret(Caret::new(index));
            assert!(at.y == next_row.y && near(at.x, next_row.x), "{index}");
            continue;
        }
        assert!(at.y == mirrored.y && near(at.x, mirrored.x), "{index}");
    }
    // An empty right-to-left line puts its caret on the right.
    let empty = aligned_leaf(
        cx,
        plain("").with_direction(crate::LayoutDirection::Rtl),
        Default::default(),
    );
    assert!(near(empty.position_for_index(0).x, empty.bounds().right()));
}

#[gpui::test]
fn aligned_mixed_leaves_move_their_pieces(cx: &mut TestAppContext) {
    let words = "the quick brown fox jumps over the lazy dog and ";
    let paragraph = |align| {
        let mut paragraph = Paragraph::default();
        paragraph.push(InlineNode::new(words));
        paragraph.push(atom());
        paragraph.push(InlineNode::new(words));
        paragraph.with_align(align)
    };
    let len = words.len() * 2 + '\u{FFFC}'.len_utf8();
    for align in [
        ParagraphAlign::Start,
        ParagraphAlign::Center,
        ParagraphAlign::End,
        ParagraphAlign::Justify,
    ] {
        let leaf = aligned_leaf(cx, paragraph(align), atom_plugin());
        assert!(leaf.whole().is_none());
        assert_carets_keep_their_line_with(&leaf, align == ParagraphAlign::Start);
        assert!(
            leaf.bounds().right() <= px(120.5),
            "{align:?}: {:?}",
            leaf.bounds()
        );
        let line = leaf.line_height();
        let atom = words.len()..words.len() + '\u{FFFC}'.len_utf8();
        for index in (0..=len).filter(|i| *i <= atom.start || *i >= atom.end) {
            let caret = leaf.position_for_caret(Caret::new(index));
            let hit = leaf.caret_for_position(point(caret.x, caret.y + line / 2.));
            // The hit lands on the caret, or on one drawn in the same
            // place: a space hanging at the edge, or an atom and the
            // text after it, which share a caret index.
            let at = leaf.position_for_caret(hit);
            assert!(
                hit.index == index || (near(at.x, caret.x) && near(at.y, caret.y)),
                "{align:?} {index}: {hit:?} at {at:?}, caret at {caret:?}"
            );
        }
        // The first row is a wrapped one: it reaches the right edge.
        let first_y = leaf.position_for_index(0).y;
        let row_end = (0..=len)
            .map(|index| leaf.position_for_caret(Caret::upstream(index)))
            .filter(|at| at.y == first_y)
            .map(|at| at.x)
            .fold(Pixels::ZERO, Pixels::max);
        let right = leaf.bounds().right();
        match align {
            ParagraphAlign::Start => assert!(row_end < right - px(12.)),
            ParagraphAlign::Center => assert!(leaf.position_for_index(0).x > px(0.)),
            _ => assert!(
                row_end > right - px(12.),
                "{align:?}: {row_end:?} {right:?}"
            ),
        }
    }
}

#[gpui::test]
fn justified_flows_widen_spaces_up_to_an_atom(cx: &mut TestAppContext) {
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::new("aa bb "));
    paragraph.push(atom());
    paragraph.push(InlineNode::new(
        "cc dd ee ff gg hh ii jj kk ll mm nn oo pp qq rr ss tt",
    ));
    for align in [ParagraphAlign::Justify, ParagraphAlign::End] {
        let leaf = aligned_leaf(cx, paragraph.clone().with_align(align), atom_plugin());
        // The space before the atom ends where the atom starts.
        let before = leaf.position_for_caret(Caret::upstream(6));
        let after = leaf.position_for_caret(Caret::new(6));
        assert_eq!(before.y, leaf.position_for_index(0).y);
        assert!(near(before.x, after.x), "{align:?}: {before:?} {after:?}");
        // Spaces hanging past the edge do not widen the paragraph.
        assert!(leaf.bounds().right() <= px(120.5), "{:?}", leaf.bounds());
    }
}

#[gpui::test]
fn justified_paragraphs_keep_their_leading_spaces(cx: &mut TestAppContext) {
    let text = "  aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo pp";
    for align in [
        ParagraphAlign::Justify,
        ParagraphAlign::Center,
        ParagraphAlign::End,
    ] {
        let leaf = aligned_leaf(cx, plain(text).with_align(align), Default::default());
        let x = |index| leaf.position_for_index(index).x;
        assert!(x(0) < x(1) && x(1) < x(2), "{align:?}");
        // Each space is a caret of its own.
        let line = leaf.line_height();
        let y = leaf.position_for_index(0).y + line / 2.;
        assert_eq!(leaf.index_for_position(point(x(1), y)), 1, "{align:?}");
        if align == ParagraphAlign::Justify {
            // They are kept as they are, not widened.
            let start = aligned_leaf(cx, plain(text), Default::default());
            assert!(near(x(2), start.position_for_index(2).x));
        }
    }
}

#[gpui::test]
fn wrapped_mixed_leaf_carets_keep_their_line(cx: &mut TestAppContext) {
    let words = "the quick brown fox jumps over the lazy dog and ";
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::new(words));
    paragraph.push(atom());
    paragraph.push(InlineNode::new(words));
    let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
    let geometries = draw(cx, blocks, HashMap::new(), atom_plugin(), px(120.));
    let leaf = &geometries[&1];
    assert!(leaf.whole().is_none());
    assert_carets_keep_their_line(leaf);
}

#[gpui::test]
fn mixed_text_and_atoms_report_boxes(cx: &mut TestAppContext) {
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::new("ab"));
    paragraph.push(atom());
    paragraph.push(InlineNode::new("cd"));
    let atom_len = '\u{FFFC}'.len_utf8();
    let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
    let geometries = draw(cx, blocks, HashMap::new(), atom_plugin(), px(300.));
    let leaf = &geometries[&1];
    assert_eq!(leaf.len(), 2 + atom_len + 2);
    // The box is hit-testable, and only the box.
    let range = 2..2 + atom_len;
    let before = leaf.position_for_index(2);
    let after = leaf.position_for_index(2 + atom_len);
    assert!(after.x > before.x, "the caret moves across the atom");
    let inside = point(
        (before.x + after.x) / 2.,
        before.y + leaf.line_height() / 2.,
    );
    assert_eq!(leaf.atom_at(inside), Some(range.clone()));
    assert_eq!(leaf.atom_at(point(before.x - px(8.), inside.y)), None);
    // Clicking either half of the atom puts the caret on its near edge.
    let quarter = |t: f32| point(before.x + (after.x - before.x) * t, inside.y);
    assert_eq!(leaf.index_for_position(quarter(0.25)), range.start);
    assert_eq!(leaf.index_for_position(quarter(0.75)), range.end);
    // Text on both sides keeps its own indices.
    let end = leaf.position_for_index(leaf.len());
    assert_eq!(
        leaf.index_for_position(point(end.x + px(40.), inside.y)),
        leaf.len()
    );
    assert_eq!(leaf.index_for_position(point(px(-40.), inside.y)), 0);
}

#[gpui::test]
fn rekeying_cloned_leaves_preserves_each_identity(cx: &mut TestAppContext) {
    let original = plain("shared source").with_leaf_key(1);
    let copy = original.clone().with_leaf_key(2);
    let code = CodeBlock::new("let x = 1;".into(), None, None::<Span>).with_leaf_key(3);
    let copy_code = code.clone().with_leaf_key(4);
    let leaves = draw(
        cx,
        vec![
            BlockNode::Paragraph(original),
            BlockNode::Paragraph(copy),
            BlockNode::CodeBlock(code),
            BlockNode::CodeBlock(copy_code),
        ],
        HashMap::new(),
        Default::default(),
        px(300.),
    );
    assert_eq!(leaves.len(), 4);
    assert_eq!(leaves[&1].len(), "shared source".len());
    assert_eq!(leaves[&3].len(), "let x = 1;".len());
    assert!(leaves[&1].bounds().top() < leaves[&2].bounds().top());
    assert!(leaves[&3].bounds().top() < leaves[&4].bounds().top());
}

#[gpui::test]
fn image_only_leaf_reports_its_box(cx: &mut TestAppContext) {
    let image = ImageNode {
        url: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'/>".into(),
        width: Some(px(20.).into()),
        height: Some(px(20.).into()),
        ..Default::default()
    };
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::image(image));
    let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
    let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(300.));
    let leaf = &geometries[&1];
    let atom_len = '\u{FFFC}'.len_utf8();
    assert_eq!(leaf.len(), atom_len);
    let inside = leaf.bounds().center();
    assert_eq!(leaf.atom_at(inside), Some(0..atom_len));
}

#[test]
fn table_and_paragraph_builders_read_back() {
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::new("hi").marks(vec![(0..2, TextMark::default().bold())]));
    assert_eq!(paragraph.children()[0].text(), "hi");
    assert!(paragraph.children()[0].mark_runs()[0].1.bold);
    assert!(paragraph.children()[0].as_image().is_none());
    assert!(paragraph.children()[0].as_custom().is_none());
    let table = Table::new(vec![vec![paragraph]], vec![ColumnAlign::Center]);
    assert_eq!(table.rows().count(), 1);
    assert_eq!(table.column_aligns(), [ColumnAlign::Center]);
}

#[gpui::test]
fn list_markers_and_quote_bars_stand_where_the_text_starts(cx: &mut TestAppContext) {
    let item = |key: u64, rtl: bool| {
        let mut paragraph = plain("item").with_leaf_key(key);
        if rtl {
            paragraph = paragraph.with_direction(crate::LayoutDirection::Rtl);
        }
        BlockNode::List {
            children: vec![BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(paragraph)],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            }],
            ordered: true,
            start: None,
            span: None,
        }
    };
    let quote = |key: u64, rtl: bool| {
        let mut paragraph = plain("quote").with_leaf_key(key);
        if rtl {
            paragraph = paragraph.with_direction(crate::LayoutDirection::Rtl);
        }
        BlockNode::Blockquote {
            children: vec![BlockNode::Paragraph(paragraph)],
            span: None,
        }
    };
    let blocks = vec![
        item(1, false),
        item(2, true),
        quote(3, false),
        quote(4, true),
    ];
    let width = px(300.);
    let geometries = draw(cx, blocks, HashMap::new(), Default::default(), width);
    let bounds = |key: u64| geometries[&key].bounds();
    for (ltr, rtl) in [(1, 2), (3, 4)] {
        // The left-to-right text is pushed right by its marker or bar,
        // the right-to-left text left.
        assert!(bounds(ltr).left() > bounds(rtl).left(), "{ltr} {rtl}");
        assert!(bounds(rtl).right() < bounds(ltr).right(), "{ltr} {rtl}");
    }
}
