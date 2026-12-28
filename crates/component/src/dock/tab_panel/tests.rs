use std::{
    cell::{Cell, RefCell},
    sync::Arc,
};

use gpui::{
    Entity, EventEmitter, FocusHandle, Focusable, Modifiers, MouseButton, Pixels, TestAppContext,
    VisualTestContext,
};
use isonomic_ui_base::dock::{DockArea, DockAreaRenderer, DockLayout, DockPlacement, PanelEvent};

use super::*;
use crate::{
    ElementExt as _,
    dock::{
        DockSkin, Panel, panel_handle,
        test_support::{HideableProbe, MeasuredProbe},
    },
};

struct Probe {
    focus_handle: FocusHandle,
}

/// Draws nothing, but runs the real gates the skin's tab bar runs and
/// records what they decided for every group it was asked to draw.
#[derive(Default)]
struct Recorded {
    /// One entry per tab: whether its tab would start a drag.
    draggable: Vec<bool>,
}

struct Recorder {
    log: Rc<RefCell<Recorded>>,
}

fn recording_area(
    cx: &mut TestAppContext,
) -> (
    Entity<DockArea>,
    Rc<RefCell<Recorded>>,
    &mut VisualTestContext,
) {
    cx.update(|cx| {
        crate::init(cx);
    });
    let log = Rc::new(RefCell::new(Recorded::default()));
    let renderer = Rc::new(Recorder { log: log.clone() });
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("skin", None, window, cx).with_renderer(renderer)
    });
    (area, log, cx)
}

/// A panel that allows zooming and asks for the control in the toolbar.
/// `Probe`'s default is `PanelControl::Menu`, which draws no button.
struct ToolbarZoomProbe {
    focus_handle: FocusHandle,
}

/// A panel that offers no zoom control but leaves base's `zoomable`
/// default alone. Withholding the control is meant to be enough.
struct NoControlProbe {
    focus_handle: FocusHandle,
}

/// A panel that says "never zoom" in base's half but still names a place
/// for the control in this crate's half.
struct UnzoomableProbe {
    focus_handle: FocusHandle,
}

/// Draw one panel through the real [`DockSkin`] and report whether its tab
/// bar offered a zoom control.
///
/// The real skin, not a recorder: the bug this guards is `render_toolbar`
/// asking only half the question, so a test that calls `zoom_control`
/// itself would pass with the bug in place.
fn drew_zoom_control(
    cx: &mut TestAppContext,
    panel: impl FnOnce(&mut App) -> Arc<dyn isonomic_ui_base::dock::PanelView>,
) -> bool {
    cx.update(|cx| {
        crate::init(cx);
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        let skin = DockSkin::new(cx);
        DockArea::new("skin", None, window, cx).with_renderer(skin)
    });

    cx.update(|window, cx| {
        let layout = DockLayout::tabs().panel_view(panel(cx), cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));
    cx.debug_bounds(ZOOM_CONTROL_SELECTOR).is_some()
}

/// Panel with a chosen `closable` that records whether it was made active.
struct TabProbe {
    focus_handle: FocusHandle,
    closable: bool,
    activated: Rc<Cell<bool>>,
}

/// Render a two-tab group through the real [`DockSkin`] and report whether
/// the first tab drew a close button. The second tab is a non-closable
/// filler (a lone panel draws no tab bar) that never draws one, so the
/// probe is unambiguous.
fn drew_close_button(cx: &mut TestAppContext, closable: bool, enabled: bool) -> bool {
    cx.update(|cx| crate::init(cx));
    let mut skin = None;
    let (area, cx) = cx.add_window_view(|window, cx| {
        let renderer = DockSkin::new(cx);
        skin = Some(renderer.clone());
        DockArea::new("skin", None, window, cx).with_renderer(renderer)
    });
    let skin = skin.expect("skin constructed with the area");
    if enabled {
        cx.update(|_, cx| skin.set_close_button_visible(true, cx));
    }
    cx.update(|window, cx| {
        let under_test = TabProbe::new(closable, cx);
        let filler = TabProbe::new(false, cx);
        let layout = DockLayout::tabs()
            .panel_view(panel_handle(under_test), cx)
            .panel_view(panel_handle(filler), cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));
    let button = cx.debug_bounds(CLOSE_BUTTON_SELECTOR);
    if enabled && closable {
        assert_eq!(
            button.as_ref().map(|bounds| bounds.size.width),
            Some(px(20.)),
            "the close button keeps the standard XS hover target"
        );
    }
    button.is_some()
}

mod cases;
mod events;
mod layout;
mod render;
mod traits;
