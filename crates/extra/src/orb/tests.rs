// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use isonomic_ui::{
    Context, Render, TestAppContext,
    component::h_flex,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use std::time::Duration;

#[test]
fn clock_caps_a_long_frame_and_scales_motion_together() {
    let mut tick = Tick::default();
    let now = Instant::now();
    tick.advance(now, 2.);
    tick.advance(now + Duration::from_secs(60), 2.);
    assert_eq!(tick.time, 0.2);
}

struct Pair(bool);

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let orb = || AgentOrb::new(AgentOrbState::Reasoning).paused(self.0);
        h_flex()
            .child(orb().id("a").label("Reasoning"))
            .child(orb().id("b"))
    }
}

#[isonomic_ui::test]
fn decorative_orbs_stay_quiet_and_matching_orbs_share_one_tick(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    for (reduced, paused, expected) in [(true, false, 0), (false, true, 0), (false, false, 1)] {
        cx.update(|cx| cx.set_reduce_motion(reduced));
        let (_, visual) = cx.add_window_view(|_, _| Pair(paused));
        visual.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_by_label("Reasoning").role(), Some(Role::Image));
            assert_eq!(window.find("b").role(), None);
            assert_eq!(window.simulate_next_frame(cx), expected);
        });
    }
}

#[isonomic_ui::test]
fn offscreen_orbs_do_not_request_frames(cx: &mut TestAppContext) {
    struct Clipped;
    impl Render for Clipped {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().relative().overflow_hidden().size(px(100.)).child(
                div()
                    .absolute()
                    .top(px(180.))
                    .child(ThinkingOrb::new(ThinkingOrbState::Working)),
            )
        }
    }
    cx.update(isonomic_ui::init);
    let (_, visual) = cx.add_window_view(|_, _| Clipped);
    visual.update(|window, cx| {
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
}

#[isonomic_ui::test]
fn an_indicator_uses_the_orbs_state_and_has_one_spoken_name(cx: &mut TestAppContext) {
    use crate::thinking_indicator::ThinkingIndicator;
    struct Status;
    impl Render for Status {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ThinkingIndicator::with_orb(
                "reply",
                AgentOrb::new(AgentOrbState::Searching).label("Secondary"),
            )
            .words(["Checking", "Reading"], 1000)
        }
    }
    cx.update(|cx| {
        isonomic_ui::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, visual) = cx.add_window_view(|_, _| Status);
    visual.update(|window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Searching…").role(),
            Some(Role::Status)
        );
        assert!(window.find_all_by_role(Role::Image).is_empty());
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
}

#[isonomic_ui::test]
fn pausing_the_orb_also_pauses_the_status_text(cx: &mut TestAppContext) {
    use crate::thinking_indicator::ThinkingIndicator;
    struct Paused;
    impl Render for Paused {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            h_flex()
                .child(ThinkingIndicator::with_orb(
                    "one",
                    AgentOrb::new(AgentOrbState::Searching).paused(true),
                ))
                .child(
                    ThinkingIndicator::with_orb(
                        "two",
                        AgentOrb::new(AgentOrbState::Working).speed(0.),
                    )
                    .words(["Writing", "Checking"], 1000),
                )
        }
    }
    cx.update(|cx| {
        isonomic_ui::init(cx);
        cx.set_reduce_motion(false);
    });
    let (_, visual) = cx.add_window_view(|_, _| Paused);
    visual.update(|window, cx| {
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
}
