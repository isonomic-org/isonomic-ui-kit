// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, ParentElement as _, Render, Styled as _, Task, TestAppContext, VisualTestContext,
    Window, div, point, px,
};
use isonomic_ui_base::TestSupportExt as _;

use super::{
    AudioEngine, AudioError, AudioPlayback, AudioPlayer, AudioPlayerEvent, AudioPlayerState,
    AudioSource, AudioSummary, PlaybackStatus,
};

/// What the engine was told, and what it answers.
struct Fake {
    log: RefCell<Vec<String>>,
    status: RefCell<PlaybackStatus>,
    readable: RefCell<bool>,
}

#[derive(Clone)]
struct FakeEngine(Rc<Fake>);

impl FakeEngine {
    fn new() -> Self {
        Self(Rc::new(Fake {
            log: Default::default(),
            status: RefCell::new(PlaybackStatus::Paused(Duration::ZERO)),
            readable: RefCell::new(true),
        }))
    }

    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.log.borrow_mut())
    }

    fn now(&self, status: PlaybackStatus) {
        *self.0.status.borrow_mut() = status;
    }
}

fn summary() -> AudioSummary {
    AudioSummary {
        duration: secs(8.),
        levels: Arc::new([0.2, 1., 0.5, 0.]),
    }
}

impl AudioEngine for FakeEngine {
    fn summarize(&self, _: &AudioSource, _: &App) -> Task<Result<AudioSummary, AudioError>> {
        self.0.log.borrow_mut().push("summarize".into());
        Task::ready(match *self.0.readable.borrow() {
            true => Ok(summary()),
            false => Err(AudioError::Unreadable("broken".into())),
        })
    }

    fn open(&self, _: &AudioSource, _: &App) -> Result<Box<dyn AudioPlayback>, AudioError> {
        Ok(Box::new(FakePlayback(self.0.clone())))
    }
}

struct FakePlayback(Rc<Fake>);

impl FakePlayback {
    fn log(&self, what: String) {
        self.0.log.borrow_mut().push(what);
    }
}

impl AudioPlayback for FakePlayback {
    fn play(&mut self) {
        self.log("play".into());
        let at = match &*self.0.status.borrow() {
            PlaybackStatus::Paused(at) | PlaybackStatus::Playing(at) => *at,
            _ => Duration::ZERO,
        };
        *self.0.status.borrow_mut() = PlaybackStatus::Playing(at);
    }

    fn pause(&mut self) {
        self.log("pause".into());
    }

    fn seek(&mut self, position: Duration) {
        self.log(format!("seek {}", position.as_secs_f32()));
        *self.0.status.borrow_mut() = PlaybackStatus::Playing(position);
    }

    fn set_volume(&mut self, volume: f32) {
        self.log(format!("volume {volume}"));
    }

    fn status(&self) -> PlaybackStatus {
        self.0.status.borrow().clone()
    }
}

struct Page {
    players: Vec<Entity<AudioPlayerState>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(600.))
            .children(self.players.iter().enumerate().map(|(ix, player)| {
                div()
                    .id(("place", ix))
                    .test_support()
                    .child(AudioPlayer::new(player).volume())
            }))
    }
}

type Events = Rc<RefCell<Vec<AudioPlayerEvent>>>;

struct Test<'a> {
    engine: FakeEngine,
    players: Vec<Entity<AudioPlayerState>>,
    events: Events,
    cx: &'a mut VisualTestContext,
}

fn open(cx: &mut TestAppContext, count: usize, engine: FakeEngine) -> Test<'_> {
    cx.update(crate::init);
    let events = Events::default();
    let (page, cx) = cx.add_window_view(|_, cx| {
        let players = (0..count)
            .map(|_| {
                let engine = Rc::new(engine.clone());
                let source = vec![0u8];
                cx.new(|cx| AudioPlayerState::with_engine(source, engine, cx))
            })
            .collect();
        Page { players }
    });
    let players = cx.update(|window, cx| {
        window.activate_window();
        page.read(cx).players.clone()
    });
    cx.update(|_, cx| {
        let events = events.clone();
        cx.subscribe(&players[0], move |_, event, _| {
            events.borrow_mut().push(*event)
        })
        .detach();
    });
    let mut test = Test {
        engine,
        players,
        events,
        cx,
    };
    test.settle();
    test
}

