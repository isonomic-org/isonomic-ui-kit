// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the run schedule board.

use crate::Story;
use isonomic_ui::assets::IconName;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Window,
};
use isonomic_ui_extra::run_schedule_board::{RunScheduleBoard, ScheduledSession, auto_place};

const DAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];
const HOURS: (u32, u32) = (8, 18);
const CAP: u32 = 5;

/// A week of bookkeeping sessions with a five-hour daily cap. The story
/// moves sessions where they're dropped and places the rest on Auto.
pub struct RunScheduleBoardStory {
    sessions: Vec<ScheduledSession>,
}

impl RunScheduleBoardStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            sessions: vec![
                ScheduledSession::new("recon", "Reconcile last week", 2)
                    .icon(IconName::Wallet)
                    .agent("Reconciler")
                    .detail("Bank and cards")
                    .count(IconName::Receipt, "214")
                    .share(30)
                    .at(0, 9),
                ScheduledSession::new("pay", "Build the supplier run", 3)
                    .icon(IconName::Send)
                    .agent("Payables")
                    .detail("Friday's payments")
                    .count(IconName::Receipt, "31")
                    .share(45)
                    .at(3, 10),
                ScheduledSession::new("payroll", "Payroll check", 1)
                    .icon(IconName::User)
                    .at(4, 9),
                ScheduledSession::new("chase", "Chase overdue invoices", 1)
                    .icon(IconName::Email)
                    .agent("Collections")
                    .detail("Friendly reminders")
                    .count(IconName::Email, "12")
                    .share(15),
                ScheduledSession::new("receipts", "File receipts", 2)
                    .icon(IconName::Receipt)
                    .agent("Reconciler")
                    .detail("Everything since Monday")
                    .count(IconName::Receipt, "86")
                    .share(35),
                ScheduledSession::new("close", "Draft the month-end close", 3)
                    .icon(IconName::Document)
                    .agent("Controller")
                    .detail("Note for the board")
                    .count(IconName::Document, "4")
                    .count(IconName::Checkmark, "18")
                    .share(60),
                ScheduledSession::new("vendors", "Refresh vendor balances", 1)
                    .icon(IconName::DataBase)
                    .agent("Payables")
                    .detail("All 48 vendors")
                    .count(IconName::User, "48")
                    .share(10),
            ],
        })
    }
}

impl Story for RunScheduleBoardStory {
    fn title() -> &'static str {
        "Run schedule board"
    }

    fn description() -> &'static str {
        "A week of hour slots where limited assistant sessions are placed by dragging, or by an auto mode."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for RunScheduleBoardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let place = cx.entity();
        let auto = cx.entity();
        RunScheduleBoard::new(
            "week",
            DAYS.iter().map(|d| SharedString::from(*d)).collect(),
            HOURS,
            CAP,
        )
        .sessions(self.sessions.clone())
        .now(1, 11.5)
        .auto(self.sessions.iter().all(|s| s.slot.is_some()))
        .on_place(move |id, slot, _, cx| {
            place.update(cx, |this, cx| {
                if let Some(session) = this.sessions.iter_mut().find(|s| &s.id == id) {
                    session.slot = slot;
                }
                cx.notify();
            })
        })
        .on_auto(move |_, cx| {
            auto.update(cx, |this, cx| {
                auto_place(&mut this.sessions, DAYS.len(), HOURS, CAP);
                cx.notify();
            })
        })
    }
}
