// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An assistant's turn opens with a header row and a person's does not, in
//! a headless window.

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::chat_thread::{ChatThread, Speaker, ThreadMessage};

struct Thread(Speaker);

impl Render for Thread {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).h(px(320.)).child(ChatThread::new(
            "thread",
            vec![
                ThreadMessage::new("one", self.0, "Close March for the Lisbon office.", 0)
                    .model("Fast"),
            ],
        ))
    }
}

#[isonomic_ui::test]
fn only_the_assistant_has_a_header_row(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, assistant) = cx.add_window_view(|_, _| Thread(Speaker::Assistant));
    assistant.update(|window, cx| window.draw(cx).clear(cx));
    let header = assistant
        .debug_bounds("chat-turn-header")
        .expect("an assistant's header");
    assert_eq!(header.size.height, px(16.), "{header:?}");

    let (_, person) = cx.add_window_view(|_, _| Thread(Speaker::Person));
    person.update(|window, cx| window.draw(cx).clear(cx));
    assert!(person.debug_bounds("chat-turn-header").is_none());
}