impl Test<'_> {
    fn settle(&mut self) {
        for _ in 0..3 {
            self.cx.update(|window, cx| window.draw(cx).clear(cx));
            self.cx.run_until_parked();
        }
    }

    fn tick(&mut self) {
        self.cx.executor().advance_clock(Duration::from_millis(60));
        self.settle();
    }

    fn read<R>(&mut self, read: impl FnOnce(&AudioPlayerState, &App) -> R) -> R {
        let player = self.players[0].clone();
        self.cx.update(|_, cx| read(player.read(cx), cx))
    }

    fn update(
        &mut self,
        ix: usize,
        update: impl FnOnce(&mut AudioPlayerState, &mut Window, &mut Context<AudioPlayerState>),
    ) {
        let player = self.players[ix].clone();
        self.cx.update(|window, cx| {
            player.update(cx, |player, cx| update(player, window, cx));
        });
        self.settle();
    }

    fn position(&mut self) -> f32 {
        self.read(|player, _| player.position().as_secs_f32())
    }

    /// The middle of the waveform of the first player.
    fn waveform(&mut self) -> gpui::Bounds<gpui::Pixels> {
        let slider = self.read(|player, _| player.seek_slider.clone()).unwrap();
        self.cx.update(|_, cx| slider.read(cx).bounds())
    }

    fn events(&self) -> Vec<AudioPlayerEvent> {
        std::mem::take(&mut *self.events.borrow_mut())
    }
}

fn secs(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds)
}

#[gpui::test]
fn it_plays_follows_the_sound_and_ends(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, FakeEngine::new());
    assert_eq!(test.engine.told(), ["summarize"]);
    assert_eq!(
        test.read(|player, _| player.loaded_summary().cloned()),
        Some(summary())
    );

    test.update(0, |player, _, cx| player.play(cx));
    assert_eq!(test.engine.told(), ["volume 1", "play"]);
    test.engine.now(PlaybackStatus::Playing(secs(3.)));
    test.tick();
    assert_eq!(test.position(), 3.);

    test.engine.now(PlaybackStatus::Ended);
    test.tick();
    assert_eq!(test.position(), 8.);
    assert!(!test.read(|player, _| player.is_playing()));
    assert_eq!(
        test.events(),
        [AudioPlayerEvent::Play, AudioPlayerEvent::End]
    );

    // Once more, from the start.
    test.update(0, |player, _, cx| player.play(cx));
    assert_eq!(test.engine.told(), ["seek 0", "play"]);
    assert_eq!(test.position(), 0.);
}

#[gpui::test]
fn a_lost_output_pauses_it(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, FakeEngine::new());
    test.update(0, |player, _, cx| player.play(cx));
    test.engine.now(PlaybackStatus::Paused(secs(2.)));
    test.tick();
    assert_eq!(test.position(), 2.);
    assert!(!test.read(|player, _| player.is_playing()));
    assert_eq!(
        test.events(),
        [AudioPlayerEvent::Play, AudioPlayerEvent::Pause]
    );
}

#[gpui::test]
fn pressing_the_waveform_goes_there(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, FakeEngine::new());
    test.update(0, |player, _, cx| player.play(cx));
    test.engine.told();
    let bounds = test.waveform();
    let at = |part: f32| point(bounds.left() + bounds.size.width * part, bounds.center().y);
    let none = Modifiers::default();
    test.cx
        .simulate_mouse_down(at(0.5), MouseButton::Left, none);
    test.settle();
    for part in [0.6, 0.75] {
        test.cx
            .simulate_mouse_move(at(part), MouseButton::Left, none);
    }
    // The sound goes on while the person drags, and the place shown follows.
    test.engine.now(PlaybackStatus::Playing(secs(1.)));
    test.tick();
    assert!((test.position() - 6.).abs() < 0.05, "{}", test.position());
    assert!(test.engine.told().is_empty());
    test.cx.simulate_mouse_up(at(0.75), MouseButton::Left, none);
    test.settle();
    let told = test.engine.told();
    assert_eq!(told.len(), 1);
    assert!(told[0].starts_with("seek 6") || told[0].starts_with("seek 5.9"));
}

