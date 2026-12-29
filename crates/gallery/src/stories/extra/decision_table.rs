// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the decision table.

use std::time::Duration;

use crate::Story;
use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::decision_table::{
    DecisionInput, DecisionOutput, DecisionRequest, DecisionRule, DecisionTable,
    DecisionTableEvent, HitPolicy, OutputTone,
};

/// A bike shop's warranty rules at full width, and the same table at phone
/// width, where it scrolls sideways.
pub struct DecisionTableStory {
    wide: Entity<DecisionTable>,
    narrow: Entity<DecisionTable>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn requests() -> Vec<DecisionRequest> {
    vec![
        DecisionRequest::new("w-311", "Ines Duarte")
            .from("Web form", "Claim #311")
            .source_icon(CatalogIcon::Globe)
            .value("price", 640., "$640")
            .value("plan", "Plus", "Plus")
            .value("cause", "Defect", "Defect")
            .value("age", 9., "9 months"),
        DecisionRequest::new("w-312", "Kofi Mensah")
            .from("Phone", "Claim #312")
            .source_icon(CatalogIcon::Phone)
            .value("price", 85., "$85")
            .value("plan", "Basic", "Basic")
            .value("cause", "Wear", "Wear")
            .value("age", 30., "30 months"),
        DecisionRequest::new("w-313", "Ruth Lindqvist")
            .from("In store", "Claim #313")
            .source_icon(CatalogIcon::Store)
            .value("price", 2400., "$2,400")
            .value("plan", "Plus", "Plus")
            .value("cause", "Crash", "Crash")
            .value("age", 4., "4 months"),
    ]
}

fn table(
    id: &str,
    pace: u64,
    window: &mut Window,
    cx: &mut Context<DecisionTable>,
) -> DecisionTable {
    let ok = OutputTone::Ok;
    let bad = OutputTone::Bad;
    let warn = OutputTone::Warn;
    DecisionTable::new(id.to_string(), "Warranty claim", window, cx)
        .version("v5")
        .policy(HitPolicy::First)
        .pace(Duration::from_millis(pace))
        .inputs(vec![
            DecisionInput::new("price", "Price", "number"),
            DecisionInput::new("plan", "Plan", "string"),
            DecisionInput::new("cause", "Cause", "string"),
            DecisionInput::new("age", "Age", "months"),
        ])
        .outputs(vec![
            DecisionOutput::new("decision", "Decision"),
            DecisionOutput::new("next", "Next step"),
        ])
        .rules(vec![
            DecisionRule::new("r1")
                .when("price", "> 2000")
                .then_badge("decision", "Review", warn)
                .then_with_icon("next", "Inspect", CatalogIcon::UserService),
            DecisionRule::new("r2")
                .when("cause", "\"Defect\"")
                .when("age", "<= 24")
                .then_badge("decision", "Replace", ok)
                .then_with_icon("next", "Order part", CatalogIcon::Delivery),
            DecisionRule::new("r3")
                .when("plan", "\"Plus\"")
                .when("cause", "\"Crash\", \"Theft\"")
                .when("age", "<= 12")
                .then_badge("decision", "Replace", ok)
                .then_with_icon("next", "Order part", CatalogIcon::Delivery),
            DecisionRule::new("r4")
                .when("cause", "\"Wear\"")
                .then_badge("decision", "Decline", bad)
                .then_with_icon("next", "Service", CatalogIcon::Tools),
            DecisionRule::new("r5")
                .when("price", "[0..100]")
                .when("age", "<= 36")
                .then_badge("decision", "Refund", ok)
                .then_with_icon("next", "Credit", CatalogIcon::Wallet),
            DecisionRule::new("r6")
                .then_badge("decision", "Review", warn)
                .then_with_icon("next", "Ticket", CatalogIcon::Ticket),
        ])
        .history(requests())
}

impl DecisionTableStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let wide = cx.new(|cx| {
                let mut t = table("warranty", 420, window, cx);
                t.set_request(requests()[0].clone(), cx);
                t
            });
            let narrow = cx.new(|cx| {
                let mut t = table("warranty-narrow", 0, window, cx);
                t.set_request(requests()[1].clone(), cx);
                t
            });
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, table, event: &DecisionTableEvent, _, cx| {
                            this.last = match event {
                                DecisionTableEvent::Decided(rules) => {
                                    format!("Decided by {}", rules.join(", "))
                                }
                                DecisionTableEvent::Pick(id) => {
                                    if let Some(req) = requests().into_iter().find(|r| r.id() == id)
                                    {
                                        table.update(cx, |t, cx| t.set_request(req, cx));
                                    }
                                    format!("Checking {id} again")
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
                last: "Pick a face in the foot to check that claim, or Tab to the rules.".into(),
                _events: events,
            }
        })
    }
}

impl Story for DecisionTableStory {
    fn title() -> &'static str {
        "Decision table"
    }

    fn description() -> &'static str {
        "An agent checking a request against a table of rules until one matches."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for DecisionTableStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(48.))
            .pb(px(160.))
            .child(div().max_w(px(1080.)).child(self.wide.clone()))
            .child(div().w(px(360.)).child(self.narrow.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
