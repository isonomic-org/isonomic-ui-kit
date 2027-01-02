// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the model router.

use std::time::Duration;

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::model_router::{
    ModelRouter, ModelRouterEvent, RouterFallback, RouterModel, RouterPolicy, RouterStrategy,
};

/// The gateway behind a help desk's answer drafts: four models, three ways
/// to split the traffic, and a fallback for the strongest one.
pub struct ModelRouterStory {
    wide: Entity<ModelRouter>,
    narrow: Entity<ModelRouter>,
    single: Entity<ModelRouter>,
    empty: Entity<ModelRouter>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn models() -> Vec<RouterModel> {
    vec![
        RouterModel::new("granite", "Granite Large", 2.08, 0.0118).provider("Fernway Labs"),
        RouterModel::new("swift", "Swift 3", 1.21, 0.0042).provider("Harbor Compute"),
        RouterModel::new("pebble", "Pebble Mini", 0.58, 0.0006).provider("Fernway Labs"),
        RouterModel::new("ember", "Ember Fast", 0.97, 0.0017).provider("Kiln Systems"),
    ]
}

fn strategies() -> Vec<RouterStrategy> {
    vec![
        RouterStrategy::new(
            "cost",
            "Cost",
            &[
                ("granite", 5.),
                ("swift", 25.),
                ("pebble", 45.),
                ("ember", 25.),
            ],
        ),
        RouterStrategy::new(
            "balanced",
            "Balanced",
            &[
                ("granite", 18.),
                ("swift", 40.),
                ("pebble", 28.),
                ("ember", 14.),
            ],
        ),
        RouterStrategy::new(
            "quality",
            "Quality",
            &[
                ("granite", 52.),
                ("swift", 36.),
                ("pebble", 4.),
                ("ember", 8.),
            ],
        ),
    ]
}

fn live() -> RouterPolicy {
    RouterPolicy {
        strategy: "balanced".into(),
        fallback: RouterFallback {
            enabled: true,
            from: "granite".into(),
            to: "swift".into(),
        },
    }
}

impl ModelRouterStory {
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let wide = cx.new(|cx| {
                ModelRouter::new("desk", "Model router", window, cx)
                    .environment("help-desk-prod")
                    .models(models())
                    .strategies(strategies())
                    .live(live())
                    .version(14)
            });
            let narrow = cx.new(|cx| {
                ModelRouter::new("desk-narrow", "Model router", window, cx)
                    .environment("help-desk-staging")
                    .models(models())
                    .strategies(strategies())
                    .live(RouterPolicy {
                        strategy: "cost".into(),
                        ..live()
                    })
                    .version(6)
            });
            let single = cx.new(|cx| {
                ModelRouter::new("solo", "Summaries", window, cx)
                    .environment("digest-prod")
                    .models(vec![RouterModel::new(
                        "pebble",
                        "Pebble Mini",
                        0.58,
                        0.0006,
                    )])
                    .live(RouterPolicy::default())
                    .version(2)
            });
            let empty = cx.new(|cx| {
                ModelRouter::new("none", "Translation", window, cx)
                    .environment("translate-dev")
                    .version(1)
            });
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, router, event: &ModelRouterEvent, _, cx| {
                            this.last = match event {
                                ModelRouterEvent::Change(policy) => format!(
                                    "Changed to {}, fallback {}",
                                    policy.strategy,
                                    if policy.fallback.enabled { "on" } else { "off" }
                                ),
                                ModelRouterEvent::Deploy(policy) => {
                                    let router = router.downgrade();
                                    cx.spawn(async move |_, cx| {
                                        cx.background_executor()
                                            .timer(Duration::from_millis(1400))
                                            .await;
                                        _ = router.update(cx, |router, cx| router.deployed(cx));
                                    })
                                    .detach();
                                    format!("Deploying {}", policy.strategy)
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
                single,
                empty,
                last: "Pick a strategy, change the fallback, then deploy.".into(),
                _events: events,
            }
        })
    }
}

impl Story for ModelRouterStory {
    fn title() -> &'static str {
        "Model router"
    }

    fn description() -> &'static str {
        "How a gateway splits its traffic across models, with a strategy, a fallback and deploy."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ModelRouterStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(40.))
            .pb(px(160.))
            .child(div().max_w(px(480.)).child(self.wide.clone()))
            .child(div().w_full().max_w(px(360.)).child(self.narrow.clone()))
            .child(div().max_w(px(520.)).child(self.single.clone()))
            .child(div().max_w(px(520.)).child(self.empty.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
