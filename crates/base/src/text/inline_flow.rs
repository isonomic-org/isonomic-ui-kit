// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    cell::RefCell,
    ops::Range,
    rc::Rc,
    sync::{Arc, Mutex},
};
use unicode_segmentation::UnicodeSegmentation as _;

use gpui::{
    AbsoluteLength, AnyElement, App, AvailableSpace, Bounds, DefiniteLength, Element, ElementId,
    GlobalElementId, Hsla, ImageSource, InspectorElementId, InteractiveElement as _, IntoElement,
    LayoutId, LineFragment as WrapLineFragment, ObjectFit, Pixels, Refineable as _, ShapedLine,
    SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled, StyledImage as _,
    TextRun, TextStyle, WhiteSpace, Window, img, point, prelude::FluentBuilder as _, px, relative,
    size,
};

use super::state::ParagraphRows;
use crate::text::text_view::{LinkClickHandlerFn, handle_link_click};

use super::{
    align::{RowAlign, is_gap},
    inline::{
        FlowPiece, Inline, InlineHighlight, InlineState, code_insets, text_runs, text_size_ranges,
    },
    inline_object::{InlineObject, MeasuredInlineObject},
    node::LinkMark,
    range_highlight::RevealAt,
};

const IMAGE_LEN: usize = 1;
pub(super) const INLINE_CODE_PADDING: f32 = 4.;

pub(super) struct InlineFlow {
    id: ElementId,
    items: Vec<InlineFlowItem>,
    link_click_handler: Option<Arc<LinkClickHandlerFn>>,
    /// The block editor leaf this flow renders (design D3): its fragments
    /// and atoms are reported to the editor sink as pieces.
    editor_key: Option<u64>,
    /// The paragraph alignment; `None` follows the inherited text style.
    align: Option<RowAlign>,
}

/// Bytes an image or custom inline node occupies in an editor leaf (one
/// U+FFFC).
const EDITOR_ATOM_LEN: usize = '\u{FFFC}'.len_utf8();

pub(super) type InlineRenderer = dyn Fn(&super::InlineRenderContext, &mut Window, &mut App) -> Option<super::InlineElement>
    + Send
    + Sync;

pub(super) enum InlineFlowItem {
    Object {
        text: SharedString,
        id: usize,
        renderer: Arc<InlineRenderer>,
        accessibility_label: SharedString,
        selected: Arc<Mutex<bool>>,
        style: gpui::HighlightStyle,
        link: Option<LinkMark>,
    },
    Text {
        state: Arc<Mutex<InlineState>>,
        text: SharedString,
        links: Vec<(Range<usize>, LinkMark)>,
        highlights: Vec<(Range<usize>, InlineHighlight)>,
        /// Range highlight backgrounds, in this item's byte space. They are
        /// only painted, so unlike `highlights` they take no part in layout.
        backgrounds: Vec<(Range<usize>, Hsla)>,
        /// The start of a pending reveal, when it is in this item.
        reveal: Option<RevealAt>,
    },
    Image {
        source: ImageSource,
        link: Option<LinkMark>,
        title: String,
        width: Option<DefiniteLength>,
        height: Option<DefiniteLength>,
    },
}

pub(crate) struct InlineFlowLayoutState {
    typography: InlineFlowTypography,
    frame_state: Rc<RefCell<InlineFlowFrameState>>,
    /// The layout this element's last measurement returned, which is the
    /// one to paint. Per element, not per state: two flows under the same
    /// id (the same document shown twice) share the state's layouts but
    /// paint their own.
    current: Rc<RefCell<Option<Rc<InlineFlowLayout>>>>,
}

/// What a flow keeps from one frame to the next, as GPUI element state under
/// the flow's id.
#[derive(Default)]
struct InlineFlowFrameState {
    /// One state per text fragment, by text-fragment index. A fragment's `Inline`
    /// retains its shaped text under its state (see `RetainedLayout`), so
    /// the state has to be the same one next frame for the text to be
    /// found; a fresh state per frame shaped every fragment again and left
    /// an entry in the table that nobody would take.
    fragment_states: Vec<Arc<Mutex<InlineState>>>,
    /// What `layouts` were laid out from. A frame whose items or typography
    /// differ starts over.
    key: Option<FlowLayoutKey>,
    /// The layouts of `key`, one per wrap width the flow was measured at:
    /// taffy probes a flow at more than one width in a frame (unconstrained,
    /// then the column's). A frame that changes nothing finds every width
    /// here and wraps and shapes nothing.
    layouts: Vec<Rc<InlineFlowLayout>>,
}

/// How many wrap widths a flow keeps a layout for.
const LAYOUTS_PER_FLOW: usize = 3;

/// Everything but the wrap width that a flow's layout depends on.
struct FlowLayoutKey {
    items: Vec<MeasureItem>,
    image_sizes: Vec<Option<Size<Pixels>>>,
    typography: InlineFlowTypography,
}

