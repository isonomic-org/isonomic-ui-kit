use super::*;

use std::cell::{Cell, RefCell};

use gpui::{
    Context, InteractiveElement as _, Modifiers, MouseButton, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, div,
};

/// Timing standing in for what a styled layer projects. Base itself ships
/// none of these; see [`motionless_base_snaps_every_transition`].
const ENTER: Duration = Duration::from_millis(300);
const EXIT: Duration = Duration::from_millis(500);
const EXPAND: Duration = Duration::from_millis(300);

#[derive(Clone)]
struct TestHandle {
    offset: Rc<Cell<Point<Pixels>>>,
    content_size: Size<Pixels>,
    drag_starts: Rc<Cell<usize>>,
    drag_ends: Rc<Cell<usize>>,
}

struct ScrollbarHarness {
    handle: TestHandle,
    axis: ScrollbarAxis,
    mode: ScrollbarMode,
    scroll_viewport_size: Option<Size<Pixels>>,
}

fn harness(
    cx: &mut TestAppContext,
    axis: ScrollbarAxis,
    mode: ScrollbarMode,
    content_size: Size<Pixels>,
) -> (&mut VisualTestContext, TestHandle) {
    let handle = TestHandle::new(content_size);
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollbarHarness {
            handle,
            axis,
            mode,
            scroll_viewport_size: None,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, handle)
}

/// A vertical scrollbar with an occluding element over part of it, as a
/// menu or dialog would be.
struct CoveredHarness {
    handle: TestHandle,
    mode: ScrollbarMode,
    cover: Bounds<Pixels>,
}

fn covered_harness(
    cx: &mut TestAppContext,
    mode: ScrollbarMode,
    cover: Bounds<Pixels>,
) -> (&mut VisualTestContext, TestHandle) {
    let handle = TestHandle::new(size(px(100.), px(500.)));
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| CoveredHarness {
            handle,
            mode,
            cover,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, handle)
}

mod events;
mod layout;
mod render;
