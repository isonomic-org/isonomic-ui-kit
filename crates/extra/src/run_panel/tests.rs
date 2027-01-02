// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use isonomic_ui::{Context, Render, TestAppContext, component::Theme, test::TestWindowExt as _};

#[derive(Default)]
struct Host {
    actions: Vec<RunAction>,
    finished: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        RunPanel::new(
            "details",
            cx.listener(|this, action: &RunAction, _, _| {
                this.actions.push(action.clone());
            }),
        )
        .step(RunStep::new("read", "Read", StepState::Done))
        .step(RunStep::new("write", "Write", StepState::Current))
        .step(RunStep::new("send", "Send", StepState::Waiting))
        .output(
            RunOutput::new("new", IconName::File, "Report")
                .description("First draft")
                .writing(!self.finished),
        )
        .output(RunOutput::new("other", IconName::File, "Notes").writing(true))
        .context(RunContext::new(
            "source",
            IconName::File,
            "Inventory",
            "File",
        ))
    }
}

#[isonomic_ui::test]
fn progress_output_and_context_have_distinct_targets(cx: &mut TestAppContext) {
    cx.update(|cx| {
        isonomic_ui::init(cx);
        cx.set_reduce_motion(true);
    });
    let (host, cx) = cx.add_window_view(|_, _| Host::default());
    cx.update(|window, cx| {
        window.render_frame(cx);
        let panel = window.find("details");
        assert_eq!(panel.role(), Some(Role::Region));
        assert_eq!(panel.bounds().size.width, px(300.));
        assert_eq!(window.find("close").bounds().size.height, px(28.));
        assert_eq!(window.find("step-read").bounds().size.height, px(30.));
        assert_eq!(window.find("step-read").label(), Some("Read, Done"));
        assert_eq!(
            window.find("step-write").label(),
            Some("Write, In progress")
        );
        assert_eq!(window.find("step-send").label(), Some("Send, Waiting"));
        assert_eq!(
            window.find("output-other").label(),
            Some("Notes, Still writing")
        );
        assert_eq!(
            window.find("context-source").label(),
            Some("Inventory, File")
        );
        assert!(window.find("preview").visible());
        assert!(window.find("output-new").bounds().size.height > px(30.));
        assert_eq!(window.find("output-other").bounds().size.height, px(30.));

        for (id, expected) in [
            ("progress", RunAction::OpenSection(RunSection::Progress)),
            ("step-write", RunAction::OpenStep("write".into())),
            ("outputs", RunAction::OpenSection(RunSection::Outputs)),
            ("output-new", RunAction::OpenOutput("new".into())),
            ("output-other", RunAction::OpenOutput("other".into())),
            ("context", RunAction::OpenSection(RunSection::Context)),
            ("context-source", RunAction::OpenContext("source".into())),
            ("close", RunAction::Close),
        ] {
            assert_eq!(window.find(id).role(), Some(Role::Button));
            window.click(id, cx);
            assert_eq!(host.read(cx).actions, [expected], "{id}");
            host.update(cx, |host, _| host.actions.clear());
        }

        host.update(cx, |host, cx| {
            host.finished = true;
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("preview").is_none());
        assert_eq!(
            window.find("output-new").label(),
            Some("Report, First draft")
        );
    });
}

#[isonomic_ui::test]
fn panel_follows_theme_and_keyboard_navigation(cx: &mut TestAppContext) {
    cx.update(|cx| {
        isonomic_ui::init(cx);
        cx.set_reduce_motion(true);
        Theme::update(cx, |theme| theme.layout.side_pane_width = px(264.));
        LayoutDirection::Rtl.set_global(cx);
    });
    let (host, cx) = cx.add_window_view(|_, _| Host::default());
    cx.update(|window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("details").bounds().size.width, px(264.));
        assert!(window.find("close").bounds().right() <= window.find("progress").bounds().left());
        window.focus_next(cx);
        window.press("enter", cx);
        window.press("space", cx);
        assert_eq!(
            host.read(cx).actions,
            [
                RunAction::OpenSection(RunSection::Progress),
                RunAction::OpenSection(RunSection::Progress),
            ]
        );
    });
}
