// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent metro map.

use crate::Story;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
};
use isonomic_ui_extra::agent_metro_map::{
    AgentMetroMap, LabelSide, LineStatus, MetroLine, MetroStation, StationStatus,
};

/// A made-up release with a lead, a coder and a writer, waiting on your
/// approval to ship, and an onboarding run that hasn't started yet.
pub struct AgentMetroMapStory {
    approved: bool,
}

impl AgentMetroMapStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { approved: false })
    }
}

impl Story for AgentMetroMapStory {
    fn title() -> &'static str {
        "Agent metro map"
    }

    fn description() -> &'static str {
        "A multi-agent run as a metro map: a line per agent, a station per step, interchanges where work is handed over and a train on each line."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

fn release(approved: bool) -> (Vec<MetroStation>, Vec<MetroLine>) {
    let mut ship = MetroStation::new("ship", "Ship", 5, 1).detail("Release 3.1 to all users.");
    if !approved {
        ship = ship.status(StationStatus::Waiting);
    }
    let stations = vec![
        MetroStation::new("brief", "Brief", 0, 1).detail("Read the request and the error logs."),
        MetroStation::new("split", "Share out", 1, 1).duration("55s"),
        MetroStation::new("fix", "Make patch", 2, 0)
            .label_side(LabelSide::Above)
            .tools(["Repository", "Terminal"])
            .duration("5m 48s"),
        MetroStation::new("tests", "Tests", 3, 0)
            .label_side(LabelSide::Above)
            .tools(["Terminal"])
            .duration("3m 05s"),
        MetroStation::new("notes", "Sum it up", 2, 2).duration("1m 20s"),
        MetroStation::new("review", "Review", 4, 1).duration("1m 45s"),
        ship,
    ];
    let lead =
        MetroLine::new("lead", "Lead", ["brief", "split", "review", "ship"]).model("Large model");
    let lead = if approved {
        lead.status(LineStatus::Done)
    } else {
        lead.at("ship")
    };
    let lines = vec![
        lead,
        MetroLine::new("coder", "Coder", ["split", "fix", "tests", "review"])
            .model("Code model")
            .status(LineStatus::Done),
        MetroLine::new("writer", "Writer", ["split", "notes", "review"])
            .model("Small model")
            .status(LineStatus::Done),
    ];
    (stations, lines)
}

fn onboarding() -> (Vec<MetroStation>, Vec<MetroLine>) {
    (
        vec![
            MetroStation::new("hello", "Welcome", 0, 0),
            MetroStation::new("account", "Account", 1, 0),
            MetroStation::new("import", "Import data", 2, 1),
            MetroStation::new("invite", "Invite team", 2, 0),
            MetroStation::new("tour", "Tour", 3, 0),
        ],
        vec![
            MetroLine::new("guide", "Guide", ["hello", "account", "invite", "tour"]).at("account"),
            MetroLine::new("loader", "Loader", ["account", "import", "tour"])
                .status(LineStatus::Idle),
        ],
    )
}

impl Render for AgentMetroMapStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let (stations, lines) = release(self.approved);
        let (start, guides) = onboarding();
        v_flex()
            .gap_6()
            .child(
                AgentMetroMap::new("metro-release", stations, lines)
                    .title("Launch 3.1")
                    .on_approve(move |_, _, cx| {
                        view.update(cx, |this, cx| {
                            this.approved = true;
                            cx.notify();
                        });
                    })
                    .on_reject(|_, _, _| {}),
            )
            .child(AgentMetroMap::new("metro-onboarding", start, guides).title("Onboarding"))
    }
}
