// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc, time::Duration};

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, ParentElement as _, Pixels, Point, Render, RenderImage, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px,
};
use image::{Frame, RgbaImage};
use isonomic_ui_base::test_support::{ElementSnapshot, semantic_snapshots};

use super::{
    VideoEngine, VideoError, VideoFrame, VideoInfo, VideoPlayback, VideoPlayer, VideoPlayerEvent,
    VideoPlayerState, VideoSource, VideoStatus,
};

/// What the engine was told, and what it answers.
struct Fake {
    log: RefCell<Vec<String>>,
    status: RefCell<VideoStatus>,
    /// The next new picture.
    frame: RefCell<Option<VideoFrame>>,
    readable: RefCell<bool>,
    info: RefCell<Option<VideoInfo>>,
}

#[derive(Clone)]
struct FakeEngine(Rc<Fake>);

impl FakeEngine {
    fn new() -> Self {
        Self(Rc::new(Fake {
            log: Default::default(),
            status: RefCell::new(VideoStatus::Paused(Duration::ZERO)),
            frame: RefCell::new(Some(picture())),
            readable: RefCell::new(true),
            info: RefCell::new(Some(info())),
        }))
    }

    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.log.borrow_mut())
    }

    fn now(&self, status: VideoStatus) {
        *self.0.status.borrow_mut() = status;
    }
}

impl VideoEngine for FakeEngine {
    fn open(&self, _: &VideoSource, _: &App) -> Result<Box<dyn VideoPlayback>, VideoError> {
        self.0.log.borrow_mut().push("open".into());
        match *self.0.readable.borrow() {
            true => Ok(Box::new(FakePlayback(self.0.clone()))),
            false => Err(VideoError::Unreadable("broken".into())),
        }
    }
}

struct FakePlayback(Rc<Fake>);

impl FakePlayback {
    fn log(&self, what: String) {
        self.0.log.borrow_mut().push(what);
    }
}

impl VideoPlayback for FakePlayback {
    fn info(&self) -> Option<VideoInfo> {
        *self.0.info.borrow()
    }

    fn play(&mut self) {
        self.log("play".into());
        let mut status = self.0.status.borrow_mut();
        let at = match &*status {
            VideoStatus::Paused(at) | VideoStatus::Playing(at) => *at,
            _ => Duration::ZERO,
        };
        *status = VideoStatus::Playing(at);
    }

    fn pause(&mut self) {
        self.log("pause".into());
    }

    fn seek(&mut self, position: Duration) {
        self.log(format!("seek {}", position.as_secs_f32().round()));
        *self.0.status.borrow_mut() = VideoStatus::Playing(position);
    }

    fn set_volume(&mut self, volume: f32) {
        self.log(format!("volume {volume}"));
    }

    fn status(&mut self) -> VideoStatus {
        self.0.status.borrow().clone()
    }

    fn frame(&mut self) -> Option<VideoFrame> {
        self.0.frame.borrow_mut().take()
    }
}

fn info() -> VideoInfo {
    VideoInfo {
        duration: secs(8.),
        ratio: 2.,
    }
}

fn image() -> Arc<RenderImage> {
    Arc::new(RenderImage::new([Frame::new(RgbaImage::new(4, 2))]))
}

fn picture() -> VideoFrame {
    VideoFrame::Image(image())
}

fn secs(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds)
}

struct Page {
    players: Vec<Entity<VideoPlayerState>>,
    still: bool,
    shown: bool,
    /// How far above the top of the page the players are.
    scrolled: f32,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (still, shown) = (self.still, self.shown);
        div()
            .relative()
            .top(px(-self.scrolled))
            .w(px(600.))
            .children(self.players.iter().filter(|_| shown).map(|player| {
                let player = VideoPlayer::new(player).loop_button();
                match still {
                    true => player.poster(image()),
                    false => player,
                }
            }))
    }
}

struct Test<'a> {
    engine: FakeEngine,
    page: Entity<Page>,
    players: Vec<Entity<VideoPlayerState>>,
    events: Rc<RefCell<Vec<VideoPlayerEvent>>>,
    cx: &'a mut VisualTestContext,
}

