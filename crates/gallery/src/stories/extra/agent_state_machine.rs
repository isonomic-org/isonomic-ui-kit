// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent state machine.

use crate::Story;
use isonomic_ui::assets::IconName;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window,
};
use isonomic_ui_extra::agent_state_machine::{
    AgentStateMachine, MachineState, MachineTransition, StateKind,
};

/// A made-up research agent that can wait for approval; Approve moves it on.
pub struct AgentStateMachineStory {
    current: SharedString,
}

impl AgentStateMachineStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            current: "ask".into(),
        })
    }
}

impl Story for AgentStateMachineStory {
    fn title() -> &'static str {
        "Agent state machine"
    }

    fn description() -> &'static str {
        "One agent as a state diagram: states as cards, transitions with counts, retries as loops and the current state glowing."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentStateMachineStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let states = [
            MachineState::new("plan", "Planning")
                .color(theme.magenta)
                .tools(["Tracker", "Docs"])
                .apps([IconName::Task, IconName::Document])
                .visits(3)
                .time(7_000.)
                .at(0, 0)
                .description("Works out what to look up next"),
            MachineState::new("recall", "Recalling notes")
                .color(theme.blue)
                .tools(["Notes"])
                .apps([IconName::Notebook])
                .at(0, 1),
            MachineState::new("tool", "Using a tool")
                .color(theme.cyan)
                .tools(["Repo", "Search", "Docs", "Sheets"])
                .apps([IconName::Code, IconName::Search, IconName::DataBase])
                .visits(4)
                .time(23_000.)
                .at(1, 0),
            MachineState::new("ask", "Holding for you")
                .kind(StateKind::Waiting)
                .tools(["Chat"])
                .apps([IconName::Chat])
                .visits(1)
                .time(36_000.)
                .at(1, 1)
                .description("Wants to open a change request on the app repo"),
            MachineState::new("hand", "Handing off")
                .color(theme.yellow)
                .tools(["Helper", "Repo"])
                .apps([IconName::AiAgent, IconName::Code])
                .at(1, 2),
            MachineState::new("read", "Reading results")
                .color(theme.green)
                .tools(["Repo", "Docs"])
                .apps([IconName::Document, IconName::Code])
                .visits(1)
                .time(4_000.)
                .at(2, 0),
            MachineState::new("check", "Running checks")
                .color(theme.green)
                .tools(["Tests"])
                .apps([IconName::TestTool])
                .at(2, 1),
            MachineState::new("fail", "Gave up")
                .kind(StateKind::Error)
                .tools(["Repo"])
                .apps([IconName::Code])
                .at(2, 2),
            MachineState::new("write", "Writing answer")
                .color(theme.magenta)
                .tools(["Editor", "Chat"])
                .apps([IconName::Edit, IconName::Chat])
                .at(3, 0),
            MachineState::new("done", "Done")
                .kind(StateKind::Final)
                .at(3, 1),
        ];
        let transitions = [
            MachineTransition::new("plan", "tool", "lacks facts").count(3),
            MachineTransition::new("tool", "tool", "slow, try again")
                .count(1)
                .detail("The search tool gave no reply in 45s"),
            MachineTransition::new("tool", "plan", "too little").count(2),
            MachineTransition::new("plan", "recall", "needs context").count(1),
            MachineTransition::new("recall", "plan", "recalled"),
            MachineTransition::new("plan", "ask", "asks to act").count(1),
            MachineTransition::new("ask", "tool", "approved"),
            MachineTransition::new("plan", "hand", "too big alone"),
            MachineTransition::new("tool", "read", "got results").count(1),
            MachineTransition::new("hand", "read", "helper reported"),
            MachineTransition::new("read", "check", "has a change"),
            MachineTransition::new("check", "fail", "checks keep failing"),
            MachineTransition::new("check", "write", "checks pass"),
            MachineTransition::new("read", "write", "has enough"),
            MachineTransition::new("write", "done", "answered"),
        ];
        let current = self.current.clone();
        let entity = cx.entity();
        let reject = entity.clone();

        v_flex().items_start().gap_6().child(
            AgentStateMachine::new("agent-state-machine", "Atlas", states, transitions)
                .title("Study assistant")
                .model("Large reasoning")
                .current(current)
                .on_approve(move |_, _, cx| {
                    entity.update(cx, |story, cx| {
                        story.current = "tool".into();
                        cx.notify();
                    })
                })
                .on_reject(move |_, _, cx| {
                    reject.update(cx, |story, cx| {
                        story.current = "plan".into();
                        cx.notify();
                    })
                }),
        )
    }
}
