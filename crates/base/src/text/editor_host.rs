// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Host API for external editors.
//!
//! An editor that lives outside isonomic-ui keeps its own document model and
//! hands isonomic-ui a [`BlockNode`] tree, the same tree [`TextView`] renders.
//! isonomic-ui renders it and gives back, per text leaf, the geometry the editor
//! needs for hit-testing, caret placement and platform input (IME) bounds.
//!
//! The boundary is deliberately narrow:
//!
//! - **In:** a [`BlockNode`] tree whose text leaves carry a host-chosen `u64`
//!   key (see [`Paragraph::with_leaf_key`] and [`CodeBlock::with_leaf_key`]),
//!   a [`RenderContext`], and per-key decoration ranges: backgrounds, and
//!   lines ([`TextLine`]) drawn over the text.
//! - **Out:** one opaque [`LeafGeometry`] per key from
//!   [`collect_leaf_geometry`].
//!
//! Nothing lower is exposed: no `TextLayout`, no layout internals, no sink
//! trait, no retained-layout or projection caches.
//!
//! The host owns editing semantics, document revisions, accessibility and native
//! input integration. This module provides horizontal TextView block rendering;
//! it is not a complete visual-caret navigation or pagination API. Extend the
//! public boundary additively while keeping rendering internals private.
//!
//! [`TextView`]: super::TextView

use std::{
    cell::RefCell,
    collections::HashMap,
    ops::Range,
    rc::Rc,
    sync::{Arc, OnceLock},
};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, ElementId, HighlightStyle, Hsla, ImageSource,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels, Point, SharedString,
    SharedUri, Window, WrappedLineLayout, div, point, px,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::bidi_caret::BidiRows;
use super::{
    TextViewDefaults, TextViewStyle,
    align::{AlignedLayout, AlignedRows},
    document::{NodeRenderOptions, PrevBlock, flow_position},
    editor_seam::{self, EditorSink},
    format::markdown,
    markdown_ext::MarkdownExtensions,
    node::NodeContext,
};

pub use super::align::ParagraphAlign;
pub use super::node::{
    BlockNode, BlockState, CodeBlock, ColumnumnAlign as ColumnAlign, ImageNode, InlineNode,
    LinkMark, Paragraph, Span, Table, TextMark,
};

/// Parses Markdown with the parser [`TextView`](super::TextView) uses,
/// including the given extensions, into the block tree.
pub fn parse_markdown(
    source: &str,
    extensions: Arc<MarkdownExtensions>,
) -> Result<Vec<BlockNode>, SharedString> {
    let mut cx = NodeContext {
        markdown_extensions: extensions,
        ..Default::default()
    };
    let parsed = markdown::parse(source, &mut cx)?;
    Ok(Arc::unwrap_or_clone(parsed.blocks))
}

/// What [`BlockNode::render`] needs besides the node: the text style, code
/// highlighter and Markdown extensions.
#[derive(Clone)]
pub struct RenderContext {
    node: NodeContext,
}

/// Where a block stands in the flow it is rendered in, which decides the gaps
/// around it: the first block takes no gap above, the last none below, and a
/// heading or rule counts the block before it.
#[derive(Clone, Copy, Debug)]
pub struct FlowPosition {
    is_first: bool,
    is_last: bool,
    prev: PrevBlock,
}

/// Runs `f`, which should prepaint rendered blocks, and returns its result
/// with the geometry every keyed text leaf reported meanwhile.
///
/// `decorations` maps a leaf key to byte ranges of that leaf's text (atoms
/// count as one `U+FFFC` each) to paint behind the text: the host's selection,
/// find matches, anything. Leaves without a key, or without an entry, paint as
/// usual. Atom decorations cover the whole atom and paint over its content
/// so selections remain visible over opaque images. Supply translucent colors
/// for overlays. Ranges are half-open; empty ranges paint nothing.
/// Scopes nest, and the previous one is restored even if `f` panics.
///
/// Keys must be unique within one collection scope. Nested scopes are isolated:
/// an outer scope does not collect the inner scope's leaves. Only prepainted
/// leaves are returned; absence is not evidence that a document leaf was removed.
/// The host owns document revisions, virtualization, focus, native input and
/// UTF-16/UTF-8 conversion for platform input APIs.
pub fn collect_leaf_geometry<R>(
    decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    f: impl FnOnce() -> R,
) -> (R, HashMap<u64, LeafGeometry>) {
    collect_leaf_geometry_with_lines(decorations, HashMap::new(), f)
}

/// The style of a [`TextLine`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextLineKind {
    /// A solid line under the text.
    Underline,
    /// A dotted line under the text.
    DottedUnderline,
    /// A wavy line under the text, as for a misspelling.
    WavyUnderline,
    /// A solid line through the middle of the text.
    Strike,
}

