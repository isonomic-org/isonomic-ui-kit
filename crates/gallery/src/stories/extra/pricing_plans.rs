// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the pricing plans section.

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::pricing_plans::{
    Billing, PlanFeature, PlanLimit, PlanTool, PricingEvent, PricingPlan, PricingPlans,
};

/// Three plans for a form builder at full width, and the same at phone width.
pub struct PricingPlansStory {
    wide: Entity<PricingPlans>,
    narrow: Entity<PricingPlans>,
    last: SharedString,
    _events: Vec<Subscription>,
}

const FEATURES: [&str; 6] = [
    "Unlimited forms",
    "Your own domain",
    "Webhooks",
    "File uploads up to 1 GB",
    "Single sign-on",
    "Audit history",
];

fn features(included: [bool; 6]) -> Vec<PlanFeature> {
    FEATURES
        .iter()
        .zip(included)
        .map(|(label, on)| PlanFeature::new(*label, on))
        .collect()
}

fn plans(cx: &App) -> Vec<PricingPlan> {
    let theme = cx.theme();
    let tools = |n: usize| -> Vec<PlanTool> {
        [
            PlanTool::new("Sheets", Some(theme.success)),
            PlanTool::new("Mail", Some(theme.danger)),
            PlanTool::new("Chat", Some(theme.chart_2)),
            PlanTool::new("Payments", Some(theme.chart_4)),
            PlanTool::new("Drive", None),
            PlanTool::new("Calendar", Some(theme.info)),
        ]
        .into_iter()
        .take(n)
        .collect()
    };
    let limits = |responses: &str, editors: &str, spaces: &str| {
        vec![
            PlanLimit::new(
                AssetIcon::Document,
                "Responses a month",
                responses.to_string(),
            ),
            PlanLimit::new(AssetIcon::UserMultiple, "Editors", editors.to_string()),
            PlanLimit::new(AssetIcon::Folder, "Spaces", spaces.to_string()),
        ]
    };
    vec![
        PricingPlan::new("solo", "Solo", Some(15.), Some(12.))
            .limits(limits("1,000", "1", "1"))
            .sync("Daily", "Two-way sync", "Pick 2 of 6")
            .tools(tools(3))
            .features(features([true, false, false, true, false, false])),
        PricingPlan::new("studio", "Studio", Some(49.), Some(39.))
            .badge("Most picked")
            .limits(limits("25,000", "8", "5"))
            .sync("Every 10 min", "Two-way sync", "Pick 4 of 6")
            .tools(tools(5))
            .features(features([true, true, true, true, false, false])),
        PricingPlan::new("company", "Company", Some(149.), Some(119.))
            .limits(limits("Unlimited", "Unlimited", "25"))
            .sync("Live", "Two-way sync", "All 6")
            .tools(tools(6))
            .features(features([true, true, true, true, true, true])),
    ]
}

impl PricingPlansStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let wide = cx.new(|cx| {
                let plans = plans(cx);
                PricingPlans::new("forms", window, cx)
                    .subtitle("Every plan starts with a 30-day trial. Change or cancel any time.")
                    .plans(plans)
            });
            let narrow = cx.new(|cx| {
                let plans = plans(cx);
                PricingPlans::new("forms-narrow", window, cx)
                    .subtitle("Every plan starts with a 30-day trial.")
                    .plans(plans)
                    .billing(Billing::Monthly)
                    .details_closed()
            });
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, _, event: &PricingEvent, _, cx| {
                            this.last = match event {
                                PricingEvent::Select(plan, billing) => {
                                    format!("Picked {plan}, billed {billing:?}")
                                }
                                PricingEvent::Billing(billing) => format!("Showing {billing:?}"),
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
                last: "Switch the billing, fold the details, or pick a plan.".into(),
                _events: events,
            }
        })
    }
}

impl Story for PricingPlansStory {
    fn title() -> &'static str {
        "Pricing plans"
    }

    fn description() -> &'static str {
        "Plan cards with a monthly or yearly switch, limits and details that fold."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for PricingPlansStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(48.))
            .pb(px(160.))
            .child(div().max_w(px(720.)).child(self.wide.clone()))
            .child(div().max_w(px(360.)).child(self.narrow.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
