// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent router.

use std::time::Duration;

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::agent_router::{
    AgentRouter, AgentRouterEvent, RouteChannel, RouteRequest, RouteStatus, RouterAgent,
};

/// A ticket desk for a small hosting company: requests come in, the router
/// reads each and hands it on while you watch.
pub struct AgentRouterStory {
    wide: Entity<AgentRouter>,
    narrow: Entity<AgentRouter>,
    last: SharedString,
    _events: Vec<Subscription>,
    _loop: isonomic_ui::Task<()>,
}

// Platform snapshots can omit element IDs. Keep the two settled desks distinguishable.
fn desk_names(id: &str, sampling: bool) -> (&'static str, [&'static str; 3]) {
    if sampling && id == "desk-narrow" {
        ("Help desk", ["Accounts", "Support", "Quotes"])
    } else {
        ("Ticket desk", ["Billing", "IT questions", "Sales"])
    }
}

fn agents(cx: &App, [billing, tech, sales]: [&'static str; 3]) -> Vec<RouterAgent> {
    let theme = cx.theme();
    vec![
        RouterAgent::new("billing", billing)
            .model("Ledger 2")
            .load(0.4)
            .color(theme.chart_5),
        RouterAgent::new("tech", tech)
            .model("Fixer 4")
            .activity("Checking the DNS records")
            .load(0.7)
            .color(theme.info),
        RouterAgent::new("sales", sales)
            .model("Pitch 1")
            .load(0.1)
            .color(theme.success),
        RouterAgent::human("person", "Help desk lead"),
    ]
}

/// The script: each step is the list of requests at that moment.
fn script() -> Vec<Vec<RouteRequest>> {
    let refund = || {
        RouteRequest::new("q1", "Charged twice in March")
            .from("devi@lantern.dev", RouteChannel::Email)
            .preview("Two charges for the same plan on the 3rd.")
    };
    let dns = || {
        RouteRequest::new("q2", "Site down after DNS change")
            .from("Marco", RouteChannel::Chat)
            .tags(&["Outage"])
    };
    let quote = || {
        RouteRequest::new("q3", "Quote for 40 servers")
            .from("Okafor & Daughters", RouteChannel::Ticket)
            .tags(&["Lead", "Large"])
    };
    let legal = || {
        RouteRequest::new("q4", "Data request under the privacy law")
            .from("Hana", RouteChannel::Email)
    };
    let routed_dns = dns()
        .status(RouteStatus::Routed)
        .to("tech", 0.91)
        .scores(&[("tech", 0.91), ("billing", 0.05), ("sales", 0.04)])
        .reason("Mentions an outage and a DNS change.");
    let routed_quote = quote()
        .status(RouteStatus::Routed)
        .to("sales", 0.86)
        .scores(&[("sales", 0.86), ("billing", 0.1), ("tech", 0.04)])
        .reason("Asks for a price on new servers.");
    let routing_refund = refund().status(RouteStatus::Routing);
    let routed_refund = refund()
        .status(RouteStatus::Routed)
        .to("billing", 0.94)
        .scores(&[("billing", 0.94), ("tech", 0.04), ("sales", 0.02)])
        .reason("A double charge on an invoice.");
    let escalated_legal = legal()
        .status(RouteStatus::Escalated)
        .to("person", 0.52)
        .scores(&[("billing", 0.3), ("tech", 0.12), ("sales", 0.06)])
        .reason("No agent is sure enough; legal requests go to a person.");
    vec![
        vec![routing_refund, routed_quote.clone(), routed_dns.clone()],
        vec![
            routed_refund.clone(),
            routed_quote.clone(),
            routed_dns.clone(),
        ],
        vec![
            legal().status(RouteStatus::Routing),
            routed_refund.clone(),
            routed_quote.clone(),
            routed_dns.clone(),
        ],
        vec![escalated_legal, routed_refund, routed_quote, routed_dns],
    ]
}

impl AgentRouterStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            // Sample the settled queues without moving requests between input and capture.
            let sampling = std::env::var("ISONOMIC_UI_ROUTER_SNAPSHOT").as_deref() == Ok("1");
            let steps = script();
            let initial = if sampling { steps.len() - 1 } else { 0 };
            let build = |id: &str, window: &mut Window, cx: &mut Context<AgentRouter>| {
                let (title, names) = desk_names(id, sampling);
                let agents = agents(cx, names);
                AgentRouter::new(
                    id.to_string(),
                    title,
                    RouterAgent::new("router", "Router").model("Sorter mini"),
                    window,
                    cx,
                )
                .agents(agents)
                .requests(steps[initial].clone())
            };
            let wide = cx.new(|cx| build("desk", window, cx));
            let narrow = cx.new(|cx| build("desk-narrow", window, cx));
            let (w, n) = (wide.downgrade(), narrow.downgrade());
            let run = cx.spawn(async move |_, cx| {
                if sampling {
                    return;
                }
                let mut step = initial;
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(2600))
                        .await;
                    step = (step + 1) % steps.len();
                    let list = steps[step].clone();
                    let ok = w
                        .update(cx, |r, cx| r.set_requests(list.clone(), cx))
                        .is_ok()
                        && n.update(cx, |r, cx| r.set_requests(list, cx)).is_ok();
                    if !ok {
                        return;
                    }
                }
            });
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, _, event: &AgentRouterEvent, _, cx| {
                            this.last = match event {
                                AgentRouterEvent::Select(id) => format!("Opened {id}"),
                                AgentRouterEvent::Reroute(id, to) => {
                                    format!("Asked to send {id} to {to}")
                                }
                            }
                            .into();
                            cx.notify();
                        },
                    )
                })
                .collect();
            Self {
                wide,
                narrow,
                last: "Open a queued request to see the scores, or Tab in and walk the cards."
                    .into(),
                _events: events,
                _loop: run,
            }
        })
    }
}

impl Story for AgentRouterStory {
    fn title() -> &'static str {
        "Agent router"
    }

    fn description() -> &'static str {
        "A router agent sorting requests to the agents that handle them, or to a person."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

fn narrow_frame() -> isonomic_ui::Div {
    div().w_full().max_w(px(360.))
}

impl Render for AgentRouterStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(48.))
            .pb(px(160.))
            .child(div().max_w(px(880.)).child(self.wide.clone()))
            .child(narrow_frame().child(self.narrow.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settled_desks_distinguish_each_queue_and_request() {
        use isonomic_ui_extra::agent_router::spoken_request;
        use std::collections::HashSet;

        let wide = desk_names("desk", true);
        let narrow = desk_names("desk-narrow", true);
        assert_eq!(desk_names("desk", false), wide);
        assert_eq!(desk_names("desk-narrow", false), wide);
        assert_ne!(wide.0, narrow.0);

        let requests = script().pop().unwrap();
        let mut labels = HashSet::new();
        for (_, names) in [wide, narrow] {
            for (id, name) in ["q1", "q2", "q3"].into_iter().zip(names) {
                let request = requests.iter().find(|r| r.id().as_ref() == id).unwrap();
                assert!(labels.insert(format!("{name}, 1 in queue")));
                assert!(labels.insert(spoken_request(request, Some(name))));
            }
        }
        assert_eq!(labels.len(), 12);
    }

    #[test]
    fn narrow_router_fills_available_space_up_to_360_pixels() {
        let mut frame = narrow_frame();
        assert_eq!(
            frame.style().size.width,
            Some(isonomic_ui::relative(1.).into())
        );
        assert_eq!(frame.style().max_size.width, Some(px(360.).into()));
    }
}
