// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use gpui::{
    AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, ParentElement as _, Pixels, Render, RenderImage, ScrollDelta, ScrollEvent,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use image::{Frame, RgbaImage};

use super::{ImageViewer, ImageViewerState, ViewerImage};

struct Viewer(Entity<ImageViewerState>);

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.))
            .h(px(344.))
            .child(ImageViewer::new(&self.0))
    }
}

fn picture(width: u32, height: u32) -> ViewerImage {
    let frame = Frame::new(RgbaImage::new(width, height));
    ViewerImage::new(Arc::new(RenderImage::new([frame])), "A picture")
}

/// A viewer 400 by 300 on two pictures, 1600 by 1200 and 100 by 100 pixels.
fn open(cx: &mut TestAppContext) -> (Entity<ImageViewerState>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state =
            cx.new(|cx| ImageViewerState::new([picture(1600, 1200), picture(100, 100)], cx));
        state.read(cx).focus_handle.clone().focus(window, cx);
        Viewer(state)
    });
    let state = view.read_with(cx, |view, _| view.0.clone());
    draw(cx);
    (state, cx)
}

fn draw(cx: &mut VisualTestContext) {
    // The frame is measured in one draw and used in the next.
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
}

fn place(state: &Entity<ImageViewerState>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    draw(cx);
    state.read_with(cx, |state, _| state.placement().expect("a loaded picture"))
}

fn index(state: &Entity<ImageViewerState>, cx: &mut VisualTestContext) -> usize {
    state.read_with(cx, |state, _| state.index())
}

#[gpui::test]
fn a_large_picture_opens_whole_and_a_small_one_at_its_own_size(cx: &mut TestAppContext) {
    let (state, cx) = open(cx);
    let first = place(&state, cx);
    assert_eq!(first.origin, point(px(0.), px(0.)));
    assert!((first.size.width - px(400.)).abs() < px(1.));

    cx.simulate_keystrokes("right");
    let density = cx.update(|window, _| window.scale_factor());
    let second = place(&state, cx);
    assert_eq!(second.size, size(px(100. / density), px(100. / density)));
    assert_eq!(second.center(), point(px(200.), px(150.)));
}

#[gpui::test]
fn the_keys_zoom_then_move_and_only_then_change_picture(cx: &mut TestAppContext) {
    let (state, cx) = open(cx);
    let whole = place(&state, cx);
    cx.simulate_keystrokes("1");
    let actual = place(&state, cx);
    assert!(actual.size.width > whole.size.width);
    assert_eq!(state.read_with(cx, |state, _| state.scale()), 1.);

    // The arrow now moves the picture instead of changing it.
    cx.simulate_keystrokes("right");
    let moved = place(&state, cx);
    assert_eq!(moved.origin.x, actual.origin.x - px(48.));
    assert_eq!(index(&state, cx), 0);

    cx.simulate_keystrokes("0");
    assert_eq!(place(&state, cx), whole);
    cx.simulate_keystrokes("=");
    assert!(place(&state, cx).size.width > whole.size.width);
    cx.simulate_keystrokes("-");
    assert!(state.read_with(cx, |state, _| state.is_fit()));

    // Page Down changes picture even while zoomed, and the next opens whole.
    cx.simulate_keystrokes("1 pagedown");
    assert_eq!(index(&state, cx), 1);
    assert!(state.read_with(cx, |state, _| state.is_fit()));
    cx.simulate_keystrokes("pagedown");
    assert_eq!(index(&state, cx), 1, "the last picture is the end");
    cx.simulate_keystrokes("home");
    assert_eq!(index(&state, cx), 0);
}

#[gpui::test]
fn dragging_moves_a_zoomed_picture_up_to_its_edge(cx: &mut TestAppContext) {
    let (state, cx) = open(cx);
    let none = Modifiers::default();
    let left = MouseButton::Left;
    let whole = place(&state, cx);
    cx.simulate_mouse_down(point(px(200.), px(150.)), left, none);
    cx.simulate_mouse_move(point(px(100.), px(150.)), left, none);
    cx.simulate_mouse_up(point(px(100.), px(150.)), left, none);
    assert_eq!(place(&state, cx), whole, "a whole picture stays put");

    cx.simulate_keystrokes("1");
    let before = place(&state, cx);
    cx.simulate_mouse_down(point(px(200.), px(150.)), left, none);
    draw(cx);
    // Past the edge of the window, where the stage no longer sees the pointer.
    cx.simulate_mouse_move(point(px(170.), px(120.)), left, none);
    let dragged = place(&state, cx);
    assert_eq!(dragged.origin, before.origin - point(px(30.), px(30.)));
    cx.simulate_mouse_move(point(px(-9000.), px(150.)), left, none);
    assert_eq!(place(&state, cx).right(), px(400.), "it stops at its edge");
    cx.simulate_mouse_up(point(px(-9000.), px(150.)), left, none);
    draw(cx);
    let released = place(&state, cx);
    cx.simulate_mouse_move(point(px(200.), px(150.)), None, none);
    assert_eq!(place(&state, cx), released);
}