/// A line drawn over a range of a leaf's text: an underline or a strike in
/// one color. It is painted over the glyphs and never changes layout, so
/// changing it does not shape the text again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLine {
    /// How the line is drawn.
    pub kind: TextLineKind,
    /// The line's color.
    pub color: Hsla,
}

/// [`collect_leaf_geometry`], with `lines` drawn over the text as well.
///
/// `lines` maps a leaf key to byte ranges of that leaf's text, in the same
/// space as `decorations`, each with a [`TextLine`]: spell-check, suggestions,
/// comments. A range that wraps is drawn on every row it covers. Lines are
/// drawn over text only: a range over an atom draws nothing there. Ranges
/// are half-open; empty ranges draw nothing; overlapping lines all draw.
pub fn collect_leaf_geometry_with_lines<R>(
    decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    lines: HashMap<u64, Vec<(Range<usize>, TextLine)>>,
    f: impl FnOnce() -> R,
) -> (R, HashMap<u64, LeafGeometry>) {
    let collector = Rc::new(Collector {
        pieces: RefCell::default(),
        decorations,
        lines,
    });
    let result = editor_seam::with_sink(collector.clone(), f);
    let mut pieces = collector.pieces.take();
    pieces.retain(|_, pieces| !pieces.is_empty());
    let leaves = pieces
        .into_iter()
        .map(|(key, pieces)| (key, LeafGeometry { pieces }))
        .collect();
    (result, leaves)
}

struct Collector {
    pieces: RefCell<HashMap<u64, Vec<Piece>>>,
    decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
    lines: HashMap<u64, Vec<(Range<usize>, TextLine)>>,
}

/// Copy mutable frame state, sharing only immutable shaped lines.
#[derive(Clone)]
struct LayoutSnapshot {
    bounds: Bounds<Pixels>,
    len: usize,
    line_height: Pixels,
    text: SharedString,
    lines: Vec<Arc<WrappedLineLayout>>,
    /// Where each row is drawn.
    rows: Arc<AlignedRows>,
    /// The drawn characters of each hard line with right-to-left text,
    /// worked out on first use.
    bidi: Arc<OnceLock<Vec<Option<BidiRows>>>>,
    /// The direction the text was shaped in; `None` when its first strong
    /// character decided.
    base_rtl: Option<bool>,
}

/// How a leaf was laid out: one layout for the whole leaf, or (for a mixed
/// paragraph rendered as a flow) single-line text fragments and atom boxes in
/// leaf byte order.
#[derive(Clone)]
enum Piece {
    Whole(LayoutSnapshot),
    Text {
        start: usize,
        layout: LayoutSnapshot,
    },
    Empty {
        start: usize,
        bounds: Bounds<Pixels>,
    },
    Atom {
        range: Range<usize>,
        bounds: Bounds<Pixels>,
    },
}

/// Which side of a soft wrap a caret sits on.
///
/// At a soft wrap one byte offset names two caret positions: the end of the
/// upper visual line and the start of the lower one. Same terms as AppKit's
/// `NSSelectionAffinity` and Flutter's `TextAffinity`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CaretAffinity {
    /// The end of the visual line before the offset.
    Upstream,
    /// The start of the visual line after the offset.
    #[default]
    Downstream,
}

/// A caret position: a byte offset plus the side of a soft wrap it is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Caret {
    /// The byte offset into the leaf's text.
    pub index: usize,
    /// The visual line the caret is on when `index` is at a soft wrap.
    pub affinity: CaretAffinity,
}

/// Where one keyed text leaf was laid out in the last frame.
///
/// Indices are byte offsets into the leaf's text, where each inline atom
/// (image, custom node) is one `U+FFFC` (3 bytes). Coordinates are window
/// pixels and are valid for the frame that produced them. It is a value, not a
/// handle: it owns its bounds and shares immutable shaped lines, never the
/// renderer's mutable layout state. Later frames do not mutate this snapshot.
/// The host must replace it after content, width, typography or scrolling changes.
#[derive(Clone)]
pub struct LeafGeometry {
    pieces: Vec<Piece>,
}

/// The closest index in a whole-leaf layout for a window point.
fn whole_index_at(layout: &LayoutSnapshot, at: Point<Pixels>) -> usize {
    if let Some(caret) = bidi_caret_at(layout, at) {
        return caret.index;
    }
    let bounds = layout.bounds();
    let line_height = layout.line_height();
    let at = layout.rows.to_shaped(bounds.origin, line_height, at);
    let mut top = bounds.top();
    let mut start = 0;
    let lines = layout.line_layouts();
    for (ix, line) in lines.iter().enumerate() {
        let height = line.size(line_height).height.max(line_height);
        let is_last = ix + 1 == lines.len();
        if at.y < top + height || is_last {
            let local = point(
                (at.x - bounds.left()).max(px(0.)),
                (at.y - top).clamp(px(0.), (height - px(1.)).max(px(0.))),
            );
            let index = match line.closest_index_for_position(local, line_height) {
                Ok(ix) | Err(ix) => ix,
            };
            return start + index;
        }
        top += height;
        start += line.len() + 1;
    }
    0
}

