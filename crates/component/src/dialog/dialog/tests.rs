use super::*;
use gpui::{
    AppContext as _, Bounds, Context, Render, StatefulInteractiveElement as _, TestAppContext,
    VisualTestContext, size,
};
use std::{cell::Cell, rc::Rc};

struct DialogHost {
    clicks: Rc<Cell<usize>>,
}

/// A window of `window_size` whose root renders the dialog layer, with
/// motion reduced so the entrance animation settles on its first frame.
pub(crate) fn window(
    cx: &mut TestAppContext,
    window_size: gpui::Size<Pixels>,
) -> &mut VisualTestContext {
    let (cx, _) = window_with_click_count(cx, window_size);
    cx
}

/// [`window`], also returning how often the click target beneath the
/// dialog was pressed.
fn window_with_click_count(
    cx: &mut TestAppContext,
    window_size: gpui::Size<Pixels>,
) -> (&mut VisualTestContext, Rc<Cell<usize>>) {
    cx.update(|cx| {
        crate::init(cx);
        cx.set_reduce_motion(true);
    });
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| DialogHost { clicks: counter });
        crate::Root::new(view, window, cx)
    });
    cx.simulate_resize(window_size);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, clicks)
}

fn open(
    cx: &mut VisualTestContext,
    build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
) {
    cx.update(|window, cx| window.open_dialog(cx, build));
    cx.run_until_parked();
    // Mount the layer and paint the current animation sample.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Draws one frame, so an exit transition samples the clock at its
/// current value.
fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn surface(cx: &mut VisualTestContext, layer_ix: usize) -> Bounds<Pixels> {
    let selector = ["dialog-0", "dialog-1"][layer_ix];
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("dialog layer {layer_ix} was not painted"))
}

/// What a screen reader calls each open dialog, in no particular order.
fn spoken_names(cx: &mut VisualTestContext) -> Vec<Option<String>> {
    cx.update(|window, _| {
        isonomic_ui_base::test_support::snapshots(window)
            .into_iter()
            .filter(|node| {
                matches!(
                    node.role(),
                    Some(gpui::Role::Dialog | gpui::Role::AlertDialog)
                )
            })
            .map(|node| node.label().map(str::to_string))
            .collect()
    })
}

/// The most opaque background painted at the surface's current bounds.
fn surface_alpha(cx: &mut VisualTestContext) -> f32 {
    let bounds = cx.debug_bounds("dialog-0").unwrap();
    let scale = cx.update(|window, _| window.scale_factor());
    let left = f32::from(bounds.origin.x) * scale;
    let top = f32::from(bounds.origin.y) * scale;
    let width = f32::from(bounds.size.width) * scale;
    let height = f32::from(bounds.size.height) * scale;
    cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                (quad.bounds.origin.x.0 - left).abs() < 1.0
                    && (quad.bounds.origin.y.0 - top).abs() < 1.0
                    && (quad.bounds.size.width.0 - width).abs() < 1.0
                    && (quad.bounds.size.height.0 - height).abs() < 1.0
            })
            .filter_map(|quad| quad.background.as_solid().map(|color| color.a))
            .fold(0.0_f32, f32::max)
    })
}

mod cases;
mod events;
