// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Invoice and credit note: an invoice and its credit note stacked like two
//! sheets of paper.
//!
//! A switch on top picks the sheet in front; the other tucks behind with only
//! its top edge showing. The invoice shows the amount due, who it is from and
//! to, its terms, the lines (grouped under a heading where a line has a
//! group) and the totals. The credit note lists the same lines with a box to
//! pick each one and an amount to credit, never more than the line's total,
//! and adds up the credit with its tax. Issue locks the note and reports what
//! was credited; Edit opens it again.
//!
//! Below 560px the parties stack, the rate and tax columns hide and the
//! credit list drops its total column.

use std::cell::Cell;
use std::rc::Rc;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::motion::transition;
use isonomic_ui::base::{PressableExt as _, TestSupportExt as _};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::checkbox::Checkbox;
use isonomic_ui::component::input::{Input, InputEvent, InputState};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, PressTintExt as _, Sizable as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::common::{KeyStopExt as _, ease_out, over};

/// Below this width the parties stack and the side columns hide.
const NARROW: f32 = 560.;

/// Which sheet is in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sheet {
    /// The invoice.
    #[default]
    Invoice,
    /// The credit note.
    Credit,
}

/// Who an invoice is from or to.
#[derive(Debug, Clone, Default)]
pub struct InvoiceParty {
    name: SharedString,
    lines: Vec<SharedString>,
}

impl InvoiceParty {
    /// A name and its address lines.
    pub fn new(name: impl Into<SharedString>, lines: &[&str]) -> Self {
        Self {
            name: name.into(),
            lines: lines
                .iter()
                .map(|l| SharedString::from(l.to_string()))
                .collect(),
        }
    }
}

/// One line on the invoice.
#[derive(Debug, Clone)]
pub struct InvoiceLine {
    id: SharedString,
    name: SharedString,
    qty: f64,
    rate: f64,
    tax: f64,
    group: Option<SharedString>,
}

impl InvoiceLine {
    /// A line: quantity, rate per unit, and tax in percent. A negative rate
    /// is a discount.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        qty: f64,
        rate: f64,
        tax: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            qty,
            rate,
            tax,
            group: None,
        }
    }

    /// List the line under this heading.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// The line's price before tax.
    pub fn total(&self) -> f64 {
        round_cents(self.qty * self.rate)
    }

    /// The line's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// What the invoice tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum InvoiceCreditEvent {
    /// The credit note was issued: the amount per line, and the total with tax.
    Issued {
        /// Each picked line and the amount credited on it.
        credits: Vec<(SharedString, f64)>,
        /// The credit with tax.
        total: f64,
    },
    /// The issued credit note was opened for editing again.
    Reopened,
    /// Pay online was pressed.
    PayOnline,
    /// A PDF of this sheet was asked for.
    Pdf(Sheet),
}

fn round_cents(v: f64) -> f64 {
    (v * 100.).round() / 100.
}

/// The symbol and decimals for a currency given as a symbol or an ISO code.
fn currency_parts(currency: &str) -> (String, usize, bool) {
    let iso = currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase());
    if !iso {
        return (currency.to_string(), 2, false);
    }
    let (symbol, places) = match currency {
        "USD" => ("$", 2),
        "EUR" => ("€", 2),
        "GBP" => ("£", 2),
        "JPY" => ("¥", 0),
        "INR" => ("₹", 2),
        other => return (format!("{other} "), 2, true),
    };
    (symbol.to_string(), places, true)
}

/// An amount with thousands separators and its currency in front.
pub fn money(amount: f64, currency: &str) -> String {
    let (symbol, places, _) = currency_parts(currency);
    let negative = amount < 0. && amount.abs() >= 0.005;
    let fixed = format!("{:.*}", places, amount.abs());
    let (whole, cents) = match fixed.split_once('.') {
        Some((w, c)) => (w.to_string(), Some(c.to_string())),
        None => (fixed.clone(), None),
    };
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!(
        "{}{symbol}{grouped}{}",
        if negative { "-" } else { "" },
        cents.map(|c| format!(".{c}")).unwrap_or_default()
    )
}

/// A typed amount without separators or symbols, clamped to `0..=max`.
pub fn parse_amount(text: &str, max: f64) -> Option<f64> {
    let clean: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let value: f64 = clean.parse().ok()?;
    let (lo, hi) = if max < 0. { (max, 0.) } else { (0., max) };
    Some(round_cents(value.clamp(lo, hi)))
}

