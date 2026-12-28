// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use gpui::{
    App, AppContext as _, Bounds, Context, Element, ElementId, Entity, EntityId, EventEmitter,
    Global, GlobalElementId, Half, Hitbox, HitboxBehavior, Hsla, InputEvent as _,
    InspectorElementId, IntoElement, LayoutId, LongPressEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, SharedString, Style,
    Subscription, TextLayout, TouchDragEvent, TouchPhase, WeakEntity, Window, point, px,
};

use crate::text::align::AlignedRows;
use crate::text_boundary::{line_range_at, word_range_at};
use crate::touch_selection::{
    EdgeDrag, SelectionEdge, TouchHandle, TouchSelectionSnapshot, caret_in_view, caret_line_box,
};
use crate::{AutoScroll, GlobalState};

/// An opaque selection layer identifier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextSelectionScopeId(u64);

/// Stable participant-defined identity for virtualized participant content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextSelectionContentKey(u64);

/// A selection endpoint anchored to a participant's content coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSelectionEndpoint {
    entity_id: Option<EntityId>,
    point: Point<Pixels>,
    content_key: Option<TextSelectionContentKey>,
}

/// Window-coordinate anchor and cursor points for painting a selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSelectionWindowPoints {
    anchor: Point<Pixels>,
    cursor: Point<Pixels>,
}

/// Participant-relative selection endpoints with an optional rendering projection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSelectionSnapshot {
    anchor: TextSelectionEndpoint,
    cursor: TextSelectionEndpoint,
    is_selecting: bool,
    window_points: Option<TextSelectionWindowPoints>,
    coverage: TextSelectionCoverage,
}

/// How much of one participant participates in a window selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextSelectionCoverage {
    /// Only the interval between this participant's two endpoints is selected.
    #[default]
    Bounded,
    /// The participant is selected from its beginning through its endpoint.
    FromStart,
    /// The participant is selected from its endpoint through its end.
    ToEnd,
    /// The entire participant lies between endpoints in other participants.
    Full,
}

/// Retained element state proving a participant is still in the window.
///
/// A participant reports its geometry from `paint`, which a cached view
/// (`Entity::cached`) skips: GPUI replays the recorded frame instead. The
/// element's retained state is replayed with it, so this marker outlives the
/// frames whose paint never ran, and dies with the frame that drops the
/// element for good.
struct RenderedMarker;

/// Per-frame geometry reported by a [`TextSelectionHandle`] participant.
pub struct TextSelectionRegistration {
    hitbox: Hitbox,
    bounds: Bounds<Pixels>,
    scroll_offset: Point<Pixels>,
    scope: TextSelectionScopeId,
    document_order: u64,
    paint_order: bool,
    text_bounds: Vec<Bounds<Pixels>>,
    self_scroll: bool,
    selection_edges: Option<(Bounds<Pixels>, Bounds<Pixels>)>,
    rendered: Option<WeakEntity<RenderedMarker>>,
}

/// Laid-out text reported by a plain selection participant during paint.
#[derive(Clone)]
pub struct TextSelectionRun {
    /// Logical order within the containing participant.
    document_order: u64,
    /// The exact text used to produce `layout`.
    text: SharedString,
    /// Laid-out glyph geometry in window coordinates.
    layout: TextLayout,
    /// The run's window-coordinate paint bounds.
    bounds: Bounds<Pixels>,
    /// The boundary a triple-click drag snaps to in this run.
    triple_click: TripleClickSelection,
    /// Where the rows of `layout` are drawn, when not where it shaped them.
    rows: Option<Arc<AlignedRows>>,
}

#[derive(Clone, Copy)]
enum TripleClickSelection {
    LogicalLine,
    Paragraph,
    Row(Bounds<Pixels>),
}

/// Selection projected onto a participant's laid-out text runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextSelectionProjection {
    /// Selected UTF-8 byte ranges paired with the input runs.
    ranges: Vec<Option<Range<usize>>>,
    /// Whether the participant participates in the current selection.
    is_active: bool,
}

type FocusCallback = Rc<dyn Fn(&mut Window, &mut App)>;
type ClearHandler = Rc<dyn Fn(&mut App)>;
type CopyCallback = Rc<dyn Fn(&mut App) -> String>;
type ContentKeyResolver = Rc<dyn Fn(Point<Pixels>, &App) -> Option<TextSelectionContentKey>>;

