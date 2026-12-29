// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Billing phase editor: one phase of a billing schedule as a form, with its products, discount and minimum.
//!
//! The form shows one phase at a time: its name, when it starts and how long
//! it runs, then a table of the products it bills, each with how often it
//! repeats, its price and whether it is billed in advance or in arrears.
//! Below the table are actions to add a product, a discount or a minimum,
//! and a footer with the first invoice and the phase total. A contract with
//! several phases pages between them from the header.
//!
//! An amount that does not read as money is marked, and the totals keep its
//! last good value until it does. The editor reports every change with the
//! whole plan, so its owner can keep it, check it or save it.

use std::collections::{HashMap, HashSet};

use isonomic_ui::assets::IconName as Glyph;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use isonomic_ui::{
    AnyElement, App, AppContext as _, Context, Div, ElementId, Entity, EventEmitter,
    Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{EscapeLetsGoExt as _, FieldWellExt as _, KeyStopExt as _, resting_shadow};

/// How often a product is billed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeats {
    /// Billed once in the phase.
    Once,
    /// Billed every month.
    Monthly,
    /// Billed every three months.
    Quarterly,
    /// Billed every year.
    Yearly,
}

/// One product billed in a phase.
#[derive(Debug, Clone, PartialEq)]
pub struct LineItem {
    /// Identifies the item within its phase.
    pub id: SharedString,
    /// What it is.
    pub name: SharedString,
    /// How many.
    pub quantity: u32,
    /// The price of one, in cents, for each time it is billed.
    pub unit_cents: i64,
    /// How often it is billed.
    pub repeats: Repeats,
    /// Whether each period is billed at its start rather than its end.
    pub in_advance: bool,
}

/// One phase of a contract.
#[derive(Debug, Clone, PartialEq)]
pub struct BillingPhase {
    /// Identifies the phase.
    pub id: SharedString,
    /// Its name, such as "Build-out phase".
    pub name: SharedString,
    /// When it starts, as written, such as "2027-01-01".
    pub start: SharedString,
    /// How many months it runs. Ignored for a milestone.
    pub months: u32,
    /// Whether it lasts until a milestone is met rather than a set time.
    /// Repeating products bill one period.
    pub milestone: bool,
    /// What it bills.
    pub items: Vec<LineItem>,
    /// A discount on the products, in percent.
    pub discount_percent: u32,
    /// The least the phase bills in all, in cents. Zero for none.
    pub minimum_cents: i64,
}

fn duration_label(milestone: bool, months: u32) -> String {
    if milestone {
        "Milestone".into()
    } else if months == 1 {
        "1 month".into()
    } else {
        format!("{months} months")
    }
}

/// The sums for one phase, in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseTotals {
    /// The products over the phase, before the discount.
    pub subtotal: i64,
    /// What the discount takes off.
    pub discount: i64,
    /// What brings the phase up to its minimum.
    pub top_up: i64,
    /// What the repeating products come to in a month, after the discount.
    pub monthly: i64,
    /// What the first invoice bills: one-offs and whatever is billed in advance.
    pub first_invoice: i64,
    /// What the whole phase bills.
    pub total: i64,
}

/// Read money as written, such as "1,250", "1250.5" or "$1,250.00", into cents.
pub fn parse_cents(text: &str) -> Option<i64> {
    let cleaned: String = text
        .trim()
        .chars()
        .filter(|ch| !matches!(ch, ',' | ' ' | '$' | '\u{20ac}' | '\u{a3}'))
        .collect();
    if cleaned.is_empty() {
        return Some(0);
    }
    let (whole, fraction) = match cleaned.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (cleaned.as_str(), ""),
    };
    if fraction.len() > 2
        || !whole.chars().all(|ch| ch.is_ascii_digit())
        || !fraction.chars().all(|ch| ch.is_ascii_digit())
        || whole.is_empty() && fraction.is_empty()
    {
        return None;
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let cents: i64 = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().ok()? * 10,
        _ => fraction.parse().ok()?,
    };
    whole.checked_mul(100)?.checked_add(cents)
}

/// Write cents as money with thousands separators: "1,250.00".
pub fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.unsigned_abs();
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (ix, digit) in whole.chars().enumerate() {
        if ix > 0 && (whole.len() - ix).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}{grouped}.{:02}", cents % 100)
}

/// Write a date given as "2026-01-01" the way people read it: "1 Jan 2026".
/// Anything else is shown as written.
pub fn readable_date(text: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let parts: Vec<&str> = text.trim().split('-').collect();
    if let [year, month, day] = parts.as_slice()
        && year.len() == 4
        && let (Ok(month), Ok(day)) = (month.parse::<usize>(), day.parse::<u32>())
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
    {
        return format!("{day} {} {year}", MONTHS[month - 1]);
    }
    text.trim().to_string()
}

/// What happened in the editor.
#[derive(Debug, Clone, PartialEq)]
pub enum BillingPhaseEvent {
    /// The plan changed. Carries every phase as it now stands.
    Changed(Vec<BillingPhase>),
}

/// What a text field edits.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Field {
    Start(SharedString),
    Minimum(SharedString),
    ItemName(SharedString, SharedString),
    ItemPrice(SharedString, SharedString),
}

/// Which menu is open.
#[derive(Clone, PartialEq, Eq)]
enum Menu {
    Duration,
    Repeats(SharedString),
    Cadence(SharedString),
}

/// The lengths offered for a phase; `None` is a milestone.
const DURATIONS: [Option<u32>; 7] = [
    None,
    Some(1),
    Some(3),
    Some(6),
    Some(12),
    Some(24),
    Some(36),
];

/// One phase of a billing schedule at a time, edited as a form with live totals.
pub struct BillingPhaseEditor {
    phases: Vec<BillingPhase>,
    title: SharedString,
    currency: SharedString,
    shown: usize,
    phase_controls: bool,
    menu: Option<Menu>,
    discounting: HashSet<SharedString>,
    flooring: HashSet<SharedString>,
    inputs: HashMap<Field, Entity<InputState>>,
    invalid: Vec<Field>,
    made: usize,
    _subscriptions: Vec<Subscription>,
}

mod layout;
mod logic;
mod render;

#[cfg(test)]
mod tests;
