// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Notices sit in the bottom end corner, clear of a page's header and first rows.

use isonomic_ui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px,
};
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::toast_queue::{TOAST_INSET, Toast, ToastQueue};

struct Page {
    queue: Entity<ToastQueue>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .w(px(800.))
            .h(px(600.))
            .child(ToastQueue::layer(&self.queue, cx))
    }
}

#[isonomic_ui::test]
fn the_toast_layer_sits_in_the_bottom_end_corner(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let queue = cx.new(|_| ToastQueue::new());
    queue.update(cx, |queue, cx| {
        queue.push(
            Toast::new(Tone::Success, "Chat archived").action("Undo"),
            cx,
        );
    });
    let (_, view) = cx.add_window_view({
        let queue = queue.clone();
        move |_, _| Page { queue }
    });
    view.update(|window, cx| window.draw(cx).clear(cx));
    let layer = view.debug_bounds("toast-layer").expect("the layer");
    assert!(layer.size.height > px(0.));
    assert_eq!(layer.right(), px(800. - TOAST_INSET));
    assert_eq!(layer.bottom(), px(600. - TOAST_INSET));
}
