// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the common sound formats and plays them on the default output.

mod convert;
mod decode;
mod output;
mod worker;

use gpui::{App, AppContext as _, Task};

use super::{AudioEngine, AudioError, AudioPlayback, AudioSource, AudioSummary};

/// Plays sounds on the system's default output (Core Audio, WASAPI or ALSA).
///
/// It reads WAV, FLAC, MP3, AAC and ALAC in MP4, and Ogg Vorbis. Sounds are
/// decoded as they play, away from the window's thread, so a long one takes no
/// more memory than a short one.
#[derive(Clone, Debug, Default)]
pub struct SystemAudio {
    _private: (),
}

impl SystemAudio {
    /// The engine; it opens nothing until a sound plays.
    pub fn new() -> Self {
        Self::default()
    }
}

impl AudioEngine for SystemAudio {
    fn summarize(&self, source: &AudioSource, cx: &App) -> Task<Result<AudioSummary, AudioError>> {
        let source = source.clone();
        cx.background_spawn(async move { decode::summarize(&source) })
    }

    fn open(&self, source: &AudioSource, _: &App) -> Result<Box<dyn AudioPlayback>, AudioError> {
        Ok(Box::new(worker::Playback::new(source.clone())?))
    }
}
