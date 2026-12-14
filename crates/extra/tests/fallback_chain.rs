// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A fallback route reads left to right: the request, the targets in a
//! column of cards, then the response, with the title and totals above, in
//! a headless window.

use std::time::Duration;

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::fallback_route_view::{AttemptStatus, FallbackRouteView, RouteAttempt};

struct Route;

impl Render for Route {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(800.)).p_4().child(
            FallbackRouteView::new("route", "Summarize the contract")
                .route("chat/summarize")
                .attempt(
                    RouteAttempt::new("Large model")
                        .provider("East")
                        .status(AttemptStatus::Failed)
                        .tries(3)
                        .elapsed(Duration::from_millis(900)),
                )
                .attempt(
                    RouteAttempt::new("Medium model")
                        .provider("West")
                        .status(AttemptStatus::Trying),
                )
                .attempt(RouteAttempt::new("Small model").provider("Local"))
                .total_cost("$0.004"),
        )
    }
}

#[isonomic_ui::test]
fn the_route_reads_left_to_right(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Route);
    view.update(|window, cx| window.draw(cx).clear(cx));
    let mut bounds = |name: &'static str| view.debug_bounds(name).expect(name);

    let title = bounds("fallback-title");
    let flow = bounds("fallback-flow");
    assert!(title.bottom() <= flow.top(), "{title:?} {flow:?}");
    assert_eq!(flow.top() - title.bottom(), px(10.));

    let request = bounds("fallback-request");
    let response = bounds("fallback-response");
    let first = bounds("fallback-card-0");
    let last = bounds("fallback-card-2");
    assert_eq!(request.size.width, px(140.));
    assert_eq!(first.size.height, px(60.));
    assert_eq!(last.top() - first.bottom(), px(10. * 2. + 60.));
    // Links span 48px either side of the column.
    assert_eq!(first.left() - request.right(), px(48.));
    assert_eq!(response.left() - first.right(), px(48.));
    // The request and response sit level with the middle of the column.
    let column_mid = (first.top() + last.bottom()) / 2.;
    let request_mid = request.top() + request.size.height / 2.;
    assert!(
        (column_mid - request_mid).abs() < px(1.),
        "{column_mid:?} {request_mid:?}"
    );
}

#[isonomic_ui::test]
fn every_target_wears_its_place_in_the_order(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Route);
    view.update(|window, cx| window.draw(cx).clear(cx));
    for name in ["fallback-badge-0", "fallback-badge-1", "fallback-badge-2"] {
        let badge = view.debug_bounds(name).expect(name);
        assert_eq!(badge.size.width, px(13.), "{name}");
    }
}