fn open(cx: &mut TestAppContext, count: usize, still: bool, engine: FakeEngine) -> Test<'_> {
    cx.update(crate::init);
    let (page, cx) = cx.add_window_view(|_, cx| {
        let players = (0..count)
            .map(|_| {
                let engine = Rc::new(engine.clone());
                cx.new(|cx| {
                    let state = VideoPlayerState::with_engine(Path::new("a.mp4"), engine, cx);
                    match still {
                        true => state.info(info(), cx),
                        false => state,
                    }
                })
            })
            .collect();
        Page {
            players,
            still,
            shown: true,
            scrolled: 0.,
        }
    });
    let players = cx.update(|window, cx| {
        window.activate_window();
        page.read(cx).players.clone()
    });
    let events = Rc::<RefCell<Vec<_>>>::default();
    cx.update(|_, cx| {
        let events = events.clone();
        cx.subscribe(&players[0], move |_, event, _| {
            events.borrow_mut().push(*event)
        })
        .detach();
    });
    let mut test = Test {
        engine,
        page,
        players,
        events,
        cx,
    };
    test.settle();
    test
}

impl Test<'_> {
    /// Draws a few frames, each as the screen would ask for it.
    fn settle(&mut self) {
        for _ in 0..3 {
            self.cx.update(|window, cx| {
                let id = window.window_handle().window_id();
                for player in &self.players {
                    player.update(cx, |player, cx| player.follow(id, cx));
                }
            });
            self.cx.update(|window, cx| window.draw(cx).clear(cx));
            self.cx.run_until_parked();
        }
    }

    fn tick(&mut self) {
        self.cx.executor().advance_clock(Duration::from_millis(60));
        self.settle();
    }

    fn read<R>(&mut self, read: impl FnOnce(&VideoPlayerState) -> R) -> R {
        let player = self.players[0].clone();
        self.cx.update(|_, cx| read(player.read(cx)))
    }

    fn update(
        &mut self,
        ix: usize,
        update: impl FnOnce(&mut VideoPlayerState, &mut Context<VideoPlayerState>),
    ) {
        let player = self.players[ix].clone();
        self.cx.update(|_, cx| player.update(cx, update));
        self.settle();
    }

    fn position(&mut self) -> f32 {
        self.read(|player| player.position().as_secs_f32())
    }

    fn is_playing(&mut self) -> bool {
        self.read(|player| player.is_playing())
    }

    fn events(&self) -> Vec<VideoPlayerEvent> {
        std::mem::take(&mut *self.events.borrow_mut())
    }

    fn find(&mut self, label: &str) -> Vec<ElementSnapshot> {
        self.cx.update(|window, _| {
            semantic_snapshots(window)
                .into_iter()
                .filter(|it| it.label() == Some(label))
                .collect()
        })
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.settle();
        self.cx.simulate_click(at, Modifiers::default());
        self.settle();
    }

    fn click_on(&mut self, label: &str) {
        let button = self.find(label).pop().expect(label);
        self.click(button.bounds().center());
    }

    fn key(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(KeyUpEvent { keystroke });
        self.settle();
    }
}

/// A place on the picture away from the controls.
const PICTURE: Point<Pixels> = Point {
    x: px(300.),
    y: px(60.),
};

#[gpui::test]
fn it_shows_its_first_picture_and_never_plays_by_itself(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.tick();
    assert_eq!(test.engine.told(), ["open", "volume 1"]);
    assert!(!test.is_playing());
    assert!(test.read(|player| player.frame().is_some()));
    assert_eq!(test.read(|player| player.loaded_info()), Some(info()));
    // Only the button on the picture shows, and the player has its shape.
    assert_eq!(test.find("Play").len(), 1);
    assert!(test.find("Mute").is_empty());
    let size = test.find("Video player").remove(0).bounds().size;
    assert_eq!((size.width, size.height), (px(600.), px(300.)));
}

#[gpui::test]
fn a_known_video_with_a_still_opens_only_to_play(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, true, FakeEngine::new());
    test.tick();
    assert!(test.engine.told().is_empty());
    test.click(PICTURE);
    assert_eq!(test.engine.told(), ["open", "volume 1", "play"]);
    assert!(test.is_playing());
}

#[gpui::test]
fn it_plays_follows_the_video_and_ends(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.engine.told();
    test.click(PICTURE);
    assert_eq!(test.engine.told(), ["play"]);
    let next = image();
    *test.engine.0.frame.borrow_mut() = Some(VideoFrame::Image(next.clone()));
    test.engine.now(VideoStatus::Playing(secs(3.)));
    test.tick();
    assert_eq!(test.position(), 3.);
    assert!(test.read(
        |player| matches!(player.frame(), Some(VideoFrame::Image(it)) if Arc::ptr_eq(it, &next))
    ));

    test.engine.now(VideoStatus::Ended);
    test.tick();
    assert_eq!(test.position(), 8.);
    assert!(!test.is_playing());
    assert_eq!(
        test.events(),
        [VideoPlayerEvent::Play, VideoPlayerEvent::End]
    );

    // Once more, from the start.
    test.click(PICTURE);
    assert_eq!(test.engine.told(), ["seek 0", "play"]);
    assert_eq!(test.position(), 0.);
}

