// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the relay run card.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, IconName, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};
use isonomic_ui_extra::relay_run::{RelayAgent, RelayEvent, RelayRun};

/// A month-end close passing from agent to agent, and one that finished.
pub struct RelayRunStory {
    paused: bool,
    last: SharedString,
}

impl RelayRunStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            paused: false,
            last: "Running".into(),
        })
    }
}

impl Story for RelayRunStory {
    fn title() -> &'static str {
        "Relay run"
    }

    fn description() -> &'static str {
        "One run passed from agent to agent, on a single card."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for RelayRunStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let story = cx.entity();
        let agents = || {
            [
                RelayAgent::new("Collector").role("Gathers"),
                RelayAgent::new("Preparer").role("Drafts"),
                RelayAgent::new("Checker").role("Ties out"),
                RelayAgent::new("Poster").role("Posts"),
            ]
        };
        let mut running = RelayRun::new("close-run", "Month-end close")
            .task("Supplier statement match")
            .elapsed("4:12")
            .cost("$1.53");
        for agent in agents() {
            running = running.agent(agent);
        }
        let running = running
            .current(1)
            .progress(0.4)
            .event(RelayEvent::new(
                IconName::Search,
                "Collected 14 statements",
                "0:38",
            ))
            .event(
                RelayEvent::new(IconName::FileText, "Handed to Preparer", "1:05")
                    .note("statements.zip"),
            )
            .event(RelayEvent::new(
                IconName::Check,
                "Matched 9 of 14 suppliers",
                "3:51",
            ))
            .doing("matching the last 5 suppliers")
            .paused(self.paused)
            .on_pause(move |paused, _, cx| {
                story.update(cx, |this, cx| {
                    this.paused = paused;
                    this.last = if paused { "Paused" } else { "Running" }.into();
                    cx.notify();
                })
            });

        let mut finished = RelayRun::new("done-run", "Payroll journal")
            .task("March payroll")
            .elapsed("6:40")
            .cost("$0.92");
        for agent in agents() {
            finished = finished.agent(agent);
        }
        let finished = finished
            .event(RelayEvent::new(
                IconName::Check,
                "Posted to the ledger",
                "6:40",
            ))
            .doing("Every step done");

        v_flex()
            .gap_4()
            .child(running)
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
            .child(finished)
    }
}
