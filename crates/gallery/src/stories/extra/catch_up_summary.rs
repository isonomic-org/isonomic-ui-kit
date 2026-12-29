// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the catch-up summary.

use crate::Story;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, IconName, TextRole as _,
    button::{Button, ButtonRounded, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div, prelude::FluentBuilder as _, px,
};
use isonomic_ui_extra::catch_up_summary::{CatchUpItem, CatchUpKind, CatchUpSummary};
use isonomic_ui_extra::common::pixel_mark;

/// What bookkeeping assistants did over a lunch break. The story keeps the
/// fold and says which jump was clicked.
pub struct CatchUpSummaryStory {
    folded: bool,
    opened: Option<String>,
    reply: Entity<InputState>,
}

fn items() -> Vec<CatchUpItem> {
    use CatchUpKind::*;
    vec![
        CatchUpItem::new("approve", NeedsYou, "Supplier run").action("Decide"),
        CatchUpItem::new("reply", NeedsYou, "Payment plan").action("Decide"),
        CatchUpItem::new("cards", Failed, "Card matches").action("Retry"),
        CatchUpItem::new("recon", Done, "Bank reconciliation").action("Open"),
        CatchUpItem::new("reminders", Done, "Payment reminders").action("Open"),
        CatchUpItem::new("payroll", Done, "Payroll draft").action("Open"),
        CatchUpItem::new("vat", Done, "VAT return").action("Open"),
        CatchUpItem::new("note", Note, "Budget"),
    ]
}

/// The quiet line under each item, by item id.
const DETAILS: &[(&str, &str)] = &[
    (
        "approve",
        "Waiting on: pay all 9 bills or hold the two over budget?",
    ),
    (
        "reply",
        "Waiting on: offer Northwind Dental three months or six?",
    ),
    (
        "cards",
        "Failed: the March ledger is locked, 201 lines waiting",
    ),
    ("recon", "Matched all 61 operating account lines"),
    ("reminders", "Sent 5 of 7, two bounced"),
    ("payroll", "Ready for Friday"),
    ("vat", "Filed for the first quarter"),
    ("note", "Spend today is $0.84 of the $5 daily budget"),
];

impl CatchUpSummaryStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let reply =
                cx.new(|cx| InputState::new(window, cx).placeholder("Reply to the assistant…"));
            // Repaint as the reply is typed, so the send button fills in.
            cx.observe(&reply, |_, _, cx| cx.notify()).detach();
            Self {
                folded: false,
                opened: None,
                reply,
            }
        })
    }
}

impl Story for CatchUpSummaryStory {
    fn title() -> &'static str {
        "Catch-up summary"
    }

    fn description() -> &'static str {
        "What happened while you were away, as a card that folds to a divider."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for CatchUpSummaryStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fold = cx.entity();
        let open = cx.entity();
        let typed = !self.reply.read(cx).value().is_empty();
        let theme = cx.theme();
        v_flex()
            .w_full()
            .max_w(px(600.))
            .gap_3()
            .child(
                h_flex().justify_end().child(
                    div()
                        .px_3p5()
                        .py_2()
                        .rounded(px(18.))
                        .bg(theme.muted)
                        .text_body_large()
                        .child("Close March before Friday \u{2013} ping me if you need anything."),
                ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .text_body_large()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .rounded(corner::sm(cx))
                            .bg(theme.muted)
                            .child(pixel_mark(
                                "catch-up-mark".into(),
                                "Assistant",
                                theme.chart_5,
                                false,
                                true,
                                3.,
                            )),
                    )
                    .child("On it. I\u{2019}ll split it into tasks and keep going while you\u{2019}re out."),
            )
            .child(
                DETAILS
                    .iter()
                    .fold(
                        CatchUpSummary::new("lunch", "2 h 10 min", items()),
                        |summary, (item, text)| summary.detail(*item, *text),
                    )
                    .folded(self.folded)
                    .on_fold(move |_, cx| {
                        fold.update(cx, |this, cx| {
                            this.folded = !this.folded;
                            cx.notify();
                        })
                    })
                    .on_open(move |id, _, cx| {
                        open.update(cx, |this, cx| {
                            this.opened = Some(id.to_string());
                            cx.notify();
                        })
                    }),
            )
            .child(
                h_flex()
                    .h(px(48.))
                    .pl_2()
                    .pr_2()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .shadow_sm()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.reply).appearance(false)),
                    )
                    .child(
                        // A filled round send: gray until there is a reply.
                        Button::new("send")
                            .primary()
                            .icon(IconName::ArrowUp)
                            .rounded(ButtonRounded::Size(px(14.)))
                            .accessibility_label("Send")
                            .disabled(!typed)
                            .when(!typed, |this| {
                                this.bg(theme.muted_foreground)
                                    .text_color(theme.background)
                            }),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(match &self.opened {
                        Some(id) => format!("Jumped to: {id}"),
                        None => "Click the header to fold it to a divider; Escape or Got it does too.".into(),
                    }),
            )
    }
}
