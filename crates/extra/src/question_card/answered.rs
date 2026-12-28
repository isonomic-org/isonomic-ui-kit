// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A question drawn frozen: read-only, with the answer it was given marked,
//! or the reason it was not answered.
//!
//! The question card holds only the questions that still wait. Once one is
//! answered, or the conversation moves on, or the request expires or is
//! withdrawn, it is drawn again with this element, in the same words and the
//! same order of options, so that history redraws exactly and an answered
//! question can never be answered twice.

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{ActiveTheme as _, Icon, StyledExt as _, h_flex, look, v_flex};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, TestSupportExt as _,
    Window, div, prelude::FluentBuilder as _, px,
};

use super::{Question, QuestionAnswer, Row, rows};
use crate::chat_thread::CHAT_COLUMN_WIDTH;
use crate::common::{Unanswered, unanswered_note};

/// What became of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestionOutcome {
    /// It was answered with this.
    Answered(QuestionAnswer),
    /// It was not answered, for this reason.
    Unanswered(Unanswered),
}

/// Which of the rows the answer picked, in row order.
fn picked(rows: &[Row], answer: &QuestionAnswer) -> Vec<bool> {
    rows.iter()
        .map(|row| match (answer, &row.answer) {
            (QuestionAnswer::Options(ids), QuestionAnswer::Option(id)) => ids.contains(id),
            (answer, row) => answer == row,
        })
        .collect()
}

/// What a screen reader hears for the whole question.
fn outcome_words(question: &Question, outcome: &QuestionOutcome) -> String {
    let rows = rows(question);
    let said = match outcome {
        QuestionOutcome::Answered(QuestionAnswer::Text(text)) => format!("answered: {text}"),
        QuestionOutcome::Answered(answer) => {
            let titles: Vec<&str> = rows
                .iter()
                .zip(picked(&rows, answer))
                .filter(|(_, on)| *on)
                .map(|(row, _)| row.title.as_ref())
                .collect();
            if titles.is_empty() {
                "answered".into()
            } else {
                format!("answered: {}", titles.join(", "))
            }
        }
        QuestionOutcome::Unanswered(why) => why.words().to_string(),
    };
    format!("{}, {said}", question.text)
}

/// A question that takes no more answers, drawn read-only.
#[derive(IntoElement)]
pub struct AnsweredQuestion {
    id: ElementId,
    style: StyleRefinement,
    question: Question,
    outcome: QuestionOutcome,
}

impl AnsweredQuestion {
    /// Draw `question` frozen with what became of it.
    pub fn new(id: impl Into<ElementId>, question: Question, outcome: QuestionOutcome) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            question,
            outcome,
        }
    }
}

impl Styled for AnsweredQuestion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AnsweredQuestion {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let success = theme.success;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let chip = look::ink::wash_strong(cx);
        let subtle = look::ink::subtle(cx);
        let hairline = look::ink::hairline(cx);

        let rows = rows(&self.question);
        let marks = match &self.outcome {
            QuestionOutcome::Answered(answer) => picked(&rows, answer),
            QuestionOutcome::Unanswered(_) => vec![false; rows.len()],
        };
        let anything_picked = marks.iter().any(|on| *on);
        let words = outcome_words(&self.question, &self.outcome);

