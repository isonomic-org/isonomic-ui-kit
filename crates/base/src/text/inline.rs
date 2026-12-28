// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

mod selection_paint;

use super::align::{AlignedLayout, AlignedRows, RowAlign, paint_rows};
use super::editor_host::{TextLine, TextLineKind};
use super::state::ParagraphRows;
#[cfg(target_family = "wasm")]
use async_channel::bounded;
use gpui::Corners;
#[cfg(not(target_family = "wasm"))]
use smol::channel::bounded;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    mem,
    ops::Range,
    rc::Rc,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicUsize, Ordering},
    },
};

use gpui::{
    AnyTooltip, App, BorderStyle, Bounds, ClickEvent, CursorStyle, Edges, Element, ElementId,
    ForegroundExecutor, Global, GlobalElementId, Half, HighlightStyle, Hitbox, HitboxBehavior,
    Hsla, InspectorElementId, IntoElement, LayoutId, MouseButton, MouseClickEvent, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, StyleRefinement, StyledText, Task,
    TextAlign, TextLayout, TextRun, TextStyle, Window, point, px, size,
};

use crate::{
    GlobalState, TextSelection,
    async_util::Sender,
    input::Selection,
    text::TextViewMultiClickKind,
    text::node::LinkMark,
    text::range_highlight::RevealAt,
    text::selection::word_range_at,
    text::state::LineSpan,
    text::text_view::{LinkClickHandlerFn, handle_link_click},
    text_selection::text_rows_extent,
};

/// The style applied to one range of inline text.
///
/// A [`HighlightStyle`] carries no font family, so the family an inline code
/// span is set in rides beside it; `None` keeps the family of the enclosing
/// text style.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct InlineHighlight {
    pub(super) style: HighlightStyle,
    pub(super) font_family: Option<SharedString>,
    pub(super) font_size_scale: Option<f32>,
    /// Typography and box refinements for an inline code span.
    pub(super) code_style: Option<StyleRefinement>,
}

#[cfg(test)]
thread_local! {
    pub(super) static COMBINED_HIGHLIGHT_INPUTS: Cell<usize> = const { Cell::new(0) };
}

/// A inline element used to render a inline text and support selectable.
///
/// All text in TextView (including the CodeBlock) used this for text rendering.
pub(super) struct Inline {
    text: SharedString,
    links: Rc<Vec<(Range<usize>, LinkMark)>>,
    highlights: Vec<(Range<usize>, InlineHighlight)>,
    styled_text: StyledText,
    /// The resolved style from a parent deferred layout, when there is one.
    text_style: Option<TextStyle>,
    paint_origin: Option<Point<Pixels>>,
    selection_bounds: Option<Bounds<Pixels>>,
    /// What a triple click selects, when the text is one row of a wrapped
    /// inline flow: the whole paragraph, as its first and last rows.
    paragraph_rows: Option<ParagraphRows>,
    selection_source: Option<(Arc<Mutex<InlineState>>, Range<usize>)>,
    /// Range highlight backgrounds, painted behind the text.
    range_backgrounds: Vec<(Range<usize>, Hsla)>,
    /// Lines an editor host draws over ranges of the text (underlines and
    /// strikes), painted over the glyphs.
    range_lines: Vec<(Range<usize>, TextLine)>,
    /// The start of a pending reveal, when it is in this text.
    reveal: Option<RevealAt>,
    link_click_handler: Option<Arc<LinkClickHandlerFn>>,
    link_tooltip: bool,
    /// What this frame's layout was shaped with, to hand the shaped text to
    /// the next frame (see [`RetainedLayout`]).
    retained_key: Option<(Vec<TextRun>, TextStyle)>,
    /// The shaped text is in the table, not in `styled_text`, until paint
    /// takes it back.
    handed_over: bool,
    /// A fragment of an editor leaf laid out by `InlineFlow`: the leaf's key
    /// and the leaf byte offset of this text's index 0.
    editor_piece: Option<(u64, usize)>,
    /// The paragraph alignment; `None` follows the inherited text style.
    align: Option<RowAlign>,
    /// The direction the host gave the paragraph, right-to-left when
    /// `true`; `None` takes it from the first strong character.
    base_rtl: Option<bool>,
    /// For one piece of a justified flow row: how much wider each space
    /// in the byte range is drawn.
    stretch: Option<FlowPiece>,
    /// Where this frame's rows are drawn, set in prepaint.
    rows: Arc<AlignedRows>,

