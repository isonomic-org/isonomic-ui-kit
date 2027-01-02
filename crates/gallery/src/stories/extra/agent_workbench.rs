// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent workbench.

use std::time::Duration;

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Task, Window, div, px,
};
use isonomic_ui_extra::agent_workbench::{
    AgentWorkbench, StepAt, WorkbenchAgent, WorkbenchEvent, WorkbenchFile, WorkbenchStep,
    WorkbenchTool, WorkbenchUser,
};

/// An assistant moving a meeting and sending the notes, played on a loop,
/// and the same run finished at phone width.
pub struct AgentWorkbenchStory {
    live: Entity<AgentWorkbench>,
    done: Entity<AgentWorkbench>,
    last: SharedString,
    _events: Vec<Subscription>,
    _play: Task<()>,
}

fn user() -> WorkbenchUser {
    WorkbenchUser::new(
        "Priya Shah",
        "Move Thursday's roadmap review with Tomas to next week and send him the updated plan first.",
    )
}

fn agent() -> WorkbenchAgent {
    WorkbenchAgent::new("helper-7", "Assistant")
        .subtitle("Works in your team workspace")
        .detail("Model", "Careful")
        .detail("Can reach", "Mail, calendar, files")
        .detail("Asks before", "Sending to anyone new")
}

fn tools(cx: &App) -> Vec<WorkbenchTool> {
    let theme = cx.theme();
    vec![
        WorkbenchTool::new("mail", "Mail", AssetIcon::Email)
            .color(theme.danger)
            .scope("Read & send · priya@northwind.test")
            .last("Mailed the Monday summary", "2 h ago")
            .detail("Account", "priya@northwind.test")
            .detail("May", "Read and send"),
        WorkbenchTool::new("calendar", "Calendar", AssetIcon::Calendar)
            .color(theme.info)
            .scope("View & post · Team")
            .last("Booked the design sync", "Yesterday")
            .detail("Calendar", "Team")
            .detail("May", "View and post"),
        WorkbenchTool::new("drive", "Shared drive", AssetIcon::FolderShared)
            .color(theme.success)
            .scope("Read & share · Product")
            .detail("Folder", "Product")
            .detail("May", "Read and share"),
    ]
}

fn files(cx: &App) -> Vec<WorkbenchFile> {
    let theme = cx.theme();
    vec![
        WorkbenchFile::new("plan", "roadmap-plan-v3.pdf")
            .icon(AssetIcon::DocumentPdf, theme.danger)
            .meta("9 pages")
            .detail("Added", "Today, 09:12")
            .detail("Size", "1.4 MB"),
        WorkbenchFile::new("notes", "review-notes.docx")
            .icon(AssetIcon::Document, theme.info)
            .meta("3 pages")
            .detail("Added", "Today, 09:12"),
        WorkbenchFile::new("numbers", "may-figures.csv")
            .icon(AssetIcon::Csv, theme.success)
            .meta("24 KB")
            .detail("Added", "Today, 09:13"),
    ]
}

/// The run, step by step: what it does and the file it reads.
fn script() -> Vec<(WorkbenchStep, Option<&'static str>)> {
    vec![
        (
            WorkbenchStep::new("read", "Reading the updated plan").at(StepAt::Files),
            Some("plan"),
        ),
        (
            WorkbenchStep::new("find", "Finding a free hour for both next week").tool("calendar"),
            None,
        ),
        (
            WorkbenchStep::new("share", "Sharing roadmap-plan-v3.pdf with Tomas").tool("drive"),
            None,
        ),
        (
            WorkbenchStep::new("move", "Moving the review to Tue 14:00").tool("calendar"),
            None,
        ),
        (
            WorkbenchStep::new("send", "Sending Tomas the plan and new time").tool("mail"),
            None,
        ),
    ]
}

/// The first `upto` steps, the last of them still running.
fn steps_upto(upto: usize) -> Vec<WorkbenchStep> {
    let script = script();
    let mut out: Vec<WorkbenchStep> = script.into_iter().take(upto).map(|(s, _)| s).collect();
    let len = out.len();
    if let Some(last) = out.last_mut().filter(|_| len > 0) {
        *last = last.clone().running(true);
    }
    out
}

fn finished_tools(cx: &App) -> Vec<WorkbenchTool> {
    let mut tools = tools(cx);
    tools[0] = tools[0]
        .clone()
        .last("Sent Tomas the plan and new time", "Just now");
    tools[1] = tools[1]
        .clone()
        .last("Moved the review to Tue 14:00", "Just now");
    tools[2] = tools[2]
        .clone()
        .last("Shared the plan with Tomas", "Just now");
    tools
}

impl AgentWorkbenchStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let live = cx.new(|cx| {
                AgentWorkbench::new(user(), agent(), cx)
                    .title("Assistant at work")
                    .tools(tools(cx))
                    .files(files(cx))
                    .steps(steps_upto(2))
            });
            let done = cx.new(|cx| {
                let all: Vec<WorkbenchStep> = script().into_iter().map(|(s, _)| s).collect();
                AgentWorkbench::new(user(), agent().subtitle("Finished at 09:16"), cx)
                    .title("Finished run")
                    .tools(finished_tools(cx))
                    .files(files(cx))
                    .steps(all)
                    .done(true)
            });
            let events = [&live, &done]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, _, event: &WorkbenchEvent, _, cx| {
                            let WorkbenchEvent::Open(target) = event;
                            this.last = match target {
                                Some(target) => format!("Opened {target:?}"),
                                None => "Closed the info card".into(),
                            }
                            .into();
                            cx.notify();
                        },
                    )
                })
                .collect();
            let target = live.downgrade();
            let play = cx.spawn(async move |_, cx| {
                let total = script().len();
                let mut upto = 2;
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(2400))
                        .await;
                    upto = if upto > total { 1 } else { upto + 1 };
                    let alive = target.update(cx, |bench, cx| {
                        if upto > total {
                            let all = script().into_iter().map(|(s, _)| s).collect();
                            bench.set_steps(all, cx);
                            bench.set_reading(None, cx);
                            bench.set_tools(finished_tools(cx), cx);
                            bench.set_done(true, cx);
                        } else {
                            if upto == 1 {
                                bench.set_tools(tools(cx), cx);
                            }
                            let reading = script()[upto - 1].1.map(SharedString::from);
                            bench.set_done(false, cx);
                            bench.set_reading(reading, cx);
                            bench.set_steps(steps_upto(upto), cx);
                        }
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            });
            Self {
                live,
                done,
                last: "Click the agent, a tool or a file for its details.".into(),
                _events: events,
                _play: play,
            }
        })
    }
}

impl Story for AgentWorkbenchStory {
    fn title() -> &'static str {
        "Agent workbench"
    }

    fn description() -> &'static str {
        "One agent at work: who asked, what it was given, the tools it calls and what it does now."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentWorkbenchStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(40.))
            .pb(px(160.))
            .child(div().max_w(px(900.)).child(self.live.clone()))
            .child(div().w_full().max_w(px(360.)).child(self.done.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
