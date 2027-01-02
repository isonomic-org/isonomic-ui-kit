// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the segmented switcher.

use crate::Story;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{ActiveTheme as _, IconName, Sizable as _, v_flex};
use isonomic_ui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use isonomic_ui_extra::segmented_switcher::{Segment, SegmentedSwitcher};

/// Regular and compact trays for dashboard pages and layout, followed by
/// underlined billing choices.
pub struct SegmentedSwitcherStory {
    page: usize,
    layout: usize,
    billing: usize,
}

impl SegmentedSwitcherStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            page: 1,
            layout: 1,
            billing: 1,
        })
    }
}

impl Story for SegmentedSwitcherStory {
    fn title() -> &'static str {
        "Segmented switcher"
    }

    fn description() -> &'static str {
        "A short row of joined choices where exactly one is on, on the tab bar's sliding pill, each with an optional icon and count."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

/// A quiet heading over one switcher.
fn section(title: &'static str, control: impl IntoElement, cx: &App) -> AnyElement {
    v_flex()
        .gap_2()
        .child(
            div()
                .text_sm()
                .line_height(px(20.))
                .text_color(cx.theme().muted_foreground)
                .child(title),
        )
        .child(control)
        .into_any_element()
}

/// A hairline between sections.
fn rule(cx: &App) -> AnyElement {
    div()
        .h(px(1.))
        .w_full()
        .bg(cx.theme().border)
        .into_any_element()
}

impl Render for SegmentedSwitcherStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = cx.entity();
        let layout = cx.entity();
        let billing = cx.entity();
        let pages = SegmentedSwitcher::new(
            "dashboard-page",
            vec![
                Segment::new("Overview"),
                Segment::new("Analytics"),
                Segment::new("Reports"),
                Segment::new("Notifications").count(3),
            ],
            self.page,
        )
        .label("Dashboard")
        .tray()
        .on_select(move |ix, _, cx| {
            page.update(cx, |this, cx| {
                this.page = ix;
                cx.notify();
            })
        });
        let layouts = SegmentedSwitcher::new(
            "layout",
            vec![
                Segment::new("List").icon(IconName::Menu),
                Segment::new("Board").icon(IconName::LayoutDashboard),
                Segment::new("Calendar").icon(IconName::Calendar),
            ],
            self.layout,
        )
        .label("Layout")
        .tray()
        .small()
        .on_select(move |ix, _, cx| {
            layout.update(cx, |this, cx| {
                this.layout = ix;
                cx.notify();
            })
        });
        let plans = SegmentedSwitcher::new(
            "billing",
            vec![
                Segment::new("Monthly"),
                Segment::new("Yearly").badge("Save 20%"),
            ],
            self.billing,
        )
        .label("Billing")
        .underline()
        .on_select(move |ix, _, cx| {
            billing.update(cx, |this, cx| {
                this.billing = ix;
                cx.notify();
            })
        });

        super::story_card(440.)
            .gap_4()
            .p_5()
            .rounded(corner::xl(cx))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(section("Dashboard", pages, cx))
            .child(rule(cx))
            .child(section("Layout", layouts, cx))
            .child(rule(cx))
            .child(section("Billing", plans, cx))
    }
}
