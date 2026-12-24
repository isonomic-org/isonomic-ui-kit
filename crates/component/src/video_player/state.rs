// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription,
    Task, WeakEntity, Window, WindowId,
};
use isonomic_ui_base::slider::{SliderEvent, SliderState};

use super::{
    VideoEngine, VideoError, VideoFrame, VideoInfo, VideoPlayback, VideoSource, VideoStatus,
    default_engine,
};
use crate::now_playing;

/// How often the place in the video is read while it plays.
const TICK: Duration = Duration::from_millis(50);

/// How far an arrow key goes.
const STEP: Duration = Duration::from_secs(5);

/// How long the controls stay after the pointer stops.
const CONTROLS_STAY: Duration = Duration::from_millis(2500);

/// How many frames of a window may pass without the player in them before the
/// window counts as not showing it any more.
const AWAY: u32 = 30;

/// How many frames to look for a new picture after something other than playing
/// changed it, such as a jump.
const LOOK: u32 = 240;

/// What a [`VideoPlayerState`] reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VideoPlayerEvent {
    /// The video started or went on.
    Play,
    /// The video stands still: the person paused it, another player started, it
    /// is not shown any more, the sound output went away, or it could not be
    /// played on.
    Pause,
    /// The video played to its end. A looping one starts over without this.
    End,
    /// The person, or the app, went to this place.
    Seek(Duration),
}

/// A video, whether it plays, and where.
///
/// Only one player in the app plays at a time, counting sounds: starting one
/// pauses the one before. A video that no [`VideoPlayer`](super::VideoPlayer)
/// shows any more pauses.
pub struct VideoPlayerState {
    source: VideoSource,
    engine: Option<Rc<dyn VideoEngine>>,
    playback: Option<Box<dyn VideoPlayback>>,
    info: Option<VideoInfo>,
    error: Option<VideoError>,
    playing: bool,
    /// Whether it ever played or was sought in, so its still has done its work.
    started: bool,
    looping: bool,
    position: Duration,
    frame: Option<VideoFrame>,
    /// How many more window frames to look for a new picture while paused.
    look: u32,
    /// The windows that show it, with how many frames each drew without it.
    pub(super) windows: HashMap<WindowId, u32>,
    /// In seconds, once the length is known.
    pub(super) seek_slider: Option<Entity<SliderState>>,
    seek_changed: Option<Subscription>,
    /// Where the person drags to, while they do.
    scrub: Option<Duration>,
    volume: f32,
    muted: bool,
    /// When the pointer last moved over the player.
    pointed: Option<Instant>,
    /// Whether the pointer is over the controls.
    at_controls: bool,
    ticking: Option<Task<()>>,
    pub(super) focus_handle: FocusHandle,
    pub(super) controls: FocusHandle,
    _released: Subscription,
}

impl EventEmitter<VideoPlayerEvent> for VideoPlayerState {}

impl Focusable for VideoPlayerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl VideoPlayerState {
    /// A video to play with the system's engine. It does not start by itself.
    pub fn new(source: impl Into<VideoSource>, cx: &mut Context<Self>) -> Self {
        Self::create(source.into(), default_engine(), cx)
    }

    /// A video to play with `engine`.
    pub fn with_engine(
        source: impl Into<VideoSource>,
        engine: Rc<dyn VideoEngine>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::create(source.into(), Some(engine), cx)
    }

