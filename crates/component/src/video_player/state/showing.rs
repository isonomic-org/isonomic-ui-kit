// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeps the picture going in the windows that show a video, and pauses it when
//! none does.

use gpui::{Context, WeakEntity, Window, WindowId};

use super::{VideoFrame, VideoPlayerState};

/// How many frames of a window may pass without the player in them before the
/// window counts as not showing it any more.
const AWAY: u32 = 30;

/// How many reads of the place a video may play before a window shows it.
const UNSEEN: u32 = 20;

/// How many frames to look for a new picture after something other than playing
/// changed it, such as a jump.
pub(super) const LOOK: u32 = 240;

impl VideoPlayerState {
    pub(super) fn show_frame(&mut self, frame: Option<VideoFrame>, cx: &mut Context<Self>) {
        // Not at once: the window that is being updated could not let go of it.
        if let Some(VideoFrame::Image(image)) = std::mem::replace(&mut self.frame, frame) {
            cx.defer(move |cx| cx.drop_image(image, None));
        }
    }

    /// The person can see it in `window`, with a still picture or without.
    pub(in super::super) fn seen(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !still || self.info.is_none() {
            self.open(cx);
        }
        self.unseen = 0;
        let id = window.window_handle().window_id();
        if let Some(away) = self.windows.get_mut(&id) {
            *away = 0;
        } else if self.wants_frames() {
            self.windows.insert(id, 0);
            follow(cx.entity().downgrade(), id, window);
        }
    }

    /// Whether another picture may come.
    fn wants_frames(&self) -> bool {
        self.playback.is_some() && (self.playing || self.scrub.is_some() || self.look > 0)
    }

    /// Looks for a new picture, once for each frame that `window` draws. False
    /// when that is over.
    pub(in super::super) fn follow(&mut self, window: WindowId, cx: &mut Context<Self>) -> bool {
        let Some(away) = self.windows.get_mut(&window) else {
            return false;
        };
        *away += 1;
        if *away > AWAY {
            self.windows.remove(&window);
            self.pause_unless_shown(cx);
            return false;
        }
        if *away > AWAY / 2 {
            cx.notify();
        }
        self.read(cx);
        if let Some(playback) = &mut self.playback {
            // A slow disk may take its time before there is a first picture.
            if playback.info().is_some() {
                self.look = self.look.saturating_sub(1);
            }
            if let Some(frame) = playback.frame() {
                self.show_frame(Some(frame), cx);
                cx.notify();
            }
        }
        let more = self.wants_frames();
        if !more {
            self.windows.remove(&window);
        }
        more
    }

    fn pause_unless_shown(&mut self, cx: &mut Context<Self>) {
        if self.windows.is_empty() {
            // The line that is dragged is gone too, and so are the controls.
            if let Some(place) = self.scrub.take() {
                self.position = place;
            }
            self.at_controls = false;
            self.pause(cx);
        }
    }

    /// Pauses it once its windows closed, or if none came to show it.
    pub(super) fn look_for_windows(&mut self, cx: &mut Context<Self>) {
        if self.windows.is_empty() {
            self.unseen += 1;
            if self.unseen > UNSEEN {
                self.pause(cx);
            }
            return;
        }
        let open: Vec<_> = cx.windows().iter().map(|it| it.window_id()).collect();
        self.windows.retain(|window, _| open.contains(window));
        self.pause_unless_shown(cx);
    }
}

/// Looks for pictures as long as `window` draws frames and more may come.
fn follow(state: WeakEntity<VideoPlayerState>, id: WindowId, window: &Window) {
    window.on_next_frame(move |window, cx| {
        let more = state.update(cx, |state, cx| state.follow(id, cx));
        if more.unwrap_or(false) {
            follow(state, id, window);
        }
    });
}
