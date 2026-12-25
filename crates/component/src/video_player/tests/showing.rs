// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a video goes on while a window shows it, and only then.

use gpui::{AnyView, StyleRefinement};

use super::*;

/// Keeps what it drew until something in it changes, as a dock panel does.
struct Panel(Entity<VideoPlayerState>);

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        VideoPlayer::new(&self.0)
    }
}

struct Dock(Entity<Panel>);

impl Render for Dock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let style = StyleRefinement::default().w(px(600.)).h(px(300.));
        div().child(AnyView::from(self.0.clone()).cached(style))
    }
}

#[gpui::test]
fn it_plays_on_in_a_view_that_keeps_what_it_drew(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let engine = Rc::new(FakeEngine::new());
    let player = cx.new(|cx| VideoPlayerState::with_engine(Path::new("a.mp4"), engine, cx));
    let shown = player.clone();
    let (_, cx) = cx.add_window_view(|_, cx| Dock(cx.new(|_| Panel(shown))));
    for frame in 0..90 {
        cx.update(|window, cx| {
            let id = window.window_handle().window_id();
            player.update(cx, |player, cx| {
                player.follow(id, cx);
                if frame == 3 {
                    player.play(cx);
                }
            });
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    assert!(cx.update(|_, cx| player.read(cx).is_playing()));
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
