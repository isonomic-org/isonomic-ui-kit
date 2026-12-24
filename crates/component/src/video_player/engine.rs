// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use gpui::{App, RenderImage, SharedString, SurfaceSource};

/// Where a video comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum VideoSource {
    /// A file on this machine.
    File(Arc<Path>),
}

impl From<PathBuf> for VideoSource {
    fn from(path: PathBuf) -> Self {
        Self::File(path.into())
    }
}

impl From<&Path> for VideoSource {
    fn from(path: &Path) -> Self {
        Self::File(path.into())
    }
}

/// What is known about a video once it is opened. An app can store it with the
/// video and give it back with
/// [`VideoPlayerState::info`](super::VideoPlayerState::info).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    /// How long the video is.
    pub duration: Duration,
    /// How wide its picture is for each unit of height.
    pub ratio: f32,
}

/// One picture of a video.
#[derive(Clone, Debug)]
pub enum VideoFrame {
    /// A buffer of the system's that is drawn without a copy.
    Surface(SurfaceSource),
    /// A decoded picture.
    Image(Arc<RenderImage>),
}

/// Why a video does not play.
#[derive(Clone, Debug, PartialEq)]
pub enum VideoError {
    /// It cannot be read, or is not in a format the engine knows.
    Unreadable(SharedString),
    /// This build has no engine: turn on the `video` feature on macOS, or bring
    /// one.
    NoEngine,
}

impl std::fmt::Display for VideoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(reason) => write!(f, "the video cannot be read: {reason}"),
            Self::NoEngine => f.write_str("there is no video engine"),
        }
    }
}

impl std::error::Error for VideoError {}

/// Opens videos.
pub trait VideoEngine {
    /// Gets `source` ready to play from its start. It must return at once, and
    /// report later trouble in [`VideoPlayback::status`].
    fn open(&self, source: &VideoSource, cx: &App) -> Result<Box<dyn VideoPlayback>, VideoError>;
}

/// How far a video is, and whether it goes on.
#[derive(Clone, Debug, PartialEq)]
pub enum VideoStatus {
    /// Playing, at this place, or about to.
    Playing(Duration),
    /// Standing still at this place, because it was paused or because the sound
    /// output went away.
    Paused(Duration),
    /// Played to its end.
    Ended,
    /// It cannot play.
    Failed(VideoError),
}

/// One open video. Dropping it stops the video. No method may wait.
pub trait VideoPlayback {
    /// What is known about the video, once it is.
    fn info(&self) -> Option<VideoInfo>;
    /// Plays on from the current place.
    fn play(&mut self);
    /// Stands still.
    fn pause(&mut self);
    /// Goes to `position`, playing or not as before. While a person drags, this
    /// comes many times a second; only the newest place counts.
    fn seek(&mut self, position: Duration);
    /// Sets how loud it plays, from 0 to 1.
    fn set_volume(&mut self, volume: f32);
    /// Where it is now.
    fn status(&mut self) -> VideoStatus;
    /// The picture for the current place, if it is another than the last one
    /// this gave.
    fn frame(&mut self) -> Option<VideoFrame>;
}