/// Subtotal, tax and total for these lines at these amounts.
pub fn totals<'a>(rows: impl IntoIterator<Item = (&'a InvoiceLine, f64)>) -> (f64, f64, f64) {
    let (mut sub, mut tax) = (0., 0.);
    for (line, amount) in rows {
        sub += amount;
        tax += amount * line.tax / 100.;
    }
    let (sub, tax) = (round_cents(sub), round_cents(tax));
    (sub, tax, round_cents(sub + tax))
}

/// The plain amount a field starts from, without separators.
fn plain(amount: f64) -> String {
    format!("{amount:.2}")
}

struct CreditRow {
    picked: bool,
    field: Entity<InputState>,
    confirmed: f64,
}

/// An invoice and its credit note.
pub struct InvoiceCredit {
    id: SharedString,
    seller: InvoiceParty,
    buyer: InvoiceParty,
    invoice_no: SharedString,
    credit_no: SharedString,
    invoice_date: SharedString,
    due_date: SharedString,
    period: SharedString,
    lines: Vec<InvoiceLine>,
    rows: Vec<CreditRow>,
    currency: SharedString,
    sheet: Sheet,
    issued: bool,
    focus: FocusHandle,
    /// The two sheet tabs' Tab stops, so arrow keys move focus with the pick.
    sheet_stops: [FocusHandle; 2],
    width: Rc<Cell<f32>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<InvoiceCreditEvent> for InvoiceCredit {}

impl Focusable for InvoiceCredit {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl InvoiceCredit {
    /// An empty invoice.
    pub fn new(id: impl Into<SharedString>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            id: id.into(),
            seller: InvoiceParty::default(),
            buyer: InvoiceParty::default(),
            invoice_no: SharedString::default(),
            credit_no: SharedString::default(),
            invoice_date: SharedString::default(),
            due_date: SharedString::default(),
            period: SharedString::default(),
            lines: Vec::new(),
            rows: Vec::new(),
            currency: "$".into(),
            sheet: Sheet::Invoice,
            issued: false,
            focus: cx.focus_handle(),
            sheet_stops: [
                cx.focus_handle().tab_stop(true),
                cx.focus_handle().tab_stop(true),
            ],
            width: Rc::new(Cell::new(0.)),
            _subs: Vec::new(),
        }
    }

    /// Who the invoice is from.
    pub fn seller(mut self, seller: InvoiceParty) -> Self {
        self.seller = seller;
        self
    }

    /// Who the invoice is to.
    pub fn buyer(mut self, buyer: InvoiceParty) -> Self {
        self.buyer = buyer;
        self
    }

    /// The invoice and credit note numbers.
    pub fn numbers(
        mut self,
        invoice: impl Into<SharedString>,
        credit: impl Into<SharedString>,
    ) -> Self {
        self.invoice_no = invoice.into();
        self.credit_no = credit.into();
        self
    }

    /// The invoice date, the due date and the billing period; an empty one
    /// leaves its line out.
    pub fn dates(
        mut self,
        invoice: impl Into<SharedString>,
        due: impl Into<SharedString>,
        period: impl Into<SharedString>,
    ) -> Self {
        self.invoice_date = invoice.into();
        self.due_date = due.into();
        self.period = period.into();
        self
    }

    /// A symbol ("$", "£") or an ISO code ("EUR"); a code is also shown after
    /// the applied total.
    pub fn currency(mut self, currency: impl Into<SharedString>) -> Self {
        self.currency = currency.into();
        self
    }

    /// The lines; every line starts picked for its full total.
    pub fn lines(
        mut self,
        lines: Vec<InvoiceLine>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        self.rows = lines
            .iter()
            .map(|line| {
                let field = cx.new(|cx| {
                    let mut state = InputState::new(window, cx).validate(|text, _| {
                        text.chars()
                            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
                    });
                    state.set_value(plain(line.total()), window, cx);
                    state
                });
                CreditRow {
                    picked: true,
                    field,
                    confirmed: line.total(),
                }
            })
            .collect();
        self._subs = self
            .rows
            .iter()
            .enumerate()
            .map(|(ix, row)| {
                cx.subscribe_in(
                    &row.field,
                    window,
                    move |this, _, event: &InputEvent, window, cx| match event {
                        InputEvent::PressEnter { .. } | InputEvent::Blur => {
                            this.confirm(ix, window, cx)
                        }
                        InputEvent::Change => cx.notify(),
                        _ => {}
                    },
                )
            })
            .collect();
        self.lines = lines;
        self
    }

