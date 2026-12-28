use super::*;

#[gpui::test]
fn wrapped_leaf_maps_indices_and_positions(cx: &mut TestAppContext) {
    let text = "the quick brown fox jumps over the lazy dog and keeps running far away";
    let blocks = vec![BlockNode::Paragraph(plain(text).with_leaf_key(1))];
    let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(120.));
    let leaf = &geometries[&1];
    assert_eq!(leaf.len(), text.len());
    assert!(!leaf.is_empty());
    let line = leaf.line_height();
    assert!(line > px(0.) && leaf.caret_height() <= line);
    let mut last_y = px(-1.);
    let mut lines = std::collections::BTreeSet::new();
    for index in 0..=text.len() {
        let caret = leaf.position_for_index(index);
        assert!(caret.y >= last_y, "carets never move up");
        last_y = caret.y;
        lines.insert((caret.y.as_f32() * 100.) as i64);
        // Hit-testing at a caret lands on that caret (at a soft wrap the
        // end of a line and the start of the next share a caret index).
        let hit = leaf.index_for_position(point(caret.x, caret.y + line / 2.));
        assert_eq!(
            leaf.position_for_index(hit),
            caret,
            "index {index} hit {hit}"
        );
    }
    assert!(lines.len() >= 3, "the text wraps onto several lines");
    // Far outside the leaf clamps to its ends.
    assert_eq!(leaf.index_for_position(point(px(-500.), px(-500.))), 0);
    assert_eq!(
        leaf.index_for_position(point(px(5000.), px(5000.))),
        text.len()
    );
}

#[gpui::test]
fn justified_rows_fill_the_width_except_the_last(cx: &mut TestAppContext) {
    let text = ALIGNED_TEXT;
    let start = aligned_leaf(cx, plain(text), Default::default());
    let leaf = aligned_leaf(
        cx,
        plain(text).with_align(ParagraphAlign::Justify),
        Default::default(),
    );
    let (left, right) = (leaf.bounds().left(), leaf.bounds().right());
    let rows = caret_rows(&leaf, text);
    let start_rows = caret_rows(&start, text);
    let (last, wrapped) = rows.split_last().unwrap();
    let mut justified = 0;
    for (row, start_row) in wrapped.iter().zip(&start_rows) {
        assert!(near(row[0].1.x, left));
        // A row of one word has no space to widen and stays at the start.
        let words = text[row[0].0..row.last().unwrap().0].trim_end();
        if words.contains(' ') {
            assert!(near(ink_end(row, text), right), "{row:?}");
            justified += 1;
        } else {
            assert!(near(ink_end(row, text), ink_end(start_row, text)));
        }
    }
    assert!(justified >= 3);
    // The last row sits at the start, as it would unjustified.
    let start_last = start_rows.last().unwrap();
    for ((_, a), (_, b)) in last.iter().zip(start_last) {
        assert!(near(a.x, b.x));
    }
    // Inside a word nothing is widened; across a space the row is.
    let row = &rows[0];
    let start_row = &start_rows[0];
    let gap = |row: &[(usize, Point<Pixels>)], i: usize| row[i + 1].1.x - row[i].1.x;
    assert!(near(gap(row, 0), gap(start_row, 0)), "t to h");
    let space = text.find(' ').unwrap();
    assert!(gap(row, space) > gap(start_row, space) + px(1.));
    // A click in the middle of a widened space takes its nearer edge.
    let y = row[0].1.y + leaf.line_height() / 2.;
    let before = row[space].1.x;
    let after = row[space + 1].1.x;
    let quarter = |t: f32| point(before + (after - before) * t, y);
    assert_eq!(leaf.index_for_position(quarter(0.25)), space);
    assert_eq!(leaf.index_for_position(quarter(0.75)), space + 1);
}

#[gpui::test]
fn a_hard_break_ends_a_justified_row_at_the_start(cx: &mut TestAppContext) {
    let text = "the quick brown fox jumps over the lazy dog\nand on";
    for (direction, at_right) in [
        (crate::LayoutDirection::Ltr, false),
        (crate::LayoutDirection::Rtl, true),
    ] {
        let leaf = aligned_leaf(
            cx,
            plain(text)
                .with_align(ParagraphAlign::Justify)
                .with_direction(direction),
            Default::default(),
        );
        let (left, right) = (leaf.bounds().left(), leaf.bounds().right());
        let rows = caret_rows(&leaf, text);
        let newline = text.find('\n').unwrap();
        let broken = rows
            .iter()
            .position(|row| row.iter().any(|(index, _)| *index == newline))
            .unwrap();
        assert!(broken > 0, "the first line wraps");
        for (ix, row) in rows.iter().enumerate() {
            let filled = near(row[0].1.x, left) && near(ink_end(row, text), right);
            if ix < broken {
                assert!(filled, "row {ix} ends at a wrap and fills the width");
            } else if at_right {
                // Right to left, the start is the right edge.
                assert!(near(ink_end(row, text), right), "row {ix}");
                assert!(!filled, "row {ix} keeps its width");
            } else {
                assert!(near(row[0].1.x, left) && !filled, "row {ix}");
            }
        }
    }
}

