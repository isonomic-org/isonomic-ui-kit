// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the activity recap.

use crate::Story;
use isonomic_ui::component::IconName;
use isonomic_ui::{App, AppContext as _, Context, Entity, IntoElement, Render, Window};
use isonomic_ui_extra::activity_recap::{ActivityRecap, RecapBucket, RecapItem, RecapLane};

/// A bookkeeping team's night, hour by hour. The story keeps the bar the
/// pointer is on.
pub struct ActivityRecapStory {
    picked: Option<usize>,
}

impl ActivityRecapStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { picked: None })
    }
}

impl Story for ActivityRecapStory {
    fn title() -> &'static str {
        "Activity recap"
    }

    fn description() -> &'static str {
        "A day's work as a stacked bar chart over time, then lanes of what needs review, what failed and what's done."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ActivityRecapStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use RecapLane::*;
        let pick = cx.entity();
        ActivityRecap::new(
            "overnight",
            "While you were away",
            vec![
                RecapBucket::new("6:40 pm", 1, 0, 0),
                RecapBucket::new("8 pm", 6, 0, 0),
                RecapBucket::new("9 pm", 1, 0, 0),
                RecapBucket::new("10 pm", 4, 0, 0),
                RecapBucket::new("11 pm", 0, 0, 0),
                RecapBucket::new("12 am", 5, 0, 0),
                RecapBucket::new("1 am", 0, 0, 0),
                RecapBucket::new("2 am", 0, 0, 0),
                RecapBucket::new("3 am", 0, 0, 0),
                RecapBucket::new("4 am", 0, 0, 0),
                RecapBucket::new("5 am", 4, 0, 1),
                RecapBucket::new("6 am", 2, 1, 0),
                RecapBucket::new("7 am", 3, 0, 1),
                RecapBucket::new("8:10 am", 0, 0, 0),
            ],
            vec![
                RecapItem::new(
                    "r1",
                    Review,
                    "Approve Friday's supplier run, $14,822.10",
                    "Payables \u{b7} over the limit",
                )
                .time("2:14 am")
                .icon(IconName::Inbox),
                RecapItem::new(
                    "r2",
                    Review,
                    "Post the March accruals",
                    "Ledger \u{b7} all 212 lines balance",
                )
                .time("4:37 am")
                .action("Post")
                .icon(IconName::BookOpen),
                RecapItem::new(
                    "f1",
                    Failed,
                    "Post 201 card matches",
                    "March is locked in the ledger",
                )
                .time("3:02 am")
                .icon(IconName::HardDrive),
                RecapItem::new(
                    "d1",
                    Done,
                    "Matched operating account lines",
                    "every line matched",
                )
                .count(61)
                .time("7:05 pm")
                .icon(IconName::Check),
                RecapItem::new("d2", Done, "Filed receipts from the inbox", "")
                    .count(43)
                    .time("8:10 pm")
                    .icon(IconName::FileText),
                RecapItem::new("d3", Done, "Sent payment reminders", "4 marked urgent")
                    .count(17)
                    .time("10:30 pm")
                    .icon(IconName::Bell),
            ],
        )
        .since("Since 6:40 pm", "13h 30m")
        .picked(self.picked)
        .on_pick(move |ix, _, cx| {
            pick.update(cx, |this, cx| {
                this.picked = ix;
                cx.notify();
            })
        })
    }
}
