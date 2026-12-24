// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{rc::Rc, time::Duration};

use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription,
    Task, Window,
};
use isonomic_ui_base::slider::{SliderEvent, SliderState};

use super::{
    AudioEngine, AudioError, AudioPlayback, AudioSource, AudioSummary, PlaybackStatus,
    default_engine,
};
use crate::now_playing;

/// How often the place in the sound is read while it plays.
const TICK: Duration = Duration::from_millis(50);

/// How far an arrow key goes.
const STEP: Duration = Duration::from_secs(5);

/// What an [`AudioPlayerState`] reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AudioPlayerEvent {
    /// The sound started or went on.
    Play,
    /// The sound stands still: the person paused it, another player started, or
    /// the output went away.
    Pause,
    /// The sound played to its end.
    End,
    /// The person, or the app, went to this place.
    Seek(Duration),
}

/// A sound, whether it plays, and where.
///
/// Only one player in the app sounds at a time: starting one pauses the one
/// before. The sound goes on while the state is alive, also when no
/// [`AudioPlayer`](super::AudioPlayer) shows it.
pub struct AudioPlayerState {
    source: AudioSource,
    engine: Option<Rc<dyn AudioEngine>>,
    playback: Option<Box<dyn AudioPlayback>>,
    summary: Option<AudioSummary>,
    summarizing: Option<Task<()>>,
    error: Option<AudioError>,
    playing: bool,
    position: Duration,
    /// The slider over the waveform, in seconds, once the length is known.
    pub(super) seek_slider: Option<Entity<SliderState>>,
    seek_changed: Option<Subscription>,
    /// Where the person drags to, while they do.
    scrub: Option<Duration>,
    pub(super) volume_slider: Entity<SliderState>,
    muted: bool,
    ticking: Option<Task<()>>,
    pub(super) focus_handle: FocusHandle,
    _volume_changed: Subscription,
}

impl EventEmitter<AudioPlayerEvent> for AudioPlayerState {}

impl Focusable for AudioPlayerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl AudioPlayerState {
    /// A sound to play with the system's engine. It does not start by itself.
    pub fn new(
        source: impl Into<AudioSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::create(source.into(), default_engine(), window, cx)
    }

    /// A sound to play with `engine`.
    pub fn with_engine(
        source: impl Into<AudioSource>,
        engine: Rc<dyn AudioEngine>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::create(source.into(), Some(engine), window, cx)
    }