/// The caret nearest to `at` when the hard line under it holds
/// right-to-left text: the nearer edge of the character under the point.
fn bidi_caret_at(layout: &LayoutSnapshot, at: Point<Pixels>) -> Option<Caret> {
    let bounds = layout.bounds();
    let line_height = layout.line_height();
    let at = layout.rows.to_shaped(bounds.origin, line_height, at);
    let mut top = bounds.top();
    let mut start = 0;
    let lines = layout.line_layouts();
    for (ix, line) in lines.iter().enumerate() {
        let height = line.size(line_height).height.max(line_height);
        if at.y < top + height || ix + 1 == lines.len() {
            let bidi = layout.bidi_line(ix)?;
            let row = if line_height > Pixels::ZERO {
                ((at.y - top).max(px(0.)) / line_height) as usize
            } else {
                0
            };
            let row = row.min(line.wrap_boundaries.len());
            let (offset, affinity) = bidi.hit(row, at.x - bounds.left())?;
            return Some(Caret {
                index: start + offset,
                affinity,
            });
        }
        top += height;
        start += line.len() + 1;
    }
    None
}

/// The byte offsets where each soft-wrapped row after the first starts.
fn wrap_starts(line: &WrappedLineLayout) -> impl Iterator<Item = usize> + '_ {
    line.wrap_boundaries
        .iter()
        .map(|b| line.unwrapped_layout.runs[b.run_ix].glyphs[b.glyph_ix].index)
}

/// [`whole_index_at`] plus the affinity of the visual row that was hit.
fn whole_caret_at(layout: &LayoutSnapshot, at: Point<Pixels>) -> Caret {
    if let Some(caret) = bidi_caret_at(layout, at) {
        return caret;
    }
    let index = whole_index_at(layout, at);
    let bounds = layout.bounds();
    let line_height = layout.line_height();
    let mut top = bounds.top();
    let mut start = 0;
    let lines = layout.line_layouts();
    for (ix, line) in lines.iter().enumerate() {
        let height = line.size(line_height).height.max(line_height);
        if at.y < top + height || ix + 1 == lines.len() {
            let row = ((at.y - top).max(px(0.)) / line_height) as usize;
            // The hit row ends where the next row starts: an index there is
            // the end of the hit row.
            let row_end = wrap_starts(line).nth(row).map(|i| start + i);
            return if row_end == Some(index) {
                Caret::upstream(index)
            } else {
                Caret::new(index)
            };
        }
        top += height;
        start += line.len() + 1;
    }
    Caret::new(index)
}

/// The top of `caret` in a whole-leaf layout, on the row its affinity names.
fn whole_position_for_caret(layout: &LayoutSnapshot, caret: Caret) -> Option<Point<Pixels>> {
    let index = caret.index.min(layout.len());
    let line_height = layout.line_height();
    let mut origin = layout.bounds().origin;
    let mut start = 0;
    let mut row_base = 0;
    for (line_ix, line) in layout.line_layouts().iter().enumerate() {
        if index <= start + line.len() {
            let local = index - start;
            let bidi = layout.bidi_line(line_ix);
            if let Some((row, x)) = bidi.and_then(|bidi| bidi.position(local, caret.affinity)) {
                let x = layout.rows.x(row_base + row, x);
                return Some(origin + point(x, line_height * row as f32));
            }
            let unwrapped = &line.unwrapped_layout;
            // Row starts: 0, then each wrap. Pick the last row starting at or
            // before `local`; upstream steps back off a row that starts there.
            let mut row = 0;
            let mut row_start = 0;
            for (ix, wrap) in wrap_starts(line).enumerate() {
                if wrap < local || (wrap == local && caret.affinity == CaretAffinity::Downstream) {
                    row = ix + 1;
                    row_start = wrap;
                } else {
                    break;
                }
            }
            let x = unwrapped.x_for_index(local) - unwrapped.x_for_index(row_start);
            let x = layout.rows.x(row_base + row, x);
            return Some(origin + point(x, line_height * row as f32));
        }
        start += line.len() + 1;
        row_base += line.wrap_boundaries.len() + 1;
        origin.y += line.size(line_height).height;
    }
    None
}

mod cursor;
mod layout;
mod render;

#[cfg(test)]
mod tests;
