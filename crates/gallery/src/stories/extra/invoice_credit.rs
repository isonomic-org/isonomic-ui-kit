// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the invoice and credit note.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::invoice_credit::{
    InvoiceCredit, InvoiceCreditEvent, InvoiceLine, InvoiceParty, Sheet,
};

/// A software subscription invoice at full width, and its credit note at
/// phone width.
pub struct InvoiceCreditStory {
    wide: Entity<InvoiceCredit>,
    narrow: Entity<InvoiceCredit>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn invoice(window: &mut Window, cx: &mut Context<InvoiceCredit>) -> InvoiceCredit {
    InvoiceCredit::new("october", window, cx)
        .seller(InvoiceParty::new(
            "Quarry Lane Software",
            &["7 Mill Yard", "Leeds", "LS2 7EY", "United Kingdom"],
        ))
        .buyer(InvoiceParty::new(
            "Ostrava Tile Works s.r.o.",
            &["Nádražní 41", "Ostrava", "702 00", "Czechia"],
        ))
        .numbers("QL-3308", "QC-0421")
        .dates("2 Nov 2026", "2 Dec 2026", "1 Oct – 31 Oct 2026")
        .currency("USD")
        .lines(
            vec![
                InvoiceLine::new("team", "Team plan", 1., 2400., 20.),
                InvoiceLine::new("seats", "Added seats", 8., 35., 20.),
                InvoiceLine::new("loyal", "Second-year discount", 1., -240., 20.),
                InvoiceLine::new("sync", "Sync jobs (per 100)", 3215., 0.6, 20.).group("Usage"),
                InvoiceLine::new("store", "Storage (GB)", 412., 0.25, 20.).group("Usage"),
            ],
            window,
            cx,
        )
}

impl InvoiceCreditStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let wide = cx.new(|cx| invoice(window, cx));
            let narrow = cx.new(|cx| {
                let mut view = invoice(window, cx);
                view.set_sheet(Sheet::Credit, cx);
                view
            });
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, _, event: &InvoiceCreditEvent, _, cx| {
                            this.last = match event {
                                InvoiceCreditEvent::Issued { credits, total } => format!(
                                    "Issued a credit of {total:.2} across {} lines",
                                    credits.len()
                                ),
                                InvoiceCreditEvent::Reopened => "Credit note reopened".into(),
                                InvoiceCreditEvent::PayOnline => "Pay online pressed".into(),
                                InvoiceCreditEvent::Pdf(sheet) => format!("PDF of {sheet:?}"),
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
                last: "Switch to the credit note, drop a line or lower an amount, then issue."
                    .into(),
                _events: events,
            }
        })
    }
}

impl Story for InvoiceCreditStory {
    fn title() -> &'static str {
        "Invoice and credit note"
    }

    fn description() -> &'static str {
        "An invoice and its credit note stacked like paper: pick lines, set amounts, issue."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for InvoiceCreditStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(48.))
            .pb(px(160.))
            .child(div().max_w(px(720.)).child(self.wide.clone()))
            .child(div().w(px(360.)).max_w_full().child(self.narrow.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
