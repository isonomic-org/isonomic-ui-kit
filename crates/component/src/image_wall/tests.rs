// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    Context, Entity, InteractiveElement as _, IntoElement, KeyUpEvent, Keystroke,
    ParentElement as _, Render, RenderImage, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point,
    prelude::FluentBuilder as _, px,
};
use image::{Frame, RgbaImage};

use super::{ImageWall, ImageWallItem};

/// A wall in a container 400 by 300 that scrolls, and what happened to it.
struct Page {
    items: Rc<[ImageWallItem]>,
    scroll_handle: ScrollHandle,
    built: Rc<RefCell<Vec<usize>>>,
    clicked: Rc<RefCell<Vec<usize>>>,
    draws: usize,
    away: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.draws += 1;
        self.built.borrow_mut().clear();
        let clicked = self.clicked.clone();
        div()
            .id("page")
            .w(px(400.))
            .h(px(300.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .when(!self.away, |this| {
                this.child(
                    ImageWall::new("wall")
                        .items(self.items.clone())
                        .row_height(px(100.))
                        .track_scroll(&self.scroll_handle)
                        .on_click(move |ix, _, _| clicked.borrow_mut().push(*ix)),
                )
            })
    }
}

fn open(
    cx: &mut TestAppContext,
    items: impl FnOnce(&Rc<RefCell<Vec<usize>>>) -> Vec<ImageWallItem>,
) -> (Entity<Page>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (page, cx) = cx.add_window_view(|_, _| {
        let built = Rc::new(RefCell::new(Vec::new()));
        Page {
            items: items(&built).into(),
            scroll_handle: ScrollHandle::new(),
            built,
            clicked: Rc::default(),
            draws: 0,
            away: false,
        }
    });
    settle(cx);
    (page, cx)
}

/// `count` tiles half as wide again as they are high, which note being built.
fn tiles(count: usize) -> impl FnOnce(&Rc<RefCell<Vec<usize>>>) -> Vec<ImageWallItem> {
    move |built| {
        (0..count)
            .map(|ix| {
                let built = built.clone();
                ImageWallItem::element(1.5, format!("Tile {ix}"), move |_, _| {
                    built.borrow_mut().push(ix);
                    div()
                })
            })
            .collect()
    }
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
}

/// Presses keys, letting go of each before the next.
fn press(keys: &'static str, cx: &mut VisualTestContext) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyUpEvent { keystroke });
        settle(cx);
    }
}

fn built(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<usize> {
    settle(cx);
    page.read_with(cx, |page, _| page.built.borrow().clone())
}

#[gpui::test]
fn only_tiles_near_the_part_that_shows_are_built(cx: &mut TestAppContext) {
    let (page, cx) = open(cx, tiles(3000));
    let first = built(&page, cx);
    assert_eq!(first[0], 0);
    assert!(first.len() < 30, "{} built", first.len());

    let handle = page.read_with(cx, |page, _| page.scroll_handle.clone());
    handle.set_offset(point(px(0.), px(-20_000.)));
    page.update(cx, |_, cx| cx.notify());
    let later = built(&page, cx);
    // The tile that has the tab stop stays, along with its row.
    let far: Vec<usize> = later.iter().copied().filter(|ix| *ix > 10).collect();
    assert!(!far.is_empty() && far.len() < 30, "{later:?}");
    assert!(far[0] > 300, "{later:?}");
}

#[gpui::test]
fn it_comes_to_rest(cx: &mut TestAppContext) {
    let (page, cx) = open(cx, tiles(50));
    let draws = page.read_with(cx, |page, _| page.draws);
    cx.run_until_parked();
    assert_eq!(page.read_with(cx, |page, _| page.draws), draws);
}

#[gpui::test]
fn the_wall_is_one_tab_stop_and_the_arrows_move_in_it(cx: &mut TestAppContext) {
    // Three tiles to a row.
    let (page, cx) = open(cx, tiles(60));
    let clicked_by = |keys: &'static str, cx: &mut VisualTestContext| {
        press(keys, cx);
        settle(cx);
        let clicked = page.read_with(cx, |page, _| page.clicked.clone());
        clicked.take()
    };
    cx.update(|window, cx| window.focus_next(cx));
    settle(cx);
    assert_eq!(clicked_by("enter", cx), [0]);
    assert_eq!(clicked_by("right enter", cx), [1]);
    assert_eq!(clicked_by("down enter", cx), [4]);
    assert_eq!(clicked_by("up left space", cx), [0]);
    // There is nothing before the first.
    assert_eq!(clicked_by("left up enter", cx), [0]);

    let handle = page.read_with(cx, |page, _| page.scroll_handle.clone());
    assert_eq!(clicked_by("end enter", cx), [59]);
    assert!((handle.offset().y + handle.max_offset().y).abs() < px(1.));
    assert_eq!(clicked_by("home enter", cx), [0]);
    assert_eq!(handle.offset().y, px(0.));
}

#[gpui::test]
fn a_pressed_tile_reports_itself_and_takes_the_keyboard(cx: &mut TestAppContext) {
    let (page, cx) = open(cx, tiles(6));
    let clicked = page.read_with(cx, |page, _| page.clicked.clone());
    cx.simulate_click(point(px(200.), px(150.)), Default::default());
    assert_eq!(clicked.take(), [4]);
    settle(cx);
    press("left enter", cx);
    assert_eq!(clicked.take(), [3]);
}

