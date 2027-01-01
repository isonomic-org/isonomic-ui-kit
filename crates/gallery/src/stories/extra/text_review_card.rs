// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review, edit and save a short change log entry.

use crate::Story;
use isonomic_ui::component::{button::Button, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, prelude::FluentBuilder as _,
};
use isonomic_ui_extra::{
    common::Unanswered,
    text_review_card::{TextReviewAnswer, TextReviewCard, TextReviewEvent},
};

const DRAFT: &str = "You can now pin a saved view to the sidebar and open it with one click.";

/// The same draft before a decision and after it.
pub struct TextReviewCardStory {
    last: Option<TextReviewEvent>,
}

impl TextReviewCardStory {
    /// Start with a draft awaiting review.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { last: None })
    }
}

impl Story for TextReviewCardStory {
    fn title() -> &'static str {
        "Text review card"
    }

    fn description() -> &'static str {
        "Approve, edit, reject or skip a draft before it is used."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for TextReviewCardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let text: SharedString = match &self.last {
            Some(TextReviewEvent::Edit(text)) => text.clone(),
            _ => DRAFT.into(),
        };
        let card = TextReviewCard::new("review", "Review the summary", text)
            .purpose("For the release notes");
        let card = match self.last {
            Some(TextReviewEvent::Approve) => card.answered(TextReviewAnswer::Approved),
            Some(TextReviewEvent::Edit(_)) => card.answered(TextReviewAnswer::Edited),
            Some(TextReviewEvent::Reject) => card.answered(TextReviewAnswer::Rejected),
            Some(TextReviewEvent::Skip) => card.unanswered(Unanswered::Skipped),
            None => card.on_event(move |event, _, cx| {
                view.update(cx, |story, cx| {
                    story.last = Some(event);
                    cx.notify();
                });
            }),
        };
        v_flex()
            .gap_3()
            .child(card)
            .when(self.last.is_some(), |this| {
                this.child(
                    Button::new("again")
                        .label("Review again")
                        .on_click(cx.listener(|story, _, _, cx| {
                            story.last = None;
                            cx.notify();
                        })),
                )
            })
            .child(
                TextReviewCard::new("writing", "Review the summary", "")
                    .purpose("For the release notes")
                    .writing(true),
            )
            .child(
                TextReviewCard::new(
                    "record",
                    "Earlier draft",
                    "Saved views now support pinning.",
                )
                .answered(TextReviewAnswer::Edited),
            )
    }
}
