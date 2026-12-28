use gpui::{TestAppContext, VisualTestContext};

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use super::*;
use crate::dock::TabGroupContext;
use crate::dock::test_support::{Log, PanelSignal, TestPanel, drain, drain_active, log_of};

fn setup(cx: &mut TestAppContext) -> (Entity<DockArea>, &mut VisualTestContext) {
    cx.update(|cx| {
        let _ = crate::Theme::global_mut(cx);
    });
    cx.add_window_view(|window, cx| DockArea::new("test-dock", None, window, cx))
}

/// Two tab groups side by side, holding one logging panel each.
fn two_groups<'a>(
    log: &Log,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DockArea>,
    Entity<TestPanel>,
    &'a mut VisualTestContext,
) {
    let (area, cx) = setup(cx);
    let log = log.clone();
    let alpha = cx.update(|window, cx| {
        let alpha = TestPanel::logging("Alpha", &log, cx);
        let beta = TestPanel::logging("Beta", &log, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha.clone()), None)
                    .child(DockLayout::tabs().panel(beta), None),
                window,
                cx,
            );
        });
        alpha
    });
    (area, alpha, cx)
}

/// The id of the center split's `ix`-th child container.
fn child_node(area: &Entity<DockArea>, ix: usize, cx: &mut VisualTestContext) -> NodeId {
    cx.read(|cx| {
        let PaneRef::Split { children, .. } = area
            .read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .root()
            .kind()
        else {
            panic!("the center root is a split");
        };
        children[ix].id()
    })
}

fn panel_id_of(panel: &Entity<TestPanel>) -> PanelId {
    PanelId::from(panel.entity_id())
}

fn move_alpha_into_the_other_group(
    area: &Entity<DockArea>,
    alpha: &Entity<TestPanel>,
    cx: &mut VisualTestContext,
) {
    let target = child_node(area, 1, cx);
    let alpha_id = panel_id_of(alpha);
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.move_panel(
                alpha_id,
                InsertTarget::Tabs {
                    node: target,
                    ix: None,
                    activate: true,
                },
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();
}

fn collect_sizes(state: &PanelState, out: &mut Vec<Pixels>) {
    if let PanelInfo::Stack { sizes, .. } = &state.info {
        out.extend(sizes.iter().copied());
    }
    for child in &state.children {
        collect_sizes(child, out);
    }
}

fn register_test_panels(cx: &mut App) {
    for name in ["Alpha", "Beta", "Gamma"] {
        crate::dock::registry::register_panel(cx, name, move |_, _, cx| {
            Arc::new(TestPanel::new(name, cx)) as Arc<dyn PanelView>
        });
    }
}

/// One tab group holding `names`, installed as the whole center.
///
/// The `DockItem::tabs` the old `TabPanel` tests built is now a described
/// layout the area reconciles, so the group entity is reached through the
/// tree rather than handed back by the constructor.
fn one_group<'a>(
    log: &Log,
    names: &[&'static str],
    active_ix: Option<usize>,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DockArea>,
    Vec<Entity<TestPanel>>,
    &'a mut VisualTestContext,
) {
    let (area, cx) = setup(cx);
    let log = log.clone();
    let names = names.to_vec();
    let panels = cx.update(|window, cx| {
        let panels: Vec<_> = names
            .iter()
            .map(|name| TestPanel::logging(name, &log, cx))
            .collect();
        let layout = panels
            .iter()
            .fold(DockLayout::tabs(), |layout, panel| {
                layout.panel(panel.clone())
            })
            .active_index(active_ix.unwrap_or(0));
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
        panels
    });
    (area, panels, cx)
}

/// The live group behind the center split's `ix`-th child.
fn group_of(area: &Entity<DockArea>, ix: usize, cx: &mut VisualTestContext) -> Entity<TabGroup> {
    let node = child_node(area, ix, cx);
    cx.read(|cx| area.read(cx).groups.get(&node).unwrap().entity.clone())
}

fn move_panel_into(
    area: &Entity<DockArea>,
    panel: PanelId,
    node: NodeId,
    ix: Option<usize>,
    activate: bool,
    cx: &mut VisualTestContext,
) {
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.move_panel(panel, InsertTarget::Tabs { node, ix, activate }, window, cx);
        });
    });
    cx.run_until_parked();
}

fn is_center_empty(area: &Entity<DockArea>, cx: &mut VisualTestContext) -> bool {
    cx.read(|cx| area.read(cx).is_empty(DockPlacement::Center, cx))
}

/// A panel that draws a measurable box, so a test can read where a slot
/// actually landed rather than what `ResizableState` believes about it.
struct MeasuredPanel {
    name: &'static str,
    focus_handle: FocusHandle,
}

fn draw_frames(cx: &mut VisualTestContext, frames: usize) {
    for _ in 0..frames {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// The skin's stand-in for a panel this build cannot construct. It keeps
/// the original state, which is the obligation
/// [`DockAreaRenderer::build_placeholder`] documents.
struct SkinPlaceholder {
    state: PanelState,
    focus_handle: FocusHandle,
}

struct PlaceholderSkin {
    asked: Rc<std::cell::RefCell<Vec<String>>>,
}

/// A skin that records what it was asked to draw.
///
/// The chrome is the point: a tab bar is drawn by the *group*, and it does
/// not run if the area renders the bare panel instead, so what lands in
/// this log says which of the two is on screen — a question no reading of
/// `is_zoomed()` can answer.
struct RecordingSkin {
    tab_bars: Rc<RefCell<Vec<NodeId>>>,
}

struct RecordingTabGroup {
    drawn: Rc<RefCell<Vec<NodeId>>>,
}

type DrawLog = Rc<RefCell<Vec<NodeId>>>;

/// [`setup`], with a skin that records the tab bars drawn.
fn setup_recording(cx: &mut TestAppContext) -> (Entity<DockArea>, DrawLog, &mut VisualTestContext) {
    cx.update(|cx| {
        let _ = crate::Theme::global_mut(cx);
    });
    let tab_bars: DrawLog = Rc::default();
    let skin = Rc::new(RecordingSkin {
        tab_bars: tab_bars.clone(),
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("test-dock", None, window, cx).with_renderer(skin)
    });
    (area, tab_bars, cx)
}

fn zoom_signals(log: &Log) -> Vec<(&'static str, PanelSignal)> {
    drain(log)
        .into_iter()
        .filter(|(_, signal)| matches!(signal, PanelSignal::Zoomed(_)))
        .collect()
}

mod cases;
mod cases_2;
mod layout;
mod render;
mod traits;
