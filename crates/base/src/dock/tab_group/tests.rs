use std::cell::RefCell;

use gpui::{
    AppContext as _, Entity, Modifiers, MouseButton, StatefulInteractiveElement as _,
    TestAppContext, VisualTestContext, point, px, size,
};

use super::*;
use crate::dock::test_support::{PanelSignal, build_group, drain, drain_active, log_of, panel_id};

/// The node `build_group` gives its group.
fn group_node() -> NodeId {
    NodeId::from_u64(1)
}

fn elsewhere() -> NodeId {
    NodeId::from_u64(7)
}

fn content_bounds() -> Bounds<Pixels> {
    Bounds {
        origin: point(px(0.), px(0.)),
        size: size(px(400.), px(300.)),
    }
}

/// Collect the group's outgoing intents as readable strings, so an
/// assertion reads as the sentence the event means.
fn record_events(group: &Entity<TabGroup>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let events: Rc<RefCell<Vec<String>>> = Rc::default();
    let sink = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(group, move |_, event: &TabGroupEvent, _| {
            sink.borrow_mut().push(describe(event));
        })
        .detach();
    });
    events
}

fn describe(event: &TabGroupEvent) -> String {
    match event {
        TabGroupEvent::Drop {
            panel,
            source,
            target,
        } => match target {
            InsertTarget::Tabs { node, ix, activate } => format!(
                "drop panel {} from {} into tabs {} at {:?} activate={}",
                panel.as_u64(),
                source.as_u64(),
                node.as_u64(),
                ix,
                activate
            ),
            InsertTarget::Split {
                node, placement, ..
            } => format!(
                "drop panel {} from {} split {} {}",
                panel.as_u64(),
                source.as_u64(),
                node.as_u64(),
                placement
            ),
        },
        TabGroupEvent::DragDrop { target, .. } => format!(
            "item onto {} at {:?}",
            target.node().as_u64(),
            target.placement()
        ),
        TabGroupEvent::ClosePanel { panel } => format!("close {}", panel.as_u64()),
        TabGroupEvent::ActiveChanged { ix } => format!("active {ix}"),
        TabGroupEvent::ZoomIn => "zoom in".into(),
        TabGroupEvent::ZoomOut => "zoom out".into(),
    }
}

// ---- the renderer seam ----

/// Where `RecordingRenderer` puts its content frame. Deliberately not the
/// window's own origin or size, so a listener on the outer frame would
/// report different bounds.
fn skin_content() -> Bounds<Pixels> {
    Bounds {
        origin: point(px(100.), px(50.)),
        size: size(px(400.), px(300.)),
    }
}

/// A skin that records which hooks base calls, and lays its two frames out
/// at known coordinates so a test can tell them apart by hit geometry.
struct RecordingRenderer {
    calls: Rc<RefCell<Vec<&'static str>>>,
}

fn build_skinned_group<'a>(
    names: &[&'static str],
    cx: &'a mut TestAppContext,
) -> (
    Entity<TabGroup>,
    Rc<RefCell<Vec<&'static str>>>,
    &'a mut VisualTestContext,
) {
    let calls: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let renderer = Rc::new(RecordingRenderer {
        calls: calls.clone(),
    });
    let (group, cx) = cx.add_window_view(|window, cx| {
        TabGroup::new(NodeId::from_u64(1), window, cx).with_renderer(renderer)
    });

    let names = names.to_vec();
    let log = log_of();
    cx.update(|window, cx| {
        let views: Vec<Arc<dyn PanelView>> = names
            .iter()
            .map(|name| {
                Arc::new(crate::dock::test_support::TestPanel::logging(
                    name, &log, cx,
                )) as _
            })
            .collect();
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(false), window, cx);
            group.sync_from_tree(views, 0, window, cx);
        });
    });
    cx.run_until_parked();
    calls.borrow_mut().clear();

    (group, calls, cx)
}

/// Press on the skin's tab, start the drag, and move into the right-hand
/// third of `skin_content()`.
fn drag_from_the_tab_into_the_content(cx: &mut VisualTestContext) {
    cx.simulate_mouse_down(
        point(px(20.), px(10.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(
        point(px(30.), px(14.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(
        point(px(450.), px(200.)),
        MouseButton::Left,
        Modifiers::none(),
    );
}

mod cursor;
mod events;
