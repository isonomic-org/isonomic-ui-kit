use super::*;
use gpui::{
    Context, InteractiveElement as _, ParentElement as _, Render, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, div,
};

struct ScrollTest {
    handle: ScrollHandle,
    enabled: bool,
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn scroll(cx: &mut VisualTestContext, delta: f32, phase: TouchPhase) {
    cx.simulate_event(ScrollEvent {
        position: point(px(100.), px(100.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(delta))),
        touch_phase: phase,
        ..Default::default()
    });
}

struct WheelViewport(ScrollHandle, Pixels);

/// A scroll area with a shorter one inside it, 100 px down.
struct Nested {
    outer: ScrollHandle,
    inner: ScrollHandle,
    inner_enabled: bool,
}

fn nested(cx: &mut TestAppContext, inner_enabled: bool) -> (Nested, &mut VisualTestContext) {
    let (outer, inner) = (ScrollHandle::new(), ScrollHandle::new());
    let (_, cx) = cx.add_window_view({
        let (outer, inner) = (outer.clone(), inner.clone());
        move |_, _| Nested {
            outer,
            inner,
            inner_enabled,
        }
    });
    draw(cx);
    (
        Nested {
            outer,
            inner,
            inner_enabled,
        },
        cx,
    )
}

fn scroll_at(cx: &mut VisualTestContext, y: f32, delta: f32, phase: TouchPhase) {
    cx.simulate_event(ScrollEvent {
        position: point(px(100.), px(y)),
        delta: ScrollDelta::Pixels(point(px(0.), px(delta))),
        touch_phase: phase,
        ..Default::default()
    });
    draw(cx);
}

struct ListTest(gpui::ListState);

mod animation;
mod cases;
mod render;
