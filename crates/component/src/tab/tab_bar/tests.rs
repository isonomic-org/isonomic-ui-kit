use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{Context, Modifiers, MouseButton, MouseUpEvent, Render, TestAppContext};

use super::*;
use crate::scroll::ScrollableElement as _;

struct Harness {
    group_handler: bool,
    disabled: bool,
    child_clicks: Rc<Cell<usize>>,
    group_clicks: Rc<Cell<usize>>,
}

fn harness(
    cx: &mut TestAppContext,
    group_handler: bool,
    disabled: bool,
) -> (
    &mut gpui::VisualTestContext,
    Rc<Cell<usize>>,
    Rc<Cell<usize>>,
) {
    cx.update(crate::theme::init);
    let child_clicks = Rc::new(Cell::new(0));
    let group_clicks = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let child_clicks = child_clicks.clone();
        let group_clicks = group_clicks.clone();
        move |_, _| Harness {
            group_handler,
            disabled,
            child_clicks,
            group_clicks,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, child_clicks, group_clicks)
}

struct WindowTabs {
    selected: Rc<Cell<Option<usize>>>,
    closed: Rc<RefCell<Vec<usize>>>,
}

struct MenuHarness {
    group_handler: bool,
    clicks: Rc<RefCell<Vec<String>>>,
    events: Rc<RefCell<Vec<ClickEvent>>>,
}

/// Opens the overflow menu and activates its first item.
fn choose_first_menu_item(
    group_handler: bool,
    activate: impl FnOnce(&mut gpui::VisualTestContext),
    cx: &mut TestAppContext,
) -> (Vec<String>, Vec<ClickEvent>) {
    cx.update(crate::init);
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let clicks = clicks.clone();
        let events = events.clone();
        move |_, _| MenuHarness {
            group_handler,
            clicks,
            events,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tab = cx.debug_bounds("First-tab").unwrap();
    // The menu button is the last thing in the 240px bar.
    let more = point(px(232.), tab.center().y);
    cx.simulate_mouse_down(more, MouseButton::Left, Modifiers::default());
    cx.simulate_event(MouseUpEvent {
        position: more,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: 1,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    activate(cx);
    cx.run_until_parked();
    (clicks.borrow().clone(), events.borrow().clone())
}

struct ContentHarness;

struct DirectionHarness {
    suffix: bool,
}

struct ScrollHarness {
    scroll_handle: ScrollHandle,
}

struct DynamicScrollHarness {
    scroll_handle: ScrollHandle,
    menu: bool,
    size: Size,
    tabs: usize,
    selected_index: usize,
}

struct ManualScrollHarness {
    scroll_handle: ScrollHandle,
    tabs: usize,
    selected_index: usize,
    label: &'static str,
    top: Pixels,
}

fn draw(cx: &mut gpui::VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

struct FlexHarness {
    variant: TabVariant,
}

struct ClickRevealHarness {
    group_handler: bool,
    scroll_handle: Option<ScrollHandle>,
}

fn click_reveal_harness(
    cx: &mut TestAppContext,
    group_handler: bool,
    scroll_handle: Option<ScrollHandle>,
    reduce_motion: bool,
) -> &mut gpui::VisualTestContext {
    cx.update(|cx| {
        crate::theme::init(cx);
        cx.set_reduce_motion(reduce_motion);
    });
    let (_, cx) = cx.add_window_view(move |_, _| ClickRevealHarness {
        group_handler,
        scroll_handle,
    });
    draw(cx);
    cx
}

fn next_frame(cx: &mut gpui::VisualTestContext) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(16));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
}

struct WheelHarness {
    scroll_handle: Option<ScrollHandle>,
    variant: TabVariant,
}

fn wheel_tabs(handle: Option<&ScrollHandle>, variant: TabVariant, tabs: usize) -> TabBar {
    TabBar::new("wheel-tabs")
        .w_full()
        .with_variant(variant)
        .when_some(handle, |tabs, handle| tabs.track_scroll(handle))
        .children((0..tabs).map(|ix| {
            Tab::new()
                .w(px(60.))
                .label(format!("Tab {ix}"))
                .debug_selector(move || format!("wheel-tab-{ix}"))
        }))
}

fn wheel(
    cx: &mut gpui::VisualTestContext,
    position: gpui::Point<Pixels>,
    delta: gpui::ScrollDelta,
    touch_phase: gpui::TouchPhase,
) {
    cx.simulate_event(gpui::ScrollEvent {
        position,
        delta,
        touch_phase,
        ..Default::default()
    });
    draw(cx);
}

#[derive(Clone)]
enum WheelParent {
    Div(ScrollHandle),
    List(gpui::ListState),
    Scrollable,
}

struct NestedWheelHarness {
    parent: WheelParent,
    scroll_handle: ScrollHandle,
    tabs: usize,
}

struct WheelLineHeightHarness {
    scroll_handle: ScrollHandle,
    font_size: Pixels,
    line_height: Pixels,
}

struct WheelHitboxHarness {
    scroll_handle: ScrollHandle,
    occluded: bool,
}

/// A bar of two underlined tabs, the first selected, in a box `width`
/// wide, which the view shows once `shown`.
struct LateBar {
    shown: bool,
    width: Pixels,
}

/// Shows a bar in a window drawn before, as a view shows one once its
/// data came, and draws the bar's first frame.
fn show_late_bar(cx: &mut TestAppContext, width: Pixels) -> &mut gpui::VisualTestContext {
    cx.update(crate::theme::init);
    let (view, cx) = cx.add_window_view(move |_, _| LateBar {
        shown: false,
        width,
    });
    draw(cx);
    view.update(cx, |bar, cx| {
        bar.shown = true;
        cx.notify();
    });
    draw(cx);
    cx
}

/// The underline indicators the frame drawn last painted.
fn painted_indicators(cx: &mut gpui::VisualTestContext) -> Vec<Bounds<Pixels>> {
    cx.update(|window, cx| {
        let primary: Background = cx.theme().tokens.primary.into();
        let scale_factor = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background == primary)
            .map(|quad| quad.bounds.map(|value| px(value.0 / scale_factor)))
            .filter(|bounds| bounds.size.height == px(2.))
            .collect()
    })
}

/// A segmented bar of two tabs, the first selected, all disabled.
struct DisabledSegments;

mod events;
mod render;
mod scroll;
