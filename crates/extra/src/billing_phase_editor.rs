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
use isonomic_ui::component::look::corner;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use isonomic_ui::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, resting_shadow};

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

impl Repeats {
    /// Every choice, in menu order.
    pub const ALL: [Repeats; 4] = [Self::Once, Self::Monthly, Self::Quarterly, Self::Yearly];

    /// The name shown in the table.
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::Monthly => "Monthly",
            Self::Quarterly => "Quarterly",
            Self::Yearly => "Yearly",
        }
    }

    /// What one price covers, after "/".
    pub fn per(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Monthly => "month",
            Self::Quarterly => "quarter",
            Self::Yearly => "year",
        }
    }

    /// How many months one period lasts, or none for a one-off.
    pub fn months(self) -> Option<u32> {
        match self {
            Self::Once => None,
            Self::Monthly => Some(1),
            Self::Quarterly => Some(3),
            Self::Yearly => Some(12),
        }
    }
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

impl LineItem {
    /// Create an item billed monthly, in advance.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        quantity: u32,
        unit_cents: i64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            quantity,
            unit_cents,
            repeats: Repeats::Monthly,
            in_advance: true,
        }
    }

    /// Set how often it is billed.
    pub fn repeats(mut self, repeats: Repeats) -> Self {
        self.repeats = repeats;
        self
    }

    /// Bill each period at its end.
    pub fn in_arrears(mut self) -> Self {
        self.in_advance = false;
        self
    }

    /// What one billing of it comes to, in cents.
    pub fn amount(&self) -> i64 {
        self.unit_cents * self.quantity as i64
    }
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

impl BillingPhase {
    /// Create an empty phase that runs for some months.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        start: impl Into<SharedString>,
        months: u32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            start: start.into(),
            months: months.max(1),
            milestone: false,
            items: Vec::new(),
            discount_percent: 0,
            minimum_cents: 0,
        }
    }

    /// Make the phase last until a milestone rather than a set time.
    pub fn milestone(mut self) -> Self {
        self.milestone = true;
        self
    }

    /// Add a product.
    pub fn item(mut self, item: LineItem) -> Self {
        self.items.push(item);
        self
    }

    /// Set the discount, in percent.
    pub fn discount(mut self, percent: u32) -> Self {
        self.discount_percent = percent.min(100);
        self
    }

    /// Set the least the phase bills, in cents.
    pub fn minimum(mut self, cents: i64) -> Self {
        self.minimum_cents = cents.max(0);
        self
    }

    /// How long it runs, in words: "Milestone" or "6 months".
    pub fn duration(&self) -> String {
        duration_label(self.milestone, self.months)
    }

    /// How many times an item is billed over the phase.
    pub fn times(&self, item: &LineItem) -> i64 {
        match item.repeats.months() {
            None => 1,
            Some(_) if self.milestone => 1,
            Some(period) => self.months.max(1).div_ceil(period) as i64,
        }
    }

    /// What the phase bills, on its first invoice and over its length.
    pub fn totals(&self) -> PhaseTotals {
        let percent = self.discount_percent.min(100) as i64;
        let less = |cents: i64| cents - cents * percent / 100;
        let subtotal: i64 = self
            .items
            .iter()
            .map(|item| item.amount() * self.times(item))
            .sum();
        let discount = subtotal * percent / 100;
        let after = subtotal - discount;
        let top_up = (self.minimum_cents - after).max(0);
        let monthly: i64 = self
            .items
            .iter()
            .filter_map(|item| item.repeats.months().map(|m| item.amount() / m as i64))
            .sum();
        let first: i64 = self
            .items
            .iter()
            .filter(|item| item.repeats == Repeats::Once || item.in_advance)
            .map(LineItem::amount)
            .sum();
        PhaseTotals {
            subtotal,
            discount,
            top_up,
            monthly: less(monthly),
            first_invoice: less(first),
            total: after + top_up,
        }
    }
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

impl EventEmitter<BillingPhaseEvent> for BillingPhaseEditor {}