    fn create(
        source: AudioSource,
        engine: Option<Rc<dyn AudioEngine>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let volume_slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(1.)
                .step(0.05)
                .default_value(1.)
        });
        Self {
            source,
            error: engine.is_none().then_some(AudioError::NoEngine),
            engine,
            playback: None,
            summary: None,
            summarizing: None,
            playing: false,
            position: Duration::ZERO,
            seek_slider: None,
            seek_changed: None,
            scrub: None,
            _volume_changed: cx.subscribe_in(
                &volume_slider,
                window,
                |this, _, event: &SliderEvent, _, cx| {
                    if let SliderEvent::Change(_) = event {
                        this.muted = false;
                        this.apply_volume(cx);
                    }
                },
            ),
            volume_slider,
            muted: false,
            ticking: None,
            focus_handle: cx.focus_handle(),
        }
    }

    /// The length and levels of the sound, worked out before, so that it does
    /// not have to be read again to show them.
    pub fn summary(
        mut self,
        summary: AudioSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        self.set_summary(summary, window, cx);
        self
    }

    fn set_summary(&mut self, summary: AudioSummary, window: &mut Window, cx: &mut Context<Self>) {
        let length = summary.duration.as_secs_f32().max(f32::MIN_POSITIVE);
        let position = self.position.as_secs_f32();
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(length)
                .step(0.)
                .default_value(position)
        });
        self.seek_changed = Some(cx.subscribe_in(
            &slider,
            window,
            |this, _, event: &SliderEvent, window, cx| match event {
                SliderEvent::Change(value) => {
                    this.scrub = Some(seconds(value.end()));
                    cx.notify();
                }
                SliderEvent::Release(value) => {
                    this.scrub = None;
                    this.seek(seconds(value.end()), window, cx);
                }
            },
        ));
        self.seek_slider = Some(slider);
        self.summary = Some(summary);
        cx.notify();
    }

    /// Plays another sound from now on, from its start and paused.
    pub fn set_source(&mut self, source: impl Into<AudioSource>, cx: &mut Context<Self>) {
        self.stop(cx);
        self.source = source.into();
        self.error = self.engine.is_none().then_some(AudioError::NoEngine);
        self.playback = None;
        self.summary = None;
        self.summarizing = None;
        self.seek_slider = None;
        self.seek_changed = None;
        self.scrub = None;
        self.position = Duration::ZERO;
        cx.notify();
    }

    /// Starts to read the sound, unless that was done.
    pub(super) fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.summary.is_some() || self.summarizing.is_some() || self.error.is_some() {
            return;
        }
        let Some(engine) = &self.engine else {
            return;
        };
        let summary = engine.summarize(&self.source, cx);
        self.summarizing = Some(cx.spawn_in(window, async move |this, cx| {
            let summary = summary.await;
            this.update_in(cx, |this, window, cx| match summary {
                Ok(summary) => this.set_summary(summary, window, cx),
                Err(error) => this.fail(error, cx),
            })
            .ok();
        }));
    }

    /// The length and levels of the sound, once they are worked out. Observe
    /// the state to store them.
    pub fn loaded_summary(&self) -> Option<&AudioSummary> {
        self.summary.as_ref()
    }

    /// Why the sound does not play, if it does not.
    pub fn error(&self) -> Option<&AudioError> {
        self.error.as_ref()
    }

    /// Whether the sound plays now.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// How long the sound is, once that is known.
    pub fn duration(&self) -> Option<Duration> {
        self.summary.as_ref().map(|summary| summary.duration)
    }

    /// Where the sound is, or where the person drags to.
    pub fn position(&self) -> Duration {
        let position = self.scrub.unwrap_or(self.position);
        self.duration()
            .map_or(position, |duration| position.min(duration))
    }

    /// Play on from the current place, or from the start after the end.
    pub fn play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.playing || self.error.is_some() {
            return;
        }
        if self.playback.is_none() {
            let Some(engine) = &self.engine else {
                return;
            };
            match engine.open(&self.source, cx) {
                Ok(mut playback) => {
                    playback.set_volume(self.volume(cx));
                    if self.position > Duration::ZERO {
                        playback.seek(self.position);
                    }
                    self.playback = Some(playback);
                }
                Err(error) => return self.fail(error, cx),
            }
        }
        let at_end = self
            .duration()
            .is_some_and(|duration| self.position >= duration);
        if at_end {
            self.go_to(Duration::ZERO, window, cx);
        }
        if let Some(playback) = &mut self.playback {
            playback.play();
        }
        self.playing = true;
        let this = cx.entity().downgrade();
        now_playing::start(
            cx.entity_id(),
            move |cx| {
                this.update(cx, |this, cx| this.pause(cx)).ok();
            },
            cx,
        );
        self.ticking = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let playing = this.update_in(cx, |this, window, cx| {
                    this.tick(window, cx);
                    this.playing
                });
                if !playing.unwrap_or(false) {
                    break;
                }
            }
        }));
        cx.emit(AudioPlayerEvent::Play);
        cx.notify();
    }

    /// Stand still at the current place.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if self.playing {
            self.stop(cx);
            cx.emit(AudioPlayerEvent::Pause);
        }
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(playback) = &mut self.playback {
            playback.pause();
        }
        self.playing = false;
        cx.notify();
    }

    /// Play if it stands still, and the other way around.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.playing {
            true => self.pause(cx),
            false => self.play(window, cx),
        }
    }

    /// Go to `position`, playing or not as before.
    pub fn seek(&mut self, position: Duration, window: &mut Window, cx: &mut Context<Self>) {
        if self.error.is_some() {
            return;
        }
        self.go_to(position, window, cx);
        cx.emit(AudioPlayerEvent::Seek(self.position));
    }

    fn go_to(&mut self, position: Duration, window: &mut Window, cx: &mut Context<Self>) {
        self.position = self
            .duration()
            .map_or(position, |duration| position.min(duration));
        if let Some(playback) = &mut self.playback {
            playback.seek(self.position);
        }
        self.move_slider(window, cx);
        cx.notify();
    }

    /// An arrow key's step.
    pub(super) fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let position = match forward {
            true => self.position + STEP,
            false => self.position.saturating_sub(STEP),
        };
        self.seek(position, window, cx);
    }

    /// How loud it plays, from 0 to 1.
    pub fn volume(&self, cx: &App) -> f32 {
        match self.muted {
            true => 0.,
            false => self.volume_slider.read(cx).value().end(),
        }
    }

    /// Set how loud it plays, from 0 to 1.
    pub fn set_volume(&mut self, volume: f32, window: &mut Window, cx: &mut Context<Self>) {
        if volume.is_nan() {
            return;
        }
        self.muted = false;
        self.volume_slider.update(cx, |slider, cx| {
            slider.set_value(volume.clamp(0., 1.), window, cx);
        });
        self.apply_volume(cx);
    }

    /// Whether it plays without sound.
    pub fn is_muted(&self, cx: &App) -> bool {
        self.volume(cx) == 0.
    }

    /// Turns the sound off, or back on as loud as it was.
    pub(super) fn toggle_muted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_muted(cx) {
            self.muted = true;
            self.apply_volume(cx);
        } else if self.muted && self.volume_slider.read(cx).value().end() > 0. {
            self.muted = false;
            self.apply_volume(cx);
        } else {
            self.set_volume(1., window, cx);
        }
    }

    fn apply_volume(&mut self, cx: &mut Context<Self>) {
        let volume = self.volume(cx);
        if let Some(playback) = &mut self.playback {
            playback.set_volume(volume);
        }
        cx.notify();
    }

    /// Reads where the sound is.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(status) = self.playback.as_ref().map(|playback| playback.status()) else {
            return;
        };
        if !self.playing {
            return;
        }
        match status {
            PlaybackStatus::Playing(position) => self.position = position,
            PlaybackStatus::Paused(position) => {
                self.position = position;
                self.playing = false;
                cx.emit(AudioPlayerEvent::Pause);
            }
            PlaybackStatus::Ended => {
                self.position = self.duration().unwrap_or(self.position);
                self.playing = false;
                cx.emit(AudioPlayerEvent::End);
            }
            PlaybackStatus::Failed(error) => return self.fail(error, cx),
        }
        self.move_slider(window, cx);
        cx.notify();
    }

    /// The slider says where the sound is, unless the person drags it.
    fn move_slider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some(slider), None) = (&self.seek_slider, self.scrub) {
            let position = self.position.as_secs_f32();
            slider.update(cx, |slider, cx| slider.set_value(position, window, cx));
        }
    }

    fn fail(&mut self, error: AudioError, cx: &mut Context<Self>) {
        log::warn!("{error}");
        self.playback = None;
        self.playing = false;
        self.error = Some(error);
        cx.notify();
    }

    /// Tries again after an error.
    pub(super) fn retry(&mut self, cx: &mut Context<Self>) {
        self.error = self.engine.is_none().then_some(AudioError::NoEngine);
        self.summarizing = None;
        cx.notify();
    }
}

fn seconds(value: f32) -> Duration {
    Duration::try_from_secs_f32(value).unwrap_or_default()
}
