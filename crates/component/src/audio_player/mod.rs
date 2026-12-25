// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays a sound, with its waveform to see and to seek in.
//!
//! [`AudioPlayerState`] owns the sound and [`AudioPlayer`] draws it. Playing is
//! replaceable: implement [`AudioEngine`] to decode and play in another way.
//!
//! With the `audio` feature, a state without its own engine uses the
//! `SystemAudio` engine, which reads the common formats and plays on the
//! system's default output.

mod engine;
mod state;
#[cfg(all(feature = "audio", not(target_family = "wasm")))]
mod system;
pub(crate) mod time;
mod view;

#[cfg(test)]
mod tests;

pub use engine::{
    AudioEngine, AudioError, AudioPlayback, AudioSource, AudioSummary, PlaybackStatus,
};
pub use state::{AudioPlayerEvent, AudioPlayerState};
#[cfg(all(feature = "audio", not(target_family = "wasm")))]
pub use system::SystemAudio;
pub use view::AudioPlayer;

use std::rc::Rc;

use gpui::{App, KeyBinding, actions};

actions!(
    audio_player,
    [SeekLeft, SeekRight, SeekForward, SeekBack, Toggle]
);

const CONTEXT: &str = "AudioWaveform";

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
fn default_engine() -> Option<Rc<dyn AudioEngine>> {
    #[cfg(all(feature = "audio", not(target_family = "wasm")))]
    return Some(Rc::new(SystemAudio::new()));
    #[allow(unreachable_code)]
    None
}
