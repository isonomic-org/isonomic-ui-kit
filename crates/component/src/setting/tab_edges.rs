// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tab through every row of a settings page, drawn or not.
//!
//! A page keeps its groups in a GPUI `list`, which draws only the groups in
//! view, and only drawn controls are in the window's Tab order. So Tab left
//! the page at the last row on screen and never reached the rows below it.
//!
//! Two focus stops of no size sit just before and just after the list. When
//! Tab lands on the one after it from inside the list and the list has more
//! below, the page scrolls half a screen and Tab goes on from the row that
//! had focus, once the next frame has drawn the rows that came into view.
//! Shift+Tab does the same upwards with the stop before the list. Coming in
//! from outside, Tab starts at the top of the page and Shift+Tab at its end.

use gpui::{App, FocusHandle, ListOffset, ListState, Pixels, Window, px};

/// What to do once the frame after a scroll is on screen.
#[derive(Clone)]
enum Step {
    /// Tab on from the control that had focus before the page scrolled down
    /// from `top`.
    Forward(Option<FocusHandle>, ListOffset),
    /// Shift+Tab on from the control that had focus before the page scrolled
    /// up from `top`.
    Backward(Option<FocusHandle>, ListOffset),
    /// Focus the first control of a page just scrolled to its top.
    EnterTop,
    /// Focus the last control of a page just scrolled to its end.
    EnterEnd,
}

/// The two stops around a page's list, and where Tab is in its walk.
pub(super) struct TabEdges {
    pub(super) before: FocusHandle,
    pub(super) after: FocusHandle,
    /// The last focused control that is not one of the two stops.
    last_focus: Option<FocusHandle>,
    pending: Option<Step>,
    queued: bool,
}

impl TabEdges {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            before: cx.focus_handle().tab_stop(true),
            after: cx.focus_handle().tab_stop(true),
            last_focus: None,
            pending: None,
            queued: false,
        }
    }
}

/// Called on every render of the page: remembers where focus is, and moves
/// it on when it has landed on one of the two stops.
pub(super) fn track<S: 'static>(
    owner: &gpui::Entity<S>,
    edges: fn(&mut S) -> &mut TabEdges,
    list: &ListState,
    window: &mut Window,
    cx: &mut App,
) {
    let focused = window.focused(cx);
    let start = owner.update(cx, |state, _| {
        let edges = edges(state);
        let on_edge = focused
            .as_ref()
            .filter(|focused| **focused == edges.before || **focused == edges.after)
            .cloned();
        if on_edge.is_none()
            && let Some(focused) = focused
        {
            edges.last_focus = Some(focused);
        }
        if edges.queued {
            return None;
        }
        let step = edges.pending.take();
        if step.is_none() && on_edge.is_none() {
            return None;
        }
        edges.queued = true;
        Some((step, on_edge))
    });
    let Some((step, on_edge)) = start else {
        return;
    };
    let owner = owner.clone();
    let list = list.clone();
    // Focus can only follow the Tab order of a frame that is on screen.
    window.defer(cx, move |window, cx| {
        let (before, after, last_focus) = owner.update(cx, |state, _| {
            let edges = edges(state);
            edges.queued = false;
            (
                edges.before.clone(),
                edges.after.clone(),
                edges.last_focus.clone(),
            )
        });
        let walk = Walk {
            before: &before,
            after: &after,
            list: &list,
        };
        let on_a_stop = before.is_focused(window) || after.is_focused(window);
        let next = match (step, on_edge) {
            // Focus moved on meanwhile, by a click, a page switch or a walk
            // along the Tab order that passed a stop within one update: the
            // control that has focus now keeps it.
            _ if !on_a_stop => None,
            (Some(step), _) => walk.run(step, window, cx),
            (None, Some(edge)) if edge == after && after.is_focused(window) => {
                walk.arrive_after(last_focus, window, cx)
            }
            (None, Some(edge)) if edge == before && before.is_focused(window) => {
                walk.arrive_before(last_focus, window, cx)
            }
            _ => None,
        };
        let scrolling = next.is_some();
        owner.update(cx, |state, _| edges(state).pending = next);
        if scrolling {
            window.refresh();
        }
    });
}

struct Walk<'a> {
    before: &'a FocusHandle,
    after: &'a FocusHandle,
    list: &'a ListState,
}

