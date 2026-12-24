// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use gpui::{App, SharedString, Task};

/// Where a sound comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum AudioSource {
    /// A file on this machine.
    File(Arc<Path>),
    /// A whole file already in memory.
    Bytes(Arc<[u8]>),
}

impl From<PathBuf> for AudioSource {
    fn from(path: PathBuf) -> Self {
        Self::File(path.into())
    }
}

impl From<&Path> for AudioSource {
    fn from(path: &Path) -> Self {
        Self::File(path.into())
    }
}

impl From<Arc<[u8]>> for AudioSource {
    fn from(bytes: Arc<[u8]>) -> Self {
        Self::Bytes(bytes)
    }
}

impl From<Vec<u8>> for AudioSource {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Bytes(bytes.into())
    }
}

/// What is worked out about a sound once, by reading all of it. An app can
/// store it with the sound and give it back with
/// [`AudioPlayerState::summary`](super::AudioPlayerState::summary).
#[derive(Clone, Debug, PartialEq)]
pub struct AudioSummary {
    /// How long the sound is.
    pub duration: Duration,
    /// How loud it is from start to end, from 0 to 1, evenly spaced.
    pub levels: Arc<[f32]>,
}

/// Why a sound does not play.
#[derive(Clone, Debug, PartialEq)]
pub enum AudioError {
    /// It cannot be read, or is not in a format the engine knows.
    Unreadable(SharedString),
    /// There is nothing to play it on.
    NoOutput(SharedString),
    /// This build has no engine: turn on the `audio` feature or bring one.
    NoEngine,
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(reason) => write!(f, "the sound cannot be read: {reason}"),
            Self::NoOutput(reason) => write!(f, "there is no sound output: {reason}"),
            Self::NoEngine => f.write_str("there is no audio engine"),
        }
    }
}

impl std::error::Error for AudioError {}

/// Reads and plays sounds.
pub trait AudioEngine {
    /// Reads all of `source`, away from the window's thread.
    fn summarize(&self, source: &AudioSource, cx: &App) -> Task<Result<AudioSummary, AudioError>>;

    /// Gets `source` ready to play from its start. It must return at once, and
    /// report later trouble in [`AudioPlayback::status`].
    fn open(&self, source: &AudioSource, cx: &App) -> Result<Box<dyn AudioPlayback>, AudioError>;
}

/// How far a sound is, and whether it goes on.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaybackStatus {
    /// Playing, at this place.
    Playing(Duration),
    /// Standing still at this place, because it was paused or because the
    /// output went away.
    Paused(Duration),
    /// Played to its end.
    Ended,
    /// It cannot play.
    Failed(AudioError),
}

/// One sound being played. Dropping it stops the sound. No method may wait.
pub trait AudioPlayback {
    /// Plays on from the current place.
    fn play(&mut self);
    /// Stands still.
    fn pause(&mut self);
    /// Goes to `position`, playing or not as before.
    fn seek(&mut self, position: Duration);
    /// Sets how loud it plays, from 0 to 1.
    fn set_volume(&mut self, volume: f32);
    /// Where it is now.
    fn status(&self) -> PlaybackStatus;
}