impl BillingPhaseEditor {
    /// Create an editor for these phases.
    pub fn new(phases: Vec<BillingPhase>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut editor = Self {
            phases: Vec::new(),
            title: "Create a billing schedule".into(),
            currency: "$".into(),
            shown: 0,
            phase_controls: true,
            menu: None,
            discounting: HashSet::new(),
            flooring: HashSet::new(),
            inputs: HashMap::new(),
            invalid: Vec::new(),
            made: 0,
            _subscriptions: Vec::new(),
        };
        editor.set_phases(phases, window, cx);
        editor
    }

    /// Set the heading. "Create a billing schedule" by default.
    pub fn set_title(&mut self, title: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.title = title.into();
        cx.notify();
    }

    /// Show or hide the header's phase controls: the pager, remove and add
    /// phase, and the all-phases total. On by default; off, the editor
    /// edits the shown phase alone.
    pub fn set_phase_controls(&mut self, show: bool, cx: &mut Context<Self>) {
        self.phase_controls = show;
        cx.notify();
    }

    /// Show this currency sign before amounts. "$" by default.
    pub fn set_currency(&mut self, sign: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.currency = sign.into();
        cx.notify();
    }

    /// Replace the phases, such as after loading a saved plan.
    pub fn set_phases(
        &mut self,
        phases: Vec<BillingPhase>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.phases = phases;
        self.shown = 0;
        self.menu = None;
        self.inputs.clear();
        self.invalid.clear();
        self._subscriptions.clear();
        self.discounting.clear();
        self.flooring.clear();
        let phases = self.phases.clone();
        for phase in &phases {
            self.phase_fields(phase, window, cx);
        }
        cx.notify();
    }

    /// The phases as they now stand.
    pub fn phases(&self) -> &[BillingPhase] {
        &self.phases
    }

    /// Which phase the form shows.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// Show another phase.
    pub fn show(&mut self, ix: usize, cx: &mut Context<Self>) {
        let ix = ix.min(self.phases.len().saturating_sub(1));
        if ix != self.shown {
            self.shown = ix;
            self.menu = None;
            cx.notify();
        }
    }

    fn phase_fields(&mut self, phase: &BillingPhase, window: &mut Window, cx: &mut Context<Self>) {
        self.field(
            Field::Start(phase.id.clone()),
            &phase.start,
            "YYYY-MM-DD",
            window,
            cx,
        );
        let minimum = if phase.minimum_cents == 0 {
            String::new()
        } else {
            money(phase.minimum_cents)
        };
        self.field(
            Field::Minimum(phase.id.clone()),
            &minimum,
            "0.00",
            window,
            cx,
        );
        for item in &phase.items {
            self.item_fields(&phase.id, item, window, cx);
        }
    }

    fn item_fields(
        &mut self,
        phase: &SharedString,
        item: &LineItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = Field::ItemName(phase.clone(), item.id.clone());
        let price = Field::ItemPrice(phase.clone(), item.id.clone());
        self.field(name, &item.name, "Product name", window, cx);
        self.field(price, &money(item.unit_cents), "0.00", window, cx);
    }

