// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the client context workspace.

use std::time::Duration;

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::client_context::{
    ClientContext, ClientContextEvent, ClientFigure, ClientInfo, ClientReport, ClientSetting,
    ContextEntry,
};

/// A haulage company's workspace at full width, and the same at phone width.
pub struct ClientContextStory {
    wide: Entity<ClientContext>,
    narrow: Entity<ClientContext>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn clients(cx: &App) -> Vec<ClientInfo> {
    let theme = cx.theme();
    vec![
        ClientInfo::new(
            "harlow",
            "Harlow Freight",
            "Regional haulage, 140 trucks",
            theme.chart_2,
        ),
        ClientInfo::new(
            "bramble",
            "Bramble Bakery",
            "Six shops and a wholesale line",
            theme.chart_4,
        ),
    ]
}

fn figures(client: &str) -> Vec<ClientFigure> {
    if client == "bramble" {
        return vec![
            ClientFigure::new("rev", "Revenue", "$212k", "$198k")
                .change(7.1)
                .points(&[180., 186., 190., 198., 205., 212.]),
            ClientFigure::new("cost", "Costs", "$171k", "$169k")
                .change(1.2)
                .up_is_good(false)
                .points(&[160., 165., 166., 169., 170., 171.]),
            ClientFigure::new("cash", "Cash", "$64k", "$58k")
                .change(10.3)
                .points(&[50., 52., 55., 58., 61., 64.]),
            ClientFigure::new("margin", "Margin", "19.3%", "14.6%")
                .change(4.7)
                .points(&[12., 13., 14., 14.6, 17., 19.3]),
        ];
    }
    vec![
        ClientFigure::new("rev", "Revenue", "$1.84M", "$1.71M")
            .change(7.6)
            .points(&[1.52, 1.58, 1.61, 1.66, 1.71, 1.84]),
        ClientFigure::new("burn", "Fuel spend", "$412k", "$438k")
            .change(-5.9)
            .up_is_good(false)
            .points(&[460., 452., 449., 441., 438., 412.]),
        ClientFigure::new("cash", "Cash on hand", "$2.3M", "$2.3M")
            .change(0.)
            .points(&[2.2, 2.25, 2.3, 2.28, 2.3, 2.3]),
        ClientFigure::new("late", "Late invoices", "$96k", "$71k")
            .change(35.2)
            .up_is_good(false)
            .points(&[52., 60., 58., 66., 71., 96.]),
    ]
}

fn entries(client: &str) -> Vec<ContextEntry> {
    if client == "bramble" {
        return vec![
            ContextEntry::note(
                "b1",
                "Lena Park",
                "Today",
                "Price the wholesale line before the spring menu.",
            ),
            ContextEntry::source("b2", "Last week", "Shop tills"),
        ];
    }
    vec![
        ContextEntry::note(
            "n1",
            "Marta Silva",
            "Today, 9:40",
            "Board wants a fuel hedge plan by the 15th. Start from @[Fuel cost outlook].",
        ),
        ContextEntry::report("n2", "Tomas Berg", "Yesterday", "Fuel cost outlook"),
        ContextEntry::files(
            "n3",
            "Marta Silva",
            "Nov 24",
            &["Q3 fleet ledger.xlsx", "Depot leases.pdf"],
        ),
        ContextEntry::note(
            "n4",
            "Tomas Berg",
            "Nov 20",
            "Decided: chase anything over 45 days weekly, not monthly. See @[Late invoice review].",
        ),
        ContextEntry::source("n5", "Nov 18", "Ledger books"),
    ]
}

fn reports() -> Vec<ClientReport> {
    vec![
        ClientReport::new(
            "fuel",
            "Fuel cost outlook",
            "Made yesterday · 6 pages",
            "Spend fell 6% on the new routes; a hedge on half of next year's diesel caps the worst case at $4.9M.",
        ),
        ClientReport::new(
            "late",
            "Late invoice review",
            "Made Nov 20 · 3 pages",
            "Three shippers hold 70% of what is late; two of them pay within a week of a call.",
        ),
        ClientReport::new(
            "cash",
            "Thirteen-week cash",
            "Made Nov 12 · 2 pages",
            "Cash stays above $1.9M in every week, with the lowest point just before the January leases.",
        ),
    ]
}

fn settings() -> Vec<ClientSetting> {
    vec![
        ClientSetting::new(
            "daily",
            "Sync every morning",
            "Pull new ledger entries at 6:00.",
            true,
        ),
        ClientSetting::new(
            "alerts",
            "Warn on big swings",
            "Flag any figure that moves more than 10% in a month.",
            true,
        ),
        ClientSetting::new(
            "share",
            "Share reports with the client",
            "They can read reports, not notes.",
            false,
        ),
    ]
}

fn workspace(window: &mut Window, cx: &mut Context<ClientContext>) -> ClientContext {
    let list = clients(cx);
    let first = list[0].clone();
    ClientContext::new(first, "Marta Silva", window, cx)
        .clients(list)
        .synced("Synced 4 min ago")
        .figures(figures("harlow"))
        .entries(entries("harlow"))
        .reports(reports())
        .source("Ledger books", "Connected Nov 18 · read only")
        .settings(settings())
}

impl ClientContextStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let wide = cx.new(|cx| workspace(window, cx));
            let narrow = cx.new(|cx| workspace(window, cx));
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, view, event: &ClientContextEvent, _, cx| {
                            this.last = match event {
                                ClientContextEvent::Switch(id) => {
                                    let ix = usize::from(id.as_ref() == "bramble");
                                    let client = clients(cx).swap_remove(ix);
                                    view.update(cx, |v, cx| {
                                        v.set_client(client, figures(id), entries(id), cx)
                                    });
                                    format!("Showing {id}")
                                }
                                ClientContextEvent::Sync => {
                                    let target = view.downgrade();
                                    view.update(cx, |v, cx| v.set_synced("Syncing…", cx));
                                    cx.spawn(async move |_, cx| {
                                        cx.background_executor()
                                            .timer(Duration::from_millis(900))
                                            .await;
                                        _ = target.update(cx, |v, cx| {
                                            v.set_synced("Synced just now", cx)
                                        });
                                    })
                                    .detach();
                                    "Syncing".into()
                                }
                                ClientContextEvent::Added(text) => format!("Added: {text}"),
                                ClientContextEvent::Removed(id) => format!("Removed {id}"),
                                ClientContextEvent::Setting(id, on) => {
                                    format!("{id} {}", if *on { "on" } else { "off" })
                                }
                                ClientContextEvent::Disconnect => "Disconnect pressed".into(),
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
                last: "Pick a figure, write a note, or open a report.".into(),
                _events: events,
            }
        })
    }
}

impl Story for ClientContextStory {
    fn title() -> &'static str {
        "Client context"
    }

    fn description() -> &'static str {
        "One client's figures, notes, reports and settings, in one workspace."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ClientContextStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(48.))
            .pb(px(160.))
            .child(div().max_w(px(1000.)).child(self.wide.clone()))
            .child(div().w(px(360.)).child(self.narrow.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