    state: Arc<Mutex<InlineState>>,
}

/// The inline text state, used RefCell to keep the selection state.
#[derive(Debug, Default)]
pub(crate) struct InlineState {
    /// The text that actually rendering, matched with selection.
    pub(super) text: SharedString,
    pub(super) selection: Option<Selection>,
    pub(super) selection_rows: Option<Box<selection_paint::Rows>>,
    /// The rows of the last layout and what they were measured from.
    pub(super) aligned_rows: Option<(RowsKey, Arc<AlignedRows>)>,
    /// Set only through the editor host API (`Paragraph::with_leaf_key`):
    /// the leaf reports its geometry to the collector installed by
    /// `editor_host::collect_leaf_geometry`. `None` for every plain `TextView`.
    pub(crate) editor_key: Option<u64>,
    /// UI owners of retained layouts; cleanup metadata is not document state.
    pub(super) cleanup_senders: Vec<Sender<()>>,
}

/// What [`AlignedRows`] were measured from: the shaped lines (shared
/// between frames while the text and width hold), the width and the
/// alignment.
/// The lines are held, so a freed line's address cannot name another.
#[derive(Debug)]
pub(super) struct RowsKey {
    lines: Vec<Arc<gpui::WrappedLineLayout>>,
    width: Pixels,
    align: RowsKeyAlign,
}

#[derive(Debug, PartialEq)]
enum RowsKeyAlign {
    Align(RowAlign),
    Stretch(FlowPiece),
}

/// How a text piece of an aligned flow row is drawn: each space in `gaps`
/// `extra` wider, and with `clamp` nothing past its box, where the spaces
/// hanging past the row's edge are cut.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FlowPiece {
    pub(super) extra: Pixels,
    pub(super) gaps: Range<usize>,
    pub(super) clamp: bool,
}

/// One frame's [`StyledText`], kept for the next frame's [`Inline`] of the
/// same [`InlineState`].
///
/// A [`TextLayout`] remembers the size and the shaped lines of its last
/// measurement and answers a repeated measure at the same wrap width from
/// them, but a fresh `StyledText` every frame throws that away, so every
/// frame of a scroll paid for a line wrapper, a shaping-cache lookup that
/// hashes the whole paragraph, and the allocations around them for every
/// visible paragraph. Handing the same `StyledText` to the next frame makes
/// those measurements hits. A layout is only reused when the text, the runs
/// (colors, fades, fonts) and the text style (font size, line height) it was
/// shaped with are unchanged; a different wrap width misses inside
/// `TextLayout` and reshapes as before.
///
/// `StyledText` is main-thread only (an `Rc` inside), while `InlineState`
/// travels through the background parse, so the layouts live in a
/// thread-local table keyed by the state's address, with a `Weak` to tell a
/// live state from a reused address.
struct RetainedLayout {
    state: Weak<Mutex<InlineState>>,
    styled_text: StyledText,
    text: SharedString,
    runs: Vec<TextRun>,
    text_style: TextStyle,
    base_rtl: Option<bool>,
}

thread_local! {
    static RETAINED_LAYOUTS: RefCell<HashMap<usize, RetainedLayout>> = RefCell::new(HashMap::new());
    /// [`DROPPED_STATES`] when this thread's table was last swept.
    static SWEPT_AT_DROPS: Cell<usize> = const { Cell::new(0) };
}

/// Dead entries (states that were dropped without a final paint, e.g. a
/// replaced document) are swept once the table grows past this many, or by
/// the UI cleanup task after an [`InlineState`] was dropped.
const RETAINED_SWEEP_AT: usize = 4096;

