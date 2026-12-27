// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turn headers, and the row under a turn, in a headless window.

use isonomic_ui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px,
};
use isonomic_ui_extra::chat_thread::{
    ChatThread, Speaker, TASK_CARD_HEIGHT, TaskCard, ThreadMessage,
};
use isonomic_ui_extra::common::Tone;

struct Thread(Speaker, bool);

impl Render for Thread {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).h(px(320.)).child(
            ChatThread::new(
                "thread",
                vec![
                    ThreadMessage::new("one", self.0, "Close March for the Lisbon office.", 0)
                        .model("Fast")
                        .below(div().w(px(28.)).h(px(28.)).debug_selector(|| "copy".into())),
                ],
            )
            .headers(self.1),
        )
    }
}

#[isonomic_ui::test]
fn with_headers_on_only_the_assistant_has_a_header_row(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, assistant) = cx.add_window_view(|_, _| Thread(Speaker::Assistant, true));
    assistant.update(|window, cx| window.draw(cx).clear(cx));
    let header = assistant
        .debug_bounds("chat-turn-header")
        .expect("an assistant's header");
    assert_eq!(header.size.height, px(16.), "{header:?}");

    let (_, person) = cx.add_window_view(|_, _| Thread(Speaker::Person, true));
    person.update(|window, cx| window.draw(cx).clear(cx));
    assert!(person.debug_bounds("chat-turn-header").is_none());
}

#[isonomic_ui::test]
fn a_reply_has_no_header_and_its_actions_sit_under_it(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, assistant) = cx.add_window_view(|_, _| Thread(Speaker::Assistant, false));
    assistant.update(|window, cx| window.draw(cx).clear(cx));
    assert!(assistant.debug_bounds("chat-turn-header").is_none());
    let below = assistant
        .debug_bounds("chat-turn-below")
        .expect("a row under the reply");
    let copy = assistant.debug_bounds("copy").unwrap();
    assert_eq!(below.size.height, px(28.));
    assert!(copy.top() >= below.top() && copy.bottom() <= below.bottom());
    // The reply's text sits above the row.
    assert!(below.top() > px(20.), "{below:?}");
}

struct Run;

impl Render for Run {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).h(px(320.)).child(ChatThread::new(
            "run",
            vec![
                ThreadMessage::new("one", Speaker::Assistant, "First part.", 0),
                ThreadMessage::new("two", Speaker::Assistant, "Second part.", 60),
            ],
        ))
    }
}

#[isonomic_ui::test]
fn a_run_of_replies_is_stamped_once_under_its_last_turn(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, run) = cx.add_window_view(|_, _| Run);
    run.update(|window, cx| window.draw(cx).clear(cx));
    // Only the last turn has a row under it: it holds the run's one time.
    let below = run.debug_bounds("chat-turn-below").expect("a stamp");
    assert!(below.top() > px(40.), "{below:?}");
}

struct Asked;

impl Render for Asked {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(720.)).h(px(320.)).child(ChatThread::new(
            "asked",
            vec![
                ThreadMessage::new("one", Speaker::Person, "Close March.", 0)
                    .below(div().w(px(28.)).h(px(28.)).debug_selector(|| "edit".into())),
            ],
        ))
    }
}

#[isonomic_ui::test]
fn a_persons_actions_sit_under_the_bubble_which_keeps_to_its_text(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, asked) = cx.add_window_view(|_, _| Asked);
    asked.update(|window, cx| window.draw(cx).clear(cx));
    let turn = asked.debug_bounds("chat-turn").expect("the turn");
    let below = asked
        .debug_bounds("chat-turn-below")
        .expect("a row under the bubble");
    // One line in the bubble is 42 high: 20 of text, 10 above and below, and
    // the 1px edge. The row starts 4 under it and is 28 high.
    assert_eq!(below.top() - turn.top(), px(46.), "{turn:?} {below:?}");
    assert_eq!(below.size.height, px(28.));
    assert_eq!(turn.size.height, px(74.), "{turn:?}");
}

struct Linked;

impl Render for Linked {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(720.)).h(px(320.)).child(ChatThread::new(
            "linked",
            vec![
                ThreadMessage::new("one", Speaker::Assistant, "Started it.", 0)
                    .below(TaskCard::new("task", "Close March").state("Working", Tone::Info)),
            ],
        ))
    }
}

#[isonomic_ui::test]
fn a_task_card_under_a_reply_is_forty_high(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, linked) = cx.add_window_view(|_, _| Linked);
    linked.update(|window, cx| window.draw(cx).clear(cx));
    let card = linked.debug_bounds("task-card").expect("a task card");
    let below = linked.debug_bounds("chat-turn-below").expect("the row");
    assert_eq!(card.size.height, px(TASK_CARD_HEIGHT), "{card:?}");
    assert!(card.top() >= below.top() && card.bottom() <= below.bottom());
}
