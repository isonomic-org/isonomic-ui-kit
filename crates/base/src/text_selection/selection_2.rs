use super::*;

/// Projects a participant selection snapshot onto laid-out plain-text runs.
///
/// The returned states retain the input order so callers can pair every state
/// with its run. The ranges are always character boundaries; `order` is used
/// only when a participant caches selected text for copying.
pub(super) fn project_ranges(
    snapshot: Option<TextSelectionSnapshot>,
    runs: &[TextSelectionRun],
) -> TextSelectionProjection {
    let Some(snapshot) = snapshot else {
        return TextSelectionProjection {
            ranges: vec![None; runs.len()],
            is_active: false,
        };
    };
    let Some(window_points) = snapshot.window_points() else {
        return TextSelectionProjection {
            ranges: vec![None; runs.len()],
            is_active: true,
        };
    };

    TextSelectionProjection {
        ranges: runs
            .iter()
            .map(|run| selection_range_for_run(run, window_points.anchor, window_points.cursor))
            .collect(),
        is_active: true,
    }
}

pub(super) fn selection_range_for_run(
    run: &TextSelectionRun,
    selection_start: Point<Pixels>,
    selection_end: Point<Pixels>,
) -> Option<Range<usize>> {
    if run.text.len() != run.layout.len() {
        return None;
    }

    if run.text.is_empty() {
        return None;
    }

    let line_height = run.layout.line_height();
    // Each character is tested with its row's top and height, so a run whose
    // rows all miss the band, or all lie strictly inside it with no endpoint
    // on any row, has the same answer for every character. Decide those
    // without the walk below, which scans the layout twice per character.
    let (rows_top, rows_bottom) = text_rows_extent(&run.layout, line_height);
    let band_top = selection_start.y.min(selection_end.y);
    let band_bottom = selection_start.y.max(selection_end.y);
    if rows_bottom <= band_top || rows_top > band_bottom {
        return None;
    }
    if band_top < rows_top && band_bottom >= rows_bottom {
        return Some(0..run.text.len());
    }

    let mut range = None;
    for (offset, character) in run.text.char_indices() {
        let next_offset = offset + character.len_utf8();
        let Some(position) = run.position_for_index(offset) else {
            continue;
        };

        let char_width = run
            .position_for_index(next_offset)
            .filter(|next| next.y == position.y)
            .map_or_else(|| line_height.half(), |next| next.x - position.x);

        if point_in_selection_band(
            position,
            char_width,
            selection_start,
            selection_end,
            line_height,
        ) {
            range.get_or_insert(offset..offset).end = next_offset;
        }
    }
    range
}

/// The top of the first laid-out row of `text_layout` and the bottom of its
/// last one, each row `line_height` tall as a selection band test sees it.
///
/// Both ends are accumulated the way [`TextLayout::position_for_index`] places
/// rows, so comparisons against them agree with a per-character walk to the
/// bit. The last laid-out row may hold no character such a walk tests (a
/// trailing empty line, or a row whose only character is placed at the end of
/// the row before it); callers treat the extent as covering, never as exact.
pub(crate) fn text_rows_extent(text_layout: &TextLayout, line_height: Pixels) -> (Pixels, Pixels) {
    let top = text_layout.bounds().top();
    let layout_line_height = text_layout.line_height();
    let lines = text_layout.line_layouts();
    let mut last_line_top = top;
    for line in lines.iter().take(lines.len().saturating_sub(1)) {
        last_line_top += line.size(layout_line_height).height;
    }
    let last_row_top = lines.last().map_or(top, |line| {
        last_line_top + line.wrap_boundaries.len() as f32 * layout_line_height
    });
    (top, last_row_top + line_height)
}

/// The carets at the two ends of what `click_count` clicks at `position`
/// select: the word under it for two, its line or paragraph for three.
pub(super) fn carets_for_multi_click(
    runs: &[TextSelectionRun],
    position: Point<Pixels>,
    click_count: usize,
) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    let run = runs.iter().find(|run| run.bounds.contains(&position))?;
    if run.text.len() != run.layout.len() {
        return None;
    }
    let offset = match run.index_for_position(position) {
        Ok(offset) => offset,
        // Beside a line, as after a short last one: three clicks still mean that line.
        Err(nearest) if click_count >= 3 => nearest,
        Err(_) => return None,
    };
    unit_carets(run, offset, click_count)
}

