use std::cell::Cell;

use gpui::{
    Context, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Render, Styled as _, TestAppContext, VisualTestContext, div, rgb, rgba,
};

use super::*;
use crate::text::{InlineElement, MarkdownNode, markdown_ext::TestInlinePlugin};

type Geometries = Rc<RefCell<HashMap<u64, LeafGeometry>>>;

/// Stands in for an editor's root element: prepaints its child inside a
/// `collect_leaf_geometry` scope and keeps what the leaves reported.
struct Probe {
    child: Option<AnyElement>,
    decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    out: Geometries,
    /// Replaces `collect_leaf_geometry` with a custom sink.
    sink: Option<Rc<dyn EditorSink>>,
}

struct Host {
    blocks: Vec<BlockNode>,
    extensions: Arc<MarkdownExtensions>,
    decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    out: Geometries,
    width: Pixels,
    sink: Option<Rc<dyn EditorSink>>,
    render_context: Option<RenderContext>,
}

fn draw(
    cx: &mut TestAppContext,
    blocks: Vec<BlockNode>,
    decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    extensions: Arc<MarkdownExtensions>,
    width: Pixels,
) -> HashMap<u64, LeafGeometry> {
    draw_and_inspect(cx, blocks, decorations, extensions, width, |_| ()).0
}

fn draw_and_inspect<R>(
    cx: &mut TestAppContext,
    blocks: Vec<BlockNode>,
    decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    extensions: Arc<MarkdownExtensions>,
    width: Pixels,
    inspect: impl FnOnce(&mut Window) -> R,
) -> (HashMap<u64, LeafGeometry>, R) {
    cx.update(crate::init);
    let out = Geometries::default();
    let (_, vcx) = cx.add_window_view({
        let out = out.clone();
        move |_, _| Host {
            blocks,
            extensions,
            decorations,
            out,
            width,
            sink: None,
            render_context: None,
        }
    });
    settle(vcx);
    let inspected = vcx.update(|window, _| inspect(window));
    (out.take(), inspected)
}

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn plain(text: &str) -> Paragraph {
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::new(text.to_string()));
    paragraph
}

fn atom_plugin() -> Arc<MarkdownExtensions> {
    Arc::new(
        MarkdownExtensions::default().plugin(TestInlinePlugin::new("atom").render_with(
            |_, _, _, _| {
                Some(InlineElement::new(div().w(px(24.)).h(px(16.))).with_baseline(px(12.)))
            },
        )),
    )
}

fn atom() -> InlineNode {
    InlineNode::custom(MarkdownNode::new("atom", ()).text("\u{FFFC}"))
}

/// Clicks the left and right edge of every visual line and checks the
/// caret maps back to the clicked line ().
fn assert_carets_keep_their_line(leaf: &LeafGeometry) {
    assert_carets_keep_their_line_with(leaf, true);
}

/// [`assert_carets_keep_their_line`]; `wrapping` asks that some edge
/// click lands on a soft wrap, which a row whose spaces hang past the
/// edge it is aligned to need not do.
fn assert_carets_keep_their_line_with(leaf: &LeafGeometry, wrapping: bool) {
    let bounds = leaf.bounds();
    let line = leaf.line_height();
    let rows = (bounds.size.height / line).round() as usize;
    assert!(rows >= 3, "the text wraps onto several lines");
    let mut wraps = 0;
    for row in 0..rows {
        let row_top = bounds.top() + line * row as f32;
        let y = row_top + line / 2.;
        for x in [bounds.left() + px(1.), bounds.right() - px(1.)] {
            let caret = leaf.caret_for_position(point(x, y));
            assert_eq!(caret.index, leaf.index_for_position(point(x, y)));
            let pos = leaf.position_for_caret(caret);
            assert!(
                (pos.y - row_top).abs() <= line / 2.,
                "row {row} x {x:?}: {caret:?} at {pos:?}, row top {row_top:?}"
            );
            if leaf.position_for_index(caret.index).y != pos.y {
                wraps += 1;
            }
        }
    }
    assert!(!wrapping || wraps > 0, "some clicks land on a soft wrap");
}

const ALIGNED_TEXT: &str = "the quick brown fox jumps over the lazy dog and keeps running far away";

fn aligned_leaf(
    cx: &mut TestAppContext,
    paragraph: Paragraph,
    extensions: Arc<MarkdownExtensions>,
) -> LeafGeometry {
    let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
    let mut geometries = draw(cx, blocks, HashMap::new(), extensions, px(120.));
    geometries
        .remove(&1)
        .expect("the leaf reports its geometry")
}

/// The carets of each visual row, by row, in byte order.
fn caret_rows(leaf: &LeafGeometry, text: &str) -> Vec<Vec<(usize, Point<Pixels>)>> {
    let mut rows: Vec<Vec<(usize, Point<Pixels>)>> = Vec::new();
    for index in 0..=text.len() {
        let at = leaf.position_for_caret(Caret::new(index));
        match rows.last_mut() {
            Some(row) if row[0].1.y == at.y => row.push((index, at)),
            _ => rows.push(vec![(index, at)]),
        }
    }
    rows
}

/// Every caret is hit where it is drawn, and lies inside the leaf.
fn assert_carets_round_trip(leaf: &LeafGeometry, text: &str) {
    let line = leaf.line_height();
    let bounds = leaf.bounds();
    for index in 0..=text.len() {
        let caret = leaf.position_for_index(index);
        assert!(
            caret.x >= bounds.left() - px(0.5) && caret.x <= bounds.right() + px(0.5),
            "caret {index} at {caret:?} outside {bounds:?}"
        );
        let hit = leaf.index_for_position(point(caret.x, caret.y + line / 2.));
        assert_eq!(
            leaf.position_for_index(hit),
            caret,
            "index {index} hit {hit}"
        );
    }
}

/// The x where the ink of a caret row ends: before a space the row ends in.
fn ink_end(row: &[(usize, Point<Pixels>)], text: &str) -> Pixels {
    let ink = row
        .iter()
        .rev()
        .find(|(index, _)| *index == 0 || !text[..*index].ends_with(' '))
        .unwrap_or(&row[0]);
    ink.1.x
}

fn near(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() < px(0.75)
}

/// Records which leaves ask for backgrounds, to prove decorations are
/// requested for keyed leaves only.
#[derive(Default)]
struct Recorder {
    asked: RefCell<Vec<u64>>,
}

/// A leaf of one shaped line, drawn at `origin`.
fn shaped_leaf(text: &str, cuts: &[usize], origin: Point<Pixels>) -> LeafGeometry {
    let line = crate::text::bidi_caret::tests::shaped(text, cuts);
    let size = line.size(px(20.));
    LeafGeometry {
        pieces: vec![Piece::Whole(LayoutSnapshot {
            bounds: Bounds::new(origin, size),
            len: text.len(),
            line_height: px(20.),
            text: text.to_string().into(),
            lines: vec![Arc::new(line)],
            rows: Arc::new(AlignedRows::identity()),
            bidi: Arc::default(),
            base_rtl: None,
        })],
    }
}

mod cases;
mod events;
mod layout;
mod render;
