// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{ops::Range, rc::Rc};

use gpui::{Bounds, Context, Entity, FocusHandle, Pixels, ScrollHandle, Subscription, Window, px};

use super::layout::{self, Row};
use crate::picture::PictureCache;

/// Where a key moves the keyboard to.
#[derive(Clone, Copy)]
pub(super) enum Step {
    Previous,
    Next,
    Above,
    Below,
    First,
    Last,
}

/// The rows of the last frame, for the keys to move through.
pub(super) struct Placed {
    pub(super) rows: Vec<Row>,
    pub(super) ratios: Rc<[f32]>,
    pub(super) gap: Pixels,
}

impl Placed {
    fn step(&self, from: usize, to: Step) -> Option<usize> {
        let last = self.ratios.len().checked_sub(1)?;
        let from = from.min(last);
        let beside = |below| layout::beside(&self.rows, &self.ratios, self.gap, from, below);
        match to {
            Step::Previous => from.checked_sub(1),
            Step::Next => (from < last).then_some(from + 1),
            Step::Above => beside(false),
            Step::Below => beside(true),
            Step::First => Some(0),
            Step::Last => Some(last),
        }
    }
}

/// What a wall keeps between frames.
pub(super) struct Mount {
    /// How wide the wall is, from the last frame; none before the first.
    pub(super) width: Pixels,
    /// The part of the wall to draw, from its top: what shows, and some more
    /// on each side so that scrolling does not outrun it.
    pub(super) near: Range<Pixels>,
    /// The tile that has the keyboard, or gets it next.
    pub(super) active: usize,
    pub(super) focus_handle: FocusHandle,
    pub(super) cache: Entity<PictureCache>,
    /// Where the wall is in the window, from the last frame.
    top: Pixels,
    pub(super) placed: Placed,
    /// The container the wall scrolls in.
    pub(super) scroll_handle: Option<ScrollHandle>,
    /// Whether the keyboard left because the window did.
    window_left: bool,
    _subscriptions: [Subscription; 3],
}

impl Mount {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cache = PictureCache::new(cx);
        let focus_handle = cx.focus_handle();
        Self {
            width: px(0.),
            near: px(0.)..px(0.),
            active: 0,
            top: px(0.),
            placed: Placed {
                rows: Vec::new(),
                ratios: Rc::new([]),
                gap: px(0.),
            },
            scroll_handle: None,
            window_left: false,
            _subscriptions: [
                cx.observe(&cache, |_, _, cx| cx.notify()),
                // Tab may come back to a tile that has been scrolled away.
                cx.on_focus(&focus_handle, window, |this, window, cx| {
                    let window_came_back = std::mem::take(&mut this.window_left);
                    if window.last_input_was_keyboard() && !window_came_back {
                        this.reveal();
                        cx.notify();
                    }
                }),
                cx.on_blur(&focus_handle, window, |this, window, _| {
                    this.window_left = !window.is_window_active();
                }),
            ],
            focus_handle,
            cache,
        }
    }

    /// Takes in where the wall is and how much of it shows, while drawing.
    pub(super) fn measure(
        &mut self,
        wall: Bounds<Pixels>,
        shown: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.top = wall.top();
        let near = near(
            &self.near,
            shown.top() - wall.top()..shown.bottom() - wall.top(),
        );
        if self.width == wall.size.width && near.is_none() {
            return;
        }
        self.width = wall.size.width;
        if let Some(near) = near {
            self.near = near;
        }
        // Drawing again has to wait until this draw is over.
        let mount = cx.entity().downgrade();
        window.defer(cx, move |_, cx| {
            mount.update(cx, |_, cx| cx.notify()).ok();
        });
    }

    /// Scrolls the tile that has the keyboard into view.
    fn reveal(&self) {
        let row = self
            .placed
            .rows
            .iter()
            .find(|row| row.tiles.contains(&self.active));
        let (Some(row), Some(handle)) = (row, &self.scroll_handle) else {
            return;
        };
        let (view, mut offset) = (handle.bounds(), handle.offset());
        let (top, bottom) = (self.top + row.top, self.top + row.bottom());
        if top < view.top() || row.height > view.size.height {
            offset.y += view.top() - top;
        } else if bottom > view.bottom() {
            offset.y += view.bottom() - bottom;
        }
        handle.set_offset(offset);
    }

    /// Moves the keyboard to another tile; false if there is none that way.
    pub(super) fn step(&mut self, to: Step, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tile) = self.placed.step(self.active, to) else {
            return false;
        };
        self.activate(tile, window, cx);
        self.reveal();
        true
    }

    pub(super) fn activate(&mut self, tile: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active = tile;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }
}

/// The part to draw when `shown` shows, or none while `now` still does.
fn near(now: &Range<Pixels>, shown: Range<Pixels>) -> Option<Range<Pixels>> {
    let height = shown.end - shown.start;
    let covered = now.start <= shown.start - height / 4. && now.end >= shown.end + height / 4.;
    let tight = now.end - now.start <= height * 3.;
    (!covered || !tight).then(|| shown.start - height / 2. ..shown.end + height / 2.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_to_draw_moves_only_when_scrolling_nears_its_edge() {
        let first = near(&(px(0.)..px(0.)), px(0.)..px(400.)).unwrap();
        assert_eq!(first, px(-200.)..px(600.));
        assert_eq!(near(&first, px(0.)..px(400.)), None);
        assert_eq!(near(&first, px(90.)..px(490.)), None);
        assert_eq!(near(&first, px(150.)..px(550.)), Some(px(-50.)..px(750.)));
        // A much smaller window draws less.
        assert_eq!(near(&first, px(0.)..px(100.)), Some(px(-50.)..px(150.)));
        // Nothing showing comes to rest too.
        let none = near(&first, px(50.)..px(50.)).unwrap();
        assert_eq!(near(&none, px(50.)..px(50.)), None);
    }
}