/// Notifications emitted by a text-selection participant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextSelectionEvent {
    /// The participant's window-selection projection changed.
    SelectionChanged(Option<TextSelectionSnapshot>),
    /// The active drag requests vertical auto-scroll, or `None` to stop.
    AutoScroll(Option<Pixels>),
    /// Window selection cleared the participant's participant-local state.
    Cleared,
    /// The touch selection the participant takes part in changed: it
    /// appeared, its ends moved, a handle drag began or ended, or it went
    /// away. The participant paints the handles and lays their hitboxes out
    /// from the ends it painted last frame, so it renders once more.
    TouchSelectionChanged,
}

struct CopyItem {
    document_order: u64,
    callback: Option<CopyCallback>,
    fallback: String,
}

struct SelectableTextState {
    fallback_copy_text: String,
    window_selection: RefCell<Option<WeakEntity<WindowSelectionState>>>,
    /// The selected text as the participant last painted it. Painting
    /// projects it, which is not a change of the participant.
    projected_copy_text: RefCell<Option<String>>,
    /// The participant's text as it last painted it, for hit testing.
    runs: RefCell<Vec<TextSelectionRun>>,
    local_selection: bool,
    snapshot: Option<TextSelectionSnapshot>,
    on_focus: Option<FocusCallback>,
    clear: Option<ClearHandler>,
    copy: Option<CopyCallback>,
    content_key_resolver: Option<ContentKeyResolver>,
}

/// The touch handles a participant laid out for a frame, with their hitboxes.
#[derive(Default)]
pub struct TouchHandleLayout {
    hitboxes: Vec<(SelectionEdge, Hitbox)>,
}

/// A stable, participant-neutral handle for text that participates in window selection.
#[derive(Clone)]
pub struct TextSelectionHandle(Entity<SelectableTextState>);

#[derive(Clone)]
struct ParticipantRegistration {
    participant: WeakEntity<SelectableTextState>,
    registration: Rc<TextSelectionRegistration>,
    document_order: u64,
    generation: u64,
}

#[derive(Clone)]
struct SelectionEndpoint {
    participant: Option<WeakEntity<SelectableTextState>>,
    point: Point<Pixels>,
    inside: bool,
    inside_text: bool,
    content_key: Option<TextSelectionContentKey>,
    content_key_resolver: Option<(ContentKeyResolver, Point<Pixels>)>,
}

/// The word or line a double or triple click selected. A drag from the
/// click, and a shift-click after it, extend the selection by the same unit,
/// and it stays selected whichever way they go.
#[derive(Clone)]
struct SelectionUnit {
    click_count: usize,
    start: SelectionEndpoint,
    end: SelectionEndpoint,
    /// The heights of the rows the unit starts and ends on.
    row_heights: (Pixels, Pixels),
}

/// What a long press left behind: the handles and the edit menu.
///
/// The presentation layer draws both and reports their bounds each frame, so
/// that a press on a handle or a menu item is not taken for a press on the
/// text underneath, which would clear the very selection they belong to.
#[derive(Default)]
struct TouchSelection {
    /// The current selection was made by touch and carries handles.
    active: bool,
    menu_open: bool,
    drag: Option<EdgeDrag>,
    /// Where the menu was painted this frame, and the frame before: a press
    /// arrives between frames, and the surfaces may have moved in the one
    /// that has not painted yet.
    ui_bounds: Vec<Bounds<Pixels>>,
    previous_ui_bounds: Vec<Bounds<Pixels>>,
    /// Where each participant last painted its handles. A participant drawn
    /// from an earlier frame, which does not paint again, still shows its
    /// handles where it painted them; one that paints again replaces them.
    handle_bounds: HashMap<EntityId, Vec<Bounds<Pixels>>>,
    /// The ends as last laid out: `(start, end, start_visible, end_visible)`.
    /// A frame in which no participant paints a selection — the cursor sits
    /// between two characters mid-drag — would otherwise lose the handle the
    /// finger holds, and with it the rest of the drag.
    last_edges: std::cell::Cell<Option<(Bounds<Pixels>, Bounds<Pixels>, bool, bool)>>,
}

/// Automatic order is committed only after all live TextViews have painted.
/// A partial frame is a subsequence of that order, not a new document.
#[derive(Default)]
struct ParticipantPaintOrder {
    next: u64,
    painted: Vec<EntityId>,
    last: Option<u64>,
    dirty: bool,
    refresh_requested: bool,
}

