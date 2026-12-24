// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::Ordering::Relaxed,
        mpsc::{Receiver, RecvTimeoutError, Sender, TrySendError, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use super::{
    super::{AudioError, AudioPlayback, AudioSource, PlaybackStatus},
    convert::{Resampler, to_stereo},
    decode::Decoder,
    output::{Chunk, Output, Shared},
};
use crate::output_device::Device;

/// How long the worker waits before it looks again whether the output has room.
const LOOK_AGAIN: Duration = Duration::from_millis(20);

/// How often to ask whether the device is still there while a sound plays.
const LOOK_AT_DEVICE: Duration = Duration::from_millis(500);

/// An output that fails sooner than this after it opened is not opened again.
const STUMBLE: Duration = Duration::from_secs(1);

/// How long a pause lasts before it lets go of the device. The sound fades out
/// before that.
const REST_AFTER: Duration = Duration::from_secs(1);

enum Command {
    Play,
    Seek { epoch: u64, seconds: f64 },
}

/// A sound that a thread of its own decodes and plays.
pub(super) struct Playback {
    shared: Arc<Shared>,
    failure: Arc<Mutex<Option<AudioError>>>,
    /// The thread ends when this is dropped.
    commands: Sender<Command>,
    /// None in tests, which do the thread's work themselves.
    thread: Option<JoinHandle<()>>,
}

impl Playback {
    pub(super) fn new(source: AudioSource) -> Result<Self, AudioError> {
        let shared = Arc::new(Shared::default());
        shared.volume.store(1f32.to_bits(), Relaxed);
        let failure = Arc::new(Mutex::new(None));
        let (commands, received) = channel();
        let (failed, heard) = (failure.clone(), shared.clone());
        let thread = std::thread::Builder::new()
            .name("audio-player".into())
            .spawn(move || Worker::new(source, heard).run(&received, &failed))
            .map_err(|error| AudioError::NoOutput(error.to_string().into()))?;
        Ok(Self {
            shared,
            failure,
            commands,
            thread: Some(thread),
        })
    }
}

impl AudioPlayback for Playback {
    fn play(&mut self) {
        if self.shared.is_ended() {
            self.seek(Duration::ZERO);
        }
        self.shared.playing.store(true, Relaxed);
        self.commands.send(Command::Play).ok();
    }

    fn pause(&mut self) {
        self.shared.playing.store(false, Relaxed);
    }

    fn seek(&mut self, position: Duration) {
        // After the end it stands still, and a jump does not start it.
        if self.shared.is_ended() {
            self.shared.playing.store(false, Relaxed);
        }
        let epoch = self.shared.epoch.fetch_add(1, Relaxed) + 1;
        self.shared
            .position
            .store(position.as_micros() as u64, Relaxed);
        let seconds = position.as_secs_f64();
        self.commands.send(Command::Seek { epoch, seconds }).ok();
    }

    fn set_volume(&mut self, volume: f32) {
        self.shared.volume.store(volume.to_bits(), Relaxed);
    }

    fn status(&self) -> PlaybackStatus {
        let failure = self.failure.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(error) = failure.as_ref() {
            return PlaybackStatus::Failed(error.clone());
        }
        // It only ends by itself when something went very wrong.
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            return PlaybackStatus::Failed(AudioError::NoOutput("it stopped".into()));
        }
        let position = Duration::from_micros(self.shared.position.load(Relaxed));
        if self.shared.is_ended() {
            PlaybackStatus::Ended
        } else if self.shared.playing.load(Relaxed) {
            PlaybackStatus::Playing(position)
        } else {
            PlaybackStatus::Paused(position)
        }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.shared.playing.store(false, Relaxed);
    }
}

struct Worker {
    open: Box<dyn FnMut(&Arc<Shared>) -> Result<Output, AudioError>>,
    source: AudioSource,
    shared: Arc<Shared>,
    decoder: Option<Decoder>,
    /// Open while it plays and shortly after.
    output: Option<Output>,
    opened: Instant,
    /// When the output's device was last looked at.
    looked: Instant,
    /// Decoded, but the output had no room for it.
    waiting: Option<Chunk>,
    /// Whether all of the sound is decoded.
    finished: bool,
    epoch: u64,
    /// With the rate it changes from.
    resampler: Option<(u32, Resampler)>,
}

impl Worker {
    fn new(source: AudioSource, shared: Arc<Shared>) -> Self {
        Self {
            open: Box::new(Output::open),
            source,
            shared,
            decoder: None,
            output: None,
            opened: Instant::now(),
            looked: Instant::now(),
            waiting: None,
            finished: false,
            epoch: 0,
            resampler: None,
        }
    }

