// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
    mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
};

use cpal::{
    FromSample, SampleFormat, SizedSample, StreamConfig,
    traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _},
};

use super::{super::AudioError, convert::Stereo};

/// How many pieces of sound wait to be played.
const WAITING: usize = 16;

/// How far the loudness goes toward its target with each frame, so that a
/// change of volume, a pause and a jump do not click.
const EASE: f32 = 0.004;

/// What the window's thread, the worker and the output tell each other.
#[derive(Default)]
pub(super) struct Shared {
    pub(super) playing: AtomicBool,
    /// The jump after which the sound played to its end, counted from 1.
    pub(super) ended: AtomicU64,
    /// Set by the output when it stopped by itself.
    pub(super) lost: AtomicBool,
    /// The bits of the volume, from 0 to 1.
    pub(super) volume: AtomicU32,
    /// Where the sound is, in microseconds.
    pub(super) position: AtomicU64,
    /// Goes up with every jump; sound from before one is not played.
    pub(super) epoch: AtomicU64,
}

impl Shared {
    /// Whether it played to its end, and nobody went elsewhere since.
    pub(super) fn is_ended(&self) -> bool {
        self.ended.load(Relaxed) == self.epoch.load(Relaxed) + 1
    }

    pub(super) fn is_playing(&self) -> bool {
        self.playing.load(Relaxed) && !self.is_ended()
    }
}

/// Sound ready for the output.
pub(super) struct Chunk {
    pub(super) epoch: u64,
    /// Where it starts, in seconds.
    pub(super) start: f64,
    pub(super) frames: Vec<Stereo>,
    /// Whether the sound ends with it.
    pub(super) last: bool,
}

impl Chunk {
    /// The end of the sound.
    pub(super) fn end(epoch: u64) -> Self {
        Self {
            epoch,
            start: 0.,
            frames: Vec::new(),
            last: true,
        }
    }
}

/// Feeds the output from the chunks. It runs on the system's audio thread, so
/// it neither waits nor decodes.
pub(super) struct Mixer {
    shared: Arc<Shared>,
    chunks: Receiver<Chunk>,
    /// Where chunks go when they are done, to be freed elsewhere.
    done: SyncSender<Chunk>,
    current: Option<(Chunk, usize)>,
    rate: u32,
    gain: f32,
}

impl Mixer {
    pub(super) fn new(
        shared: Arc<Shared>,
        rate: u32,
    ) -> (Self, SyncSender<Chunk>, Receiver<Chunk>) {
        let (sender, chunks) = sync_channel(WAITING);
        let (done, freed) = sync_channel(WAITING * 2);
        let mixer = Self {
            shared,
            chunks,
            done,
            current: None,
            rate,
            gain: 0.,
        };
        (mixer, sender, freed)
    }

    /// The next frame, or silence.
    pub(super) fn next(&mut self) -> Stereo {
        let playing = self.shared.is_playing();
        let target = match playing {
            true => f32::from_bits(self.shared.volume.load(Relaxed)),
            false => 0.,
        };
        self.gain += (target - self.gain) * EASE;
        if !playing && self.gain < 0.001 {
            self.gain = 0.;
            return [0.; 2];
        }
        let epoch = self.shared.epoch.load(Relaxed);
        loop {
            match &mut self.current {
                Some((chunk, at)) if chunk.epoch == epoch => {
                    if let Some(frame) = chunk.frames.get(*at) {
                        *at += 1;
                        return frame.map(|side| side * self.gain);
                    }
                    if chunk.last {
                        self.shared.ended.store(epoch + 1, Relaxed);
                        self.finish();
                        return [0.; 2];
                    }
                    self.finish();
                }
                // From before a jump: start softly at the new place.
                Some(_) => {
                    self.gain = 0.;
                    self.finish();
                }
                None => match self.chunks.try_recv() {
                    Ok(chunk) => self.current = Some((chunk, 0)),
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => return [0.; 2],
                },
            }
        }
    }

    fn finish(&mut self) {
        if let Some((chunk, _)) = self.current.take() {
            self.done.try_send(chunk).ok();
        }
    }

    /// Says where the sound is, once for each time the output asks for sound.
    pub(super) fn report(&self) {
        if let Some((chunk, at)) = &self.current
            && chunk.epoch == self.shared.epoch.load(Relaxed)
        {
            let seconds = chunk.start + *at as f64 / self.rate as f64;
            self.shared.position.store((seconds * 1e6) as u64, Relaxed);
        }
    }
}

/// What became of the device an output was opened on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Device {
    /// It is still the one to play on.
    Same,
    /// It is there, but the person chose another.
    Other,
    /// It was taken away.
    Gone,
}

/// An open output, which runs until it is dropped. It lives on the thread that
/// made it.
pub(super) struct Output {
    /// None in tests, which take the sound from the mixer themselves.
    _stream: Option<cpal::Stream>,
    device: Box<dyn Fn() -> Device>,
    pub(super) rate: u32,
    pub(super) chunks: SyncSender<Chunk>,
    pub(super) freed: Receiver<Chunk>,
}