#[gpui::test]
fn scrolling_with_the_modifier_zooms_at_the_pointer(cx: &mut TestAppContext) {
    let (state, cx) = open(cx);
    let corner = point(px(4.), px(4.));
    let whole = place(&state, cx);
    let wheel = |modifiers| ScrollEvent {
        position: corner,
        delta: ScrollDelta::Pixels(point(px(0.), px(120.))),
        modifiers,
        ..Default::default()
    };
    cx.simulate_event(wheel(Modifiers::default()));
    assert_eq!(place(&state, cx), whole);
    cx.simulate_event(wheel(Modifiers::control()));
    let zoomed = place(&state, cx);
    assert!(zoomed.size.width > whole.size.width);
    // The corner of the picture stays by the pointer.
    assert!(zoomed.origin.x > px(-4.) && zoomed.origin.y > px(-4.));
}

#[gpui::test]
fn a_viewer_without_pictures_draws_and_takes_keys(cx: &mut TestAppContext) {
    let (state, cx) = open(cx);
    state.update(cx, |state, cx| state.set_images([], 3, cx));
    draw(cx);
    cx.simulate_keystrokes("1 right pagedown end 0");
    draw(cx);
    assert_eq!(index(&state, cx), 0);
    assert!(state.read_with(cx, |state, _| state.placement()).is_none());
}

#[gpui::test]
fn only_the_neighbours_stay_in_memory(cx: &mut TestAppContext) {
    let (state, cx) = open(cx);
    let missing = |name: &str| ViewerImage::new(format!("{name}.png"), "Missing");
    state.update(cx, |state, cx| {
        state.set_images(["a", "b", "c", "d", "e"].map(missing), 0, cx)
    });
    draw(cx);
    let held =
        |cx: &mut VisualTestContext| state.read_with(cx, |state, cx| state.cache.read(cx).len());
    assert_eq!(held(cx), 2);
    state.update(cx, |state, cx| state.show(2, cx));
    draw(cx);
    assert_eq!(held(cx), 3);
}

#[gpui::test]
fn it_opens_over_the_window_and_escape_closes_it(cx: &mut TestAppContext) {
    use crate::WindowExt as _;

    cx.update(crate::init);
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|_| gpui::Empty);
        crate::Root::new(view, window, cx)
    });
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    let state = cx.new(|cx| ImageViewerState::new([picture(1600, 1200), picture(100, 100)], cx));
    cx.update(|window, cx| ImageViewer::open(&state, window, cx));
    draw(cx);
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    // The viewer has the keyboard as soon as it opens.
    cx.simulate_keystrokes("right");
    assert_eq!(index(&state, cx), 1);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui::test]
fn the_first_draw_measures_the_frame_and_then_rests(cx: &mut TestAppContext) {
    let (state, cx) = open(cx);
    let draws = std::rc::Rc::new(std::cell::Cell::new(0));
    let _seen = cx.update(|_, cx| {
        let draws = draws.clone();
        cx.observe(&state, move |_, _| draws.set(draws.get() + 1))
    });
    // The same frame again asks for nothing.
    draw(cx);
    assert_eq!(draws.get(), 0);
    // Another size asks, once, for the controls to draw again.
    let mount = state.read_with(cx, |state, _| {
        state.mount.as_ref().unwrap().upgrade().unwrap()
    });
    let frame = Bounds::new(point(px(0.), px(0.)), size(px(200.), px(150.)));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.set_frame(frame, &mount, window, cx))
    });
    cx.run_until_parked();
    assert!(draws.get() >= 1);
}