/// The carets at the two ends of the word (`click_count` 2) or the run's
/// triple-click boundary (3 or more) at the byte `offset` of `run`.
pub(super) fn unit_carets(
    run: &TextSelectionRun,
    offset: usize,
    click_count: usize,
) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    let range = match click_count {
        2 => word_range_at(&run.text, offset)?,
        3.. => match run.triple_click {
            TripleClickSelection::LogicalLine => line_range_at(&run.text, offset),
            TripleClickSelection::Paragraph => 0..run.text.len(),
            TripleClickSelection::Row(row) => {
                return Some((
                    caret_line_box(row.origin, row.size.height),
                    caret_line_box(row.top_right(), row.size.height),
                ));
            }
        },
        _ => return None,
    };
    if range.is_empty() {
        return None;
    }
    let line_height = run.layout.line_height();
    Some((
        caret_line_box(run.position_for_index(range.start)?, line_height),
        caret_line_box(run.position_for_index(range.end)?, line_height),
    ))
}

pub(super) fn point_in_selection_band(
    position: Point<Pixels>,
    char_width: Pixels,
    selection_start: Point<Pixels>,
    selection_end: Point<Pixels>,
    line_height: Pixels,
) -> bool {
    let point_in_line =
        |point: Point<Pixels>| point.y >= position.y && point.y < position.y + line_height;
    let top = selection_start.y.min(selection_end.y);
    let bottom = selection_start.y.max(selection_end.y);
    let x = position.x + char_width.half();

    if position.y + line_height <= top || position.y > bottom {
        return false;
    }

    if point_in_line(selection_start) && point_in_line(selection_end) {
        let left = selection_start.x.min(selection_end.x);
        let right = selection_start.x.max(selection_end.x);
        return x >= left && x <= right;
    }

    let (top_point, bottom_point) = if selection_start.y < selection_end.y {
        (selection_start, selection_end)
    } else {
        (selection_end, selection_start)
    };
    if point_in_line(top_point) {
        x >= top_point.x
    } else if point_in_line(bottom_point) {
        x <= bottom_point.x
    } else {
        true
    }
}

pub(super) fn resolve_copy_items(mut items: Vec<CopyItem>, cx: &mut App) -> String {
    items.sort_by_key(|item| item.document_order);
    items
        .into_iter()
        .map(|item| {
            item.callback
                .map(|callback| callback(cx))
                .unwrap_or(item.fallback)
        })
        .filter(|text| !text.trim().is_empty())
        .fold(String::new(), |mut out, text| {
            // One line break between participants: a piece that already
            // ends its last line (a text view's block does) gets no second.
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&text);
            out
        })
}

pub(super) fn dispatch_clear_handlers(handlers: Vec<ClearHandler>, cx: &mut App) {
    for handler in handlers {
        handler(cx);
    }
}

pub(super) fn clear_departed_participants(
    participants: Vec<Entity<SelectableTextState>>,
    cx: &mut App,
) -> Vec<ClearHandler> {
    participants
        .into_iter()
        .filter_map(|participant| {
            participant
                .read(cx)
                .has_selection_to_clear()
                .then(|| participant.update(cx, |state, cx| state.clear_state(cx)))
                .flatten()
        })
        .collect()
}

pub(super) fn push_text_selection_scope(
    window_id: gpui::WindowId,
    scope: TextSelectionScopeId,
    cx: &mut App,
) {
    if !cx.has_global::<TextSelectionScopeStacks>() {
        cx.set_global(TextSelectionScopeStacks::default());
    }
    cx.global_mut::<TextSelectionScopeStacks>()
        .0
        .entry(window_id)
        .or_default()
        .push(scope);
}

pub(super) fn pop_text_selection_scope(window_id: gpui::WindowId, cx: &mut App) {
    let stacks = &mut cx.global_mut::<TextSelectionScopeStacks>().0;
    let remove_stack = stacks.get_mut(&window_id).is_some_and(|stack| {
        stack.pop();
        stack.is_empty()
    });
    if remove_stack {
        stacks.remove(&window_id);
    }
}

pub(super) fn current_text_selection_scope(
    window_id: gpui::WindowId,
    cx: &App,
) -> Option<TextSelectionScopeId> {
    cx.has_global::<TextSelectionScopeStacks>()
        .then(|| {
            cx.global::<TextSelectionScopeStacks>()
                .0
                .get(&window_id)
                .and_then(|stack| stack.last().copied())
        })
        .flatten()
}