    fn field(
        &mut self,
        field: Field,
        value: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = value.to_string();
        let placeholder = SharedString::from(placeholder.to_string());
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder(placeholder);
            input.set_value(value, window, cx);
            input
        });
        let key = field.clone();
        let subscription = cx.subscribe_in(&input, window, move |this, input, event, _, cx| {
            if let InputEvent::Change = event {
                let text = input.read(cx).value().to_string();
                this.edit(&key, &text, cx);
            }
        });
        self.inputs.insert(field, input);
        self._subscriptions.push(subscription);
    }

    fn phase_mut(&mut self, id: &SharedString) -> Option<&mut BillingPhase> {
        self.phases.iter_mut().find(|phase| &phase.id == id)
    }

    fn item_mut(&mut self, phase: &SharedString, item: &SharedString) -> Option<&mut LineItem> {
        self.phase_mut(phase)
            .and_then(|phase| phase.items.iter_mut().find(|i| &i.id == item))
    }

    fn edit(&mut self, field: &Field, text: &str, cx: &mut Context<Self>) {
        let mut valid = true;
        match field {
            Field::Start(phase) => {
                if let Some(phase) = self.phase_mut(phase) {
                    phase.start = text.trim().to_string().into();
                }
            }
            Field::Minimum(phase) => match parse_cents(text) {
                Some(cents) => {
                    if let Some(phase) = self.phase_mut(phase) {
                        phase.minimum_cents = cents;
                    }
                }
                None => valid = false,
            },
            Field::ItemName(phase, item) => {
                if let Some(item) = self.item_mut(phase, item) {
                    item.name = text.trim().to_string().into();
                }
            }
            Field::ItemPrice(phase, item) => match parse_cents(text) {
                Some(cents) => {
                    if let Some(item) = self.item_mut(phase, item) {
                        item.unit_cents = cents;
                    }
                }
                None => valid = false,
            },
        }
        self.invalid.retain(|bad| bad != field);
        if !valid {
            self.invalid.push(field.clone());
        }
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(BillingPhaseEvent::Changed(self.phases.clone()));
        cx.notify();
    }

    fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = if self.menu.as_ref() == Some(&menu) {
            None
        } else {
            Some(menu)
        };
        cx.notify();
    }

    fn set_duration(&mut self, phase: &SharedString, length: Option<u32>, cx: &mut Context<Self>) {
        self.menu = None;
        if let Some(phase) = self.phase_mut(phase) {
            match length {
                None => phase.milestone = true,
                Some(months) => {
                    phase.milestone = false;
                    phase.months = months.max(1);
                }
            }
        }
        self.changed(cx);
    }

    fn set_repeats(
        &mut self,
        phase: &SharedString,
        item: &SharedString,
        repeats: Repeats,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        if let Some(item) = self.item_mut(phase, item) {
            item.repeats = repeats;
        }
        self.changed(cx);
    }

    fn set_billing(
        &mut self,
        phase: &SharedString,
        item: &SharedString,
        in_advance: bool,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        if let Some(item) = self.item_mut(phase, item) {
            item.in_advance = in_advance;
        }
        self.changed(cx);
    }

    fn step_discount(&mut self, phase: &SharedString, up: bool, cx: &mut Context<Self>) {
        if let Some(phase) = self.phase_mut(phase) {
            phase.discount_percent = if up {
                (phase.discount_percent + 5).min(100)
            } else {
                phase.discount_percent.saturating_sub(5)
            };
        }
        self.changed(cx);
    }

    fn add_discount(&mut self, phase: &SharedString, cx: &mut Context<Self>) {
        self.discounting.insert(phase.clone());
        if let Some(phase) = self.phase_mut(phase)
            && phase.discount_percent == 0
        {
            phase.discount_percent = 10;
        }
        self.changed(cx);
    }

    fn remove_discount(&mut self, phase: &SharedString, cx: &mut Context<Self>) {
        self.discounting.remove(phase);
        if let Some(phase) = self.phase_mut(phase) {
            phase.discount_percent = 0;
        }
        self.changed(cx);
    }

    fn add_minimum(&mut self, phase: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.flooring.insert(phase.clone());
        if let Some(input) = self.inputs.get(&Field::Minimum(phase.clone())) {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    fn remove_minimum(
        &mut self,
        phase: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.flooring.remove(phase);
        let field = Field::Minimum(phase.clone());
        self.invalid.retain(|bad| bad != &field);
        if let Some(phase) = self.phase_mut(phase) {
            phase.minimum_cents = 0;
        }
        if let Some(input) = self.inputs.get(&field) {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.changed(cx);
    }

    fn add_item(&mut self, phase: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.made += 1;
        let item = LineItem::new(format!("new-{}", self.made), "", 1, 0);
        if let Some(target) = self.phase_mut(phase) {
            target.items.push(item.clone());
        }
        self.item_fields(phase, &item, window, cx);
        if let Some(input) = self
            .inputs
            .get(&Field::ItemName(phase.clone(), item.id.clone()))
        {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        self.changed(cx);
    }

    fn remove_item(&mut self, phase: &SharedString, item: &SharedString, cx: &mut Context<Self>) {
        if let Some(target) = self.phase_mut(phase) {
            target.items.retain(|i| &i.id != item);
        }
        self.inputs
            .remove(&Field::ItemName(phase.clone(), item.clone()));
        self.inputs
            .remove(&Field::ItemPrice(phase.clone(), item.clone()));
        self.invalid
            .retain(|bad| bad != &Field::ItemPrice(phase.clone(), item.clone()));
        self.menu = None;
        self.changed(cx);
    }

    fn add_phase(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.made += 1;
        let number = self.phases.len() + 1;
        let phase = BillingPhase::new(
            format!("phase-{}", self.made),
            format!("Phase {number}"),
            "",
            12,
        );
        self.phase_fields(&phase, window, cx);
        self.phases.push(phase);
        self.shown = self.phases.len() - 1;
        self.menu = None;
        self.changed(cx);
    }

    fn remove_phase(&mut self, phase: &SharedString, cx: &mut Context<Self>) {
        if self.phases.len() < 2 {
            return;
        }
        self.phases.retain(|p| &p.id != phase);
        self.inputs.retain(|field, _| match field {
            Field::Start(id) | Field::Minimum(id) => id != phase,
            Field::ItemName(id, _) | Field::ItemPrice(id, _) => id != phase,
        });
        self.invalid.retain(|field| match field {
            Field::Start(id) | Field::Minimum(id) => id != phase,
            Field::ItemName(id, _) | Field::ItemPrice(id, _) => id != phase,
        });
        self.shown = self.shown.min(self.phases.len() - 1);
        self.menu = None;
        self.changed(cx);
    }

    fn input(&self, field: &Field) -> Option<Input> {
        let bad = self.invalid.contains(field);
        self.inputs
            .get(field)
            .map(|input| Input::new(input).invalid(bad))
    }
}

impl BillingPhaseEditor {
    /// A menu of choices below a trigger.
    fn menu_list(
        &self,
        id: SharedString,
        name: &str,
        width: f32,
        choices: Vec<(
            SharedString,
            bool,
            Box<dyn Fn(&mut Self, &mut Context<Self>)>,
        )>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        v_flex()
            .id(id.clone())
            .absolute()
            .top(px(34.))
            .left_0()
            .w(px(width))
            .p_1()
            .popover_style(cx)
            .role(Role::Menu)
            .aria_label(name.to_string())
            .children(
                choices
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (label, on, act))| {
                        div()
                            .id(SharedString::from(format!("{id}-{ix}")))
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(px(28.))
                            .px_2()
                            .rounded(corner::sm(cx))
                            .cursor_pointer()
                            .press_tint(cx)
                            .key_stop_inside(cx)
                            .role(Role::MenuItemRadio)
                            .aria_label(label.clone())
                            .aria_selected(on)
                            .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
                            .child(
                                div().w(px(14.)).when(on, |this| {
                                    this.child(Icon::new(IconName::Check).xsmall())
                                }),
                            )
                            .child(label)
                    }),
            )
            .into_any_element()
    }

    fn product_row(
        &self,
        phase: &BillingPhase,
        item: &LineItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let line = theme.border;
        let pid = phase.id.clone();
        let iid = item.id.clone();
        let key = format!("{pid}-{iid}");
        let named = if item.name.is_empty() {
            "product".to_string()
        } else {
            item.name.to_string()
        };
        let repeats_open = self.menu == Some(Menu::Repeats(iid.clone()));
        let billing_open = self.menu == Some(Menu::Cadence(iid.clone()));

        let (p, i) = (pid.clone(), iid.clone());
        let repeats = div()
            .relative()
            .child(
                div()
                    .id(SharedString::from(format!("{key}-repeats")))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .h(px(28.))
                    .px_2()
                    .rounded(corner::md(cx))
                    .cursor_pointer()
                    .press_tint(cx)
                    .key_stop(cx)
                    .role(Role::ComboBox)
                    .aria_label(format!(
                        "How often {named} repeats: {}",
                        item.repeats.label()
                    ))
                    .aria_expanded(repeats_open)
                    .text_color(quiet)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_menu(Menu::Repeats(i.clone()), cx)
                    }))
                    .child(Icon::new(Glyph::Repeat).xsmall())
                    .child(
                        div()
                            .text_color(theme.foreground)
                            .child(item.repeats.label()),
                    )
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .when(repeats_open, |this| {
                let choices = Repeats::ALL
                    .into_iter()
                    .map(|choice| {
                        let (p, i) = (p.clone(), iid.clone());
                        let act: Box<dyn Fn(&mut Self, &mut Context<Self>)> =
                            Box::new(move |this, cx| this.set_repeats(&p, &i, choice, cx));
                        (choice.label().into(), choice == item.repeats, act)
                    })
                    .collect();
                this.child(self.menu_list(
                    format!("{key}-repeats-menu").into(),
                    "Repeats",
                    150.,
                    choices,
                    cx,
                ))
            });

        let (p, i) = (pid.clone(), iid.clone());
        let billing = div()
            .relative()
            .child(
                div()
                    .id(SharedString::from(format!("{key}-billing")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(22.))
                    .px_1p5()
                    .rounded(corner::sm(cx))
                    .cursor_pointer()
                    .press_tint(cx)
                    .key_stop(cx)
                    .role(Role::ComboBox)
                    .aria_label(format!(
                        "When {named} is billed: {}",
                        if item.in_advance {
                            "in advance"
                        } else {
                            "in arrears"
                        }
                    ))
                    .aria_expanded(billing_open)
                    .text_caption()
                    .text_color(quiet)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_menu(Menu::Cadence(i.clone()), cx)
                    }))
                    .child(if item.in_advance {
                        "Billed in advance"
                    } else {
                        "Billed in arrears"
                    })
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .when(billing_open, |this| {
                let choices = [(true, "In advance"), (false, "In arrears")]
                    .into_iter()
                    .map(|(advance, label)| {
                        let (p, i) = (p.clone(), iid.clone());
                        let act: Box<dyn Fn(&mut Self, &mut Context<Self>)> =
                            Box::new(move |this, cx| this.set_billing(&p, &i, advance, cx));
                        (label.into(), advance == item.in_advance, act)
                    })
                    .collect();
                this.child(self.menu_list(
                    format!("{key}-billing-menu").into(),
                    "Billed",
                    140.,
                    choices,
                    cx,
                ))
            });

        let (p, i) = (pid.clone(), iid.clone());
        h_flex()
            .gap_2()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(line)
            .child(
                div().flex_1().min_w_0().children(
                    self.input(&Field::ItemName(pid.clone(), iid.clone()))
                        .map(|input| input.appearance(false).accessibility_label("Product name")),
                ),
            )
            .child(div().w(px(150.)).flex_none().child(repeats))
            .child(
                v_flex()
                    .w(px(196.))
                    .flex_none()
                    .items_end()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(div().w(px(108.)).children(
                                self.input(&Field::ItemPrice(pid, iid)).map(|input| {
                                    input
                                        .appearance(false)
                                        .prefix(div().child(self.currency.clone()))
                                        .accessibility_label(format!("Price of {named}"))
                                }),
                            ))
                            .child(div().text_color(quiet).child(if item.quantity == 1 {
                                format!("/ {}", item.repeats.per())
                            } else {
                                format!("\u{d7} {} / {}", item.quantity, item.repeats.per())
                            })),
                    )
                    .child(billing),
            )
            .child(
                Button::new(SharedString::from(format!("{key}-remove")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .accessibility_label(format!("Remove {named}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_item(&p, &i, cx))),
            )
            .into_any_element()
    }

    fn adjustment_row(
        &self,
        key: String,
        label: &'static str,
        control: impl IntoElement,
        effect: String,
        on_remove: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        h_flex()
            .gap_2()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .w(px(96.))
                    .text_color(theme.muted_foreground)
                    .child(label),
            )
            .child(control)
            .child(div().flex_1())
            .child(div().font_medium().child(effect))
            .child(
                Button::new(SharedString::from(format!("{key}-remove")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .accessibility_label(format!("Remove {}", label.to_lowercase()))
                    .on_click(cx.listener(move |this, _, window, cx| on_remove(this, window, cx))),
            )
            .into_any_element()
    }
}

impl Render for BillingPhaseEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(phase) = self.phases.get(self.shown).cloned() else {
            return div().id("billing-phase-editor").into_any_element();
        };
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let ink = theme.foreground;
        let line = theme.border;
        let danger = theme.danger;
        let fill = theme.background;
        let radius = theme.radius_lg;
        let sign = self.currency.clone();
        let totals = phase.totals();
        let pid = phase.id.clone();
        let count = self.phases.len();
        let controls = self.phase_controls;
        let shown = self.shown;
        let bad = self.invalid.len();
        let discounting = phase.discount_percent > 0 || self.discounting.contains(&pid);
        let flooring = phase.minimum_cents > 0 || self.flooring.contains(&pid);
        let duration_open = self.menu == Some(Menu::Duration);
        let all: i64 = self.phases.iter().map(|phase| phase.totals().total).sum();

        // Header: title, then the phase line, with a pager when there are several.
        let pager = h_flex()
            .gap_0p5()
            .text_caption()
            .text_color(quiet)
            .when(controls && count > 1, |this| {
                this.child(
                    Button::new("phase-prev")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronLeft)
                        .accessibility_label("Previous phase")
                        .disabled(shown == 0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.show(shown.saturating_sub(1), cx)
                        })),
                )
                .child(format!("{} of {count}", shown + 1))
                .child(
                    Button::new("phase-next")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronRight)
                        .accessibility_label("Next phase")
                        .disabled(shown + 1 >= count)
                        .on_click(cx.listener(move |this, _, _, cx| this.show(shown + 1, cx))),
                )
                .child({
                    let remove = pid.clone();
                    Button::new("phase-remove")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Delete)
                        .accessibility_label(format!("Remove {}", phase.name))
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_phase(&remove, cx)))
                })
            })
            .when(controls, |this| {
                this.child(
                    Button::new("phase-add")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .accessibility_label("Add phase")
                        .on_click(cx.listener(|this, _, window, cx| this.add_phase(window, cx))),
                )
            });
        let header = v_flex()
            .gap_1()
            .px_4()
            .pt_4()
            .child(
                h_flex()
                    .justify_between()
                    .child(div().text_lg().font_medium().child(self.title.clone()))
                    .child(pager),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().font_medium().child(phase.name.clone()))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .text_color(quiet)
                            .child("\u{b7}")
                            .child(if phase.start.is_empty() {
                                "No start date".to_string()
                            } else {
                                readable_date(&phase.start)
                            })
                            .child(Icon::new(IconName::ArrowRight).xsmall())
                            .child(phase.duration()),
                    ),
            );

        // Start date and duration.
        let field_label = |text: &'static str| div().text_color(quiet).child(text);
        let duration_choices = DURATIONS
            .into_iter()
            .map(|length| {
                let p = pid.clone();
                let on = match length {
                    None => phase.milestone,
                    Some(months) => !phase.milestone && phase.months == months,
                };
                let act: Box<dyn Fn(&mut Self, &mut Context<Self>)> =
                    Box::new(move |this, cx| this.set_duration(&p, length, cx));
                (
                    SharedString::from(duration_label(length.is_none(), length.unwrap_or(1))),
                    on,
                    act,
                )
            })
            .collect();
        let duration =
            div()
                .relative()
                .child(
                    div()
                        .id("duration")
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(36.))
                        .px_3()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(line)
                        .bg(fill)
                        .cursor_pointer()
                        .press_tint_on(fill, cx)
                        .key_stop(cx)
                        .role(Role::ComboBox)
                        .aria_label(format!("Duration: {}", phase.duration()))
                        .aria_expanded(duration_open)
                        .on_click(
                            cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Duration, cx)),
                        )
                        .child(phase.duration())
                        .child(Icon::new(IconName::ChevronDown).small().text_color(quiet)),
                )
                .when(duration_open, |this| {
                    this.child(div().absolute().top(px(6.)).left_0().w_full().child(
                        self.menu_list(
                            "duration-menu".into(),
                            "Duration",
                            200.,
                            duration_choices,
                            cx,
                        ),
                    ))
                });
        let fields = h_flex()
            .gap_3()
            .px_4()
            .pt_3()
            .pb_4()
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .gap_1p5()
                    .child(field_label("Start date"))
                    .children(self.input(&Field::Start(pid.clone())).map(|input| {
                        input
                            .accessibility_label("Start date")
                            .h(px(36.))
                            .suffix(Icon::new(Glyph::Calendar).small().text_color(quiet))
                    })),
            )
            .child(
                v_flex()
                    .flex_1()
                    .gap_1p5()
                    .child(field_label("Duration"))
                    .child(duration),
            );

        // The product table.
        let column = |text: &'static str| div().child(text);
        let table_head = h_flex()
            .gap_2()
            .px_4()
            .py_2()
            .border_t_1()
            .border_b_1()
            .border_color(line)
            .text_caption()
            .text_color(quiet)
            .child(column("NAME").flex_1())
            .child(column("REPEATS").w(px(150.)).flex_none())
            .child(column("PRICE").w(px(196.)).flex_none().text_right())
            .child(div().w(px(24.)).flex_none());
        let rows: Vec<_> = phase
            .items
            .iter()
            .map(|item| self.product_row(&phase, item, cx).into_any_element())
            .collect();
        let empty = phase.items.is_empty().then(|| {
            div()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(line)
                .text_color(quiet)
                .child("No products in this phase yet")
        });

        let discount = discounting.then(|| {
            let (down, up) = (pid.clone(), pid.clone());
            let remove = pid.clone();
            let stepper = h_flex()
                .gap_0p5()
                .child(
                    Button::new(SharedString::from(format!("{pid}-discount-down")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Minus)
                        .accessibility_label("Less discount")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.step_discount(&down, false, cx)),
                        ),
                )
                .child(
                    div()
                        .min_w(px(36.))
                        .text_center()
                        .font_medium()
                        .child(format!("{}%", phase.discount_percent)),
                )
                .child(
                    Button::new(SharedString::from(format!("{pid}-discount-up")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .accessibility_label("More discount")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.step_discount(&up, true, cx)),
                        ),
                );
            self.adjustment_row(
                format!("{pid}-discount"),
                "Discount",
                stepper,
                format!("-{sign}{}", money(totals.discount)),
                move |this, _, cx| this.remove_discount(&remove, cx),
                cx,
            )
        });
        let minimum = flooring.then(|| {
            let remove = pid.clone();
            let input = div()
                .w(px(132.))
                .children(self.input(&Field::Minimum(pid.clone())).map(|input| {
                    input
                        .small()
                        .prefix(div().child(sign.clone()))
                        .accessibility_label("Minimum for the phase")
                }));
            self.adjustment_row(
                format!("{pid}-minimum"),
                "Minimum",
                input,
                if totals.top_up > 0 {
                    format!("+{sign}{}", money(totals.top_up))
                } else {
                    "Met".to_string()
                },
                move |this, window, cx| this.remove_minimum(&remove, window, cx),
                cx,
            )
        });

        // Actions.
        let (add, disc, floor) = (pid.clone(), pid.clone(), pid.clone());
        let actions = h_flex()
            .gap_2()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(line)
            .child(
                Button::new("add-product")
                    .outline()
                    .small()
                    .icon(IconName::Plus)
                    .label("Add product")
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.add_item(&add, window, cx)),
                    ),
            )
            .child(div().flex_1())
            .when(!discounting, |this| {
                this.child(
                    Button::new("add-discount")
                        .outline()
                        .small()
                        .icon(Icon::new(Glyph::Percentage))
                        .label("Add discount")
                        .on_click(cx.listener(move |this, _, _, cx| this.add_discount(&disc, cx))),
                )
            })
            .when(!flooring, |this| {
                this.child(
                    Button::new("add-minimum")
                        .outline()
                        .small()
                        .icon(Icon::new(Glyph::Meter))
                        .label("Add minimum")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_minimum(&floor, window, cx)
                        })),
                )
            });

        // Footer: first invoice and the phase total.
        let figure = |label: &'static str, cents: i64| {
            h_flex()
                .gap_2()
                .items_baseline()
                .child(div().text_color(quiet).child(label))
                .child(
                    div()
                        .text_lg()
                        .font_medium()
                        .text_color(ink)
                        .child(format!("{sign}{}", money(cents))),
                )
        };
        let footer = v_flex()
            .gap_1()
            .px_4()
            .py_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(figure("First invoice", totals.first_invoice))
                    .child(figure("Phase total", totals.total)),
            )
            .when(count > 1 || bad > 0, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .text_caption()
                        .text_color(quiet)
                        .when(bad > 0, |this| {
                            this.child(
                                h_flex()
                                    .gap_1()
                                    .text_color(danger)
                                    .child(Icon::new(IconName::TriangleAlert).xsmall())
                                    .child(if bad == 1 {
                                        "One amount isn't a number; its last good value is used"
                                            .to_string()
                                    } else {
                                        format!(
                                            "{bad} amounts aren't numbers; their last good values are used"
                                        )
                                    }),
                            )
                        })
                        .child(div().flex_1())
                        .when(controls && count > 1, |this| {
                            this.child(format!("All {count} phases {sign}{}", money(all)))
                        }),
                )
            });

        v_flex()
            .id("billing-phase-editor")
            .w_full()
            .max_w(px(600.))
            .rounded(radius)
            .border_1()
            .border_color(line)
            .bg(fill)
            .shadow(resting_shadow(cx))
            .text_body()
            .text_color(ink)
            .line_height(relative(1.45))
            .on_key_down(
                cx.listener(|this, event: &isonomic_ui::KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" && this.menu.is_some() {
                        this.menu = None;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .child(header)
            .child(fields)
            .child(table_head)
            .children(rows)
            .children(empty)
            .children(discount)
            .children(minimum)
            .child(actions)
            .child(footer)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_reads_the_usual_ways() {
        assert_eq!(parse_cents("1250"), Some(125_000));
        assert_eq!(parse_cents("1,250.5"), Some(125_050));
        assert_eq!(parse_cents("$1,250.05"), Some(125_005));
        assert_eq!(parse_cents(".5"), Some(50));
        assert_eq!(parse_cents(""), Some(0));
        assert_eq!(parse_cents("12.345"), None);
        assert_eq!(parse_cents("twelve"), None);
    }

    #[test]
    fn money_writes_with_separators() {
        assert_eq!(money(0), "0.00");
        assert_eq!(money(125_005), "1,250.05");
        assert_eq!(money(123_456_789), "1,234,567.89");
        assert_eq!(money(-500), "-5.00");
    }

    #[test]
    fn dates_read_as_people_write_them() {
        assert_eq!(readable_date("2026-01-01"), "1 Jan 2026");
        assert_eq!(readable_date("2027-11-30"), "30 Nov 2027");
        assert_eq!(readable_date("next week"), "next week");
        assert_eq!(readable_date("2026-13-01"), "2026-13-01");
    }

    #[test]
    fn a_phase_adds_up() {
        let phase = BillingPhase::new("p", "Ramp-up", "2027-01-01", 3)
            .item(LineItem::new("seats", "Seats", 10, 4_000))
            .item(LineItem::new("setup", "Set-up fee", 1, 15_000).repeats(Repeats::Once))
            .discount(10);
        let totals = phase.totals();
        assert_eq!(totals.subtotal, 135_000);
        assert_eq!(totals.discount, 13_500);
        assert_eq!(totals.top_up, 0);
        assert_eq!(totals.monthly, 36_000);
        assert_eq!(totals.first_invoice, 49_500);
        assert_eq!(totals.total, 121_500);
    }

    #[test]
    fn longer_periods_round_up_and_arrears_wait() {
        let phase = BillingPhase::new("p", "Year one", "2027-01-01", 7)
            .item(
                LineItem::new("audit", "Audit", 1, 30_000)
                    .repeats(Repeats::Quarterly)
                    .in_arrears(),
            )
            .item(LineItem::new("licence", "Licence", 1, 120_000).repeats(Repeats::Yearly));
        assert_eq!(phase.times(&phase.items[0]), 3);
        assert_eq!(phase.times(&phase.items[1]), 1);
        let totals = phase.totals();
        assert_eq!(totals.subtotal, 210_000);
        assert_eq!(totals.first_invoice, 120_000);
    }

    #[test]
    fn a_milestone_bills_each_product_once() {
        let phase = BillingPhase::new("p", "Build-out", "2026-01-01", 6)
            .milestone()
            .item(LineItem::new("care", "Care", 2, 5_000));
        assert_eq!(phase.duration(), "Milestone");
        assert_eq!(phase.totals().total, 10_000);
    }

    #[test]
    fn the_minimum_tops_a_light_phase_up() {
        let phase = BillingPhase::new("p", "Pilot", "2027-01-01", 2)
            .item(LineItem::new("seats", "Seats", 2, 4_000))
            .minimum(20_000);
        let totals = phase.totals();
        assert_eq!(totals.top_up, 4_000);
        assert_eq!(totals.total, 20_000);
    }
}
