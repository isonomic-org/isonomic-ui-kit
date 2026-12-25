// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};
use isonomic_ui_base::TestSupportExt as _;
use rust_i18n::t;

use crate::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    v_flex,
};

/// Why typed text is not an amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountError {
    /// Nothing was typed.
    Empty,
    /// The text is not a plain number such as "0.25".
    NotANumber,
    /// More places after the point than the unit has.
    TooManyDecimals {
        /// How many the unit has.
        decimals: u32,
    },
    /// The number does not fit in 128 bits of the smallest unit.
    TooLarge,
}

/// Reads typed text as a whole number of the smallest unit, with no
/// rounding: `parse_amount("0.25", 18)` is 250000000000000000.
///
/// The point is the decimal mark. Commas or spaces may group the whole part
/// in threes ("1,000.5", "12 500"), and only there: "0,25" is refused
/// rather than read as 25. A point with nothing before it (".5") is fine; a
/// sign is not. An owner whose people write a decimal comma turns it into a
/// point before calling this.
pub fn parse_amount(text: &str, decimals: u32) -> Result<u128, AmountError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AmountError::Empty);
    }
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (text, ""),
    };
    let whole = ungroup(whole).ok_or(AmountError::NotANumber)?;
    let whole = whole.as_str();
    let digits = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    if (whole.is_empty() && fraction.is_empty()) || !digits(whole) || !digits(fraction) {
        return Err(AmountError::NotANumber);
    }
    let fraction = fraction.trim_end_matches('0');
    if fraction.len() > decimals as usize {
        return Err(AmountError::TooManyDecimals { decimals });
    }
    let scale = 10u128.checked_pow(decimals).ok_or(AmountError::TooLarge)?;
    let whole: u128 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| AmountError::TooLarge)?
    };
    let fraction_value: u128 = if fraction.is_empty() {
        0
    } else {
        let padded = format!("{fraction:0<width$}", width = decimals as usize);
        padded.parse().map_err(|_| AmountError::TooLarge)?
    };
    whole
        .checked_mul(scale)
        .and_then(|value| value.checked_add(fraction_value))
        .ok_or(AmountError::TooLarge)
}

/// The digits of a whole part, without its group marks, or `None` when a
/// mark is anywhere but between groups of three.
fn ungroup(whole: &str) -> Option<String> {
    let groups: Vec<&str> = whole.split([',', ' ', '\u{a0}', '\u{202f}']).collect();
    if groups.len() == 1 {
        return Some(whole.to_string());
    }
    let first_ok = (1..=3).contains(&groups[0].len());
    let rest_ok = groups[1..].iter().all(|group| group.len() == 3);
    (first_ok && rest_ok).then(|| groups.concat())
}

/// Writes a whole number of the smallest unit as a decimal, without
/// trailing zeros: `format_amount(250000000000000000, 18)` is "0.25".
pub fn format_amount(value: u128, decimals: u32) -> String {
    let Some(scale) = 10u128.checked_pow(decimals) else {
        return value.to_string();
    };
    let whole = value / scale;
    let fraction = value % scale;
    if fraction == 0 {
        return whole.to_string();
    }
    let fraction = format!("{fraction:0>width$}", width = decimals as usize);
    format!("{whole}.{}", fraction.trim_end_matches('0'))
}

/// A field for an amount of money: the number, its unit, an optional "Max"
/// button and a line under it with what is available or what is wrong.
///
/// The owner keeps the [`InputState`] and reads its text with
/// [`parse_amount`], which never rounds.
///
/// ```ignore
/// AmountField::new("amount", &state)
///     .unit("ETH")
///     .available("0.42 ETH")
///     .on_max(|window, cx| { /* fill in the most that can be sent */ })
/// ```
#[derive(IntoElement)]
pub struct AmountField {
    id: ElementId,
    state: Entity<InputState>,
    unit: Option<SharedString>,
    available: Option<SharedString>,
    error: Option<SharedString>,
    on_max: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    accessibility_label: Option<SharedString>,
    disabled: bool,
    style: StyleRefinement,
}

