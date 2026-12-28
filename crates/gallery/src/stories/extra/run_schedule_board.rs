// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the run schedule board.

use crate::Story;
use isonomic_ui::assets::IconName;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Window,
};
use isonomic_ui_extra::run_schedule_board::{
    RunScheduleBoard, ScheduledSession, auto_place_sessions,
};

const DAYS: [&str; 3] = ["Tue 27", "Wed 28", "Thu 29"];
const HOURS: (u32, u32) = (7, 22);
const CAP: u32 = 15;
/// Each day runs in three five-hour sessions.
const SESSION: u32 = 5;
const STARTS: [u32; 3] = [7, 12, 17];

/// Three days of bookkeeping work in five-hour sessions. The story moves
/// tasks where they're dropped and places the rest on Auto.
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
                    .at(0, 7),
                ScheduledSession::new("pay", "Build the supplier run", 3)
                    .icon(IconName::Send)
                    .agent("Payables")
                    .detail("Friday's payments")
                    .count(IconName::Receipt, "31")
                    .share(45)
                    .at(1, 7),
                ScheduledSession::new("payroll", "Payroll check", 1)
                    .icon(IconName::User)
                    .agent("Payroll")
                    .detail("Hours against rotas")
                    .count(IconName::User, "22")
                    .share(60)
                    .at(2, 7),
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
                    .share(40)
                    .at(0, 12),
                ScheduledSession::new("vendors", "Refresh vendor balances", 1)
                    .icon(IconName::DataBase)
                    .agent("Payables")
                    .detail("All 48 vendors")
                    .count(IconName::User, "48")
                    .share(20)
                    .at(1, 17),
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
        .session_hours(SESSION)
        .sessions(self.sessions.clone())
        .now(0, 11.9)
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
                auto_place_sessions(&mut this.sessions, DAYS.len(), &STARTS);
                cx.notify();
            })
        })
    }
}
