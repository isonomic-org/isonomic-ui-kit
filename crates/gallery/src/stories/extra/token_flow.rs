// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the token flow.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
};
use isonomic_ui_extra::token_flow::{
    OutcomeTone, SourceKind, TokenFlow, TokenLink, TokenModel, TokenOutcome, TokenSource,
};

/// A made-up support run across three models, and a small one still going.
pub struct TokenFlowStory;

impl TokenFlowStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for TokenFlowStory {
    fn title() -> &'static str {
        "Token flow"
    }

    fn description() -> &'static str {
        "Where a run's tokens and cost went: from what filled the prompt, through each model, to what came of it."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for TokenFlowStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let sources = [
            TokenSource::new("system", "Instructions").kind(SourceKind::System),
            TokenSource::new("user", "Customer messages").kind(SourceKind::User),
            TokenSource::new("tools", "Lookup data")
                .kind(SourceKind::Tool)
                .apps(["Orders", "Refunds", "Tickets"])
                .total(6),
            TokenSource::new("memory", "Past cases").kind(SourceKind::Memory),
            TokenSource::new("policy", "Return rules").kind(SourceKind::File),
        ];
        let models = [
            TokenModel::new("large", "Large reasoning")
                .price(6.)
                .color(theme.blue),
            TokenModel::new("medium", "Medium general")
                .price(2.5)
                .color(theme.magenta),
            TokenModel::new("small", "Small fast").price(0.4),
        ];
        let outcomes = [
            TokenOutcome::new("done", "Reply sent"),
            TokenOutcome::new("retry", "Retried").tone(OutcomeTone::Retried),
            TokenOutcome::new("cancel", "Cancelled").tone(OutcomeTone::Wasted),
        ];
        let links = [
            TokenLink::new("system", "large", 7_200.),
            TokenLink::new("system", "medium", 7_200.),
            TokenLink::new("user", "large", 11_200.),
            TokenLink::new("tools", "large", 83_200.),
            TokenLink::new("tools", "medium", 36_800.),
            TokenLink::new("tools", "small", 25_600.),
            TokenLink::new("memory", "medium", 16_800.),
            TokenLink::new("policy", "large", 9_600.),
            TokenLink::new("policy", "small", 4_800.),
            TokenLink::new("large", "done", 89_600.),
            TokenLink::new("large", "retry", 21_600.),
            TokenLink::new("medium", "done", 48_800.),
            TokenLink::new("medium", "cancel", 12_000.),
            TokenLink::new("small", "done", 24_000.),
            TokenLink::new("small", "retry", 6_400.),
        ];

        let live = TokenFlow::new(
            "token-flow-live",
            [
                TokenSource::new("sys", "Instructions"),
                TokenSource::new("ask", "Question").kind(SourceKind::User),
            ],
            [TokenModel::new("one", "Small fast").price(0.4)],
            [TokenOutcome::new("ok", "Answered")],
            [
                TokenLink::new("sys", "one", 2_400.),
                TokenLink::new("ask", "one", 600.),
                TokenLink::new("one", "ok", 3_000.),
            ],
        )
        .title("Quick question")
        .streaming(true)
        .height(160.);

        v_flex()
            .items_start()
            .gap_6()
            .child(
                TokenFlow::new("token-flow", sources, models, outcomes, links)
                    .title("Answer a return question")
                    .previous(Some(232_000.), Some(1.12)),
            )
            .child(live)
    }
}
