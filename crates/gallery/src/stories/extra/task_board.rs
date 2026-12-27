// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the task board.

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::task_board::{
    BoardLabel, BoardPerson, BoardStatus, BoardTask, DueTone, TaskBoard, TaskBoardEvent,
    TaskPriority,
};

/// A sprint for a small shop's new checkout.
pub struct TaskBoardStory {
    wide: Entity<TaskBoard>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn statuses() -> Vec<BoardStatus> {
    vec![
        BoardStatus::new("todo", "Todo", AssetIcon::Checkbox),
        BoardStatus::new("review", "In review", AssetIcon::View),
        BoardStatus::new("doing", "In progress", AssetIcon::Time),
        BoardStatus::new("done", "Done", AssetIcon::CheckboxChecked),
    ]
}

fn labels(cx: &App) -> Vec<BoardLabel> {
    let theme = cx.theme();
    vec![
        BoardLabel::new("shop", "Storefront", theme.info),
        BoardLabel::new("pay", "Payments", theme.chart_4),
        BoardLabel::new("app", "App", theme.success),
        BoardLabel::new("bug", "Bug", theme.danger),
        BoardLabel::new("new", "New", theme.chart_2),
    ]
}

fn people() -> Vec<BoardPerson> {
    vec![
        BoardPerson::new("ines", "Ines Duarte"),
        BoardPerson::new("kofi", "Kofi Mensah"),
        BoardPerson::new("ruth", "Ruth Lindqvist"),
        BoardPerson::new("pavel", "Pavel Novak"),
        BoardPerson::new("amara", "Amara Obi"),
    ]
}

fn tasks() -> Vec<BoardTask> {
    use TaskPriority::*;
    vec![
        BoardTask::new(
            "t1",
            "HB-114",
            "Show delivery dates on the basket page",
            "todo",
        )
        .priority(Medium)
        .labels(&["shop", "new"])
        .estimate("S")
        .created("Mar 3")
        .assignee("ines"),
        BoardTask::new(
            "t2",
            "HB-109",
            "Card refunds post twice for split orders",
            "todo",
        )
        .priority(High)
        .labels(&["pay", "bug"])
        .created("Feb 27")
        .due("2d", DueTone::Soon)
        .assignee("kofi"),
        BoardTask::new(
            "t3",
            "HB-097",
            "Ask the pilot stores what slows them down",
            "todo",
        )
        .priority(Low)
        .created("Feb 21")
        .subtasks(2, 4)
        .assignee("amara"),
        BoardTask::new(
            "t4",
            "HB-121",
            "Rewrite the gift card terms in plain words",
            "review",
        )
        .priority(Medium)
        .labels(&["shop"])
        .created("Mar 4")
        .due("1d", DueTone::Soon)
        .assignee("ruth"),
        BoardTask::new(
            "t5",
            "HB-105",
            "Cap discount codes at one per basket",
            "review",
        )
        .priority(High)
        .labels(&["shop", "new"])
        .estimate("L")
        .created("Feb 25")
        .assignee("pavel"),
        BoardTask::new(
            "t6",
            "HB-088",
            "Remember the last pickup store in the app",
            "review",
        )
        .priority(Medium)
        .labels(&["app"])
        .created("Feb 18")
        .change("#512")
        .assignee("ines"),
        BoardTask::new(
            "t7",
            "HB-130",
            "Receipt emails for mixed-currency orders",
            "doing",
        )
        .priority(Medium)
        .labels(&["pay"])
        .created("Mar 6")
        .assignee("kofi"),
        BoardTask::new(
            "t8",
            "HB-101",
            "Charge tax by the shipping address",
            "doing",
        )
        .priority(Urgent)
        .labels(&["pay"])
        .created("Feb 24")
        .due("4d", DueTone::Later)
        .assignee("ruth"),
        BoardTask::new(
            "t9",
            "HB-076",
            "Save the basket when the app goes offline",
            "doing",
        )
        .priority(Medium)
        .labels(&["app", "new"])
        .estimate("XL")
        .created("Feb 12")
        .change("#498")
        .assignee("pavel"),
        BoardTask::new("t10", "HB-060", "Dark theme for the order history", "done")
            .priority(Low)
            .labels(&["shop", "new"])
            .created("Feb 2")
            .assignee("amara"),
        BoardTask::new("t11", "HB-071", "Crash when a product has no photo", "done")
            .priority(High)
            .labels(&["app", "bug"])
            .created("Feb 9")
            .due("3d", DueTone::Late)
            .assignee("kofi"),
    ]
}

fn board(id: &str, compact: bool, window: &mut Window, cx: &mut Context<TaskBoard>) -> TaskBoard {
    let labels = labels(cx);
    TaskBoard::new(id.to_string(), window, cx)
        .path(&["Harbor", "Checkout", "Sprint 8"])
        .prefix("HB")
        .statuses(statuses())
        .labels(labels)
        .people(people())
        .tasks(tasks())
        .compact(compact)
}

impl TaskBoardStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let wide = cx.new(|cx| board("sprint", false, window, cx));
            let events = [&wide]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, _, event: &TaskBoardEvent, _, cx| {
                            this.last = match event {
                                TaskBoardEvent::Moved { task, status } => {
                                    format!("Moved {task} to {status}")
                                }
                                TaskBoardEvent::Edited(task) => format!("Edited {task}"),
                                TaskBoardEvent::Added(task) => format!("Added {task}"),
                                TaskBoardEvent::Deleted(task) => format!("Deleted {task}"),
                            }
                            .into();
                            cx.notify();
                        },
                    )
                })
                .collect();
            Self {
                wide,
                last: "Drag a card to another column, or Tab to it and press Alt+Right.".into(),
                _events: events,
            }
        })
    }
}

impl Story for TaskBoardStory {
    fn title() -> &'static str {
        "Task board"
    }

    fn description() -> &'static str {
        "A sprint's tasks by status: drag to move, click to edit, search and filter."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for TaskBoardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(40.))
            .pb(px(160.))
            .child(div().max_w(px(1180.)).child(self.wide.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
