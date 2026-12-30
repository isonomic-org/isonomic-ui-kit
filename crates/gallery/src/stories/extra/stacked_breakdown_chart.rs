// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the stacked breakdown chart.

use crate::Story;
use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, px,
};
use isonomic_ui_extra::stacked_breakdown_chart::{
    BreakdownDimension, BreakdownMeasure, BreakdownRecord, StackedBreakdownChart,
};

/// Shows this quarter's invoices by state and customer group, by count or by amount.
pub struct StackedBreakdownChartStory;

impl StackedBreakdownChartStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

/// How many invoices each state has per customer group, and their usual amount.
const INVOICES: [(&str, [usize; 5], f64); 6] = [
    ("Draft", [3, 1, 1, 1, 3], 180.),
    ("Scheduled", [3, 3, 4, 2, 1], 200.),
    ("Sent", [9, 7, 4, 4, 3], 240.),
    ("Overdue", [3, 4, 2, 2, 3], 410.),
    ("Disputed", [2, 1, 1, 1, 1], 520.),
    ("Paid", [20, 13, 12, 9, 7], 220.),
];
const GROUPS: [&str; 5] = ["Retail", "Wholesale", "Subscription", "Direct", "Partner"];

impl Story for StackedBreakdownChartStory {
    fn title() -> &'static str {
        "Stacked breakdown chart"
    }

    fn description() -> &'static str {
        "One set of records, split the way the reader asks."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for StackedBreakdownChartStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let records = INVOICES.iter().flat_map(|(state, counts, amount)| {
            counts.iter().zip(GROUPS).flat_map(move |(count, group)| {
                (0..*count).map(move |n| {
                    BreakdownRecord::new()
                        .field("state", *state)
                        .field("group", group)
                        .number("amount", amount + 15. * n as f64)
                })
            })
        });

        let large_values = StackedBreakdownChart::new("large-values", "Large values")
            .records([
                BreakdownRecord::new()
                    .field("state", "Fits")
                    .number("amount", 12345.6),
                BreakdownRecord::new()
                    .field("state", "Oversized")
                    .number("amount", 1e18),
            ])
            .dimension(
                BreakdownDimension::new("state", "State")
                    .value("Fits")
                    .value("Oversized"),
            )
            .measure(BreakdownMeasure::sum("Amount", "billed", "amount"))
            .max_w(px(180.))
            .text_size(px(26.));

        v_flex()
            .gap_4()
            .child(
                StackedBreakdownChart::new("invoices", "Invoices this quarter")
                    .records(records)
                    .dimension(
                        BreakdownDimension::new("state", "State")
                            .value("Draft")
                            .icon(CatalogIcon::DocumentBlank)
                            .value("Scheduled")
                            .icon(CatalogIcon::Calendar)
                            .value("Sent")
                            .icon(CatalogIcon::Send)
                            .value("Overdue")
                            .icon(CatalogIcon::Time)
                            .value("Disputed")
                            .icon(CatalogIcon::Flag)
                            .value("Paid")
                            .icon(CatalogIcon::CheckboxCheckedFilled),
                    )
                    .dimension(
                        BreakdownDimension::new("group", "Customer group")
                            .value("Retail")
                            .value("Wholesale")
                            .value("Subscription")
                            .value("Direct")
                            .value("Partner"),
                    )
                    .measure(BreakdownMeasure::count("Invoices", "invoices"))
                    .measure(BreakdownMeasure::sum("Amount", "billed", "amount")),
            )
            .child(large_values)
    }
}
