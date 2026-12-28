// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Usage meter: how much of a plan's allowance is used, and on what.
//!
//! One card answers the questions a billing page gets: how much is gone, what
//! it went into, how fast it goes each day, and how close the other limits of
//! the plan are. The share tag and the button change before the allowance
//! runs out, in words as well as colour.
//!
//! Opt-in: a history of tokens and cost over the days of the period, split
//! by model, against a spending budget. Daily bars stack by model and
//! switch between tokens and cost; under them the running spend climbs
//! toward the budget line, with the pace carried on to the period's end.
//! Pointing at a day, or moving along with the arrow keys, reads it out.
//!
//! [`UsageSummary`] is the standalone card for the same history: cost per
//! day stacked by model, the total with its change on the previous period,
//! the models' tokens and cost, and a striped budget bar.

mod summary;

pub use summary::{
    BudgetState, UsageSummary, budget_state, period_change, shown_labels, summary_tokens,
};

use std::{rc::Rc, time::Duration};

use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex, look,
    tooltip::Tooltip,
    v_flex,
};
use isonomic_ui::{
    App, ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, PathBuilder, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::resting_shadow;
use crate::toggle_button_set::{PressMode, ToggleButtonSet, ToggleItem};

/// Something the allowance went into.
#[derive(Debug, Clone)]
pub struct UsagePart {
    label: SharedString,
    amount: f64,
    color: Option<Hsla>,
}

/// Another limit of the plan, such as seats or storage.
#[derive(Debug, Clone)]
pub struct UsageLimit {
    label: SharedString,
    used: f64,
    cap: Option<f64>,
    unit: Option<SharedString>,
}

/// How close the allowance is to running out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageLevel {
    /// There is room left.
    Fine,
    /// Past the warning share.
    Low,
    /// Nothing is left.
    Out,
}

/// The level for an amount used out of an allowance. `warn_at` is the share,
/// from 0 to 1, where "low" starts.
pub fn usage_level(used: f64, allowance: f64, warn_at: f32) -> UsageLevel {
    if allowance <= 0. {
        return UsageLevel::Fine;
    }
    // Compared as f32, so that a share of exactly `warn_at` counts as low.
    let share = (used / allowance) as f32;
    if share >= 1. {
        UsageLevel::Out
    } else if share >= warn_at {
        UsageLevel::Low
    } else {
        UsageLevel::Fine
    }
}

/// An amount with grouped thousands and at most one decimal: "7,420", "3.2".
fn amount_words(value: f64) -> String {
    let tenths = (value.abs() * 10.).round() as u64;
    let digits = (tenths / 10).to_string();
    let mut words = String::new();
    if value < 0. && tenths > 0 {
        words.push('-');
    }
    for (n, digit) in digits.chars().enumerate() {
        if n > 0 && (digits.len() - n).is_multiple_of(3) {
            words.push(',');
        }
        words.push(digit);
    }
    if !tenths.is_multiple_of(10) {
        words.push('.');
        words.push_str(&(tenths % 10).to_string());
    }
    words
}

/// A part as a whole percentage of the whole.
fn percent(part: f64, whole: f64) -> u32 {
    if whole <= 0. {
        return 0;
    }
    (part / whole * 100.).round().clamp(0., 999.) as u32
}

/// When the allowance starts over, in words.
fn renewal_words(left: Duration) -> String {
    match left.as_secs() / 86_400 {
        0 => "renews today".into(),
        1 => "renews in 1 day".into(),
        days => format!("renews in {days} days"),
    }
}

/// The mean of the days that have happened.
fn daily_average(days: &[Option<f64>]) -> Option<f64> {
    let known: Vec<f64> = days.iter().flatten().copied().collect();
    (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
}

/// How strong the accent is for the part at `ix`. Later parts are grey.
fn part_strength(ix: usize) -> Option<f32> {
    [1., 0.7, 0.45, 0.28].get(ix).copied()
}

/// One model's use on each day of the history.
#[derive(Debug, Clone)]
pub struct UsageModel {
    label: SharedString,
    days: Vec<(f64, f64)>,
    color: Option<Hsla>,
}

/// What the history's bars count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UsageMetric {
    /// Tokens used.
    #[default]
    Tokens,
    /// Money spent.
    Cost,
}

/// Tokens and cost over the days of a period, by model, against a budget.
#[derive(Debug, Clone)]
pub struct UsageHistory {
    days: Vec<SharedString>,
    models: Vec<UsageModel>,
    budget: Option<f64>,
    currency: SharedString,
    metric: UsageMetric,
}

