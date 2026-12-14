// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A relay run is one card: a head, a lane of agent tiles, a log of steps
//! and a footer, in a headless window.

use isonomic_ui::component::IconName;
use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::relay_run::{RelayAgent, RelayEvent, RelayRun};

struct Run;

impl Render for Run {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(600.)).p_4().child(
            RelayRun::new("run", "Research brief")
                .task("Battery recycling")
                .elapsed("2:14")
                .cost("$0.31")
                .agent(RelayAgent::new("Planner").role("Plans"))
                .agent(RelayAgent::new("Researcher").role("Reads"))
                .agent(RelayAgent::new("Writer").role("Drafts"))
                .agent(RelayAgent::new("Editor").role("Checks"))
                .current(1)
                .event(RelayEvent::new(
                    IconName::Search,
                    "Planned 4 questions",
                    "0:12",
                ))
                .event(RelayEvent::new(
                    IconName::FileText,
                    "Handed to Researcher",
                    "0:20",
                ))
                .doing("pulling 6 sources")
                .on_pause(|_, _, _| {}),
        )
    }
}

#[isonomic_ui::test]
fn the_run_stacks_head_lane_log_and_foot(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Run);
    view.update(|window, cx| window.draw(cx).clear(cx));
    let mut bounds = |name: &'static str| view.debug_bounds(name).expect(name);

    let head = bounds("relay-run-head");
    let lane = bounds("relay-run-lane");
    let log = bounds("relay-run-log");
    let foot = bounds("relay-run-foot");
    assert_eq!(head.size.width, px(400.), "the card keeps to 400px");
    assert!(head.bottom() <= lane.top() && lane.bottom() <= log.top());
    assert!(log.bottom() <= foot.top());
    assert_eq!(foot.size.height, px(44.));
    assert_eq!(bounds("relay-run-row-0").size.height, px(32.));

    // Four tiles of 38px, evenly spread across the lane.
    let first = bounds("relay-run-tile-0");
    let second = bounds("relay-run-tile-1");
    let last = bounds("relay-run-tile-3");
    assert_eq!(first.size.width, px(38.));
    let step = second.left() - first.left();
    assert!(((last.left() - first.left()) - step * 3.).abs() < px(1.));
    assert_eq!(first.top() - lane.top(), px(30.));
}
