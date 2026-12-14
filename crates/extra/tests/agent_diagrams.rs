// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The critical path and token flow sit on one card each, with a header the
//! full width of the card and their figures in fixed line heights, in a
//! headless window.

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::{
    critical_path::{CriticalLane, CriticalPath, CriticalSpan, SpanKind},
    token_flow::{TokenFlow, TokenLink, TokenModel, TokenOutcome, TokenSource},
};

struct Path;

impl Render for Path {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(720.)).child(CriticalPath::new(
            "run",
            [
                CriticalLane::new("plan", "Planner"),
                CriticalLane::new("tools", "Tools"),
            ],
            [
                CriticalSpan::new("think", "Plan", "plan", SpanKind::Llm, 1_200.),
                CriticalSpan::new("search", "Search", "tools", SpanKind::Tool, 800.)
                    .after(["think"]),
            ],
        ))
    }
}

#[isonomic_ui::test]
fn the_critical_path_header_spans_its_card(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Path);
    view.update(|window, cx| window.draw(cx).clear(cx));
    let header = view
        .debug_bounds("critical-path-header")
        .expect("a header row");
    assert!(header.size.height >= px(60.), "{header:?}");
    assert_eq!(header.size.width, px(720.), "{header:?}");
}

struct Flow {
    streaming: bool,
}

impl Render for Flow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(720.)).child(
            TokenFlow::new(
                "flow",
                [TokenSource::new("prompt", "Prompt")],
                [TokenModel::new("model", "Model").price(3.)],
                [TokenOutcome::new("done", "Answer")],
                [
                    TokenLink::new("prompt", "model", 12_000.),
                    TokenLink::new("model", "done", 12_000.),
                ],
            )
            .previous(Some(10_000.), None)
            .streaming(self.streaming),
        )
    }
}

#[isonomic_ui::test]
fn token_flow_leads_with_its_total_and_change(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Flow { streaming: false });
    view.update(|window, cx| window.draw(cx).clear(cx));
    let card = view.debug_bounds("token-flow-card").expect("one card");
    assert_eq!(card.size.width, px(720.), "{card:?}");
    let total = view.debug_bounds("token-flow-total").expect("a total");
    assert_eq!(total.size.height, px(26.), "{total:?}");
    assert_eq!(total.left(), card.left() + px(16.), "{total:?} {card:?}");
    let change = view
        .debug_bounds("token-flow-change")
        .expect("a change pill");
    assert!(change.left() > total.right(), "{change:?} {total:?}");
}

#[isonomic_ui::test]
fn a_streaming_flow_holds_back_its_change(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Flow { streaming: true });
    view.update(|window, cx| window.draw(cx).clear(cx));
    assert!(view.debug_bounds("token-flow-total").is_some());
    assert!(view.debug_bounds("token-flow-change").is_none());
}