impl Walk<'_> {
    fn at_top(&self) -> bool {
        self.list.logical_scroll_top() == ListOffset::default()
    }

    /// Whether the last group is drawn down to its bottom. A group not yet
    /// measured is not, so the walk scrolls on until it is.
    fn at_end(&self) -> bool {
        let Some(last) = self.list.item_count().checked_sub(1) else {
            return true;
        };
        self.list
            .bounds_for_item(last)
            .is_some_and(|bounds| bounds.bottom() <= self.list.viewport_bounds().bottom() + px(1.))
    }

    fn step(&self) -> Pixels {
        let height = self.list.viewport_bounds().size.height;
        if height > px(0.) {
            height / 2.
        } else {
            px(200.)
        }
    }

    /// Whether Tab from `from` comes straight to `edge`.
    fn next_is(
        &self,
        from: &FocusHandle,
        edge: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        window.focus(from, cx);
        window.focus_next(cx);
        edge.is_focused(window)
    }

    /// Whether Shift+Tab from `from` comes straight to `edge`.
    fn prev_is(
        &self,
        from: &FocusHandle,
        edge: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        window.focus(from, cx);
        window.focus_prev(cx);
        edge.is_focused(window)
    }

    /// Whether `handle` is in the Tab order of the frame on screen. Like the
    /// two checks above, it moves focus to find out, as the toolbar does, so
    /// focus listeners see the walk.
    fn drawn(&self, handle: &FocusHandle, window: &mut Window, cx: &mut App) -> bool {
        window.focus(handle, cx);
        window.focus_next(cx);
        window.focus_prev(cx);
        handle.is_focused(window)
    }

    fn arrive_after(
        &self,
        from: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Step> {
        let leaving = from
            .as_ref()
            .is_some_and(|from| self.next_is(from, self.after, window, cx));
        if leaving {
            return self.forward(from, window, cx);
        }
        // In from below, with Shift+Tab: start at the end of the page.
        if self.at_end() {
            return self.run(Step::EnterEnd, window, cx);
        }
        window.focus(self.after, cx);
        self.list.scroll_to(ListOffset {
            item_ix: self.list.item_count(),
            offset_in_item: px(0.),
        });
        Some(Step::EnterEnd)
    }

    fn arrive_before(
        &self,
        from: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Step> {
        let leaving = from
            .as_ref()
            .is_some_and(|from| self.prev_is(from, self.before, window, cx));
        if leaving {
            return self.backward(from, window, cx);
        }
        // In from above, with Tab: start at the top of the page.
        if self.at_top() {
            return self.run(Step::EnterTop, window, cx);
        }
        window.focus(self.before, cx);
        self.list.scroll_to(ListOffset::default());
        Some(Step::EnterTop)
    }

    /// Focus is on the stop after the list, coming from `from` in it.
    fn forward(
        &self,
        from: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Step> {
        window.focus(self.after, cx);
        if self.at_end() {
            window.focus_next(cx);
            return None;
        }
        let top = self.list.logical_scroll_top();
        self.list.scroll_by(self.step());
        Some(Step::Forward(from, top))
    }

    /// Focus is on the stop before the list, coming from `from` in it.
    fn backward(
        &self,
        from: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Step> {
        window.focus(self.before, cx);
        if self.at_top() {
            window.focus_prev(cx);
            return None;
        }
        let top = self.list.logical_scroll_top();
        self.list.scroll_by(-self.step());
        Some(Step::Backward(from, top))
    }

    fn run(&self, step: Step, window: &mut Window, cx: &mut App) -> Option<Step> {
        match step {
            // A list that did not move (no height, or at its limit while its
            // last group is not measured as drawn): on past it.
            Step::Forward(_, top) if self.list.logical_scroll_top() == top => {
                window.focus(self.after, cx);
                window.focus_next(cx);
                None
            }
            Step::Backward(_, top) if self.list.logical_scroll_top() == top => {
                window.focus(self.before, cx);
                window.focus_prev(cx);
                None
            }
            Step::Forward(from, _) => {
                // A row scrolled out of the frame is not in its Tab order;
                // every drawn row then comes after it.
                match from.as_ref().filter(|from| self.drawn(from, window, cx)) {
                    Some(from) => window.focus(from, cx),
                    None => window.focus(self.before, cx),
                }
                window.focus_next(cx);
                if self.after.is_focused(window) {
                    return self.forward(from, window, cx);
                }
                None
            }
            Step::Backward(from, _) => {
                match from.as_ref().filter(|from| self.drawn(from, window, cx)) {
                    Some(from) => window.focus(from, cx),
                    None => window.focus(self.after, cx),
                }
                window.focus_prev(cx);
                if self.before.is_focused(window) {
                    return self.backward(from, window, cx);
                }
                None
            }
            Step::EnterTop => {
                window.focus(self.before, cx);
                window.focus_next(cx);
                // A page with nothing to focus: on past it.
                if self.after.is_focused(window) {
                    window.focus_next(cx);
                }
                None
            }
            Step::EnterEnd => {
                window.focus(self.after, cx);
                window.focus_prev(cx);
                if self.before.is_focused(window) {
                    window.focus_prev(cx);
                }
                None
            }
        }
    }
}