/// Window-local generic text-selection state.
#[derive(Default)]
struct WindowSelectionState {
    /// What each participant painted this frame, or last painted. Painting
    /// reports it without changing the selection: see
    /// [`WindowSelectionState::register_quietly`].
    participants: RefCell<HashMap<EntityId, ParticipantRegistration>>,
    active_scope: TextSelectionScopeId,
    /// A prepaint projection owned by this window and reset with its selection.
    table_cell_anchor: Cell<Option<(TextSelectionEndpoint, Bounds<Pixels>)>>,
    touch_select_all: bool,
    anchor: Option<SelectionEndpoint>,
    cursor: Option<SelectionEndpoint>,
    pending_extension_anchor: Option<SelectionEndpoint>,
    unit: Option<SelectionUnit>,
    is_selecting: bool,
    did_hit_text: bool,
    /// Where the press of a fresh gesture landed, in window coordinates. A
    /// drag between two blank points still selects when a whole line of text
    /// lies between them, as a page does.
    press_position: Option<Point<Pixels>>,
    frame_generation: Cell<u64>,
    finish_frame_scheduled: Cell<bool>,
    layer_painted: Cell<bool>,
    paint_order: RefCell<ParticipantPaintOrder>,
    /// Participants given an updated snapshot while drawing. Their observers
    /// run after the frame, including adapters which registered after paint.
    draw_changed: RefCell<HashMap<EntityId, WeakEntity<SelectableTextState>>>,
    refresh_held_cursor: Cell<bool>,
    touch_edges_moved: Cell<bool>,
    #[cfg(test)]
    snapshot_visits: Cell<usize>,
    mouse_down_prepared: bool,
    auto_scroll: AutoScroll,
    /// Where the anchor's text was when the last synthetic wheel went out,
    /// and how many went out without moving it. A container at its end
    /// cannot scroll further; pushing it on would only make one that
    /// bounces stretch and snap back on every tick.
    auto_scroll_stall: (Option<(Bounds<Pixels>, Point<Pixels>)>, u8),
    touch: TouchSelection,
    /// The hitboxes where a press keeps the selection, by element (see
    /// [`crate::ElementExt::keep_text_selection`]). One drawn from an earlier
    /// frame (a cached view) keeps its hitbox, and one no longer drawn never
    /// hits again. GPUI cannot tell the two apart, so an entry stays for the
    /// window's lifetime: one per element id.
    keep_regions: HashMap<GlobalElementId, Hitbox>,
    /// This entity, so that touch changes can notify observers from paths that
    /// only hold an [`App`].
    entity_id: Option<EntityId>,
}

#[derive(Default)]
/// Non-owning window locator; retained [`TextSelection`] element state owns
/// each live selection entity.
struct SelectionStateRegistry(HashMap<gpui::WindowId, WeakEntity<WindowSelectionState>>);

#[derive(Default)]
struct PendingTextSelectionScopes(HashMap<gpui::WindowId, TextSelectionScopeId>);

#[derive(Default)]
struct TextSelectionScopeStacks(HashMap<gpui::WindowId, Vec<TextSelectionScopeId>>);

/// Window-level operations for text selection.
pub struct TextSelection;

/// A zero-sized root layer which enables text selection for a window.
///
/// Mount one as the root's first child. Its stable `"window-text-selection"`
/// element identity retains the window-local selection entity across frames.
pub struct TextSelectionLayer;

/// Covers its parent with a hitbox where a press keeps the selection.
struct KeepTextSelection {
    id: ElementId,
}

struct TextSelectionScopeMarker<E> {
    scope: TextSelectionScopeId,
    element: E,
}

#[doc(hidden)]
pub struct TextSelectionLayerPrepaintState(Entity<WindowSelectionState>);

use render_2::paint_text_selection;
use selection_2::carets_for_multi_click;
#[cfg(test)]
use selection_2::clear_departed_participants;
pub(crate) use selection_2::clear_window_text_selection;
use selection_2::current_text_selection_scope;
use selection_2::dispatch_clear_handlers;
pub(crate) use selection_2::keep_text_selection;
use selection_2::live_text_selection_state;
use selection_2::project_ranges;
use selection_2::resolve_copy_items;
use selection_2::retain_text_selection_state;
use selection_2::schedule_selection_frame;
pub(crate) use selection_2::text_rows_extent;
pub(crate) use selection_2::text_selection_scope;
use selection_2::unit_carets;
use selection_2::with_text_selection_scope;
mod accessors;
mod events;
mod logic;
mod logic_2;
mod logic_3;
mod render;
mod render_2;
mod scroll;
mod selection;
mod selection_2;

#[cfg(test)]
mod tests;