impl AmountField {
    /// A field that edits `state`.
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            unit: None,
            available: None,
            error: None,
            on_max: None,
            accessibility_label: None,
            disabled: false,
            style: StyleRefinement::default(),
        }
    }

    /// The unit written at the end of the field, such as "ETH" or "USD".
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// What can be spent, written as the owner wants it read, such as
    /// "0.42 ETH". Shown under the field as "Available: 0.42 ETH".
    pub fn available(mut self, available: impl Into<SharedString>) -> Self {
        self.available = Some(available.into());
        self
    }

    /// What is wrong with the amount, such as "More than you have". The
    /// field turns to the danger colour and the text takes the place of
    /// what is available. `None` clears it.
    pub fn error(mut self, error: Option<impl Into<SharedString>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    /// Show a "Max" button that calls `handler`, which fills in the most
    /// that can be spent once the fee is taken off.
    pub fn on_max(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_max = Some(Rc::new(handler));
        self
    }

    /// The name a screen reader announces. Defaults to the localized
    /// "Amount".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Whether the field and its button are off, such as while sending.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for AmountField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AmountField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let name = self
            .accessibility_label
            .unwrap_or_else(|| t!("AmountField.label").to_string().into());
        let has_suffix = self.unit.is_some() || self.on_max.is_some();
        let suffix = h_flex()
            .gap_1()
            .when_some(self.unit, |this, unit| {
                this.child(div().text_sm().text_color(muted).child(unit))
            })
            .when_some(self.on_max, |this, handler| {
                this.child(
                    Button::new("amount-max")
                        .ghost()
                        .xsmall()
                        .label(t!("AmountField.max").to_string())
                        .tooltip(t!("AmountField.max_hint").to_string())
                        .disabled(self.disabled)
                        .on_click(move |_, window, cx| handler(window, cx)),
                )
            });
        let invalid = self.error.is_some();
        let line = match (self.error, self.available) {
            (Some(error), _) => Some(
                div()
                    .id("amount-error")
                    .role(Role::Alert)
                    .test_support()
                    .text_color(danger)
                    .child(error),
            ),
            (None, Some(available)) => Some(
                div()
                    .id("amount-available")
                    .test_support()
                    .text_color(muted)
                    .child(t!("AmountField.available", amount = available).to_string()),
            ),
            (None, None) => None,
        };
        v_flex()
            .id(self.id)
            .gap_1()
            .refine_style(&self.style)
            .child(
                Input::new(&self.state)
                    .id("amount-input")
                    .accessibility_label(name)
                    .invalid(invalid)
                    .disabled(self.disabled)
                    .when(has_suffix, |this| this.suffix(suffix)),
            )
            .when_some(line, |this, line| this.child(line.text_xs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_amounts_exactly() {
        assert_eq!(parse_amount("0.25", 18), Ok(250_000_000_000_000_000));
        assert_eq!(parse_amount("1,000.5", 2), Ok(100_050));
        assert_eq!(parse_amount(".5", 6), Ok(500_000));
        assert_eq!(parse_amount("7.", 2), Ok(700));
        assert_eq!(parse_amount(" 12 ", 0), Ok(12));
        assert_eq!(parse_amount("12 500", 0), Ok(12_500));
        assert_eq!(parse_amount("1,234,567.25", 2), Ok(123_456_725));
        assert_eq!(parse_amount("1.2300", 2), Ok(123));
    }

    #[test]
    fn refuses_what_is_not_an_amount() {
        assert_eq!(parse_amount("", 18), Err(AmountError::Empty));
        assert_eq!(parse_amount(".", 18), Err(AmountError::NotANumber));
        assert_eq!(parse_amount("-1", 18), Err(AmountError::NotANumber));
        assert_eq!(parse_amount("1e3", 18), Err(AmountError::NotANumber));
        assert_eq!(parse_amount("1.2.3", 18), Err(AmountError::NotANumber));
        // A comma is a group mark between threes, never a decimal one.
        assert_eq!(parse_amount("0,25", 18), Err(AmountError::NotANumber));
        assert_eq!(parse_amount("1.5,5", 18), Err(AmountError::NotANumber));
        assert_eq!(parse_amount("1,00", 2), Err(AmountError::NotANumber));
        assert_eq!(parse_amount(",100", 2), Err(AmountError::NotANumber));
        assert_eq!(parse_amount("1234,567", 2), Err(AmountError::NotANumber));
        assert_eq!(
            parse_amount("0.001", 2),
            Err(AmountError::TooManyDecimals { decimals: 2 })
        );
        assert_eq!(
            parse_amount("999999999999999999999999", 18),
            Err(AmountError::TooLarge)
        );
    }

    #[test]
    fn writes_amounts_back() {
        assert_eq!(format_amount(250_000_000_000_000_000, 18), "0.25");
        assert_eq!(format_amount(100_050, 2), "1000.5");
        assert_eq!(format_amount(7, 0), "7");
        assert_eq!(format_amount(3_000_000, 6), "3");
        for text in ["0.000001", "12.5", "40"] {
            let value = parse_amount(text, 6).expect("an amount");
            assert_eq!(format_amount(value, 6), text);
        }
    }
}