/// Resolved before `request_measured_layout`, while the parent's text-style
/// and rem stacks are still active.
#[derive(Clone, PartialEq)]
struct InlineFlowTypography {
    text_style: TextStyle,
    rem_size: Pixels,
    line_height: Pixels,
    align: RowAlign,
}

#[derive(Default)]
struct InlineFlowLayout {
    fragments: Vec<PositionedFragment>,
    empty_lines: Vec<(usize, Bounds<Pixels>)>,
    size: Size<Pixels>,
    wrap_width: Option<Pixels>,
}

enum PositionedFragment {
    Object {
        item_ix: usize,
        origin: gpui::Point<Pixels>,
        object: Box<MeasuredInlineObject>,
        selection_bounds: Bounds<Pixels>,
    },
    Text {
        item_ix: usize,
        origin: gpui::Point<Pixels>,
        size: Size<Pixels>,
        source_range: Range<usize>,
        font_size: Pixels,
        text: SharedString,
        links: Vec<(Range<usize>, LinkMark)>,
        highlights: Vec<(Range<usize>, InlineHighlight)>,
        selection_bounds: Bounds<Pixels>,
        /// The rounded box behind a code span, relative to the flow.
        code_background: Option<CodeBox>,
        /// How much wider each space in the byte range is drawn, on a
        /// justified row.
        stretch: Option<FlowPiece>,
    },
    Image {
        item_ix: usize,
        origin: gpui::Point<Pixels>,
        size: Size<Pixels>,
    },
}

enum MeasureItem {
    Object {
        text: SharedString,
        id: usize,
        renderer: Arc<InlineRenderer>,
        style: gpui::HighlightStyle,
    },
    Text {
        text: SharedString,
        links: Vec<(Range<usize>, LinkMark)>,
        highlights: Vec<(Range<usize>, InlineHighlight)>,
    },
    Image {
        source: ImageSource,
        width: Option<DefiniteLength>,
        height: Option<DefiniteLength>,
    },
}

struct LineFragmentLayout {
    item_ix: usize,
    kind: LineFragmentKind,
    size: Size<Pixels>,
    source_range: Range<usize>,
    baseline: Pixels,
    /// For text: where its leading and trailing spaces are, and what a
    /// justified row may widen.
    trim: Option<FragmentTrim>,
}

#[derive(Clone, Copy)]
struct FragmentTrim {
    /// The bytes of the spaces it starts with.
    lead: usize,
    /// The byte its trailing spaces start at, and their width.
    end: usize,
    trailing: Pixels,
    /// Code keeps its spacing.
    is_code: bool,
}

enum LineFragmentKind {
    Object(Box<MeasuredInlineObject>),
    Text {
        font_size: Pixels,
        text: SharedString,
        links: Vec<(Range<usize>, LinkMark)>,
        highlights: Vec<(Range<usize>, InlineHighlight)>,
        /// The code span's box, relative to the fragment.
        code_background: Option<CodeBox>,
    },
    Image,
}

/// The rounded box behind an inline code span, with its optional ring.
#[derive(Clone, Debug)]
struct CodeBox {
    bounds: Bounds<Pixels>,
    style: Arc<StyleRefinement>,
}

/// Atom decorations are overlays so they remain visible over opaque content.
pub(super) struct FlowPaintItem {
    element: AnyElement,
    background: Option<CodeBox>,
    overlays: Vec<(Bounds<Pixels>, Hsla)>,
}

#[cfg(test)]
thread_local! {
    /// How many flows were laid out (wrapped and shaped) on this thread.
    pub(super) static FLOW_LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Where a laid-out line of the flow starts, how wide the spaces hanging
/// past its edge are, and on a justified line how much wider each space is
/// drawn, with the bytes of each fragment whose spaces are widened and
/// their count.
struct LinePlacement {
    offset: Pixels,
    /// The width of each fragment's spaces hanging past the edge.
    hangs: Vec<Pixels>,
    stretch: Option<(Pixels, Vec<(Range<usize>, usize)>)>,
}

/// One run of a hard line as the renderer lays it out: text shaped once in
/// context, or an object / image of fixed width. Ranges are hard-line offsets.
enum ShapedSpan {
    Text {
        range: Range<usize>,
        line: Box<ShapedLine>,
        padding: Pixels,
    },
    Fixed {
        range: Range<usize>,
        width: Pixels,
    },
}

use helpers::byte_at;
use helpers::centered_baseline;
use helpers::code_background;
use helpers::fragments_from;
pub(super) use helpers::intrinsic_width;
#[cfg(test)]
use helpers::layout_flow;
use helpers::paragraph_rows;
use helpers::prepare_objects;
use helpers::shaped_spans;
pub(super) use helpers::slice_ranges;
use layout::layout_measured_flow;
#[cfg(test)]
use layout_2::image_size;
use layout_2::line_ranges;
use layout_2::measure_image_size;
use layout_2::place_line;
use layout_2::plain_line_height;
use layout_2::shape_line;
mod helpers;
mod layout;
mod layout_2;
mod render;
mod render_view;
mod state;

#[cfg(test)]
mod tests;
