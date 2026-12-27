// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the rate limit scheduler.

use crate::Story;
use isonomic_ui::component::v_flex;
use std::time::Duration;

use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Task, Window, prelude::FluentBuilder as _,
};
use isonomic_ui_extra::rate_limit_scheduler::{
    QueuedCall, RateLimit, RateLimitCard, RateLimitScheduler, ScheduledRun,
};

/// Opens on the day's forecast against a limit of 120k tokens a minute:
/// one run already going, three planned, a nightly batch marked, and today
/// running a little above plan. Picking a run draws its own curve; a picked
/// run moves with Left and Right, Spread out moves the planned runs apart
/// and Add run plans another.
///
/// Under it, the compact card for a model's per-minute limits: requests run
/// out, the card turns throttled and counts down to a retry with two calls
/// waiting, then capacity comes back.
pub struct RateLimitSchedulerStory {
    runs: Vec<ScheduledRun>,
    picked: Option<SharedString>,
    added: u32,
    second: u32,
    _tick: Task<()>,
}

fn runs() -> Vec<ScheduledRun> {
    vec![
        ScheduledRun::new("triage", "Inbox triage", 9 * 60, 120, 46).running(true),
        ScheduledRun::new("research", "Lead research", 11 * 60 + 30, 420, 82),
        ScheduledRun::new("report", "Report writer", 15 * 60 + 30, 300, 74),
        ScheduledRun::new("review", "Code review", 18 * 60 + 30, 160, 36),
    ]
}

/// What was used this morning, in thousands of tokens a minute.
fn history() -> Vec<(u32, u32)> {
    [
        (360, 0),
        (480, 0),
        (510, 2),
        (540, 30),
        (555, 38),
        (570, 32),
        (585, 33),
        (600, 22),
        (615, 18),
        (630, 14),
    ]
    .into_iter()
    .collect()
}

/// The compact card's scene at second `t` of its twenty-second loop:
/// requests spent, the retry countdown, and how many calls wait.
fn card_scene(t: u32) -> (u32, Option<u32>, usize) {
    match t {
        0..10 => (30 + t * 2, None, 0),
        10..18 => (50, Some(17 - t), if t < 14 { 2 } else { 1 }),
        _ => (12, None, 0),
    }
}

impl RateLimitSchedulerStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let ticker = cx.spawn(
                async move |this: isonomic_ui::WeakEntity<Self>, cx: &mut isonomic_ui::AsyncApp| {
                    loop {
                        cx.background_executor().timer(Duration::from_secs(1)).await;
                        let alive = this.update(cx, |this, cx| {
                            this.second += 1;
                            cx.notify();
                        });
                        if alive.is_err() {
                            break;
                        }
                    }
                },
            );
            Self {
                runs: runs(),
                picked: Some("research".into()),
                added: 0,
                second: 0,
                _tick: ticker,
            }
        })
    }
}

impl Story for RateLimitSchedulerStory {
    fn title() -> &'static str {
        "Rate limit scheduler"
    }

    fn description() -> &'static str {
        "A forecast of token use against a per-minute limit, over the day's runs."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for RateLimitSchedulerStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pick = cx.entity();
        let shift = cx.entity();
        let spread = cx.entity();
        let add = cx.entity();
        v_flex()
            .w_full()
            .gap_4()
            .child(
                RateLimitScheduler::new("day-forecast", 120, self.runs.clone())
                    .now(10 * 60 + 30)
                    .history(history())
                    .marker(23 * 60, "Nightly batch")
                    .picked(self.picked.clone())
                    .pace(12)
                    .on_pick(move |id, _, cx| {
                        pick.update(cx, |this, cx| {
                            this.picked = id.cloned();
                            cx.notify();
                        })
                    })
                    .on_shift(move |id, start, _, cx| {
                        shift.update(cx, |this, cx| {
                            if let Some(run) = this.runs.iter_mut().find(|r| &r.id == id) {
                                run.start = start;
                            }
                            cx.notify();
                        })
                    })
                    .on_spread(move |runs, _, cx| {
                        spread.update(cx, |this, cx| {
                            this.runs = runs;
                            cx.notify();
                        })
                    })
                    .on_add(move |_, cx| {
                        add.update(cx, |this, cx| {
                            this.added += 1;
                            let id: SharedString = format!("added-{}", this.added).into();
                            this.runs.push(ScheduledRun::new(
                                id.clone(),
                                format!("New run {}", this.added),
                                20 * 60,
                                180,
                                40,
                            ));
                            this.picked = Some(id);
                            cx.notify();
                        })
                    }),
            )
            .child({
                let (requests, retry, waiting) = card_scene(self.second % 20);
                let resets = 60 - self.second % 60;
                let queued = [
                    QueuedCall::new("c1", "draft_reply", "requests").source("1.2k tok"),
                    QueuedCall::new("c2", "classify_receipts", "requests").source("8.4k tok"),
                ];
                RateLimitCard::new(
                    "model-limits",
                    vec![
                        RateLimit::new("requests", "Requests", 50, 60).spent(requests, resets),
                        RateLimit::new("input", "Input tokens", 400_000, 60)
                            .spent(118_000 + self.second % 20 * 4_000, resets),
                        RateLimit::new("output", "Output tokens", 80_000, 60).spent(9_600, resets),
                    ],
                )
                .model("ledger-large \u{b7} Tier 2")
                .queued(queued[..waiting].to_vec())
                .when_some(retry, |this, left| this.retry_after(left, 8))
                .on_retry(|_, _| {})
            })
    }
}
