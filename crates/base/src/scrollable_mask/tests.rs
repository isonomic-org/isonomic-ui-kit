use super::*;
use gpui::{
    Context, IntoElement, ListAlignment, ListState, Render, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, Window, div, list, point, px,
};

struct HorizontalScrollAreaTest {
    scroll_handle: ScrollHandle,
}

/// Reproduces the markdown table case: the scroll area lives inside a
/// `gpui::list` item. The list registers its wheel listener after its
/// items paint, so in the bubble phase (reverse registration order) the
/// list runs first and consumes `delta.y` of every trackpad swipe.
struct ListWithHorizontalAreaTest {
    scroll_handle: ScrollHandle,
    list_state: ListState,
    occluded: bool,
}

fn setup_list_test<'a>(
    cx: &'a mut TestAppContext,
    scroll_handle: &ScrollHandle,
    list_state: &ListState,
    occluded: bool,
) -> &'a mut VisualTestContext {
    let (_, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        let list_state = list_state.clone();
        move |_, _| ListWithHorizontalAreaTest {
            scroll_handle: scroll_handle.clone(),
            list_state: list_state.clone(),
            occluded,
        }
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    cx
}

/// A list whose first row is a horizontal scroll area with content that
/// fits, like a narrow Markdown table.
struct ListWithFittingAreaTest(ListState);

/// A `MessageScroller`-shaped nesting: a `gpui::list` with a vertical
/// mask bound to its `ListState`, inside an ancestor vertical scroller.
struct ListWithVerticalMaskTest {
    outer_handle: ScrollHandle,
    list_state: ListState,
}

fn setup_vertical_mask_test<'a>(
    cx: &'a mut TestAppContext,
    outer_handle: &ScrollHandle,
    list_state: &ListState,
) -> &'a mut VisualTestContext {
    let (_, cx) = cx.add_window_view({
        let outer_handle = outer_handle.clone();
        let list_state = list_state.clone();
        move |_, _| ListWithVerticalMaskTest {
            outer_handle: outer_handle.clone(),
            list_state,
        }
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    cx
}

fn setup_horizontal_area_test<'a>(
    cx: &'a mut TestAppContext,
    scroll_handle: &ScrollHandle,
) -> &'a mut VisualTestContext {
    let (_, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| HorizontalScrollAreaTest { scroll_handle }
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    cx
}

/// Reproduces the DataTable case: a vertically scrollable element
/// nested inside an outer vertical scroller.
struct NestedVerticalScrollTest {
    outer_handle: ScrollHandle,
    inner_handle: ScrollHandle,
    inner_content_height: Pixels,
}

fn setup_nested_vertical_test<'a>(
    cx: &'a mut TestAppContext,
    outer_handle: &ScrollHandle,
    inner_handle: &ScrollHandle,
    inner_content_height: Pixels,
) -> &'a mut VisualTestContext {
    let (_, cx) = cx.add_window_view({
        let outer_handle = outer_handle.clone();
        let inner_handle = inner_handle.clone();
        move |_, _| NestedVerticalScrollTest {
            outer_handle: outer_handle.clone(),
            inner_handle: inner_handle.clone(),
            inner_content_height,
        }
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    cx
}

/// The vertical mask nested in a `gpui::list` ancestor: the list
/// registers its wheel listener after its items paint, so only a
/// capture-phase mask can stop it from scrolling on the same event.
struct ListWithVerticalAreaTest {
    scroll_handle: ScrollHandle,
    list_state: ListState,
}

/// A 100px strip of 300px content, locked to its axis like a tab strip,
/// with a vertical-wheel mask, inside a vertical scroller.
struct VerticalWheelTest {
    strip: ScrollHandle,
    page: ScrollHandle,
}

fn vertical_wheel_test(
    cx: &mut TestAppContext,
) -> (&mut VisualTestContext, ScrollHandle, ScrollHandle) {
    let (strip, page) = (ScrollHandle::new(), ScrollHandle::new());
    let (_, cx) = cx.add_window_view({
        let (strip, page) = (strip.clone(), page.clone());
        move |_, _| VerticalWheelTest { strip, page }
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, strip, page)
}

fn wheel(cx: &mut VisualTestContext, delta: ScrollDelta) {
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta,
        ..Default::default()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

mod cases;
mod render;
mod scroll;
