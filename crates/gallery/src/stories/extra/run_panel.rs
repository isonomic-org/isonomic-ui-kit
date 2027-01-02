// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Story;
use isonomic_ui::component::{IconName, button::Button, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div, px,
};
use isonomic_ui_extra::run_panel::{
    RunAction, RunContext, RunOutput, RunPanel, RunSection, RunStep, StepState,
};

pub struct RunPanelStory {
    closed: bool,
    finished: bool,
    last: String,
}

impl Story for RunPanelStory {
    fn title() -> &'static str {
        "Run panel"
    }

    fn description() -> &'static str {
        "Follow a run's progress, inspect its outputs and open its sources."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl RunPanelStory {
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            closed: false,
            finished: false,
            last: "Choose a heading or row to see its action.".into(),
        })
    }
}

impl Render for RunPanelStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = v_flex().gap_4();
        if self.closed {
            return page.child(
                div().child(
                    Button::new("reopen")
                        .label("Show run details")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.closed = false;
                            cx.notify();
                        })),
                ),
            );
        }
        let done = self.finished;
        let panel = RunPanel::new(
            "run",
            cx.listener(|this, action: &RunAction, _, cx| {
                this.last = match action {
                    RunAction::OpenSection(RunSection::Progress) => "All steps".into(),
                    RunAction::OpenSection(RunSection::Outputs) => "All outputs".into(),
                    RunAction::OpenSection(RunSection::Context) => "All sources".into(),
                    RunAction::OpenStep(id) => format!("Step {id}"),
                    RunAction::OpenOutput(id) => format!("Output {id}"),
                    RunAction::OpenContext(id) => format!("Source {id}"),
                    RunAction::Close => {
                        this.closed = true;
                        "Panel closed".into()
                    }
                };
                cx.notify();
            }),
        )
        .step(RunStep::new("1", "Collect survey results", StepState::Done))
        .step(RunStep::new(
            "2",
            "Write the report",
            if done {
                StepState::Done
            } else {
                StepState::Current
            },
        ))
        .step(RunStep::new(
            "3",
            "Check citations",
            if done {
                StepState::Done
            } else {
                StepState::Waiting
            },
        ))
        .output(
            RunOutput::new("report", IconName::File, "Survey report")
                .description("Findings from 42 interviews")
                .writing(!done),
        )
        .output(RunOutput::new("summary", IconName::FileText, "Summary").state("Ready"))
        .context(RunContext::new(
            "survey",
            IconName::File,
            "Survey.csv",
            "File",
        ))
        .context(RunContext::new(
            "review",
            IconName::Settings,
            "Analysis",
            "Skill",
        ));
        page.child(div().h(px(560.)).child(panel))
            .child(
                div().child(
                    Button::new("progress-toggle")
                        .label(if done { "Restart run" } else { "Finish run" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.finished = !this.finished;
                            cx.notify();
                        })),
                ),
            )
            .child(self.last.clone())
    }
}