#[gpui::test]
fn a_looping_video_starts_over(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.click(PICTURE);
    test.click_on("Repeat");
    assert!(test.read(|player| player.is_looping()));
    test.engine.told();
    test.engine.now(VideoStatus::Ended);
    test.tick();
    assert!(test.is_playing());
    assert_eq!(test.engine.told(), ["seek 0", "play"]);
    assert_eq!(test.events(), [VideoPlayerEvent::Play]);
}

#[gpui::test]
fn dragging_the_line_moves_the_picture(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.click(PICTURE);
    test.engine.told();
    test.events();
    let slider = test.read(|player| player.seek_slider.clone()).unwrap();
    let bounds = test.cx.update(|_, cx| slider.read(cx).bounds());
    let at = |part: f32| point(bounds.left() + bounds.size.width * part, bounds.center().y);
    let none = Modifiers::default();
    test.cx
        .simulate_mouse_down(at(0.25), MouseButton::Left, none);
    for part in [0.4, 0.5] {
        test.cx
            .simulate_mouse_move(at(part), MouseButton::Left, none);
    }
    test.tick();
    assert_eq!(test.engine.told(), ["pause", "seek 2", "seek 4"]);
    assert!(test.is_playing());
    assert!(test.events().is_empty());

    test.cx.simulate_mouse_up(at(0.5), MouseButton::Left, none);
    test.settle();
    assert_eq!(test.engine.told(), ["seek 4", "play"]);
    assert!(matches!(test.events()[..], [VideoPlayerEvent::Seek(_)]));
}

#[gpui::test]
fn the_keyboard_plays_and_seeks(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.cx.update(|window, cx| window.focus_next(cx));
    test.settle();
    // The first press moves the focus on to the time line.
    test.key("space");
    assert!(test.is_playing());
    test.key("space");
    assert!(!test.is_playing());
    for (key, position) in [
        ("right", 5.),
        ("right", 8.),
        ("left", 3.),
        ("down", 0.),
        ("up", 5.),
        ("end", 8.),
        ("home", 0.),
    ] {
        test.key(key);
        assert_eq!(test.position(), position, "{key}");
    }
    test.key("up");
    let line = test
        .cx
        .update(|window, _| semantic_snapshots(window))
        .into_iter()
        .find(|it| it.value().is_some())
        .unwrap();
    assert_eq!(line.value(), Some("5 of 8 seconds"));
    assert_eq!(line.focused(), Some(true));
}

#[gpui::test]
fn the_controls_hide_while_it_plays_and_the_pointer_rests(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.click(PICTURE);
    let pointed = |test: &mut Test| {
        let player = test.players[0].clone();
        test.cx.update(|_, cx| player.read(cx).is_pointed(cx))
    };
    assert!(pointed(&mut test));
    for _ in 0..50 {
        test.tick();
    }
    assert!(!pointed(&mut test));
    // They stay as long as the pointer is on them.
    let mute = test.find("Mute").remove(0).bounds().center();
    test.cx
        .simulate_mouse_move(mute, None, Modifiers::default());
    for _ in 0..50 {
        test.tick();
    }
    assert!(pointed(&mut test));
}

#[gpui::test]
fn one_player_plays_at_a_time(cx: &mut TestAppContext) {
    let mut test = open(cx, 2, false, FakeEngine::new());
    test.update(0, |player, cx| player.play(cx));
    test.update(1, |player, cx| player.play(cx));
    assert!(!test.is_playing());
    let second = test.players[1].clone();
    assert!(test.cx.update(|_, cx| second.read(cx).is_playing()));
}

#[gpui::test]
fn it_pauses_when_it_is_not_shown_any_more(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.click(PICTURE);
    test.page.clone().update(test.cx, |page, cx| {
        page.shown = false;
        cx.notify();
    });
    for _ in 0..12 {
        test.settle();
    }
    assert!(!test.is_playing());
    assert_eq!(test.events().last(), Some(&VideoPlayerEvent::Pause));
}

#[gpui::test]
fn it_pauses_when_it_is_scrolled_away(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.click(PICTURE);
    test.page.clone().update(test.cx, |page, cx| {
        page.scrolled = 400.;
        cx.notify();
    });
    for _ in 0..12 {
        test.settle();
    }
    assert!(!test.is_playing());
}