#[gpui::test]
fn mixed_flow_hits_land_on_grapheme_boundaries(cx: &mut TestAppContext) {
    // Accented, CJK and emoji text (a skin-tone sequence is one grapheme
    // of two chars) on both sides of atoms, so the leaf is a mixed flow.
    let parts = ["éa", "\u{FFFC}", "中文", "\u{FFFC}", "👍🏽x"];
    let mut paragraph = Paragraph::default();
    for part in parts {
        if part == "\u{FFFC}" {
            paragraph.push(atom());
        } else {
            paragraph.push(InlineNode::new(part));
        }
    }
    let text = parts.concat();
    let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
    let geometries = draw(cx, blocks, HashMap::new(), atom_plugin(), px(400.));
    let leaf = &geometries[&1];
    assert_eq!(leaf.len(), text.len());
    let boundaries: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .collect();

    // Sweep the whole line: every hit is a grapheme boundary that an
    // edit can use.
    let bounds = leaf.bounds();
    let y = bounds.top() + leaf.line_height() / 2.;
    let mut x = bounds.left() - px(4.);
    while x <= bounds.right() + px(4.) {
        let index = leaf.index_for_position(point(x, y));
        assert!(
            boundaries.contains(&index),
            "hit at {x:?} returned {index}, inside a grapheme of {text:?}"
        );
        let mut edited = text.clone();
        edited.insert(index, '|');
        x += px(0.5);
    }

    // The caret x of each boundary hits that boundary, never a byte
    // inside the character before it (`é`: offsets 1 and 2 share an x).
    for &index in &boundaries {
        let at = leaf.position_for_index(index);
        assert_eq!(
            leaf.index_for_position(point(at.x, y)),
            index,
            "caret position of {index} in {text:?}"
        );
    }
}

#[gpui::test]
fn mixed_flow_keeps_empty_lines_and_trailing_breaks(cx: &mut TestAppContext) {
    let mut paragraph = Paragraph::default();
    paragraph.push(atom());
    paragraph.push(InlineNode::new("a\n\n"));
    let mut breaks = Paragraph::default();
    breaks.push(atom());
    breaks.push(InlineNode::new("\n\n"));
    let leaves = draw(
        cx,
        vec![
            BlockNode::Paragraph(paragraph.with_leaf_key(1)),
            BlockNode::Paragraph(breaks.with_leaf_key(2)),
        ],
        HashMap::new(),
        atom_plugin(),
        px(300.),
    );
    let leaf = &leaves[&1];
    assert_eq!(leaf.len(), 6);
    let a = leaf.position_for_index(3);
    let empty = leaf.position_for_index(5);
    let end = leaf.position_for_index(6);
    assert!(a.y < empty.y && empty.y < end.y);
    for index in [5, 6] {
        let caret = leaf.position_for_index(index);
        assert_eq!(
            leaf.index_for_position(point(caret.x + px(20.), caret.y + leaf.line_height() / 2.)),
            index
        );
    }
    assert!(leaf.bounds().bottom() >= end.y + leaf.line_height());
    let breaks = &leaves[&2];
    assert_eq!(breaks.len(), 5);
    assert!(breaks.line_height() < breaks.bounds().size.height);
    assert!(breaks.position_for_index(5).y > breaks.position_for_index(4).y);
}

#[gpui::test]
fn geometry_is_an_immutable_snapshot(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let out = Geometries::default();
    let (host, vcx) = cx.add_window_view({
        let out = out.clone();
        move |_, _| Host {
            blocks: vec![BlockNode::Paragraph(
                plain("a long sentence that wraps when the viewport gets narrower")
                    .with_leaf_key(1),
            )],
            extensions: Default::default(),
            decorations: HashMap::new(),
            out,
            width: px(600.),
            sink: None,
            render_context: None,
        }
    });
    settle(vcx);
    let old = out.borrow()[&1].clone();
    let before = old.bounds();
    vcx.update(|_, cx| {
        host.update(cx, |host, cx| {
            host.width = px(80.);
            cx.notify();
        })
    });
    settle(vcx);
    assert!(out.borrow()[&1].bounds().size.height > before.size.height);
    assert_eq!(old.bounds(), before);
    assert_eq!(old.position_for_index(0), before.origin);
}

#[gpui::test]
fn decorated_leaves_still_report_geometry(cx: &mut TestAppContext) {
    let blocks = vec![BlockNode::Paragraph(plain("hello world").with_leaf_key(1))];
    let decorations = HashMap::from([(
        1,
        vec![
            (0..5, rgba(0x3366ff80).into()),
            (6..11, rgb(0xffcc00).into()),
        ],
    )]);
    let plain_geometry = draw(
        cx,
        blocks.clone(),
        HashMap::new(),
        Default::default(),
        px(300.),
    );
    let decorated = draw(cx, blocks, decorations, Default::default(), px(300.));
    assert_eq!(
        decorated[&1].bounds().size,
        plain_geometry[&1].bounds().size,
        "decorations paint behind the text and never change layout"
    );
}

#[test]
fn collect_leaf_geometry_nests_and_restores_on_panic() {
    let seen = Cell::new(0);
    let (inner_ran, geometries) = collect_leaf_geometry(HashMap::new(), || {
        assert!(editor_seam::current().is_some());
        let outer = editor_seam::current().unwrap();
        collect_leaf_geometry(HashMap::new(), || seen.set(seen.get() + 1));
        let after = editor_seam::current().unwrap();
        assert!(Rc::ptr_eq(&outer, &after), "the outer scope is restored");
        true
    });
    assert!(inner_ran && geometries.is_empty() && seen.get() == 1);
    assert!(editor_seam::current().is_none());

    let result = std::panic::catch_unwind(|| {
        collect_leaf_geometry(HashMap::new(), || panic!("boom"));
    });
    assert!(result.is_err());
    assert!(editor_seam::current().is_none(), "cleared after a panic");
}