pub(super) fn with_text_selection_scope<T>(
    window_id: gpui::WindowId,
    scope: TextSelectionScopeId,
    cx: &mut App,
    callback: impl FnOnce(&mut App) -> T,
) -> T {
    push_text_selection_scope(window_id, scope, cx);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(cx)));
    pop_text_selection_scope(window_id, cx);
    match result {
        Ok(result) => result,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

pub(crate) fn keep_text_selection(id: ElementId) -> impl IntoElement {
    KeepTextSelection { id }
}

pub(crate) fn text_selection_scope(
    scope: TextSelectionScopeId,
    element: impl IntoElement,
) -> impl IntoElement {
    TextSelectionScopeMarker {
        scope,
        element: element.into_element(),
    }
}

pub(super) fn retain_text_selection_state(
    global_id: Option<&GlobalElementId>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<WindowSelectionState> {
    let window_id = window.window_handle().window_id();
    let state = window.with_element_state::<Entity<WindowSelectionState>, _>(
        global_id.expect("TextSelection has a stable element id"),
        |retained, _| {
            let state = retained.unwrap_or_else(|| WindowSelectionState::acquire(window_id, cx));
            (state.clone(), state)
        },
    );
    // Registered once: writing the global again every frame would change it,
    // and every view that reads it, on every frame.
    let registered = cx.has_global::<SelectionStateRegistry>()
        && cx
            .global::<SelectionStateRegistry>()
            .0
            .get(&window_id)
            .is_some_and(|registered| registered.entity_id() == state.entity_id());
    if !registered {
        if !cx.has_global::<SelectionStateRegistry>() {
            cx.set_global(SelectionStateRegistry::default());
        }
        cx.global_mut::<SelectionStateRegistry>()
            .0
            .insert(window_id, state.downgrade());
    }
    state
}

pub(super) fn schedule_selection_frame(
    state: &Entity<WindowSelectionState>,
    window: &mut Window,
    cx: &mut App,
) {
    if state.read(cx).schedule_finish_frame() {
        let state = state.downgrade();
        window.defer(cx, move |window, cx| {
            let Some(state) = state.upgrade() else {
                return;
            };
            let stale = state
                .read(cx)
                .stale_participants(state.read(cx).layer_painted.get());
            // Retiring an endpoint is a real selection change. Ordinary
            // frame publication does not write the shared window entity.
            let mut handlers = if state.read(cx).endpoint_departed(&stale) {
                state.update(cx, |state, cx| state.clear_state(cx))
            } else {
                Vec::new()
            };
            let departed = state.read(cx).remove_stale_participants(stale);
            handlers.extend(clear_departed_participants(departed, cx));
            let refresh_order = state.read(cx).finish_registrations();
            let mut changes = state
                .read(cx)
                .changed_snapshots(cx)
                .into_iter()
                .map(|(participant, snapshot)| (participant.entity_id(), (participant, snapshot)))
                .collect::<HashMap<_, _>>();
            let drawn = std::mem::take(&mut *state.read(cx).draw_changed.borrow_mut());
            for (id, participant) in drawn {
                if let Some(participant) = participant.upgrade() {
                    changes.entry(id).or_insert_with(|| {
                        let snapshot = participant.read(cx).snapshot;
                        (participant, snapshot)
                    });
                }
            }
            for (_, (participant, snapshot)) in changes {
                participant.update(cx, |participant, cx| {
                    participant.set_snapshot_quietly(snapshot);
                    cx.emit(TextSelectionEvent::SelectionChanged(snapshot));
                });
            }
            dispatch_clear_handlers(handlers, cx);
            if refresh_order {
                // GPUI does not expose the position of a replayed subtree in
                // paint order. Recover it once after an incomplete topology
                // change, not on ordinary partial selection redraws.
                window.refresh();
            }
            if state.read(cx).touch_edges_moved.replace(false) {
                state.update(cx, |state, cx| state.touch_changed(cx));
            }
            // Direct participant scrolling produces no wheel event. Refresh
            // the held cursor after paint registers the new scroll geometry.
            if state.read(cx).refresh_held_cursor.replace(false) && state.read(cx).is_selecting {
                state.update(cx, |state, cx| {
                    // A handle drag holds the finger off the text; keep the
                    // same offset, or the cursor would hop between the two.
                    let position = window.mouse_position();
                    let position = state
                        .touch
                        .drag
                        .map_or(position, |drag| drag.text_position(position));
                    state.update_in_window(position, window, cx);
                });
                WindowSelectionState::resolve_content_keys(&state, cx);
            }
        });
    }
}

pub(super) fn live_text_selection_state(
    window: &Window,
    cx: &mut App,
) -> Option<Entity<WindowSelectionState>> {
    WindowSelectionState::existing(window, cx)
}

pub(crate) fn clear_window_text_selection(window_id: gpui::WindowId, cx: &mut App) {
    if !cx.has_global::<SelectionStateRegistry>() {
        return;
    }
    let Some(state) = cx
        .global::<SelectionStateRegistry>()
        .0
        .get(&window_id)
        .and_then(WeakEntity::upgrade)
    else {
        return;
    };
    let handlers = state.update(cx, |state, cx| state.clear_state(cx));
    dispatch_clear_handlers(handlers, cx);
}
