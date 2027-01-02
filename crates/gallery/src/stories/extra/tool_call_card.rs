// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the tool call card.

use std::time::Duration;

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, IconName, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Task, Window, div, px,
};
use isonomic_ui_extra::inline_diff_review::InlineDiffReview;
use isonomic_ui_extra::terminal_output::{RunStatus, TerminalLine, TerminalOutput};
use isonomic_ui_extra::tool_call_card::{ToolCallCard, ToolCallGroup, ToolCallStatus};

/// Shows a group whose last call runs, fails, and succeeds when retried.
pub struct ToolCallCardStory {
    last: ToolCallStatus,
    _run: Task<()>,
}

impl ToolCallCardStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            last: ToolCallStatus::Running,
            _run: Self::finish_later(ToolCallStatus::Failed, cx),
        })
    }

    /// Let the running call end this way after a few seconds.
    fn finish_later(outcome: ToolCallStatus, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            this.update(cx, |this, cx| {
                this.last = outcome;
                cx.notify();
            })
            .ok();
        })
    }
}

impl Story for ToolCallCardStory {
    fn title() -> &'static str {
        "Tool call card"
    }

    fn description() -> &'static str {
        "One tool call of an assistant on a single line."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ToolCallCardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let story = cx.entity();
        let posting = match self.last {
            ToolCallStatus::Running => "Posting the journal entry",
            ToolCallStatus::Success => "Posted the journal entry",
            ToolCallStatus::Failed => "Could not post the journal entry",
        };

        v_flex()
            .gap_3()
            .max_w(px(520.))
            .child(
                ToolCallGroup::new("turn")
                    .label("Used 3 tools")
                    .default_open(true)
                    .call(
                        ToolCallCard::new("search", "ledger.search", ToolCallStatus::Success)
                            .icon(IconName::Search)
                            .summary("Searched March for unmatched payments")
                            .arguments(r#"{"period":"2026-03","status":"unmatched","limit":50}"#)
                            .result(
                                r#"{"count":3,"entries":[{"id":"pay_8841","amount":1240.5,"payee":"Harbour Supply"},{"id":"pay_8857","amount":310,"payee":"Northgate Print"},{"id":"pay_8902","amount":87.25,"payee":null}]}"#,
                            )
                            .duration(Duration::from_millis(1420)),
                    )
                    .call(
                        ToolCallCard::new("rates", "fx.rate", ToolCallStatus::Success)
                            .icon(IconName::Globe)
                            .summary("Looked up the rate for 31 March")
                            .arguments(r#"{"from":"USD","to":"EUR","on":"2026-03-31"}"#)
                            .result("0.9214")
                            .duration(Duration::from_millis(380)),
                    )
                    .call(
                        ToolCallCard::new("post", "journal.post", self.last)
                            .icon(IconName::FileText)
                            .summary(posting)
                            .arguments(r#"{"entry":"accrual","amount":1637.75,"period":"2026-03"}"#)
                            .when_result(self.last)
                            .error("The period is locked. Reopen March or post to April.")
                            .on_retry(move |_, cx| {
                                story.update(cx, |this, cx| {
                                    this.last = ToolCallStatus::Running;
                                    this._run = Self::finish_later(ToolCallStatus::Success, cx);
                                    cx.notify();
                                })
                            }),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("The last call fails after four seconds. Retry lets it through."),
            )
            .child(
                ToolCallCard::new("invoices", "invoices.list", ToolCallStatus::Success)
                    .icon(IconName::FileText)
                    .summary("Listed open invoices for Harbour Supply")
                    .arguments(
                        r#"{"customer":"harbour-supply","status":"open","sort":"due","limit":20}"#,
                    )
                    .result(
                        r#"[{"id":"inv_2291","due":"2026-03-14","amount":1240.5},{"id":"inv_2307","due":"2026-03-28","amount":310},{"id":"inv_2315","due":"2026-04-04","amount":87.25}]"#,
                    )
                    .duration(Duration::from_millis(640))
                    .result_preview(true),
            )
            .child(
                ToolCallCard::new("note", "notes.read", ToolCallStatus::Success)
                    .icon(IconName::BookOpen)
                    .summary("Read the close checklist")
                    .arguments(r#"{"path":"finance/close-checklist.md"}"#)
                    .result("Lock the period after accruals post.\nSend the summary to the owner.")
                    .duration(Duration::from_millis(95))
                    .result_preview(true)
                    .foldable_arguments(false)
                    .default_open(true),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        "Folded cards can preview what came back; open ones can fold their \
                         arguments down to the names of their fields.",
                    ),
            )
            .child(
                // A question the person answered, on two lines.
                ToolCallCard::new("ask", "ask_user", ToolCallStatus::Success)
                    .icon(IconName::Info)
                    .question("Which account should the unbilled March hours be booked to?")
                    .summary("The open project, not the retainer")
                    .duration(Duration::from_secs(41)),
            )
            .child(
                // A file edit opens to the change it made.
                ToolCallCard::new("edit", "files.edit", ToolCallStatus::Success)
                    .icon(IconName::FileText)
                    .summary("contracts/terms.md")
                    .arguments(r#"{"path":"contracts/terms.md"}"#)
                    .detail(
                        InlineDiffReview::new(
                            "terms-change",
                            "Invoices are due within thirty days.",
                            "Invoices are due within 14 days of delivery.",
                        )
                        .title("Edits to the terms")
                        .read_only(true),
                    )
                    .duration(Duration::from_millis(210))
                    .default_open(true),
            )
            .child(
                // A command opens to its output.
                ToolCallCard::new("build", "shell.run", ToolCallStatus::Success)
                    .icon(IconName::SquareTerminal)
                    .summary("npm run build")
                    .detail(
                        TerminalOutput::new("build-output", "npm run build")
                            .lines(vec![
                                TerminalLine::new("> bakery@1.4.0 build"),
                                TerminalLine::new("compiled 42 files in 1.8s"),
                                TerminalLine::info("dist/ is ready"),
                            ])
                            .status(RunStatus::Succeeded)
                            .exit_code(0)
                            .time(Duration::from_millis(1800)),
                    )
                    .duration(Duration::from_millis(1900)),
            )
    }
}

/// Adds the result only once the call has returned one.
trait WhenResult {
    fn when_result(self, status: ToolCallStatus) -> Self;
}

impl WhenResult for ToolCallCard {
    fn when_result(self, status: ToolCallStatus) -> Self {
        match status {
            ToolCallStatus::Success => self.result(r#"{"posted":true,"entry_id":"je_2291"}"#),
            ToolCallStatus::Running | ToolCallStatus::Failed => self,
        }
    }
}
