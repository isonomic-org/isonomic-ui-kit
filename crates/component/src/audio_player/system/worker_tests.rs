// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use super::{super::decode::tests::wav, super::output::Mixer, *};

const RATE: u32 = 48_000;

struct Test {
    worker: Worker,
    playback: Playback,
    commands: Receiver<Command>,
    /// The one of the newest output.
    mixer: Rc<RefCell<Option<Mixer>>>,
    device: Rc<Cell<Device>>,
    opened: Rc<Cell<usize>>,
}

fn test(source: AudioSource) -> Test {
    let shared = Arc::new(Shared::default());
    shared.volume.store(1f32.to_bits(), Relaxed);
    let (sender, commands) = channel();
    let mixer = Rc::new(RefCell::new(None));
    let mut worker = Worker::new(source, shared.clone());
    let newest = mixer.clone();
    let device = Rc::new(Cell::new(Device::Same));
    let opened = Rc::new(Cell::new(0));
    let (state, count) = (device.clone(), opened.clone());
    worker.open = Box::new(move |shared| {
        count.set(count.get() + 1);
        let state = state.clone();
        let (output, mixer) = Output::silent(shared, RATE, move || state.get());
        *newest.borrow_mut() = Some(mixer);
        Ok(output)
    });
    Test {
        worker,
        playback: Playback {
            shared,
            failure: Default::default(),
            commands: sender,
            thread: None,
        },
        commands,
        mixer,
        device,
        opened,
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
        if self.worker.patience() == Some(LOOK_AGAIN) {
            self.worker.work().unwrap();
        }
        while self.worker.patience() == Some(Duration::ZERO) {
            self.worker.work().unwrap();
        }
    }

    /// As when nothing happens for a while.
    fn wait_long(&mut self) {
        self.work();
        if self.worker.patience() == Some(REST_AFTER) {
            self.worker.rest();
        }
    }

    /// As when it is time to look at the device.
    fn look(&mut self) {
        self.worker.look_at_device().unwrap();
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
        test.wait_long();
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
    // Not at once, or the sound would be cut off before it faded.
    assert_eq!(test.worker.patience(), Some(REST_AFTER));
    let place = test.at();
    test.wait_long();
    assert_eq!(test.worker.patience(), None, "it rests");
    test.playback.play();
    assert!(test.hear(0.5)[3..].iter().all(|loud| *loud));
    assert!((test.at() - place - 0.5).abs() < 0.02);
}

#[test]
fn a_jump_after_the_end_does_not_start_it() {
    let mut test = test(wav(2., 1));
    test.playback.play();
    test.hear(2.1);
    assert_eq!(test.playback.status(), PlaybackStatus::Ended);
    test.playback.seek(Duration::from_millis(1500));
    assert!(test.hear(0.2).iter().all(|loud| !loud));
    assert_eq!(
        test.playback.status(),
        PlaybackStatus::Paused(Duration::from_millis(1500))
    );
    test.playback.play();
    assert!(test.hear(0.2)[3..].iter().all(|loud| *loud));
}

#[test]
fn it_pauses_when_the_device_goes_away_and_plays_on_at_the_next() {
    for says_so in [true, false] {
        let mut test = test(wav(4., 1));
        test.playback.play();
        test.hear(2.5);
        if says_so {
            test.playback.shared.playing.store(false, Relaxed);
            test.playback.shared.lost.store(true, Relaxed);
            test.work();
        } else {
            test.device.set(Device::Gone);
            test.look();
            test.device.set(Device::Same);
        }
        assert!(matches!(test.playback.status(), PlaybackStatus::Paused(_)));
        assert_eq!(test.worker.patience(), None);
        test.playback.play();
        assert!(test.hear(0.5)[3..].iter().all(|loud| *loud));
        assert!((test.at() - 3.).abs() < 0.05, "{}", test.at());
        assert_eq!(test.opened.get(), 2);
    }
}

#[test]
fn it_goes_on_when_the_device_stumbles_but_not_for_ever() {
    let mut test = test(wav(4., 1));
    test.playback.play();
    test.hear(2.5);
    test.worker.opened -= STUMBLE;
    test.playback.shared.lost.store(true, Relaxed);
    assert!(test.hear(0.5)[3..].iter().all(|loud| *loud));
    assert_eq!(test.opened.get(), 2);
    test.playback.shared.lost.store(true, Relaxed);
    test.work();
    assert!(matches!(test.playback.status(), PlaybackStatus::Paused(_)));
    assert_eq!(test.opened.get(), 2);
}

#[test]
fn it_moves_to_the_device_the_person_chooses() {
    let mut test = test(wav(4., 1));
    test.playback.play();
    test.hear(2.5);
    test.device.set(Device::Other);
    test.look();
    test.device.set(Device::Same);
    assert!(test.hear(0.5)[3..].iter().all(|loud| *loud));
    assert!(matches!(test.playback.status(), PlaybackStatus::Playing(_)));
    assert!((test.at() - 3.).abs() < 0.05, "{}", test.at());
    assert_eq!(test.opened.get(), 2);
}