/// Each day's amount per model, for the metric: `[day][model]`, as many
/// days as any model has data for.
pub fn stack_days(models: &[UsageModel], metric: UsageMetric) -> Vec<Vec<f64>> {
    let known = models.iter().map(|m| m.days.len()).max().unwrap_or(0);
    (0..known)
        .map(|day| {
            models
                .iter()
                .map(|m| {
                    m.days.get(day).map_or(0., |(tokens, cost)| match metric {
                        UsageMetric::Tokens => *tokens,
                        UsageMetric::Cost => *cost,
                    })
                })
                .collect()
        })
        .collect()
}

/// The running total of the daily cost, across every model.
pub fn running_cost(models: &[UsageModel]) -> Vec<f64> {
    let mut total = 0.;
    stack_days(models, UsageMetric::Cost)
        .iter()
        .map(|day| {
            total += day.iter().sum::<f64>();
            total
        })
        .collect()
}

/// Where the spend ends if it keeps the pace of the days so far, over a
/// period of `days` days.
pub fn projected_spend(running: &[f64], days: usize) -> f64 {
    match running.last() {
        Some(last) => last / running.len() as f64 * days.max(running.len()) as f64,
        None => 0.,
    }
}

/// Money in a few characters: "$4.20", "$1,240".
pub fn money_words(sign: &str, value: f64) -> String {
    if value.abs() >= 1000. {
        format!("{sign}{}", amount_words(value.round()))
    } else {
        format!("{sign}{value:.2}")
    }
}

/// Tokens in a few characters: "950", "48K", "1.2M".
pub fn token_words(tokens: f64) -> String {
    if tokens >= 1e6 {
        format!("{:.1}M", tokens / 1e6)
    } else if tokens >= 1e3 {
        format!("{:.0}K", tokens / 1e3)
    } else {
        format!("{tokens:.0}")
    }
}

/// The line under the budget plot: spent so far and where the pace leads.
pub fn pace_words(sign: &str, spent: f64, projected: f64, budget: Option<f64>) -> String {
    let mut words = format!(
        "{} spent, on pace for {}",
        money_words(sign, spent),
        money_words(sign, projected)
    );
    if let Some(budget) = budget.filter(|b| *b > 0.) {
        if spent >= budget {
            words.push_str(&format!(", over the {} budget", money_words(sign, budget)));
        } else if projected > budget {
            words.push_str(&format!(
                ", {} over the {} budget",
                money_words(sign, projected - budget),
                money_words(sign, budget)
            ));
        } else {
            words.push_str(&format!(
                ", within the {} budget",
                money_words(sign, budget)
            ));
        }
    }
    words
}

/// Step the picked day with a key over `known` days with data.
pub fn step_day(at: Option<usize>, key: &str, known: usize) -> Option<Option<usize>> {
    if known == 0 {
        return None;
    }
    let last = known - 1;
    Some(match key {
        "right" => Some(at.map_or(0, |at| (at + 1).min(last))),
        "left" => Some(at.map_or(last, |at| at.saturating_sub(1))),
        "home" => Some(0),
        "end" => Some(last),
        "escape" => None,
        _ => return None,
    })
}

type PeriodHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ActionHandler = Rc<dyn Fn(UsageLevel, &mut Window, &mut App)>;

/// A card with an allowance, what used it, and the plan's other limits.
#[derive(IntoElement)]
pub struct UsageMeter {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    plan: Option<SharedString>,
    renews_in: Option<Duration>,
    allowance: f64,
    unit: SharedString,
    parts: Vec<UsagePart>,
    limits: Vec<UsageLimit>,
    periods: Vec<(SharedString, SharedString)>,
    period: Option<SharedString>,
    daily: Vec<Option<f64>>,
    daily_label: SharedString,
    warn_at: f32,
    action_label: SharedString,
    low_action_label: SharedString,
    on_period_change: Option<PeriodHandler>,
    on_action: Option<ActionHandler>,
    history: Option<UsageHistory>,
}

struct MeterState {
    /// The part the pointer is on, in the bar or in the list.
    hovered: Option<usize>,
    period: Option<SharedString>,
    /// The day picked in the history.
    day: Option<usize>,
    /// What the history counts, once switched.
    metric: Option<UsageMetric>,
    /// The part a click or Enter kept highlighted.
    kept: Option<usize>,
}

/// Where an arrow, Home or End key moves from position `at` in a run of
/// `count`, or `None` for any other key. `forward` and `back` name the
/// arrows that step.
fn step_along(key: &str, at: usize, count: usize, forward: &str, back: &str) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match key {
        "home" => Some(0),
        "end" => Some(last),
        key if key == forward => Some((at + 1).min(last)),
        key if key == back => Some(at.saturating_sub(1)),
        _ => None,
    }
}

mod render;
mod state;

#[cfg(test)]
mod tests;