    fn run(mut self, commands: &Receiver<Command>, failure: &Mutex<Option<AudioError>>) {
        loop {
            let patience = self.patience();
            let command = match patience {
                Some(wait) => commands.recv_timeout(wait),
                None => commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let done = match command {
                Ok(command) => self.obey(command),
                Err(RecvTimeoutError::Timeout) if patience == Some(REST_AFTER) => {
                    self.rest();
                    Ok(())
                }
                Err(RecvTimeoutError::Timeout) => self.work(),
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if let Err(error) = done {
                self.shared.playing.store(false, Relaxed);
                *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                return;
            }
        }
    }

    /// How long to wait for a command before working on; none to wait for as
    /// long as it takes.
    fn patience(&self) -> Option<Duration> {
        self.output.as_ref()?;
        if self.shared.lost.load(Relaxed) || (self.waiting.is_none() && !self.finished) {
            Some(Duration::ZERO)
        } else if self.shared.is_playing() {
            Some(LOOK_AGAIN)
        } else {
            Some(REST_AFTER)
        }
    }

    fn obey(&mut self, command: Command) -> Result<(), AudioError> {
        match command {
            Command::Play => {
                if self.shared.lost.load(Relaxed) {
                    self.rest();
                }
                match self.output {
                    Some(_) => Ok(()),
                    None => self.start(),
                }
            }
            Command::Seek { epoch, seconds } => {
                self.epoch = epoch;
                // Without an output, playing starts at the place anyway.
                match self.output {
                    Some(_) => self.go_to(seconds),
                    None => Ok(()),
                }
            }
        }
    }

    /// Opens the output and goes on from the current place.
    fn start(&mut self) -> Result<(), AudioError> {
        self.output = Some((self.open)(&self.shared)?);
        self.opened = Instant::now();
        self.looked = self.opened;
        self.go_to(self.shared.position.load(Relaxed) as f64 / 1e6)
    }

    /// Lets go of the device and of what was decoded for it.
    fn rest(&mut self) {
        self.output = None;
        self.waiting = None;
        self.shared.lost.store(false, Relaxed);
    }

    fn go_to(&mut self, seconds: f64) -> Result<(), AudioError> {
        self.waiting = None;
        self.resampler = None;
        // Not every format can go back once it is read to its end.
        if std::mem::take(&mut self.finished) {
            self.decoder = None;
        }
        let decoder = match self.decoder.take() {
            Some(decoder) => decoder,
            None => Decoder::open(&self.source)?,
        };
        let decoder = self.decoder.insert(decoder);
        if decoder.seek(seconds).is_err() {
            // Past the end, or in a file whose index does not have the place.
            *decoder = Decoder::open(&self.source)?;
            decoder.read_on_to(seconds);
        }
        Ok(())
    }

    /// Hands over what waits, or decodes one more piece.
    fn work(&mut self) -> Result<(), AudioError> {
        if self.shared.lost.load(Relaxed) {
            let playing = self.shared.is_playing();
            self.rest();
            if !playing {
                return Ok(());
            }
            // It only stumbled, unless it does so again and again.
            if self.opened.elapsed() < STUMBLE {
                self.shared.playing.store(false, Relaxed);
                return Ok(());
            }
            self.start()?;
        }
        if self.looked.elapsed() >= LOOK_AT_DEVICE {
            self.look_at_device()?;
        }
        let (Some(output), Some(decoder)) = (&mut self.output, &mut self.decoder) else {
            return Ok(());
        };
        output.freed.try_iter().for_each(drop);
        if self.waiting.is_none() && !self.finished {
            self.waiting = Some(match decoder.next()? {
                Some(piece) => {
                    let mut frames = Vec::new();
                    to_stereo(&piece.samples, piece.channels, &mut frames);
                    let resampler = match &mut self.resampler {
                        Some((rate, resampler)) if *rate == piece.rate => resampler,
                        other => {
                            let resampler = Resampler::new(piece.rate, output.rate);
                            &mut other.insert((piece.rate, resampler)).1
                        }
                    };
                    Chunk {
                        epoch: self.epoch,
                        start: piece.start,
                        frames: resampler.push(frames),
                        last: false,
                    }
                }
                None => {
                    self.finished = true;
                    Chunk::end(self.epoch)
                }
            });
        }
        if let Some(chunk) = self.waiting.take() {
            match output.chunks.try_send(chunk) {
                Ok(()) => {}
                Err(TrySendError::Full(chunk)) => self.waiting = Some(chunk),
                Err(TrySendError::Disconnected(_)) => {
                    self.shared.playing.store(false, Relaxed);
                    self.rest();
                }
            }
        }
        Ok(())
    }

    /// Follows the person to another device, and pauses when the one it plays
    /// on was taken away, so that headphones do not turn into loudspeakers.
    fn look_at_device(&mut self) -> Result<(), AudioError> {
        self.looked = Instant::now();
        let Some(output) = &self.output else {
            return Ok(());
        };
        match output.device() {
            Device::Same => Ok(()),
            Device::Other => {
                self.rest();
                self.start()
            }
            Device::Gone => {
                self.shared.playing.store(false, Relaxed);
                self.rest();
                Ok(())
            }
        }
    }
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;