#[gpui::test]
fn it_pauses_when_no_window_comes_to_show_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let engine = Rc::new(FakeEngine::new());
    let player = cx.new(|cx| VideoPlayerState::with_engine(Path::new("a.mp4"), engine.clone(), cx));
    player.update(cx, |player, cx| player.play(cx));
    for _ in 0..30 {
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
    }
    assert!(!player.read_with(cx, |player, _| player.is_playing()));
}

#[gpui::test]
fn a_slow_video_still_shows_its_first_picture(cx: &mut TestAppContext) {
    let engine = FakeEngine::new();
    engine.0.info.take();
    let first = engine.0.frame.take();
    let mut test = open(cx, 1, false, engine);
    for _ in 0..200 {
        test.settle();
    }
    assert!(test.read(|player| player.frame().is_none()));
    *test.engine.0.info.borrow_mut() = Some(info());
    *test.engine.0.frame.borrow_mut() = first;
    test.settle();
    assert!(test.read(|player| player.frame().is_some()));
    assert_eq!(test.read(|player| player.loaded_info()), Some(info()));
}

#[gpui::test]
fn it_starts_over_from_an_end_that_is_no_round_number(cx: &mut TestAppContext) {
    let engine = FakeEngine::new();
    let duration = Duration::from_millis(7100);
    *engine.0.info.borrow_mut() = Some(VideoInfo { duration, ..info() });
    let mut test = open(cx, 1, false, engine);
    let focus = test.read(|player| player.focus_handle.clone());
    test.cx.update(|window, cx| window.focus(&focus, cx));
    test.settle();
    test.key("space");
    test.key("space");
    test.key("end");
    assert_eq!(test.read(|player| player.position()), duration);
    test.engine.told();
    test.key("space");
    assert_eq!(test.engine.told(), ["seek 0", "play"]);
}

#[gpui::test]
fn it_pauses_when_its_window_closes(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.click(PICTURE);
    let player = test.players[0].clone();
    test.cx.update(|window, _| window.remove_window());
    test.cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(60));
    cx.run_until_parked();
    assert!(!cx.update(|cx| player.read(cx).is_playing()));
}

#[gpui::test]
fn what_cannot_be_read_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let engine = FakeEngine::new();
    *engine.0.readable.borrow_mut() = false;
    let mut test = open(cx, 1, false, engine);
    assert_eq!(test.find("This video can't be played").len(), 1);
    // It is not opened over and over.
    test.settle();
    assert_eq!(test.engine.told(), ["open"]);

    *test.engine.0.readable.borrow_mut() = true;
    test.click_on("Try again");
    assert!(test.read(|player| player.error().is_none()));
    assert_eq!(test.read(|player| player.duration()), Some(secs(8.)));
}

#[gpui::test]
fn a_failure_while_playing_is_reported(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.click(PICTURE);
    test.engine
        .now(VideoStatus::Failed(VideoError::Unreadable("cut".into())));
    test.tick();
    assert!(test.read(|player| player.error().is_some()));
    assert_eq!(
        test.events(),
        [VideoPlayerEvent::Play, VideoPlayerEvent::Pause]
    );
}

#[gpui::test]
fn muting_keeps_the_volume(cx: &mut TestAppContext) {
    let mut test = open(cx, 1, false, FakeEngine::new());
    test.update(0, |player, cx| player.set_volume(0.4, cx));
    test.click(PICTURE);
    test.click_on("Mute");
    assert_eq!(test.read(|player| player.volume()), 0.);
    test.click_on("Unmute");
    assert_eq!(test.read(|player| player.volume()), 0.4);
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn without_an_engine_it_shows_the_still_and_says_so(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (page, cx) = cx.add_window_view(|_, cx| Page {
        players: vec![cx.new(|cx| VideoPlayerState::new(Path::new("a.mp4"), cx))],
        still: true,
        shown: true,
        scrolled: 0.,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let labels: Vec<_> = cx.update(|window, _| {
        semantic_snapshots(window)
            .iter()
            .filter_map(|it| it.label().map(str::to_string))
            .collect()
    });
    assert!(labels.contains(&"This video can't be played".to_string()));
    assert!(!labels.contains(&"Try again".to_string()));
    let player = page.read_with(cx, |page, _| page.players[0].clone());
    player.update(cx, |player, cx| player.play(cx));
    assert!(!player.read_with(cx, |player, _| player.is_playing()));
}