#[gpui::test]
fn two_viewers_on_one_state_come_to_rest(cx: &mut TestAppContext) {
    struct Two(Entity<ImageViewerState>);
    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let side = |id: &'static str, width: f32| {
                div()
                    .id(id)
                    .w(px(width))
                    .h(px(300.))
                    .child(ImageViewer::new(&self.0))
            };
            div()
                .flex()
                .child(side("one", 200.))
                .child(side("two", 400.))
        }
    }

    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| {
        Two(cx.new(|cx| ImageViewerState::new([picture(1600, 1200)], cx)))
    });
    let state = view.read_with(cx, |view, _| view.0.clone());
    draw(cx);
    let draws = std::rc::Rc::new(std::cell::Cell::new(0));
    let _seen = cx.update(|_, cx| {
        let draws = draws.clone();
        cx.observe(&state, move |_, _| draws.set(draws.get() + 1))
    });
    for _ in 0..4 {
        draw(cx);
    }
    assert_eq!(draws.get(), 0);
    // The newest of the two is the one the zoom works in.
    assert_eq!(
        state.read_with(cx, |state, _| state.frame.size.width),
        px(400.)
    );
}

#[gpui::test]
fn when_the_measuring_viewer_closes_one_of_the_others_takes_over(cx: &mut TestAppContext) {
    struct Several(Entity<ImageViewerState>, usize);
    impl Render for Several {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().children((0..self.1).map(|ix| {
                div()
                    .id(ix)
                    .w(px(100. + 50. * ix as f32))
                    .h(px(300.))
                    .child(ImageViewer::new(&self.0))
            }))
        }
    }

    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| {
        Several(
            cx.new(|cx| ImageViewerState::new([picture(1600, 1200)], cx)),
            3,
        )
    });
    draw(cx);
    view.update(cx, |view, cx| {
        view.1 = 2;
        cx.notify();
    });
    for _ in 0..3 {
        draw(cx);
    }
    let state = view.read_with(cx, |view, _| view.0.clone());
    let draws = std::rc::Rc::new(std::cell::Cell::new(0));
    let _seen = cx.update(|_, cx| {
        let draws = draws.clone();
        cx.observe(&state, move |_, _| draws.set(draws.get() + 1))
    });
    for _ in 0..4 {
        draw(cx);
    }
    assert_eq!(draws.get(), 0);
}

#[gpui::test]
fn it_draws_again_inside_a_view_that_is_otherwise_not_redrawn(cx: &mut TestAppContext) {
    struct Panel(
        Entity<ImageViewerState>,
        std::rc::Rc<std::cell::Cell<usize>>,
    );
    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.1.set(self.1.get() + 1);
            div().size_full().child(ImageViewer::new(&self.0))
        }
    }
    struct Dock(Entity<Panel>);
    impl Render for Dock {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let style = gpui::StyleRefinement::default().w(px(400.)).h(px(344.));
            self.0.clone().cached(style)
        }
    }

    cx.update(crate::init);
    let draws = std::rc::Rc::new(std::cell::Cell::new(0));
    let (dock, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|cx| ImageViewerState::new([picture(1600, 1200)], cx));
        Dock(cx.new(|_| Panel(state, draws.clone())))
    });
    draw(cx);
    let state = dock.read_with(cx, |dock, cx| dock.0.read(cx).0.clone());
    let before = draws.get();
    state.update(cx, |state, cx| state.zoom_in(cx));
    draw(cx);
    assert!(draws.get() > before);
}

#[gpui::test]
fn an_oversized_picture_from_a_source_of_its_own_is_prepared_once(cx: &mut TestAppContext) {
    use crate::picture::PictureLoad;

    let (state, cx) = open(cx);
    let frame = Frame::new(RgbaImage::new(9_000, 2));
    let image = Arc::new(RenderImage::new([frame]));
    let source = gpui::ImageSource::Custom(Arc::new(move |_, _| Some(Ok(image.clone()))));
    state.update(cx, |state, cx| {
        state.set_images([ViewerImage::new(source, "A strip")], 0, cx)
    });
    for _ in 0..3 {
        draw(cx);
        // Something else in the window asks for a frame.
        state.update(cx, |_, cx| cx.notify());
    }
    let load = cx.update(|window, cx| state.update(cx, |state, cx| state.load(window, cx)));
    assert!(matches!(load, PictureLoad::Ready(_)));
    assert_eq!(
        state.read_with(cx, |state, cx| state.cache.read(cx).len()),
        1
    );
}