    /// Bring a sheet to the front.
    pub fn set_sheet(&mut self, sheet: Sheet, cx: &mut Context<Self>) {
        self.sheet = sheet;
        cx.notify();
    }

    /// The sheet in front.
    pub fn sheet(&self) -> Sheet {
        self.sheet
    }

    /// Whether the credit note has been issued.
    pub fn issued(&self) -> bool {
        self.issued
    }

    /// Pick or drop a line to credit.
    pub fn set_picked(&mut self, line: &str, picked: bool, cx: &mut Context<Self>) {
        if self.issued {
            return;
        }
        if let Some(ix) = self.lines.iter().position(|l| l.id.as_ref() == line) {
            self.rows[ix].picked = picked;
            cx.notify();
        }
    }

    /// Each picked line and the amount it credits, as the fields stand.
    pub fn credits(&self, cx: &App) -> Vec<(SharedString, f64)> {
        self.lines
            .iter()
            .zip(&self.rows)
            .filter(|(_, row)| row.picked)
            .map(|(line, row)| (line.id.clone(), self.live_amount(line, row, cx)))
            .collect()
    }

    /// The credit with tax, as the fields stand.
    pub fn credit_total(&self, cx: &App) -> f64 {
        totals(self.credit_rows(cx)).2
    }

    /// Issue the credit note.
    pub fn issue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.issued {
            return;
        }
        for ix in 0..self.rows.len() {
            self.confirm(ix, window, cx);
        }
        self.issued = true;
        let credits = self.credits(cx);
        let total = self.credit_total(cx);
        cx.emit(InvoiceCreditEvent::Issued { credits, total });
        cx.notify();
    }

    /// Open the issued credit note for editing again.
    pub fn reopen(&mut self, cx: &mut Context<Self>) {
        if self.issued {
            self.issued = false;
            cx.emit(InvoiceCreditEvent::Reopened);
            cx.notify();
        }
    }

    fn live_amount(&self, line: &InvoiceLine, row: &CreditRow, cx: &App) -> f64 {
        parse_amount(&row.field.read(cx).value(), line.total()).unwrap_or(row.confirmed)
    }

    fn credit_rows(&self, cx: &App) -> Vec<(&InvoiceLine, f64)> {
        self.lines
            .iter()
            .zip(&self.rows)
            .map(|(line, row)| {
                let amount = if row.picked {
                    self.live_amount(line, row, cx)
                } else {
                    0.
                };
                (line, amount)
            })
            .collect()
    }

