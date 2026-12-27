// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The question card fills the chat column, as wide as the composer.

use isonomic_ui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px,
};
use isonomic_ui_extra::chat_thread::CHAT_COLUMN_WIDTH;
use isonomic_ui_extra::question_card::{Question, QuestionCard, QuestionOption};

struct Pane(Entity<QuestionCard>);

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(1200.)).h(px(600.)).child(self.0.clone())
    }
}

#[isonomic_ui::test]
fn a_question_is_as_wide_as_the_chat_column(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, pane) = cx.add_window_view(|window, cx| {
        let question = Question::new("plan", "Which plan?")
            .option(QuestionOption::new("a", "Basic"))
            .option(QuestionOption::new("b", "Pro"));
        Pane(cx.new(|cx| QuestionCard::new(window, cx).questions([question])))
    });
    pane.update(|window, cx| window.draw(cx).clear(cx));
    let card = pane.debug_bounds("question-card").expect("the card");
    assert_eq!(card.size.width, CHAT_COLUMN_WIDTH, "{card:?}");
}
