// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    Context, Div, ImageSource, IntoElement, Modifiers, MouseButton, ParentElement as _, Render,
    RenderImage, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};
use image::{Frame, RgbaImage};

use super::{ImageCompare, view::part_for_test};

type Moves = Rc<RefCell<Vec<f32>>>;

struct Page(Box<dyn Fn() -> ImageCompare>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let page: Div = div().w(px(400.));
        page.child((self.0)())
    }
}

fn picture(width: u32, height: u32) -> ImageSource {
    Arc::new(RenderImage::new([Frame::new(RgbaImage::new(
        width, height,
    ))]))
    .into()
}

fn open(
    cx: &mut TestAppContext,
    compare: impl Fn() -> ImageCompare + 'static,
) -> (Moves, &mut VisualTestContext) {
    cx.update(crate::init);
    let moves = Moves::default();
    let (_, cx) = cx.add_window_view(|_, _| {
        let moves = moves.clone();
        Page(Box::new(move || {
            let moves = moves.clone();
            compare().on_change(move |position, _, _| moves.borrow_mut().push(*position))
        }))
    });
    settle(cx);
    (moves, cx)
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
}

fn pair() -> ImageCompare {
    pair_named("compare")
}

fn pair_named(id: &'static str) -> ImageCompare {
    ImageCompare::new(
        id,
        (picture(200, 100), "Rough"),
        (picture(400, 200), "Finished"),
    )
    .labels("Before", "After")
}