    fn confirm(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line) = self.lines.get(ix) else {
            return;
        };
        let row = &self.rows[ix];
        let amount =
            parse_amount(&row.field.read(cx).value(), line.total()).unwrap_or(row.confirmed);
        self.rows[ix].confirmed = amount;
        self.rows[ix]
            .field
            .update(cx, |f, cx| f.set_value(plain(amount), window, cx));
        cx.notify();
    }

    fn revert(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let amount = self.rows[ix].confirmed;
        self.rows[ix]
            .field
            .update(cx, |f, cx| f.set_value(plain(amount), window, cx));
        cx.notify();
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("inv-{}-{part}", self.id).into())
    }

    fn money(&self, amount: f64) -> String {
        money(amount, &self.currency)
    }

    fn sheet_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    fn tray_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.035))
        } else {
            theme.background.blend(isonomic_ui::hsla(0., 0., 0., 0.035))
        }
    }

    fn eyebrow(text: &str, cx: &App) -> AnyElement {
        div()
            .text_size(px(10.))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look::ink::subtle(cx))
            .child(text.to_uppercase())
            .into_any_element()
    }

    fn mark(&self, narrow: bool, cx: &App) -> AnyElement {
        let theme = cx.theme();
        h_flex()
            .flex_none()
            .gap(px(8.))
            .child(
                div()
                    .size(px(18.))
                    .rounded_full_style(cx)
                    .bg(theme.info)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(7.))
                            .rounded_full_style(cx)
                            .bg(Self::sheet_fill(cx)),
                    ),
            )
            .when(!narrow, |d| {
                d.child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look::ink::muted(cx))
                        .child(self.seller.name.clone()),
                )
            })
            .into_any_element()
    }

    fn terms(
        &self,
        rows: Vec<(&str, SharedString, Option<Sheet>)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        v_flex()
            .gap(px(8.))
            .child(Self::eyebrow("Terms", cx))
            .child(
                v_flex().children(rows.into_iter().filter(|(_, v, _)| !v.is_empty()).map(
                    |(label, value, link)| {
                        let shown = div()
                            .text_body()
                            .when(link.is_some(), |d| {
                                d.font_weight(FontWeight::MEDIUM).text_color(theme.info)
                            })
                            .when(link.is_none(), |d| d.text_color(look::ink::strong(cx)))
                            .child(value.clone());
                        let value_el = match link {
                            Some(sheet) if sheet != self.sheet => div()
                                .id(self.key(format!("go-{label}")))
                                .role(Role::Link)
                                .aria_label(format!("{label} {value}, show it"))
                                .rounded(corner::xs(cx))
                                .cursor_pointer()
                                .hover(|s| s.underline())
                                .active(|s| s.opacity(0.7))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.set_sheet(sheet, cx)),
                                )
                                .child(shown)
                                .into_any_element(),
                            _ => shown.into_any_element(),
                        };
                        h_flex()
                            .gap(px(12.))
                            .child(
                                div()
                                    .w(px(120.))
                                    .flex_none()
                                    .text_body()
                                    .text_color(look::ink::subtle(cx))
                                    .child(label.to_string()),
                            )
                            .child(value_el)
                    },
                )),
            )
            .into_any_element()
    }

    fn sum_row(label: &str, value: String, strong: bool, cx: &App) -> AnyElement {
        h_flex()
            .justify_between()
            .gap(px(12.))
            .text_body()
            .child(
                div()
                    .when(strong, |d| {
                        d.font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                    })
                    .when(!strong, |d| d.text_color(look::ink::subtle(cx)))
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_color(look::ink::strong(cx))
                    .when(strong, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(value),
            )
            .into_any_element()
    }

    fn sums(
        &self,
        rows: Vec<AnyElement>,
        last: Vec<AnyElement>,
        narrow: bool,
        cx: &App,
    ) -> AnyElement {
        h_flex()
            .child(div().when(!narrow, |d| d.flex_1()))
            .child(
                v_flex()
                    .when(narrow, |d| d.flex_1())
                    .when(!narrow, |d| d.w(px(260.)))
                    .gap(px(4.))
                    .children(rows)
                    .child(
                        v_flex()
                            .mt(px(8.))
                            .pt(px(12.))
                            .border_t_1()
                            .border_color(look::ink::hairline(cx))
                            .gap(px(2.))
                            .children(last),
                    ),
            )
            .into_any_element()
    }

    fn grid_head(cols: Vec<(&str, Option<f32>, bool)>, upper: bool, cx: &App) -> AnyElement {
        h_flex()
            .gap(px(12.))
            .pb(px(8.))
            .border_b_1()
            .border_color(look::ink::hairline(cx))
            .text_size(px(if upper { 10. } else { 12. }))
            .line_height(px(16.))
            .when(upper, |d| d.font_weight(FontWeight::MEDIUM))
            .text_color(look::ink::subtle(cx))
            .children(cols.into_iter().map(|(text, w, right)| {
                div()
                    .when_some(w, |d, w| d.w(px(w)).flex_none())
                    .when(w.is_none(), |d| d.flex_1().min_w_0())
                    .when(right, |d| d.text_right())
                    .child(if upper {
                        text.to_uppercase()
                    } else {
                        text.to_string()
                    })
            }))
            .into_any_element()
    }

    fn cell(text: String, w: Option<f32>, muted: bool, cx: &App) -> AnyElement {
        div()
            .when_some(w, |d, w| d.w(px(w)).flex_none().text_right())
            .when(w.is_none(), |d| d.flex_1().min_w_0())
            .truncate()
            .text_color(if muted {
                look::ink::muted(cx)
            } else {
                look::ink::strong(cx)
            })
            .child(text)
            .into_any_element()
    }

    fn party(label: &str, p: &InvoiceParty, cx: &App) -> AnyElement {
        v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .child(Self::eyebrow(label, cx))
            .child(
                v_flex()
                    .text_body()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(p.name.clone()),
                    )
                    .children(
                        p.lines
                            .iter()
                            .map(|l| div().text_color(look::ink::muted(cx)).child(l.clone())),
                    ),
            )
            .into_any_element()
    }

    fn render_invoice(&self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (sub, tax, total) = totals(self.lines.iter().map(|l| (l, l.total())));
        let mut head_cols = vec![("Name", None, false), ("Qty", Some(56.), true)];
        if !narrow {
            head_cols.push(("Rate", Some(96.), true));
            head_cols.push(("Tax", Some(48.), true));
        }
        head_cols.push(("Price", Some(96.), true));
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut group: Option<SharedString> = None;
        for line in &self.lines {
            if line.group != group {
                if let Some(g) = &line.group {
                    rows.push(
                        div()
                            .pt(px(12.))
                            .pb(px(2.))
                            .text_caption()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(g.clone())
                            .into_any_element(),
                    );
                }
                group = line.group.clone();
            }
            let mut cells = vec![
                div()
                    .flex_1()
                    .min_w_0()
                    .when(line.group.is_some(), |d| d.pl(px(16.)))
                    .truncate()
                    .text_color(look::ink::strong(cx))
                    .child(line.name.clone())
                    .into_any_element(),
                Self::cell(fmt_qty(line.qty), Some(56.), true, cx),
            ];
            if !narrow {
                cells.push(Self::cell(self.money(line.rate), Some(96.), false, cx));
                cells.push(Self::cell(
                    format!("{}%", fmt_qty(line.tax)),
                    Some(48.),
                    true,
                    cx,
                ));
            }
            cells.push(Self::cell(self.money(line.total()), Some(96.), false, cx));
            rows.push(
                h_flex()
                    .id(self.key(format!("line-{}", line.id)))
                    .role(Role::Row)
                    .aria_label(format!(
                        "{}, {} at {}, {}",
                        line.name,
                        fmt_qty(line.qty),
                        self.money(line.rate),
                        self.money(line.total())
                    ))
                    .gap(px(12.))
                    .py(px(10.))
                    .text_body()
                    .children(cells)
                    .into_any_element(),
            );
        }
        let due = if self.due_date.is_empty() {
            None
        } else {
            Some(format!("Due {}", self.due_date))
        };
        v_flex()
            .gap(px(28.))
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .line_height(px(32.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(self.money(total)),
                            )
                            .child(
                                h_flex()
                                    .gap(px(8.))
                                    .text_caption()
                                    .when_some(due, |d, due| {
                                        d.child(div().text_color(look::ink::subtle(cx)).child(due))
                                    })
                                    .child(
                                        div()
                                            .id(self.key("pay"))
                                            .role(Role::Link)
                                            .aria_label("Pay online")
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.info)
                                            .rounded(corner::xs(cx))
                                            .cursor_pointer()
                                            .hover(|s| s.underline())
                                            .active(|s| s.opacity(0.7))
                                            .on_click(cx.listener(|_, _, _, cx| {
                                                cx.emit(InvoiceCreditEvent::PayOnline)
                                            }))
                                            .child("Pay online"),
                                    ),
                            ),
                    )
                    .child(self.mark(narrow, cx)),
            )
            .child(
                div()
                    .flex()
                    .when(narrow, |d| d.flex_col().gap(px(20.)))
                    .when(!narrow, |d| d.flex_row().gap(px(32.)))
                    .child(Self::party("From", &self.seller, cx))
                    .child(Self::party("To", &self.buyer, cx)),
            )
            .child(self.terms(
                vec![
                    ("Invoice no", self.invoice_no.clone(), Some(Sheet::Invoice)),
                    ("Invoice date", self.invoice_date.clone(), None),
                    ("Due date", self.due_date.clone(), None),
                    ("Billing period", self.period.clone(), None),
                ],
                cx,
            ))
            .child(
                v_flex()
                    .id(self.key("lines"))
                    .role(Role::Table)
                    .aria_label("Invoice lines")
                    .child(Self::grid_head(head_cols, true, cx))
                    .children(rows),
            )
            .child(self.sums(
                vec![
                    Self::sum_row("Subtotal", self.money(sub), false, cx),
                    Self::sum_row("Tax", self.money(tax), false, cx),
                ],
                vec![Self::sum_row("Total", self.money(total), true, cx)],
                narrow,
                cx,
            ))
            .into_any_element()
    }

    fn render_credit(
        &self,
        narrow: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let rows_now = self.credit_rows(cx);
        let (sub, tax, total) = totals(rows_now.iter().map(|(l, a)| (*l, *a)));
        let (symbol, _, iso) = currency_parts(&self.currency);
        let applied = if iso {
            format!("{} {}", self.money(-total), self.currency)
        } else {
            self.money(-total)
        };
        let mut head_cols = vec![("Name", None, false)];
        if !narrow {
            head_cols.push(("Total", Some(96.), true));
        }
        head_cols.push(("Credit amount", Some(120.), true));
        let entity = cx.entity().downgrade();
        let issued = self.issued;
        let lines: Vec<AnyElement> = self
            .lines
            .iter()
            .zip(&self.rows)
            .enumerate()
            .map(|(ix, (line, row))| {
                let line_id = line.id.clone();
                let weak = entity.clone();
                h_flex()
                    .gap(px(12.))
                    .py(px(8.))
                    .text_body()
                    .child(
                        div().flex_1().min_w_0().child(
                            Checkbox::new(self.key(format!("pick-{}", line.id)))
                                .label(line.name.clone())
                                .checked(row.picked)
                                .disabled(issued)
                                .on_click(move |on: &bool, _, cx| {
                                    let on = *on;
                                    let line_id = line_id.clone();
                                    _ = weak
                                        .update(cx, |this, cx| this.set_picked(&line_id, on, cx));
                                }),
                        ),
                    )
                    .when(!narrow, |d| {
                        d.child(Self::cell(self.money(line.total()), Some(96.), true, cx))
                    })
                    .child(
                        div()
                            .w(px(120.))
                            .flex_none()
                            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                                if ev.keystroke.key == "escape" {
                                    this.revert(ix, window, cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .child(
                                Input::new(&row.field)
                                    .small()
                                    .aria_label(format!("Credit for {}", line.name))
                                    .prefix(
                                        div()
                                            .text_color(look::ink::subtle(cx))
                                            .child(symbol.trim().to_string()),
                                    )
                                    .disabled(issued || !row.picked),
                            ),
                    )
                    .into_any_element()
            })
            .collect();
        v_flex()
            .gap(px(28.))
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .child(
                                h_flex()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .text_size(px(24.))
                                            .line_height(px(32.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look::ink::strong(cx))
                                            .child("Credit note"),
                                    )
                                    .when(issued, |d| {
                                        d.child(
                                            div()
                                                .id(self.key("issued"))
                                                .test_support()
                                                .role(Role::Status)
                                                .aria_label("Issued")
                                                .px(px(6.))
                                                .py(px(2.))
                                                .rounded(corner::sm(cx))
                                                .bg(theme.success.opacity(0.14))
                                                .text_color(theme.success)
                                                .text_size(px(11.))
                                                .line_height(px(16.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child("Issued"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(look::ink::subtle(cx))
                                    .child(if self.invoice_date.is_empty() {
                                        format!("{} credited", self.money(total))
                                    } else {
                                        format!(
                                            "{} credited on {}",
                                            self.money(total),
                                            self.invoice_date
                                        )
                                    }),
                            ),
                    )
                    .child(self.mark(narrow, cx)),
            )
            .child(self.terms(
                vec![
                    (
                        "Credit note no",
                        self.credit_no.clone(),
                        Some(Sheet::Credit),
                    ),
                    (
                        "Related invoice",
                        self.invoice_no.clone(),
                        Some(Sheet::Invoice),
                    ),
                    ("Billing period", self.period.clone(), None),
                    ("Date of issue", self.invoice_date.clone(), None),
                ],
                cx,
            ))
            .child(
                v_flex()
                    .gap(px(8.))
                    .child(Self::eyebrow("Lines to credit", cx))
                    .child(
                        v_flex()
                            .id(self.key("credit-lines"))
                            .role(Role::Group)
                            .aria_label("Lines to credit")
                            .child(Self::grid_head(head_cols, false, cx))
                            .children(lines),
                    ),
            )
            .child(self.sums(
                vec![
                    Self::sum_row("Subtotal", self.money(sub), false, cx),
                    Self::sum_row("Tax", self.money(tax), false, cx),
                ],
                vec![
                    Self::sum_row("Adjustment total", self.money(-total), true, cx),
                    h_flex()
                        .id(self.key("applied"))
                        .test_support()
                        .role(Role::Status)
                        .aria_label(format!("Applied to invoice {applied}"))
                        .justify_between()
                        .text_caption()
                        .text_color(look::ink::subtle(cx))
                        .child("Applied to invoice")
                        .child(applied)
                        .into_any_element(),
                ],
                narrow,
                cx,
            ))
            .child(h_flex().justify_end().child(if issued {
                Button::new(self.key("edit"))
                    .small()
                    .outline()
                    .label("Edit credit note")
                    .on_click(cx.listener(|this, _, _, cx| this.reopen(cx)))
            } else {
                Button::new(self.key("issue"))
                    .small()
                    .primary()
                    .label("Issue credit note")
                    .disabled(total.abs() < 0.005)
                    .on_click(cx.listener(|this, _, window, cx| this.issue(window, cx)))
            }))
            .into_any_element()
    }
}

/// A quantity or percent without trailing zeros, with thousands separators.
fn fmt_qty(v: f64) -> String {
    let whole = money(v.trunc(), "");
    let whole = whole.trim_end_matches(".00").to_string();
    let frac = v.fract().abs();
    if frac < 1e-9 {
        whole
    } else {
        let f = format!("{frac:.3}");
        format!("{whole}{}", f.trim_start_matches('0').trim_end_matches('0'))
    }
}

impl Render for InvoiceCredit {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let measured = self.width.clone();
        let ruler_entity = cx.entity().downgrade();
        let ruler = canvas(
            |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before - now).abs() > 0.5 {
                    _ = ruler_entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let width = self.width.get();
        let narrow = width > 0. && width < NARROW;
        let target = if self.sheet == Sheet::Credit {
            1f32
        } else {
            0.
        };
        let progress = transition(self.key("stack"), target, over(320, ease_out()), window, cx);
        let lag = (progress - target).abs().clamp(0., 1.);
        let front = match self.sheet {
            Sheet::Invoice => self.render_invoice(narrow, cx),
            Sheet::Credit => self.render_credit(narrow, window, cx),
        };
        let fill = Self::sheet_fill(cx);
        let entity = cx.entity().downgrade();
        let sheet_now = self.sheet;
        let pad_x = if narrow { 20. } else { 36. };
        v_flex()
            .id(self.key("root"))
            .track_focus(&self.focus)
            .role(Role::Group)
            .aria_label(format!("Invoice {}", self.invoice_no))
            .relative()
            .w_full()
            .p(px(12.))
            .gap(px(12.))
            .rounded(cx.theme().radius_3xl())
            .bg(Self::tray_fill(cx))
            .child(ruler)
            .child(
                h_flex()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        h_flex()
                            .id(self.key("switch"))
                            .role(Role::TabList)
                            .aria_label("Sheet")
                            .gap(px(2.))
                            .p(px(2.))
                            .rounded(corner::lg(cx))
                            .bg(look::ink::wash(cx))
                            .on_key_down({
                                let entity = entity.clone();
                                let stops = self.sheet_stops.clone();
                                move |ev: &KeyDownEvent, window, cx| {
                                    let (sheet, stop) = match ev.keystroke.key.as_str() {
                                        "left" | "up" | "home" => (Sheet::Invoice, &stops[0]),
                                        "right" | "down" | "end" => (Sheet::Credit, &stops[1]),
                                        _ => return,
                                    };
                                    cx.stop_propagation();
                                    stop.focus(window, cx);
                                    _ = entity.update(cx, |this, cx| this.set_sheet(sheet, cx));
                                }
                            })
                            .children(
                                [
                                    (Sheet::Invoice, "Invoice", "sheet-invoice"),
                                    (Sheet::Credit, "Credit note", "sheet-credit"),
                                ]
                                .into_iter()
                                .zip(self.sheet_stops.clone())
                                .map(
                                    |((sheet, label, key), stop)| {
                                        let on = sheet_now == sheet;
                                        let entity = entity.clone();
                                        div()
                                            .id(self.key(key))
                                            .track_focus(&stop)
                                            .role(Role::Tab)
                                            .aria_label(label)
                                            .aria_selected(on)
                                            .h(px(26.))
                                            .px(px(14.))
                                            .flex()
                                            .items_center()
                                            .rounded(corner::md(cx))
                                            .text_caption()
                                            .font_weight(FontWeight::MEDIUM)
                                            .when(on, |d| {
                                                d.bg(fill)
                                                    .shadow(look::surface::knob(cx))
                                                    .text_color(look::ink::strong(cx))
                                                    .press_tint_on(fill, cx)
                                            })
                                            .when(!on, |d| {
                                                let surface =
                                                    Self::tray_fill(cx).blend(look::ink::wash(cx));
                                                d.text_color(crate::common::readable(
                                                    look::ink::subtle(cx),
                                                    surface,
                                                    cx,
                                                ))
                                                .press_tint(cx)
                                            })
                                            .key_stop_inside(cx)
                                            .pressable(true)
                                            .on_click(move |_, _, cx| {
                                                _ = entity.update(cx, |this, cx| {
                                                    this.set_sheet(sheet, cx)
                                                });
                                            })
                                            .child(label)
                                    },
                                ),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .child(
                                Button::new(self.key("pdf"))
                                    .outline()
                                    .small()
                                    .icon(Icon::new(AssetIcon::Download))
                                    .label("PDF")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(InvoiceCreditEvent::Pdf(sheet_now))
                                    })),
                            )
                            .when(sheet_now == Sheet::Invoice && !narrow, |d| {
                                d.child(
                                    Button::new(self.key("credit"))
                                        .outline()
                                        .small()
                                        .icon(Icon::new(AssetIcon::Undo))
                                        .label("Credit invoice")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.set_sheet(Sheet::Credit, cx)
                                        })),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .relative()
                    .pt(px(10.))
                    .child(
                        div()
                            .absolute()
                            .top(px(lag * 10.))
                            .left(px(14. - lag * 14.))
                            .right(px(14. - lag * 14.))
                            .h(px(48.))
                            .rounded(corner::xl(cx))
                            .bg(fill)
                            .opacity(0.55 + 0.45 * lag)
                            .shadow(look::surface::resting(cx)),
                    )
                    .child(
                        div()
                            .id(self.key("sheet"))
                            .role(Role::TabPanel)
                            .aria_label(match sheet_now {
                                Sheet::Invoice => "Invoice",
                                Sheet::Credit => "Credit note",
                            })
                            .relative()
                            .mt(px(lag * 14.))
                            .opacity(1. - 0.35 * lag)
                            .pt(px(32.))
                            .px(px(pad_x))
                            .pb(px(28.))
                            .rounded(corner::xl(cx))
                            .bg(fill)
                            .shadow(look::surface::resting(cx))
                            .child(front),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines() -> Vec<InvoiceLine> {
        vec![
            InvoiceLine::new("a", "Plan", 1., 900., 20.),
            InvoiceLine::new("b", "Seats", 5., 30., 20.),
            InvoiceLine::new("c", "Calls", 1200., 0.5, 10.).group("Usage"),
        ]
    }

    #[test]
    fn money_groups_thousands_and_keeps_the_sign() {
        assert_eq!(money(11359.68, "$"), "$11,359.68");
        assert_eq!(money(-480., "$"), "-$480.00");
        assert_eq!(money(1234567.5, "EUR"), "€1,234,567.50");
        assert_eq!(money(98000., "JPY"), "¥98,000");
        assert_eq!(money(12., "CHF"), "CHF 12.00");
        assert_eq!(money(0.001, "$"), "$0.00");
    }

    #[test]
    fn typed_amounts_stay_within_the_line() {
        assert_eq!(parse_amount("1,250.00", 2000.), Some(1250.));
        assert_eq!(parse_amount("5000", 2000.), Some(2000.));
        assert_eq!(parse_amount("-3", 2000.), Some(0.));
        assert_eq!(parse_amount("-50", -100.), Some(-50.));
        assert_eq!(parse_amount("abc", 10.), None);
    }

    #[test]
    fn totals_add_tax_per_line() {
        let l = lines();
        let (sub, tax, total) = totals(l.iter().map(|x| (x, x.total())));
        assert_eq!(sub, 1650.);
        assert_eq!(tax, 180. + 30. + 60.);
        assert_eq!(total, 1920.);
        let (sub, tax, _) = totals([(&l[0], 100.), (&l[2], 0.)]);
        assert_eq!((sub, tax), (100., 20.));
    }

    #[test]
    fn quantities_drop_trailing_zeros() {
        assert_eq!(fmt_qty(18420.), "18,420");
        assert_eq!(fmt_qty(2.5), "2.5");
        assert_eq!(fmt_qty(20.), "20");
    }
}