    fn create(
        source: VideoSource,
        engine: Option<Rc<dyn VideoEngine>>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            source,
            error: engine.is_none().then_some(VideoError::NoEngine),
            engine,
            playback: None,
            info: None,
            playing: false,
            started: false,
            looping: false,
            position: Duration::ZERO,
            frame: None,
            look: 0,
            windows: HashMap::new(),
            seek_slider: None,
            seek_changed: None,
            scrub: None,
            volume: 1.,
            muted: false,
            pointed: None,
            at_controls: false,
            ticking: None,
            focus_handle: cx.focus_handle(),
            controls: cx.focus_handle(),
            _released: cx.on_release(|this, cx| {
                if let Some(VideoFrame::Image(image)) = this.frame.take() {
                    cx.drop_image(image, None);
                }
            }),
        }
    }

    /// The length and shape of the video, known from before. A player with this
    /// and a still picture opens the video only when it is played.
    pub fn info(mut self, info: VideoInfo, cx: &mut Context<Self>) -> Self {
        self.set_info(info, cx);
        self
    }

    /// Start over at the end.
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    fn set_info(&mut self, info: VideoInfo, cx: &mut Context<Self>) {
        let length = info.duration.as_secs_f32().max(f32::MIN_POSITIVE);
        let position = self.position.as_secs_f32();
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(length)
                .step(0.)
                .default_value(position)
        });
        self.seek_changed =
            Some(
                cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| match event {
                    SliderEvent::Change(value) => this.drag_to(seconds(value.end()), cx),
                    SliderEvent::Release(value) => this.let_go(seconds(value.end()), cx),
                }),
            );
        self.seek_slider = Some(slider);
        self.info = Some(info);
        cx.notify();
    }

    /// Plays another video from now on, from its start and paused.
    pub fn set_source(&mut self, source: impl Into<VideoSource>, cx: &mut Context<Self>) {
        self.pause(cx);
        self.source = source.into();
        self.error = self.engine.is_none().then_some(VideoError::NoEngine);
        self.playback = None;
        self.info = None;
        self.seek_slider = None;
        self.seek_changed = None;
        self.scrub = None;
        self.at_controls = false;
        self.started = false;
        self.position = Duration::ZERO;
        self.show_frame(None, cx);
        cx.notify();
    }

    fn show_frame(&mut self, frame: Option<VideoFrame>, cx: &mut Context<Self>) {
        // Not at once: the window that is being updated could not let go of it.
        if let Some(VideoFrame::Image(image)) = std::mem::replace(&mut self.frame, frame) {
            cx.defer(move |cx| cx.drop_image(image, None));
        }
    }

    /// Opens the video, unless that was done.
    fn open(&mut self, cx: &mut Context<Self>) {
        if self.playback.is_some() || self.error.is_some() {
            return;
        }
        let Some(engine) = &self.engine else {
            return;
        };
        match engine.open(&self.source, cx) {
            Ok(mut playback) => {
                playback.set_volume(self.volume());
                if self.position > Duration::ZERO {
                    playback.seek(self.position);
                }
                let frame = playback.frame();
                self.playback = Some(playback);
                self.look = LOOK;
                self.read(cx);
                if frame.is_some() {
                    self.show_frame(frame, cx);
                }
            }
            Err(error) => self.fail(error, cx),
        }
    }

    /// A player draws it in `window` now, with a still picture or without.
    pub(super) fn shown(&mut self, still: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.move_slider(window, cx);
        if !still || self.info.is_none() {
            self.open(cx);
        }
        let id = window.window_handle().window_id();
        let known = self.windows.insert(id, 0).is_some();
        if !known && self.wants_frames() {
            follow(cx.entity().downgrade(), id, window);
        } else if !known {
            self.windows.remove(&id);
        }
    }

    /// Whether another picture may come.
    fn wants_frames(&self) -> bool {
        self.playback.is_some() && (self.playing || self.scrub.is_some() || self.look > 0)
    }

    /// Looks for a new picture, once for each frame that `window` draws. False
    /// when that is over.
    pub(super) fn follow(&mut self, window: WindowId, cx: &mut Context<Self>) -> bool {
        let Some(unseen) = self.windows.get_mut(&window) else {
            return false;
        };
        *unseen += 1;
        if *unseen > AWAY {
            self.windows.remove(&window);
            self.pause_unless_shown(cx);
            return false;
        }
        if *unseen > AWAY / 2 {
            cx.notify();
        }
        self.read(cx);
        self.look = self.look.saturating_sub(1);
        if let Some(frame) = self.playback.as_mut().and_then(|playback| playback.frame()) {
            self.show_frame(Some(frame), cx);
            cx.notify();
        }
        let more = self.wants_frames();
        if !more {
            self.windows.remove(&window);
        }
        more
    }

    fn pause_unless_shown(&mut self, cx: &mut Context<Self>) {
        if self.windows.is_empty() {
            self.pause(cx);
        }
    }

    /// The length and shape of the video, once they are known. Observe the
    /// state to store them.
    pub fn loaded_info(&self) -> Option<VideoInfo> {
        self.info
    }

    /// Why the video does not play, if it does not.
    pub fn error(&self) -> Option<&VideoError> {
        self.error.as_ref()
    }

    /// Whether the video plays now.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The picture shown now, unless it is still the player's still picture.
    pub fn frame(&self) -> Option<&VideoFrame> {
        self.frame.as_ref()
    }

    pub(super) fn is_started(&self) -> bool {
        self.started
    }

    /// How long the video is, once that is known.
    pub fn duration(&self) -> Option<Duration> {
        self.info.map(|info| info.duration)
    }

    /// Where the video is, or where the person drags to.
    pub fn position(&self) -> Duration {
        let position = self.scrub.unwrap_or(self.position);
        self.duration()
            .map_or(position, |duration| position.min(duration))
    }

    /// Play on from the current place, or from the start after the end.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.playing {
            return;
        }
        self.open(cx);
        if self.playback.is_none() {
            return;
        }
        let at_end = self
            .duration()
            .is_some_and(|duration| self.position >= duration);
        if at_end {
            self.go_to(Duration::ZERO, cx);
        }
        if let Some(playback) = &mut self.playback
            && self.scrub.is_none()
        {
            playback.play();
        }
        self.playing = true;
        self.started = true;
        let this = cx.entity().downgrade();
        now_playing::start(
            cx.entity_id(),
            move |cx| {
                this.update(cx, |this, cx| this.pause(cx)).ok();
            },
            cx,
        );
        self.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let playing = this.update(cx, |this, cx| {
                    this.tick(cx);
                    this.playing
                });
                if !playing.unwrap_or(false) {
                    break;
                }
            }
        }));
        cx.emit(VideoPlayerEvent::Play);
        cx.notify();
    }

    /// Stand still at the current place.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if !self.playing {
            return;
        }
        if let Some(playback) = &mut self.playback {
            playback.pause();
        }
        self.stopped(VideoPlayerEvent::Pause, cx);
    }

    fn stopped(&mut self, event: VideoPlayerEvent, cx: &mut Context<Self>) {
        self.playing = false;
        self.look = LOOK;
        cx.emit(event);
        cx.notify();
    }

    /// Play if it stands still, and the other way around.
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        match self.playing {
            true => self.pause(cx),
            false => self.play(cx),
        }
    }

    /// Go to `position`, playing or not as before.
    pub fn seek(&mut self, position: Duration, cx: &mut Context<Self>) {
        self.open(cx);
        if self.error.is_some() {
            return;
        }
        self.go_to(position, cx);
        self.started = true;
        cx.emit(VideoPlayerEvent::Seek(self.position));
    }

    fn go_to(&mut self, position: Duration, cx: &mut Context<Self>) {
        self.position = self
            .duration()
            .map_or(position, |duration| position.min(duration));
        self.look = LOOK;
        if let Some(playback) = &mut self.playback {
            playback.seek(self.position);
        }
        cx.notify();
    }

    /// An arrow key's step.
    pub(super) fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let position = match forward {
            true => self.position + STEP,
            false => self.position.saturating_sub(STEP),
        };
        self.seek(position, cx);
    }

    /// The person drags: the picture follows, silent, and events wait.
    fn drag_to(&mut self, position: Duration, cx: &mut Context<Self>) {
        self.open(cx);
        if let Some(playback) = &mut self.playback {
            if self.scrub.is_none() && self.playing {
                playback.pause();
            }
            playback.seek(position);
        }
        self.scrub = Some(position);
        self.started = true;
        cx.notify();
    }

    fn let_go(&mut self, position: Duration, cx: &mut Context<Self>) {
        self.scrub = None;
        self.seek(position, cx);
        if let Some(playback) = &mut self.playback
            && self.playing
        {
            playback.play();
        }
    }

    pub(super) fn is_scrubbing(&self) -> bool {
        self.scrub.is_some()
    }

    /// Whether it starts over at the end.
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Set whether it starts over at the end.
    pub fn set_looping(&mut self, looping: bool, cx: &mut Context<Self>) {
        self.looping = looping;
        cx.notify();
    }

    /// How loud it plays, from 0 to 1.
    pub fn volume(&self) -> f32 {
        match self.muted {
            true => 0.,
            false => self.volume,
        }
    }

    /// Set how loud it plays, from 0 to 1.
    pub fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        if !volume.is_nan() {
            self.volume = volume.clamp(0., 1.);
            self.set_muted(false, cx);
        }
    }

    /// Whether it plays without sound.
    pub fn is_muted(&self) -> bool {
        self.volume() == 0.
    }

    /// Turn the sound off, or back on as loud as it was.
    pub fn set_muted(&mut self, muted: bool, cx: &mut Context<Self>) {
        self.muted = muted;
        let volume = self.volume();
        if let Some(playback) = &mut self.playback {
            playback.set_volume(volume);
        }
        cx.notify();
    }

    pub(super) fn toggle_muted(&mut self, cx: &mut Context<Self>) {
        match self.is_muted() {
            // Turned all the way down there is nothing to go back to.
            true if self.volume == 0. => self.set_volume(1., cx),
            muted => self.set_muted(!muted, cx),
        }
    }

    /// The pointer moved over the player, or left it.
    pub(super) fn point(&mut self, inside: bool, cx: &mut Context<Self>) {
        self.pointed = inside.then(|| cx.background_executor().now());
        cx.notify();
    }

    /// The pointer moved onto the controls, or off them.
    pub(super) fn point_at_controls(&mut self, inside: bool, cx: &mut Context<Self>) {
        self.at_controls = inside;
        self.point(true, cx);
    }

    /// Whether the pointer moved over the player just now, or is at the
    /// controls.
    pub(super) fn is_pointed(&self, cx: &App) -> bool {
        self.at_controls
            || self
                .pointed
                .is_some_and(|at| cx.background_executor().now() - at < CONTROLS_STAY)
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        self.read(cx);
        if !self.windows.is_empty() {
            let open: Vec<_> = cx.windows().iter().map(|it| it.window_id()).collect();
            self.windows.retain(|window, _| open.contains(window));
            self.pause_unless_shown(cx);
        }
        cx.notify();
    }

    /// Reads what the playback knows and where it is.
    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(playback) = &mut self.playback else {
            return;
        };
        let status = playback.status();
        if let Some(info) = playback.info()
            && self.info != Some(info)
        {
            self.set_info(info, cx);
        }
        match status {
            VideoStatus::Failed(error) => self.fail(error, cx),
            _ if !self.playing || self.scrub.is_some() => {}
            VideoStatus::Playing(position) => self.position = position,
            VideoStatus::Paused(position) => {
                self.position = position;
                self.stopped(VideoPlayerEvent::Pause, cx);
            }
            VideoStatus::Ended if self.looping => {
                self.go_to(Duration::ZERO, cx);
                if let Some(playback) = &mut self.playback {
                    playback.play();
                }
            }
            VideoStatus::Ended => {
                self.position = self.duration().unwrap_or(self.position);
                self.stopped(VideoPlayerEvent::End, cx);
            }
        }
    }

    /// The slider says where the video is, unless the person drags it.
    fn move_slider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some(slider), None) = (&self.seek_slider, self.scrub) {
            let position = self.position.as_secs_f32();
            if slider.read(cx).value().end() != position {
                slider.update(cx, |slider, cx| slider.set_value(position, window, cx));
            }
        }
    }

    fn fail(&mut self, error: VideoError, cx: &mut Context<Self>) {
        log::warn!("{error}");
        self.playback = None;
        self.scrub = None;
        self.at_controls = false;
        self.error = Some(error);
        if self.playing {
            self.stopped(VideoPlayerEvent::Pause, cx);
        }
        cx.notify();
    }

    /// Tries again after an error.
    pub(super) fn retry(&mut self, cx: &mut Context<Self>) {
        self.error = self.engine.is_none().then_some(VideoError::NoEngine);
        cx.notify();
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

fn seconds(value: f32) -> Duration {
    Duration::try_from_secs_f32(value).unwrap_or_default()
}
