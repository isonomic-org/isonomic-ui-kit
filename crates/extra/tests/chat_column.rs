// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A bare thread in a wide pane keeps its turns in a centred column.

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext, Window,
    div, px,
};
use isonomic_ui_extra::chat_thread::{CHAT_COLUMN_WIDTH, ChatThread, Speaker, ThreadMessage};

struct Pane(Option<Pixels>);

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(1200.)).h(px(400.)).child(
            ChatThread::new(
                "thread",
                vec![ThreadMessage::new(
                    "one",
                    Speaker::Person,
                    "Hello there.",
                    0,
                )],
            )
            .bare()
            .column_width(self.0),
        )
    }
}

fn column(cx: &mut TestAppContext, width: Option<Pixels>) -> isonomic_ui::Bounds<Pixels> {
    cx.update(isonomic_ui::init);
    let (_, pane) = cx.add_window_view(move |_, _| Pane(width));
    pane.update(|window, cx| window.draw(cx).clear(cx));
    pane.debug_bounds("chat-column")
        .expect("the thread's column")
}

#[isonomic_ui::test]
fn a_bare_thread_centres_its_column_in_a_wide_pane(cx: &mut TestAppContext) {
    // The turns and the composer share one 720 column.
    assert_eq!(CHAT_COLUMN_WIDTH, px(720.));
    let bounds = column(cx, Some(CHAT_COLUMN_WIDTH));
    assert_eq!(bounds.size.width, CHAT_COLUMN_WIDTH, "{bounds:?}");
    assert_eq!(
        bounds.origin.x,
        (px(1200.) - CHAT_COLUMN_WIDTH) / 2.,
        "{bounds:?}"
    );
}

#[isonomic_ui::test]
fn no_column_width_fills_the_pane(cx: &mut TestAppContext) {
    let bounds = column(cx, None);
    assert_eq!(bounds.size.width, px(1200.), "{bounds:?}");
}