#[gpui::test]
fn a_picture_gives_its_tile_its_shape(cx: &mut TestAppContext) {
    let picture = |width, height| {
        let frame = Frame::new(RgbaImage::new(width, height));
        ImageWallItem::image(Arc::new(RenderImage::new([frame])), "A picture")
    };
    let (page, cx) = open(cx, |_| vec![picture(300, 100), picture(50, 100)]);
    let clicked = page.read_with(cx, |page, _| page.clicked.clone());
    // The first is six times as wide as the second.
    cx.simulate_click(point(px(290.), px(50.)), Default::default());
    cx.simulate_click(point(px(330.), px(50.)), Default::default());
    assert_eq!(clicked.take(), [0, 1]);
}

#[gpui::test]
fn an_empty_wall_and_one_with_broken_pictures_draw(cx: &mut TestAppContext) {
    let (page, cx) = open(cx, |_| Vec::new());
    cx.simulate_keystrokes("tab right enter");
    page.update(cx, |page, cx| {
        page.items = vec![
            ImageWallItem::image("missing.png", "Missing"),
            ImageWallItem::image("missing.png", "Missing too").dimensions(0., 0.),
            ImageWallItem::image("other.png", "Other").dimensions(3., f32::NAN),
        ]
        .into();
        cx.notify();
    });
    settle(cx);
    let clicked = page.read_with(cx, |page, _| page.clicked.clone());
    cx.simulate_click(point(px(20.), px(20.)), Default::default());
    assert_eq!(clicked.take(), [0]);
}

#[gpui::test]
fn a_wall_that_cannot_be_pressed_still_shows_its_tiles(cx: &mut TestAppContext) {
    struct Still(Rc<[ImageWallItem]>);
    impl Render for Still {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(400.))
                .child(ImageWall::new("wall").items(self.0.clone()))
        }
    }

    cx.update(crate::init);
    let shown = Rc::new(std::cell::Cell::new(false));
    let (_, cx) = cx.add_window_view(|_, _| {
        let shown = shown.clone();
        let tile = ImageWallItem::element(1., "A tile", move |_, _| {
            let shown = shown.clone();
            gpui::canvas(move |_, _, _| shown.set(true), |_, _, _, _| {})
        });
        Still([tile].into())
    });
    settle(cx);
    assert!(shown.get());
}

#[gpui::test]
fn a_wall_that_comes_back_is_where_it_was(cx: &mut TestAppContext) {
    let (page, cx) = open(cx, tiles(300));
    let handle = page.read_with(cx, |page, _| page.scroll_handle.clone());
    let place = point(px(0.), px(-2_000.));
    handle.set_offset(place);
    page.update(cx, |_, cx| cx.notify());
    settle(cx);

    // The page that takes its place does not scroll, so has its own handle.
    page.update(cx, |page, cx| {
        page.away = true;
        page.scroll_handle = ScrollHandle::new();
        cx.notify();
    });
    settle(cx);
    page.update(cx, |page, cx| {
        page.away = false;
        page.scroll_handle = handle.clone();
        cx.notify();
    });
    settle(cx);
    assert_eq!(handle.offset(), place);
}

#[gpui::test]
fn tab_brings_the_tile_it_goes_to_into_view(cx: &mut TestAppContext) {
    let (page, cx) = open(cx, tiles(300));
    let handle = page.read_with(cx, |page, _| page.scroll_handle.clone());
    handle.set_offset(point(px(0.), px(-2_000.)));
    page.update(cx, |_, cx| cx.notify());
    settle(cx);
    cx.update(|window, _| window.activate_window());
    cx.simulate_keystrokes("a");
    cx.update(|window, cx| window.focus_next(cx));
    settle(cx);
    assert_eq!(handle.offset().y, px(0.));

    // Coming back to the window is not coming to the wall.
    let place = point(px(0.), px(-2_000.));
    handle.set_offset(place);
    page.update(cx, |_, cx| cx.notify());
    settle(cx);
    cx.deactivate_window();
    settle(cx);
    cx.update(|window, _| window.activate_window());
    settle(cx);
    assert_eq!(handle.offset(), place);
}

#[gpui::test]
fn the_last_row_can_be_reached_at_any_width(cx: &mut TestAppContext) {
    struct Padded(Rc<[ImageWallItem]>, ScrollHandle);
    impl Render for Padded {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("page")
                .w(px(500.5))
                .h(px(300.))
                .overflow_y_scroll()
                .track_scroll(&self.1)
                .child(ImageWall::new("wall").items(self.0.clone()).p_4())
        }
    }

    cx.update(crate::init);
    let end = Rc::new(std::cell::Cell::new(px(0.)));
    let handle = ScrollHandle::new();
    let (view, cx) = cx.add_window_view(|_, _| {
        let tile = |ix: usize| {
            let end = end.clone();
            ImageWallItem::element(1.37, "A tile", move |_, _| {
                let end = end.clone();
                let last = ix == 1_999;
                gpui::canvas(
                    move |bounds, _, _| {
                        if last {
                            end.set(bounds.bottom());
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_full()
            })
        };
        Padded((0..2_000).map(tile).collect(), handle.clone())
    });
    settle(cx);
    handle.set_offset(point(px(0.), -handle.max_offset().y));
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
    // At the very end, only the padding is below the last tile.
    assert!(
        (end.get() - px(300. - 16.)).abs() < px(2.),
        "{:?}",
        end.get()
    );
}

#[test]
fn an_odd_row_height_is_put_right() {
    let wall = |height: f32| ImageWall::new("wall").row_height(px(height)).row_height;
    assert_eq!(wall(f32::NAN), wall(200.));
    assert_eq!(wall(f32::INFINITY), wall(200.));
    assert_eq!(wall(-4.), px(1.));
}