#[gpui::test]
fn the_keyboard_seeks_and_plays(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, FakeEngine::new());
    let focus = test.read(|player, _| player.focus_handle.clone());
    test.cx.update(|window, cx| window.focus(&focus, cx));
    test.settle();
    for (key, position) in [
        ("right", 5.),
        ("right", 8.),
        ("left", 3.),
        ("down", 0.),
        ("up", 5.),
        ("end", 8.),
        ("home", 0.),
    ] {
        test.cx.simulate_keystrokes(key);
        test.settle();
        assert_eq!(test.position(), position, "{key}");
    }
    test.cx.simulate_keystrokes("space");
    test.settle();
    assert!(test.read(|player, _| player.is_playing()));
    test.cx.simulate_keystrokes("enter");
    test.settle();
    assert!(!test.read(|player, _| player.is_playing()));
}

#[gpui::test]
fn one_player_sounds_at_a_time(cx: &mut TestAppContext) {
    let mut test = open(cx, 2, FakeEngine::new());
    test.update(0, |player, _, cx| player.play(cx));
    test.update(1, |player, _, cx| player.play(cx));
    assert!(!test.read(|player, _| player.is_playing()));
    let second = test.players[1].clone();
    assert!(test.cx.update(|_, cx| second.read(cx).is_playing()));
}

#[gpui::test]
fn what_cannot_be_read_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let engine = FakeEngine::new();
    *engine.0.readable.borrow_mut() = false;
    let mut test = open(cx, 1, engine);
    assert!(matches!(
        test.read(|player, _| player.error().cloned()),
        Some(AudioError::Unreadable(_))
    ));
    // It is not read over and over.
    test.settle();
    assert_eq!(test.engine.told(), ["summarize"]);
    test.update(0, |player, _, cx| player.play(cx));
    assert!(!test.read(|player, _| player.is_playing()));

    *test.engine.0.readable.borrow_mut() = true;
    test.update(0, |player, _, cx| player.retry(cx));
    assert!(test.read(|player, _| player.error().is_none()));
    assert_eq!(test.read(|player, _| player.duration()), Some(secs(8.)));
}

#[gpui::test]
fn muting_keeps_the_volume(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, FakeEngine::new());
    test.update(0, |player, window, cx| {
        player.set_volume(0.4, window, cx);
        player.play(cx);
        player.toggle_muted(window, cx);
    });
    assert_eq!(test.read(|player, cx| player.volume(cx)), 0.);
    test.update(0, |player, window, cx| player.toggle_muted(window, cx));
    let volume = test.read(|player, cx| player.volume(cx));
    assert!((volume - 0.4).abs() < 1e-6);
    // Turned all the way down there is nothing to go back to.
    test.update(0, |player, window, cx| {
        player.set_volume(0., window, cx);
        player.toggle_muted(window, cx);
    });
    assert_eq!(test.read(|player, cx| player.volume(cx)), 1.);
}

#[gpui::test]
fn it_goes_on_after_its_window_closed(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, FakeEngine::new());
    test.update(0, |player, _, cx| player.play(cx));
    let (player, engine, events) = (
        test.players[0].clone(),
        test.engine.clone(),
        test.events.clone(),
    );
    test.cx.update(|window, _| window.remove_window());
    test.cx.run_until_parked();
    engine.now(PlaybackStatus::Ended);
    cx.executor().advance_clock(Duration::from_millis(60));
    cx.run_until_parked();
    assert!(!cx.update(|cx| player.read(cx).is_playing()));
    assert_eq!(events.borrow().last(), Some(&AudioPlayerEvent::End));
}

#[gpui::test]
fn a_failure_while_playing_is_reported(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, FakeEngine::new());
    test.update(0, |player, _, cx| player.play(cx));
    test.engine
        .now(PlaybackStatus::Failed(AudioError::NoOutput("gone".into())));
    test.tick();
    assert!(test.read(|player, _| player.error().is_some()));
    assert_eq!(
        test.events(),
        [AudioPlayerEvent::Play, AudioPlayerEvent::Pause]
    );
}
