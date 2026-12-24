// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays a video, with a line to see and to seek in.
//!
//! [`VideoPlayerState`] owns the video and [`VideoPlayer`] draws it. Playing is
//! replaceable: implement [`VideoEngine`] to decode and play in another way.
//!
//! With the `video` feature, a state without its own engine uses the
//! `SystemVideo` engine on macOS, which plays with the system's own player.
//! Elsewhere there is no engine yet, and a player shows its still picture.

mod engine;
mod state;
#[cfg(all(feature = "video", target_os = "macos"))]
mod system;
mod view;

#[cfg(test)]
mod tests;

pub use engine::{
    VideoEngine, VideoError, VideoFrame, VideoInfo, VideoPlayback, VideoSource, VideoStatus,
};
pub use state::{VideoPlayerEvent, VideoPlayerState};
#[cfg(all(feature = "video", target_os = "macos"))]
pub use system::SystemVideo;
pub use view::VideoPlayer;

use std::rc::Rc;

use gpui::{App, KeyBinding, actions};

actions!(
    video_player,
    [SeekLeft, SeekRight, SeekForward, SeekBack, Toggle]
);

const CONTEXT: &str = "VideoTimeline";

pub(crate) fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("left", SeekLeft, context),
        KeyBinding::new("right", SeekRight, context),
        KeyBinding::new("up", SeekForward, context),
        KeyBinding::new("down", SeekBack, context),
        KeyBinding::new("space", Toggle, context),
        KeyBinding::new("enter", Toggle, context),
    ]);
}

/// The engine a state uses unless told otherwise, if there is one.
fn default_engine() -> Option<Rc<dyn VideoEngine>> {
    #[cfg(all(feature = "video", target_os = "macos"))]
    return Some(Rc::new(SystemVideo::new()));
    #[allow(unreachable_code)]
    None
}