#[gpui::test]
fn pressing_and_dragging_move_the_line(cx: &mut TestAppContext) {
    let (moves, cx) = open(cx, pair);
    // The frame takes the first picture's shape: 400 by 200.
    cx.simulate_click(point(px(100.), px(190.)), Modifiers::default());
    assert_eq!(moves.take(), [0.25]);
    cx.simulate_click(point(px(100.), px(210.)), Modifiers::default());
    assert_eq!(moves.take(), Vec::<f32>::new());

    let left = Some(MouseButton::Left);
    cx.simulate_mouse_down(
        point(px(100.), px(50.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(point(px(200.), px(50.)), left, Modifiers::default());
    cx.simulate_mouse_move(point(px(900.), px(50.)), left, Modifiers::default());
    cx.simulate_mouse_up(
        point(px(900.), px(50.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(moves.borrow().last(), Some(&1.));
}

#[gpui::test]
fn the_keys_move_the_line(cx: &mut TestAppContext) {
    let (moves, cx) = open(cx, || pair().default_position(0.3));
    cx.update(|window, cx| window.focus_next(cx));
    settle(cx);
    cx.simulate_keystrokes("right pageup left home end");
    let hundredths: Vec<i32> = moves
        .take()
        .into_iter()
        .map(|position| (position * 100.).round() as i32)
        .collect();
    assert_eq!(hundredths, [31, 41, 40, 0, 100]);
}

#[gpui::test]
fn pictures_that_cannot_be_opened_and_odd_numbers_draw(cx: &mut TestAppContext) {
    let (moves, cx) = open(cx, || {
        ImageCompare::new("compare", ("missing.png", "A"), (picture(0, 0), "B"))
            .ratio(f32::NAN)
            .default_position(f32::INFINITY)
    });
    // Without a shape to go by, the frame is square.
    cx.simulate_click(point(px(200.), px(390.)), Modifiers::default());
    assert_eq!(moves.take(), [0.5]);
}

#[test]
fn the_pictures_meet_at_the_line_and_swap_sides_right_to_left() {
    assert_eq!(part_for_test(true, 0.25, false), (10., 60.));
    assert_eq!(part_for_test(false, 0.25, false), (60., 210.));
    assert_eq!(part_for_test(true, 0.25, true), (160., 210.));
    assert_eq!(part_for_test(false, 0.25, true), (10., 160.));
    assert_eq!(part_for_test(true, 0., false), (10., 10.));
    assert_eq!(part_for_test(false, 1., false), (210., 210.));
}

/// The size of `page` around a comparison.
fn place_in(cx: &mut TestAppContext, page: fn(ImageCompare) -> Div) -> gpui::Size<gpui::Pixels> {
    struct Around(
        fn(ImageCompare) -> Div,
        Rc<std::cell::Cell<gpui::Size<gpui::Pixels>>>,
    );
    impl Render for Around {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use isonomic_ui_base::ElementExt as _;
            let seen = self.1.clone();
            let page = (self.0)(pair());
            // The window stretches its root, so the page is inside one.
            div().child(page.on_prepaint(move |bounds, _, _| seen.set(bounds.size)))
        }
    }
    cx.update(crate::init);
    let seen = Rc::new(std::cell::Cell::default());
    let (_, cx) = cx.add_window_view(|_, _| Around(page, seen.clone()));
    settle(cx);
    seen.get()
}

#[gpui::test]
fn it_keeps_its_shape_in_rows_and_columns(cx: &mut TestAppContext) {
    let in_a_row = place_in(cx, |compare| {
        div()
            .w(px(400.))
            .flex()
            .child(compare)
            .child(pair_named("other"))
    });
    assert_eq!(in_a_row, gpui::size(px(400.), px(100.)));
    let tall = place_in(cx, |compare| div().w(px(400.)).child(compare.h(px(120.))));
    assert_eq!(tall, gpui::size(px(400.), px(120.)));
    // A height that depends on a page without one gives way to the shape.
    let full = place_in(cx, |compare| div().w(px(400.)).child(compare.size_full()));
    assert_eq!(full, gpui::size(px(400.), px(200.)));
}

#[gpui::test]
fn a_column_without_room_does_not_squash_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let moves = Moves::default();
    struct Column(Moves);
    impl Render for Column {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let moves = self.0.clone();
            div()
                .w(px(400.))
                .h(px(100.))
                .flex()
                .flex_col()
                .child(pair().on_change(move |position, _, _| moves.borrow_mut().push(*position)))
                .child(div().h(px(600.)).flex_none())
        }
    }
    let (_, cx) = cx.add_window_view(|_, _| Column(moves.clone()));
    settle(cx);
    cx.simulate_click(point(px(100.), px(190.)), Modifiers::default());
    assert_eq!(moves.take(), [0.25]);
}

/// Where a press 100 in from the side and `y` down moves the line, if at all.
fn press_at(y: f32, cx: &mut TestAppContext, page: fn(ImageCompare) -> Div) -> Option<f32> {
    struct Around(fn(ImageCompare) -> Div, Moves);
    impl Render for Around {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let moves = self.1.clone();
            let compare =
                pair().on_change(move |position, _, _| moves.borrow_mut().push(*position));
            div().child((self.0)(compare))
        }
    }
    cx.update(crate::init);
    let moves = Moves::default();
    let (_, cx) = cx.add_window_view(|_, _| Around(page, moves.clone()));
    settle(cx);
    cx.simulate_click(point(px(100.), px(y)), Modifiers::default());
    moves.take().last().copied()
}

#[gpui::test]
fn heights_and_limits_hold_for_everything_in_it(cx: &mut TestAppContext) {
    // Each page is 400 wide, where the shape alone makes it 200 high.
    let pages: [(fn(ImageCompare) -> Div, f32); 7] = [
        (|it| div().w(px(400.)).child(it), 200.),
        (|it| div().w(px(400.)).child(it.max_h(px(120.))), 120.),
        (
            |it| div().w(px(400.)).h(px(100.)).child(it.max_h_full()),
            100.,
        ),
        (
            |it| {
                div()
                    .w(px(400.))
                    .h(px(400.))
                    .child(it.h_full().max_h(gpui::relative(0.5)))
            },
            200.,
        ),
        (|it| div().w(px(400.)).child(it.min_h(px(260.))), 260.),
        (
            |it| div().w(px(400.)).h(px(300.)).child(it.size_full()),
            300.,
        ),
        (|it| div().w(px(400.)).child(it.size_full()), 200.),
    ];
    for (ix, (page, height)) in pages.into_iter().enumerate() {
        assert_eq!(press_at(height - 5., cx, page), Some(0.25), "page {ix}");
        assert_eq!(press_at(height + 5., cx, page), None, "page {ix}");
    }
}