impl Output {
    pub(super) fn open(shared: &Arc<Shared>) -> Result<Self, AudioError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| no_output("no output device"))?;
        let supported = device.default_output_config().map_err(no_output)?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let rate = config.sample_rate.0;
        let (mixer, chunks, freed) = Mixer::new(shared.clone(), rate);
        let lost = shared.clone();
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, mixer, lost),
            SampleFormat::I16 => build::<i16>(&device, &config, mixer, lost),
            SampleFormat::U16 => build::<u16>(&device, &config, mixer, lost),
            SampleFormat::I32 => build::<i32>(&device, &config, mixer, lost),
            other => return Err(no_output(format!("unsupported sample format {other}"))),
        }?;
        stream.play().map_err(no_output)?;
        let name = device.name().ok();
        Ok(Self {
            _stream: Some(stream),
            device: Box::new(move || became_of(name.as_deref())),
            rate,
            chunks,
            freed,
        })
    }

    #[cfg(test)]
    pub(super) fn silent(
        shared: &Arc<Shared>,
        rate: u32,
        device: impl Fn() -> Device + 'static,
    ) -> (Self, Mixer) {
        let (mixer, chunks, freed) = Mixer::new(shared.clone(), rate);
        let output = Self {
            _stream: None,
            device: Box::new(device),
            rate,
            chunks,
            freed,
        };
        (output, mixer)
    }

    /// Not every system says so by itself when the device changes, so ask now
    /// and then.
    pub(super) fn device(&self) -> Device {
        (self.device)()
    }
}

/// What became of the output device with this name.
fn became_of(name: Option<&str>) -> Device {
    let Some(name) = name else {
        return Device::Same;
    };
    let host = cpal::default_host();
    let is_it = |device: cpal::Device| device.name().is_ok_and(|it| it == name);
    if host.default_output_device().is_some_and(is_it) {
        return Device::Same;
    }
    match host.output_devices().is_ok_and(|mut all| all.any(is_it)) {
        true => Device::Other,
        false => Device::Gone,
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut mixer: Mixer,
    lost: Arc<Shared>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels.max(1) as usize;
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _| {
                for frame in out.chunks_mut(channels) {
                    let [left, right] = mixer.next();
                    match frame {
                        [one] => *one = T::from_sample((left + right) / 2.),
                        [first, second, rest @ ..] => {
                            *first = T::from_sample(left);
                            *second = T::from_sample(right);
                            rest.fill(T::from_sample(0.));
                        }
                        [] => {}
                    }
                }
                mixer.report();
            },
            move |error| {
                log::warn!("the sound output stopped: {error}");
                if matches!(error, cpal::StreamError::DeviceNotAvailable) {
                    lost.playing.store(false, Relaxed);
                }
                lost.lost.store(true, Relaxed);
            },
            None,
        )
        .map_err(no_output)
}

fn no_output(reason: impl ToString) -> AudioError {
    AudioError::NoOutput(reason.to_string().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(rate: u32) -> (Arc<Shared>, Mixer, SyncSender<Chunk>, Receiver<Chunk>) {
        let shared = Arc::new(Shared::default());
        shared.volume.store(1f32.to_bits(), Relaxed);
        shared.playing.store(true, Relaxed);
        let (mixer, sender, freed) = Mixer::new(shared.clone(), rate);
        (shared, mixer, sender, freed)
    }

    fn chunk(epoch: u64, start: f64, frames: usize, last: bool) -> Chunk {
        Chunk {
            epoch,
            start,
            frames: vec![[1., -1.]; frames],
            last,
        }
    }

    #[test]
    fn it_plays_in_order_says_where_it_is_and_ends() {
        let (shared, mut mixer, sender, freed) = playing(1_000);
        sender.send(chunk(0, 2., 3_000, false)).unwrap();
        sender.send(chunk(0, 5., 500, true)).unwrap();
        for _ in 0..3_250 {
            let [left, right] = mixer.next();
            assert_eq!(left, -right);
        }
        assert!(mixer.next()[0] > 0.99);
        mixer.report();
        assert_eq!(shared.position.load(Relaxed), 5_251_000);
        for _ in 0..300 {
            mixer.next();
        }
        assert!(shared.is_ended() && !shared.is_playing());
        assert_eq!(freed.try_iter().count(), 2);
    }

    #[test]
    fn sound_from_before_a_jump_is_not_played() {
        let (shared, mut mixer, sender, _freed) = playing(1_000);
        sender.send(chunk(0, 0., 1_000, false)).unwrap();
        sender.send(chunk(0, 1., 1_000, true)).unwrap();
        mixer.next();
        shared.epoch.store(1, Relaxed);
        shared.position.store(7_000_000, Relaxed);
        assert_eq!(mixer.next(), [0.; 2]);
        mixer.report();
        assert_eq!(shared.position.load(Relaxed), 7_000_000);
        assert!(!shared.is_ended());
        sender.send(chunk(1, 7., 1_000, false)).unwrap();
        mixer.next();
        mixer.report();
        assert_eq!(shared.position.load(Relaxed), 7_001_000);
    }

    #[test]
    fn a_pause_fades_out_and_stays_where_it_is() {
        let (shared, mut mixer, sender, _freed) = playing(48_000);
        sender.send(chunk(0, 0., 48_000, false)).unwrap();
        (0..4_800).for_each(|_| _ = mixer.next());
        shared.playing.store(false, Relaxed);
        let first = mixer.next()[0];
        assert!(first > 0.9);
        (0..4_800).for_each(|_| _ = mixer.next());
        assert_eq!(mixer.next(), [0.; 2]);
        mixer.report();
        let place = shared.position.load(Relaxed);
        (0..4_800).for_each(|_| _ = mixer.next());
        mixer.report();
        assert_eq!(shared.position.load(Relaxed), place);
    }
}