/// How many [`InlineState`]s have been dropped. States drop on whichever
/// thread lets go of them last (the background parse included), so this is a
/// global count; each thread's table remembers the count it last swept at
/// ([`SWEPT_AT_DROPS`]), so that one thread's sweep does not use up another's.
static DROPPED_STATES: AtomicUsize = AtomicUsize::new(0);

/// Owns the App's retained-layout notifications and foreground sweep task.
struct RetainedLayoutCleanup {
    /// Closed before teardown so late state drops cannot wake the task.
    sender: Sender<()>,
    /// Cancelled while its executor is still alive.
    _task: Task<()>,
    // App drops its executors before globals. Closing the channel can wake
    // the task, so keep its scheduler alive until after channel/task teardown;
    // otherwise the wake drops the receiver under the channel's event lock.
    _executor: ForegroundExecutor,
}

/// The native lines and placement of a completed paint. `TextLayout::clone`
/// shares mutable measurement state; these immutable shaped lines do not.
struct PaintedSelectionLayout {
    lines: smallvec::SmallVec<[Arc<gpui::WrappedLineLayout>; 1]>,
    rows: Arc<AlignedRows>,
    bounds: Bounds<Pixels>,
    line_height: Pixels,
    len: usize,
}

/// Targets the document-owned source state, never an ephemeral flow fragment.
pub(super) struct InlineSelectionProjection {
    source: Weak<Mutex<InlineState>>,
    range: Range<usize>,
    text: SharedString,
    layout: PaintedSelectionLayout,
    selection_bounds: Option<Bounds<Pixels>>,
}

/// A host line is a hairline, as a link's underline is.
const TEXT_LINE_THICKNESS: Pixels = px(1.);

/// Where one glyph of laid-out text paints: its row, and its horizontal
/// extent past the text's origin, alignment applied. `text` is the byte range
/// of the text it draws.
#[derive(Clone, Debug, PartialEq)]
struct GlyphBox {
    text: Range<usize>,
    row: usize,
    left: Pixels,
    right: Pixels,
}

trait SelectionGeometry {
    fn len(&self) -> usize;
    fn line_height(&self) -> Pixels;
    fn rows_extent(&self) -> (Pixels, Pixels);
    fn position_for_index(&self, index: usize) -> Option<Point<Pixels>>;
}

pub(super) use layout_2::code_insets;
pub(super) use layout_2::combine_highlights;
use layout_2::dot_offsets;
pub(super) use layout_2::fade_highlights;
pub(super) use layout_2::foreground_highlights;
use layout_2::glyph_boxes;
use layout_2::has_retained_layout;
pub(super) use layout_2::init;
use layout_2::line_offset;
use layout_2::range_boxes;
use layout_2::retain_layout;
use layout_2::row_metrics;
use layout_2::selection_for_multi_click;
use layout_2::state_key;
use layout_2::take_retained_layout;
pub(super) use layout_2::text_runs;
pub(super) use layout_2::text_size_ranges;
use selection_2::paint_text_line;
pub(super) use selection_2::point_in_text_selection;
use selection_2::project_selection;
use selection_2::range_carets;
#[cfg(all(feature = "bidi-direction", not(feature = "gpui-fast")))]
use selection_2::with_base_direction;
#[cfg(not(all(feature = "bidi-direction", not(feature = "gpui-fast"))))]
use selection_2::with_base_direction;
mod layout;
mod layout_2;
mod render;
mod render_link;
mod selection;
mod selection_2;
mod traits;

#[cfg(test)]
mod fade_highlights_tests;

#[cfg(test)]
mod line_bounds_tests;

#[cfg(test)]
mod range_highlight_tests;

/// A platform text system for tests where the `Mono` family shapes twice as
/// wide as every other family, so a measurement that ignores the family of a
/// run comes out visibly short.
#[cfg(test)]
pub(super) mod test_draw;

#[cfg(test)]
pub(super) mod test_fonts;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod retained_layout_tests;
