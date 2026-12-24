// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::Ordering::Relaxed,
        mpsc::{Receiver, RecvTimeoutError, Sender, TrySendError, channel},
    },
    time::Duration,
};

use super::{
    super::{AudioError, AudioPlayback, AudioSource, PlaybackStatus},
    convert::{Resampler, to_stereo},
    decode::Decoder,
    output::{Chunk, Output, Shared},
};

/// How long the worker waits before it looks again whether the output has room.
const LOOK_AGAIN: Duration = Duration::from_millis(20);

/// How long a pause lasts before the device may rest.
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
}

impl Playback {
    pub(super) fn new(source: AudioSource) -> Result<Self, AudioError> {
        let shared = Arc::new(Shared::default());
        shared.volume.store(1f32.to_bits(), Relaxed);
        let failure = Arc::new(Mutex::new(None));
        let (commands, received) = channel();
        let (failed, heard) = (failure.clone(), shared.clone());
        std::thread::Builder::new()
            .name("audio-player".into())
            .spawn(move || Worker::new(source, heard).run(&received, &failed))
            .map_err(|error| AudioError::NoOutput(error.to_string().into()))?;
        Ok(Self {
            shared,
            failure,
            commands,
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
    output: Option<Output>,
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
            waiting: None,
            finished: false,
            epoch: 0,
            resampler: None,
        }
    }

    fn run(mut self, commands: &Receiver<Command>, failure: &Mutex<Option<AudioError>>) {
        loop {
            let command = match self.patience() {
                Some(wait) => commands.recv_timeout(wait),
                None => commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let done = match command {
                Ok(command) => self.obey(command),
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
        let output = self.output.as_ref()?;
        if self.waiting.is_none() && !self.finished {
            Some(Duration::ZERO)
        } else if self.shared.is_playing() {
            Some(LOOK_AGAIN)
        } else {
            output.is_running().then_some(REST_AFTER)
        }
    }

    fn obey(&mut self, command: Command) -> Result<(), AudioError> {
        match command {
            Command::Play => {
                if self.shared.lost.swap(false, Relaxed) {
                    self.output = None;
                }
                if self.output.is_none() {
                    let output = (self.open)(&self.shared)?;
                    self.output = Some(output);
                    // What was decoded went with the output before.
                    let place = self.shared.position.load(Relaxed) as f64 / 1e6;
                    self.go_to(place)?;
                }
                if let Some(output) = &mut self.output {
                    output.run()?;
                }
                Ok(())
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

    fn go_to(&mut self, seconds: f64) -> Result<(), AudioError> {
        self.waiting = None;
        self.finished = false;
        self.resampler = None;
        let decoder = match &mut self.decoder {
            Some(decoder) => decoder,
            None => {
                let decoder = Decoder::open(&self.source)?;
                if seconds <= 0. {
                    self.decoder = Some(decoder);
                    return Ok(());
                }
                self.decoder.insert(decoder)
            }
        };
        if decoder.seek(seconds).is_err() {
            // Past the end, or in a file that cannot be searched: the end.
            self.finished = true;
            self.waiting = Some(Chunk {
                epoch: self.epoch,
                start: seconds,
                frames: Vec::new(),
                last: true,
            });
        }
        Ok(())
    }

    /// Hands over what waits, decodes one more piece, or lets the device rest.
    fn work(&mut self) -> Result<(), AudioError> {
        let idle = self.patience() == Some(REST_AFTER);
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
                    Chunk {
                        epoch: self.epoch,
                        start: 0.,
                        frames: Vec::new(),
                        last: true,
                    }
                }
            });
        }
        if let Some(chunk) = self.waiting.take() {
            if let Err(TrySendError::Full(chunk)) = output.chunks.try_send(chunk) {
                self.waiting = Some(chunk);
            }
        }
        if idle {
            output.rest();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use super::{super::decode::tests::wav, super::output::Mixer, *};

    const RATE: u32 = 48_000;

    struct Test {
        worker: Worker,
        playback: Playback,
        commands: Receiver<Command>,
        /// The one of the newest output.
        mixer: Rc<RefCell<Option<Mixer>>>,
    }

    fn test(source: AudioSource) -> Test {
        let shared = Arc::new(Shared::default());
        shared.volume.store(1f32.to_bits(), Relaxed);
        let (sender, commands) = channel();
        let mixer = Rc::new(RefCell::new(None));
        let mut worker = Worker::new(source, shared.clone());
        let newest = mixer.clone();
        worker.open = Box::new(move |shared| {
            let (output, mixer) = Output::silent(shared, RATE);
            *newest.borrow_mut() = Some(mixer);
            Ok(output)
        });
        Test {
            worker,
            playback: Playback {
                shared,
                failure: Default::default(),
                commands: sender,
            },
            commands,
            mixer,
        }
    }

    impl Test {
        /// Plays this many seconds; true for each hundredth that was loud.
        fn hear(&mut self, seconds: f64) -> Vec<bool> {
            (0..(seconds * 100.).round() as usize)
                .map(|_| {
                    self.work();
                    let mut mixer = self.mixer.borrow_mut();
                    let mixer = mixer.as_mut().unwrap();
                    let loudest = (0..RATE / 100)
                        .map(|_| mixer.next()[0].abs())
                        .fold(0f32, f32::max);
                    mixer.report();
                    loudest > 0.1
                })
                .collect()
        }

        /// What the thread does until it would wait.
        fn work(&mut self) {
            for command in self.commands.try_iter() {
                self.worker.obey(command).unwrap();
            }
            self.worker.work().unwrap();
            while self.worker.patience() == Some(Duration::ZERO) {
                self.worker.work().unwrap();
            }
        }

        fn at(&self) -> f64 {
            match self.playback.status() {
                PlaybackStatus::Playing(at) | PlaybackStatus::Paused(at) => at.as_secs_f64(),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn it_plays_all_of_a_sound_once_and_then_again() {
        // Silent for a second, then loud for one.
        let mut test = test(wav(2., 1));
        test.playback.play();
        for _ in 0..2 {
            let heard = test.hear(1.5);
            assert!(heard[..99].iter().all(|loud| !loud));
            assert!(heard[102..].iter().all(|loud| *loud));
            assert!((test.at() - 1.5).abs() < 0.02, "{}", test.at());
            test.hear(0.6);
            assert_eq!(test.playback.status(), PlaybackStatus::Ended);
            assert_eq!(test.worker.patience(), None, "it rests");
            test.playback.play();
        }
    }

    #[test]
    fn a_jump_is_heard_from_there() {
        let mut test = test(wav(4., 2));
        test.playback.play();
        assert!(test.hear(0.5).iter().all(|loud| !loud));
        test.playback.seek(Duration::from_secs(3));
        assert_eq!(test.at(), 3.);
        let heard = test.hear(0.5);
        assert!(heard[3..].iter().all(|loud| *loud), "{heard:?}");
        assert!((test.at() - 3.5).abs() < 0.05, "{}", test.at());
        test.playback.seek(Duration::from_secs(9));
        test.hear(0.1);
        assert_eq!(test.playback.status(), PlaybackStatus::Ended);
    }

    #[test]
    fn the_device_rests_in_a_pause_and_goes_on_after() {
        let mut test = test(wav(4., 1));
        test.playback.play();
        test.hear(2.5);
        test.playback.pause();
        test.hear(0.1);
        let place = test.at();
        assert_eq!(test.worker.patience(), None, "it rests");
        test.playback.play();
        assert!(test.hear(0.5)[3..].iter().all(|loud| *loud));
        assert!((test.at() - place - 0.5).abs() < 0.02);
    }

    #[test]
    fn a_new_device_goes_on_where_the_old_one_went_away() {
        let mut test = test(wav(4., 1));
        test.playback.play();
        test.hear(2.5);
        test.playback.shared.playing.store(false, Relaxed);
        test.playback.shared.lost.store(true, Relaxed);
        assert!(matches!(test.playback.status(), PlaybackStatus::Paused(_)));
        test.playback.play();
        assert!(test.hear(0.5)[3..].iter().all(|loud| *loud));
        assert!((test.at() - 3.).abs() < 0.05, "{}", test.at());
    }
}
