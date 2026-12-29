// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the cost breakdown waterfall.

use crate::Story;
use std::time::Duration;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Window,
};
use isonomic_ui_extra::cost_breakdown_waterfall::{CostBreakdownWaterfall, CostStep};

/// What a March reconciliation run cost, step by step. The story keeps the
/// measure, the open steps and the selection.
pub struct CostBreakdownWaterfallStory {
    tokens: bool,
    open: Vec<SharedString>,
    selected: Option<SharedString>,
}

fn run() -> Vec<CostStep> {
    vec![
        CostStep::new("plan", "Plan the close", 1_850, 6_400)
            .icon(CatalogIcon::Task)
            .model("Large model")
            .split(5_100, 1_300)
            .time(Duration::from_millis(2900)),
        CostStep::new("recon", "Reconciler", 900, 3_100)
            .icon(CatalogIcon::Finance)
            .split(2_600, 500)
            .time(Duration::from_millis(1400))
            .child(
                CostStep::new("cards", "Card matcher", 11_200, 41_800)
                    .icon(CatalogIcon::Wallet)
                    .model("Small model")
                    .split(38_200, 3_600)
                    .time(Duration::from_millis(21400)),
            )
            .child(
                CostStep::new("bank", "Bank matcher", 6_300, 22_900)
                    .icon(CatalogIcon::Money)
                    .model("Small model")
                    .split(20_900, 2_000)
                    .time(Duration::from_millis(12800)),
            )
            .child(
                CostStep::new("post", "Post matches", 420, 1_500)
                    .icon(CatalogIcon::Document)
                    .model("Small model")
                    .split(1_300, 200)
                    .time(Duration::from_millis(900)),
            ),
        CostStep::new("payables", "Payables assistant", 4_100, 14_700)
            .icon(CatalogIcon::Receipt)
            .model("Medium model")
            .split(12_800, 1_900)
            .time(Duration::from_millis(8600)),
        CostStep::new("reminders", "Draft reminders", 3_600, 12_900)
            .icon(CatalogIcon::Email)
            .model("Small model")
            .split(9_400, 3_500)
            .time(Duration::from_millis(11200)),
        CostStep::new("note", "Write the close note", 1_200, 4_300)
            .icon(CatalogIcon::Edit)
            .model("Large model")
            .split(2_900, 1_400)
            .time(Duration::from_millis(4100))
            .running(true),
    ]
}

impl CostBreakdownWaterfallStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            tokens: false,
            open: vec!["recon".into()],
            selected: Some("cards".into()),
        })
    }
}

impl Story for CostBreakdownWaterfallStory {
    fn title() -> &'static str {
        "Cost breakdown waterfall"
    }

    fn description() -> &'static str {
        "What each step of a run cost, stacked up to the total."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for CostBreakdownWaterfallStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let select = cx.entity();
        let toggle = cx.entity();
        let measure = cx.entity();
        let clear = cx.entity();
        CostBreakdownWaterfall::new("march-cost", run())
            .title("March close")
            .subtitle("Bookkeeping agent, started 09:12")
            .tokens(self.tokens)
            .open(self.open.clone())
            .selected(self.selected.clone())
            .on_select(move |id, _, cx| {
                select.update(cx, |this, cx| {
                    this.selected = Some(id.clone());
                    cx.notify();
                })
            })
            .on_clear_selection(move |_, cx| {
                clear.update(cx, |this, cx| {
                    this.selected = None;
                    cx.notify();
                })
            })
            .on_toggle(move |id, _, cx| {
                toggle.update(cx, |this, cx| {
                    if let Some(at) = this.open.iter().position(|o| o == id) {
                        this.open.remove(at);
                    } else {
                        this.open.push(id.clone());
                    }
                    cx.notify();
                })
            })
            .on_measure(move |tokens, _, cx| {
                measure.update(cx, |this, cx| {
                    this.tokens = tokens;
                    cx.notify();
                })
            })
    }
}
