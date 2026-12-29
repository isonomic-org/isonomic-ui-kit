// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the usage meter.

use std::time::Duration;

use crate::Story;
use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::{ActiveTheme as _, Sizable as _, button::Button, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};
use isonomic_ui_extra::usage_meter::{
    UsageHistory, UsageLevel, UsageLimit, UsageMeter, UsageModel, UsagePart, UsageSummary,
};

/// Tokens (thousands) a day for three made-up models over 18 days, with the
/// price per thousand tokens of each.
const MODEL_DAYS: [(&str, f64, [f64; 18]); 3] = [
    (
        "Large",
        0.012,
        [
            210., 260., 240., 90., 60., 330., 310., 360., 290., 340., 120., 80., 420., 460., 440.,
            480., 150., 110.,
        ],
    ),
    (
        "Medium",
        0.004,
        [
            320., 300., 340., 120., 90., 360., 380., 350., 400., 390., 150., 100., 410., 380.,
            420., 430., 160., 120.,
        ],
    ),
    (
        "Small",
        0.001,
        [
            520., 540., 600., 300., 240., 610., 650., 640., 700., 690., 310., 260., 720., 760.,
            740., 780., 330., 280.,
        ],
    ),
];

/// Opens on a month with room left and a month that ran low, switched by
/// period. Then the summary card for one week of three models, with a button
/// that swaps in the week before so the day bars ease to their new heights,
/// and under it a team's model spend over a month against its budget, by
/// model, on pace to run over. Last, a summary of eighteen days so far close
/// to their budget.
pub struct UsageMeterStory {
    period: SharedString,
    last: SharedString,
    /// Whether the summary at the top shows the week before.
    week_before: bool,
}

impl UsageMeterStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            period: "this".into(),
            last: "Nothing pressed yet".into(),
            week_before: false,
        })
    }
}

impl Story for UsageMeterStory {
    fn title() -> &'static str {
        "Usage meter"
    }

    fn description() -> &'static str {
        "How much of a plan's allowance is used, and on what."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for UsageMeterStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let periods = cx.entity();
        let actions = periods.clone();
        // (invoices, receipts, statements, exports) and the days of the period.
        let (amounts, days): ([f64; 4], Vec<Option<f64>>) = if self.period.as_ref() == "week" {
            (
                [620., 310., 140., 40.],
                [150., 210., 190., 40., 30., 260., 230.]
                    .into_iter()
                    .map(Some)
                    .collect(),
            )
        } else if self.period.as_ref() == "this" {
            (
                [1840., 960., 410., 130.],
                [
                    150., 210., 190., 40., 30., 260., 240., 280., 230., 250., 60., 50., 300., 310.,
                    330.,
                ]
                .into_iter()
                .map(Some)
                .chain([None; 6])
                .collect(),
            )
        } else {
            (
                [2380., 1270., 560., 210.],
                [
                    180., 220., 60., 40., 250., 270., 240., 260., 230., 70., 50., 280., 300., 290.,
                    270., 250., 80., 60., 310., 320., 104.,
                ]
                .into_iter()
                .map(Some)
                .collect(),
            )
        };

        let swap = cx.entity();
        let week_before = self.week_before;
        v_flex()
            .gap_3()
            .child(
                UsageMeter::new("plan-usage", 5000.)
                    .title("Harbour Books")
                    .plan("Team plan")
                    .renews_in(Duration::from_secs(12 * 86_400))
                    .unit("documents")
                    .period("this", "This month")
                    .period("last", "Last month")
                    .period("week", "7 days")
                    .selected_period(self.period.clone())
                    .part(UsagePart::new("Invoices read", amounts[0]))
                    .part(UsagePart::new("Receipts matched", amounts[1]))
                    .part(UsagePart::new("Statements imported", amounts[2]))
                    .part(UsagePart::new("Exports", amounts[3]))
                    .daily(days)
                    .limit(UsageLimit::new("Seats", 9.).cap(10.))
                    .limit(UsageLimit::new("Storage", 2.4).cap(8.).unit("GB"))
                    .limit(UsageLimit::new("Ledgers", 6.))
                    .on_period_change(move |id, _, cx| {
                        let id = id.clone();
                        periods.update(cx, |this, cx| {
                            this.period = id;
                            cx.notify();
                        })
                    })
                    .on_action(move |level, _, cx| {
                        let line = match level {
                            UsageLevel::Fine => "Pressed with room left",
                            UsageLevel::Low => "Pressed while running low",
                            UsageLevel::Out => "Pressed with nothing left",
                        };
                        actions.update(cx, |this, cx| {
                            this.last = line.into();
                            cx.notify();
                        })
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
            .child(
                h_flex().child(
                    Button::new("summary-week")
                        .small()
                        .pressable(true)
                        .label(if week_before {
                            "Show this week"
                        } else {
                            "Show the week before"
                        })
                        .on_click(move |_, _, cx| {
                            swap.update(cx, |this, cx| {
                                this.week_before = !this.week_before;
                                cx.notify();
                            })
                        }),
                ),
            )
            .child({
                let week = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
                // The week before is the next seven made-up days, a little lighter.
                let (days, scale, previous) = if week_before {
                    (7..14, 2.1, 31.8)
                } else {
                    (0..7, 2.5, 26.4)
                };
                let history = MODEL_DAYS.iter().fold(
                    UsageHistory::new(week).budget(60.),
                    |history, (name, price, tokens)| {
                        history.model(UsageModel::new(
                            *name,
                            tokens[days.clone()]
                                .iter()
                                .map(|k| (k * 1000., k * price * scale)),
                        ))
                    },
                );
                UsageSummary::new("week-usage", history).previous_cost(previous)
            })
            .child({
                let theme = cx.theme();
                let colors = [theme.chart_1, theme.chart_2, theme.chart_3];
                let days: Vec<String> = (1..=30).map(|d| format!("Jun {d}")).collect();
                let history = MODEL_DAYS.iter().fold(
                    UsageHistory::new(days).budget(140.),
                    |history, (name, price, days)| {
                        history.model(UsageModel::new(
                            *name,
                            days.iter().map(|k| (k * 1000., k * price)),
                        ))
                    },
                );
                UsageMeter::new("model-spend", 4_000_000.)
                    .title("Research team")
                    .plan("Model usage, June")
                    .renews_in(Duration::from_secs(12 * 86_400))
                    .unit("tokens")
                    .part(UsagePart::new("Large", 4_350_000. * 0.2).color(colors[0]))
                    .part(UsagePart::new("Medium", 4_720_000. * 0.2).color(colors[1]))
                    .part(UsagePart::new("Small", 9_870_000. * 0.2).color(colors[2]))
                    .history(history)
            })
            .child({
                let days: Vec<String> = (1..=18).map(|d| format!("Jun {d}")).collect();
                let history = MODEL_DAYS.iter().fold(
                    UsageHistory::new(days).budget(110.),
                    |history, (name, price, days)| {
                        history.model(UsageModel::new(
                            *name,
                            days.iter().map(|k| (k * 1000., k * price * 1.4)),
                        ))
                    },
                );
                UsageSummary::new("month-usage", history)
                    .previous_cost(98.)
                    .budget_label("June budget")
            })
    }
}