        let lead = |n: usize, on: bool| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(22.))
                .rounded(corner::md(cx))
                .when(!on, |this| {
                    this.bg(chip)
                        .text_caption()
                        .font_medium()
                        .text_color(subtle)
                        .child(n.to_string())
                })
                .when(on, |this| {
                    this.text_color(success)
                        .child(Icon::new(AssetIcon::CheckmarkFilled).size(px(16.)))
                })
        };
        let option_rows = rows.iter().zip(marks).enumerate().map(|(ix, (row, on))| {
            h_flex()
                .gap_3()
                .min_h(px(36.))
                .pl(px(6.))
                .pr_2()
                .py_1()
                .rounded(radius + px(2.))
                .when(on, |this| this.bg(chip))
                // Once something was picked, the rest step back.
                .text_color(if on || !anything_picked { ink } else { quiet })
                .child(lead(ix + 1, on))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .when(on, |this| this.font_medium())
                                .child(row.title.clone()),
                        )
                        .when_some(row.summary.clone(), |this, summary| {
                            this.child(
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(subtle)
                                    .child(summary),
                            )
                        }),
                )
                .when(on, |this| {
                    this.child(
                        div()
                            .flex_none()
                            .text_caption()
                            .text_color(quiet)
                            .child("Chosen"),
                    )
                })
        });
        let own_words = match &self.outcome {
            QuestionOutcome::Answered(QuestionAnswer::Text(text)) => Some(text.clone()),
            _ => None,
        };
        let footer = match &self.outcome {
            QuestionOutcome::Unanswered(why) => Some(unanswered_note(*why, cx)),
            QuestionOutcome::Answered(_) => None,
        };

        v_flex()
            .id(self.id)
            .test_support()
            // As wide as the question it answered: the chat column.
            .w_full()
            .max_w(CHAT_COLUMN_WIDTH)
            .gap_2()
            .p_3()
            .rounded(radius_lg)
            .border_1()
            .border_color(hairline)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .role(Role::Group)
            .aria_label(words)
            .when_some(self.question.task.clone(), |this, task| {
                this.child(div().text_caption().text_color(quiet).child(task))
            })
            .child(div().font_medium().child(self.question.text.clone()))
            .when(!self.question.facts.is_empty(), |this| {
                this.child(v_flex().gap_0p5().children(self.question.facts.iter().map(
                    |(label, value)| {
                        h_flex()
                            .gap_2()
                            .text_caption()
                            .child(div().text_color(quiet).child(label.clone()))
                            .child(div().min_w_0().truncate().child(value.clone()))
                    },
                )))
            })
            .child(v_flex().gap_0p5().children(option_rows))
            .when_some(own_words, |this, text| {
                this.child(
                    h_flex()
                        .gap_3()
                        .min_h(px(36.))
                        .pl(px(6.))
                        .pr_2()
                        .py_1()
                        .rounded(radius + px(2.))
                        .bg(chip)
                        .child(lead(rows.len() + 1, true))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child("In your words"),
                                )
                                .child(
                                    div().child(SharedString::from(format!(
                                        "\u{201c}{text}\u{201d}"
                                    ))),
                                ),
                        ),
                )
            })
            .children(footer)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::question_card::QuestionOption;

    fn pick_one() -> Question {
        Question::new("q", "Which plan?")
            .option(QuestionOption::new("a", "Basic"))
            .option(QuestionOption::new("b", "Pro"))
            .option(QuestionOption::new("c", "Team"))
    }

    #[test]
    fn the_answer_given_is_the_one_marked() {
        let rows = rows(&pick_one());
        let one = QuestionAnswer::Option("b".into());
        assert_eq!(picked(&rows, &one), [false, true, false]);
        let some = QuestionAnswer::Options(vec!["a".into(), "c".into()]);
        assert_eq!(picked(&rows, &some), [true, false, true]);
        let words = QuestionAnswer::Text("Neither".into());
        assert_eq!(picked(&rows, &words), [false, false, false]);

        let approval = rows_of_approval();
        assert_eq!(picked(&approval, &QuestionAnswer::Decline), [false, true]);
    }

    fn rows_of_approval() -> Vec<Row> {
        rows(&Question::approval("q", "Send it?"))
    }

    #[test]
    fn a_frozen_question_says_what_became_of_it() {
        let q = pick_one();
        let answered = QuestionOutcome::Answered(QuestionAnswer::Option("c".into()));
        assert_eq!(outcome_words(&q, &answered), "Which plan?, answered: Team");
        let typed = QuestionOutcome::Answered(QuestionAnswer::Text("Later".into()));
        assert_eq!(outcome_words(&q, &typed), "Which plan?, answered: Later");
        let expired = QuestionOutcome::Unanswered(Unanswered::Expired);
        assert_eq!(
            outcome_words(&q, &expired),
            "Which plan?, Not answered \u{2013} the time ran out"
        );
    }
}
