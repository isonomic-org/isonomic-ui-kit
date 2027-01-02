// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decision table: an agent deciding by a table of rules, with the request
//! on top and the rules checked one by one until a rule matches.
//!
//! The head names the decision, its version and the hit policy. The request
//! shows who asked, where from, and a chip per input value. Each rule is a
//! row of conditions written the usual way for such tables ("-", "< 50",
//! "[50..500]", "\"Gold\", \"Platinum\"", "not(\"Basic\")") and, past a
//! quiet divider, its outputs. While checking, each cell of the rule ticks
//! or crosses until one fails and the rule fades back; a rule that matches
//! is tinted and its outputs stand out. With the First policy checking stops
//! at the first match; the others check every rule.
//!
//! The rules are one tab stop: Up and Down move, Home and End jump, Enter or
//! Space opens the rule's card with every condition against the request's
//! value, Escape closes it. Earlier requests sit as faces in the foot.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crate::common::KeyStopExt as _;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{PressableExt as _, TestSupportExt as _};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconNamed, Sizable as _, ThemeStyled as _, avatar::Avatar, h_flex,
    look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Context, ElementId, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window, canvas, div,
    prelude::FluentBuilder as _, px,
};

/// Below this width the notes column steps aside.
const WITH_NOTES: f32 = 800.;
const NUMBER_W: f32 = 32.;
const INPUT_MIN: f32 = 104.;
const OUTPUT_W: f32 = 116.;
const NOTE_W: f32 = 168.;

/// How the table treats several matching rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HitPolicy {
    /// At most one rule may match.
    Unique,
    /// The first rule that matches wins; checking stops there.
    #[default]
    First,
    /// The matching rule with the highest priority output wins.
    Priority,
    /// Several may match if they agree.
    Any,
    /// Every matching rule counts.
    Collect,
}

impl HitPolicy {
    /// The letter shown in the corner.
    pub fn letter(self) -> &'static str {
        match self {
            HitPolicy::Unique => "U",
            HitPolicy::First => "F",
            HitPolicy::Priority => "P",
            HitPolicy::Any => "A",
            HitPolicy::Collect => "C",
        }
    }

    /// The policy in a word.
    pub fn word(self) -> &'static str {
        match self {
            HitPolicy::Unique => "Unique",
            HitPolicy::First => "First",
            HitPolicy::Priority => "Priority",
            HitPolicy::Any => "Any",
            HitPolicy::Collect => "Collect",
        }
    }
}

/// A value on a request.
#[derive(Debug, Clone, PartialEq)]
pub enum DecisionValue {
    /// A number.
    Num(f64),
    /// A word or phrase.
    Text(SharedString),
}

impl From<f64> for DecisionValue {
    fn from(v: f64) -> Self {
        DecisionValue::Num(v)
    }
}

impl From<&str> for DecisionValue {
    fn from(v: &str) -> Self {
        DecisionValue::Text(SharedString::from(v.to_string()))
    }
}

/// An input column.
#[derive(Debug, Clone)]
pub struct DecisionInput {
    id: SharedString,
    label: SharedString,
    kind: SharedString,
}

impl DecisionInput {
    /// An input and the kind of value it takes ("number", "string").
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kind: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: kind.into(),
        }
    }
}

/// An output column.
#[derive(Debug, Clone)]
pub struct DecisionOutput {
    id: SharedString,
    label: SharedString,
}

impl DecisionOutput {
    /// An output column.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// How an output reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputTone {
    /// Plain text.
    #[default]
    Plain,
    /// A good outcome.
    Ok,
    /// Needs a look.
    Warn,
    /// A refusal.
    Bad,
    /// Neutral news.
    Info,
}

/// One rule.
#[derive(Debug, Clone)]
pub struct DecisionRule {
    id: SharedString,
    when: Vec<(SharedString, SharedString)>,
    then: Vec<(SharedString, SharedString, OutputTone)>,
    marks: Vec<(SharedString, SharedString)>,
    note: Option<SharedString>,
}

impl DecisionRule {
    /// An empty rule: it matches anything until it gets conditions.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            when: Vec::new(),
            then: Vec::new(),
            marks: Vec::new(),
            note: None,
        }
    }

    /// A condition on an input.
    pub fn when(
        mut self,
        input: impl Into<SharedString>,
        condition: impl Into<SharedString>,
    ) -> Self {
        self.when.push((input.into(), condition.into()));
        self
    }

    /// An output as plain text.
    pub fn then(mut self, output: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        self.then
            .push((output.into(), text.into(), OutputTone::Plain));
        self
    }

    /// An output as a badge in a tone.
    pub fn then_badge(
        mut self,
        output: impl Into<SharedString>,
        text: impl Into<SharedString>,
        tone: OutputTone,
    ) -> Self {
        self.then.push((output.into(), text.into(), tone));
        self
    }

    /// An output as plain text after a small mark, such as the channel a
    /// next step goes out on.
    pub fn then_with_icon(
        mut self,
        output: impl Into<SharedString>,
        text: impl Into<SharedString>,
        icon: impl IconNamed,
    ) -> Self {
        let output = output.into();
        self.marks.push((output.clone(), icon.path()));
        self.then.push((output, text.into(), OutputTone::Plain));
        self
    }

    /// A note on why the rule exists.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    fn condition(&self, input: &str) -> &str {
        self.when
            .iter()
            .find(|(id, _)| id.as_ref() == input)
            .map_or("-", |(_, c)| c.as_ref())
    }

    fn output(&self, output: &str) -> Option<(&SharedString, OutputTone)> {
        self.then
            .iter()
            .find(|(id, _, _)| id.as_ref() == output)
            .map(|(_, t, tone)| (t, *tone))
    }
}

/// The request being decided.
#[derive(Debug, Clone)]
pub struct DecisionRequest {
    id: SharedString,
    name: SharedString,
    source: SharedString,
    source_icon: Option<SharedString>,
    detail: SharedString,
    values: Vec<(SharedString, DecisionValue, SharedString)>,
}

impl DecisionRequest {
    /// A request from someone.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            source: SharedString::default(),
            source_icon: None,
            detail: SharedString::default(),
            values: Vec::new(),
        }
    }

    /// Where it came from and a detail ("Order #4821").
    pub fn from(
        mut self,
        source: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        self.source = source.into();
        self.detail = detail.into();
        self
    }

    /// A small mark before where it came from, such as the channel's icon.
    pub fn source_icon(mut self, icon: impl IconNamed) -> Self {
        self.source_icon = Some(icon.path());
        self
    }

    /// An input's value, and how its chip reads ("$240").
    pub fn value(
        mut self,
        input: impl Into<SharedString>,
        value: impl Into<DecisionValue>,
        shown: impl Into<SharedString>,
    ) -> Self {
        self.values.push((input.into(), value.into(), shown.into()));
        self
    }

    /// The request's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    fn get(&self, input: &str) -> Option<&(SharedString, DecisionValue, SharedString)> {
        self.values.iter().find(|(id, _, _)| id.as_ref() == input)
    }
}

/// What the table tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum DecisionTableEvent {
    /// A check finished, with the rules that matched.
    Decided(Vec<SharedString>),
    /// An earlier request was picked from the foot.
    Pick(SharedString),
}

fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', "").parse().ok()
}

fn unquote(text: &str) -> String {
    text.trim().trim_matches('"').to_string()
}

/// Whether a condition holds for a value: `None` when it cannot tell (no
/// value, or a condition it does not read).
pub fn condition_holds(condition: &str, value: Option<&DecisionValue>) -> Option<bool> {
    let c = condition.trim();
    if c.is_empty() || c == "-" {
        return Some(true);
    }
    let value = value?;
    if let Some(inner) = c.strip_prefix("not(").and_then(|r| r.strip_suffix(')')) {
        return condition_holds(inner, Some(value)).map(|b| !b);
    }
    let num = match value {
        DecisionValue::Num(n) => Some(*n),
        DecisionValue::Text(_) => None,
    };
    for (op, test) in [
        ("<=", (|a: f64, b: f64| a <= b) as fn(f64, f64) -> bool),
        ("≤", |a, b| a <= b),
        (">=", |a, b| a >= b),
        ("≥", |a, b| a >= b),
        ("<", |a, b| a < b),
        (">", |a, b| a > b),
    ] {
        if let Some(rest) = c.strip_prefix(op) {
            return Some(test(num?, number(rest)?));
        }
    }
    let first = c.chars().next()?;
    let last = c.chars().last()?;
    if matches!(first, '[' | '(' | ']') && matches!(last, ']' | ')' | '[') && c.contains("..") {
        let body = &c[first.len_utf8()..c.len() - last.len_utf8()];
        let (lo, hi) = body.split_once("..")?;
        let (lo, hi) = (number(lo)?, number(hi)?);
        let n = num?;
        let above = if first == '[' { n >= lo } else { n > lo };
        let below = if last == ']' { n <= hi } else { n < hi };
        return Some(above && below);
    }
    if c.starts_with('"') {
        let DecisionValue::Text(text) = value else {
            return Some(false);
        };
        return Some(c.split(',').any(|w| unquote(w) == text.as_ref()));
    }
    let wanted = number(c)?;
    Some(num? == wanted)
}

/// Each input's outcome for a rule, in input order.
pub fn rule_cells(
    rule: &DecisionRule,
    inputs: &[DecisionInput],
    request: &DecisionRequest,
) -> Vec<Option<bool>> {
    inputs
        .iter()
        .map(|input| {
            condition_holds(
                rule.condition(&input.id),
                request.get(&input.id).map(|(_, v, _)| v),
            )
        })
        .collect()
}

/// The rules that match, by position; First stops at the first one.
pub fn decide(
    rules: &[DecisionRule],
    inputs: &[DecisionInput],
    request: &DecisionRequest,
    policy: HitPolicy,
) -> Vec<usize> {
    let mut out = Vec::new();
    for (ix, rule) in rules.iter().enumerate() {
        if rule_cells(rule, inputs, request)
            .iter()
            .all(|c| *c == Some(true))
        {
            out.push(ix);
            if policy == HitPolicy::First {
                break;
            }
        }
    }
    out
}

/// How a condition reads in its cell: words for the chips of a list, or
/// the condition with its operators tidied.
pub fn shown_condition(condition: &str) -> Vec<String> {
    let c = condition.trim();
    if c.is_empty() || c == "-" {
        return vec!["\u{2013}".into()];
    }
    if c.starts_with('"') {
        return c.split(',').map(unquote).collect();
    }
    if let Some(inner) = c.strip_prefix("not(").and_then(|r| r.strip_suffix(')')) {
        let words: Vec<String> = inner.split(',').map(unquote).collect();
        return vec![format!("not {}", words.join(", "))];
    }
    vec![c.replace("<=", "≤").replace(">=", "≥").trim().to_string()]
}

/// A decision table.
pub struct DecisionTable {
    id: SharedString,
    name: SharedString,
    version: Option<SharedString>,
    agent: Option<SharedString>,
    policy: HitPolicy,
    inputs: Vec<DecisionInput>,
    outputs: Vec<DecisionOutput>,
    rules: Vec<DecisionRule>,
    request: Option<DecisionRequest>,
    history: Vec<DecisionRequest>,
    pace: Duration,
    checked: usize,
    matched: Vec<usize>,
    done: bool,
    cursor: usize,
    card: Option<usize>,
    focus: FocusHandle,
    width: Rc<Cell<f32>>,
    _run: Option<Task<()>>,
}

impl EventEmitter<DecisionTableEvent> for DecisionTable {}

impl Focusable for DecisionTable {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DecisionTable {
    /// An empty table with this name.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            version: None,
            agent: None,
            policy: HitPolicy::First,
            inputs: Vec::new(),
            outputs: Vec::new(),
            rules: Vec::new(),
            request: None,
            history: Vec::new(),
            pace: Duration::from_millis(420),
            checked: 0,
            matched: Vec::new(),
            done: false,
            cursor: 0,
            card: None,
            focus: cx.focus_handle().tab_stop(true),
            width: Rc::new(Cell::new(0.)),
            _run: None,
        }
    }

    /// A small tag beside the name ("v3").
    pub fn version(mut self, version: impl Into<SharedString>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// The agent that decides.
    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// The hit policy.
    pub fn policy(mut self, policy: HitPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// The input columns.
    pub fn inputs(mut self, inputs: Vec<DecisionInput>) -> Self {
        self.inputs = inputs;
        self
    }

    /// The output columns.
    pub fn outputs(mut self, outputs: Vec<DecisionOutput>) -> Self {
        self.outputs = outputs;
        self
    }

    /// The rules, in order.
    pub fn rules(mut self, rules: Vec<DecisionRule>) -> Self {
        self.rules = rules;
        self
    }

    /// Earlier requests, shown as faces in the foot.
    pub fn history(mut self, history: Vec<DecisionRequest>) -> Self {
        self.history = history;
        self
    }

    /// Time per rule while checking.
    pub fn pace(mut self, pace: Duration) -> Self {
        self.pace = pace;
        self
    }

    /// Check a request; a request with the id already shown is not checked
    /// again.
    pub fn set_request(&mut self, request: DecisionRequest, cx: &mut Context<Self>) {
        if self.request.as_ref().is_some_and(|r| r.id == request.id) {
            return;
        }
        let total = self.rules.len();
        let all = decide(&self.rules, &self.inputs, &request, self.policy);
        let stop = match (self.policy, all.first()) {
            (HitPolicy::First, Some(first)) => first + 1,
            _ => total,
        };
        self.request = Some(request);
        self.matched.clear();
        self.done = false;
        self.card = None;
        if cx.reduce_motion() || self.pace.is_zero() {
            self.checked = stop;
            self.finish(all, cx);
            return;
        }
        self.checked = 0;
        let pace = self.pace;
        self._run = Some(cx.spawn(async move |this, cx| {
            for step in 1..=stop {
                cx.background_executor().timer(pace).await;
                let more = this.update(cx, |this, cx| {
                    this.checked = step;
                    this.matched = all.iter().copied().filter(|m| *m < step).collect();
                    cx.notify();
                });
                if more.is_err() {
                    return;
                }
            }
            _ = this.update(cx, |this, cx| this.finish(all, cx));
        }));
        cx.notify();
    }

    fn finish(&mut self, matched: Vec<usize>, cx: &mut Context<Self>) {
        self.matched = matched;
        self.done = true;
        let ids = self
            .matched
            .iter()
            .filter_map(|ix| self.rules.get(*ix).map(|r| r.id.clone()))
            .collect();
        cx.emit(DecisionTableEvent::Decided(ids));
        cx.notify();
    }

    /// The rules that matched so far, by id.
    pub fn matched(&self) -> Vec<SharedString> {
        self.matched
            .iter()
            .filter_map(|ix| self.rules.get(*ix).map(|r| r.id.clone()))
            .collect()
    }

    /// Whether the check has finished.
    pub fn finished(&self) -> bool {
        self.done
    }

    /// The rule whose card is open.
    pub fn open_card(&self) -> Option<&SharedString> {
        self.card.and_then(|ix| self.rules.get(ix)).map(|r| &r.id)
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.rules.is_empty() {
            return;
        }
        let last = self.rules.len() - 1;
        match event.keystroke.key.as_str() {
            "down" => self.cursor = (self.cursor + 1).min(last),
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "enter" | "space" => {
                self.card = if self.card == Some(self.cursor) {
                    None
                } else {
                    Some(self.cursor)
                }
            }
            "escape" if self.card.is_some() => self.card = None,
            // With no card open, Escape lets go of the table and keeps going
            // up, so a dialog holding the table can still close.
            "escape" => {
                window.blur(cx);
                return;
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("dt-{}-{part}", self.id).into())
    }

    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    fn tone_color(tone: OutputTone, cx: &App) -> Option<Hsla> {
        let theme = cx.theme();
        match tone {
            OutputTone::Plain => None,
            OutputTone::Ok => Some(theme.success),
            OutputTone::Warn => Some(theme.warning),
            OutputTone::Bad => Some(theme.danger),
            OutputTone::Info => Some(theme.info),
        }
    }

    fn chip(text: String, fade: f32, cx: &App) -> AnyElement {
        div()
            .flex_none()
            .px(px(6.))
            .rounded(corner::sm(cx))
            .bg(look::ink::wash(cx).opacity(fade))
            .text_size(px(12.))
            .line_height(px(20.))
            .child(text)
            .into_any_element()
    }

    fn mark(ok: bool, fade: f32, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let color = if ok { theme.success } else { theme.danger };
        div()
            .flex_none()
            .size(px(14.))
            .opacity(fade)
            .rounded_full_style(cx)
            .flex()
            .items_center()
            .justify_center()
            .bg(color.opacity(0.16))
            .child(
                Icon::new(if ok {
                    AssetIcon::Checkmark
                } else {
                    AssetIcon::Close
                })
                .size(px(10.))
                .text_color(color),
            )
            .into_any_element()
    }

    fn render_output(
        &self,
        rule: &DecisionRule,
        out: &DecisionOutput,
        strong: bool,
        cx: &App,
    ) -> AnyElement {
        let cell = div().w(px(OUTPUT_W)).flex_none().px(px(8.));
        match rule.output(&out.id) {
            None => cell
                .text_color(look::ink::faint(cx))
                .child("\u{2013}")
                .into_any_element(),
            Some((text, tone)) => match Self::tone_color(tone, cx) {
                Some(color) => cell
                    .child(
                        div().flex().child(
                            div()
                                .px(px(6.))
                                .rounded(corner::sm(cx))
                                .bg(color.opacity(if strong { 0.2 } else { 0.1 }))
                                .text_color(crate::common::readable(
                                    color,
                                    Self::card_fill(cx)
                                        .blend(cx.theme().info.opacity(if strong {
                                            0.08
                                        } else {
                                            0.
                                        }))
                                        .blend(color.opacity(if strong { 0.2 } else { 0.1 })),
                                    cx,
                                ))
                                .text_size(px(12.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(text.clone()),
                        ),
                    )
                    .into_any_element(),
                None => {
                    let mark = rule
                        .marks
                        .iter()
                        .find(|(id, _)| id == &out.id)
                        .map(|(_, path)| {
                            Icon::default()
                                .path(path.clone())
                                .size(px(14.))
                                .flex_none()
                                .text_color(look::ink::icon(cx))
                        });
                    cell.text_color(if strong {
                        look::ink::strong(cx)
                    } else {
                        look::ink::muted(cx)
                    })
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .min_w_0()
                            .children(mark)
                            .child(div().min_w_0().truncate().child(text.clone())),
                    )
                    .into_any_element()
                }
            },
        }
    }

    fn render_rule(
        &self,
        ix: usize,
        rule: &DecisionRule,
        notes: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let checked = ix < self.checked;
        let checking = !self.done && ix == self.checked && self.request.is_some();
        let matched = self.matched.contains(&ix);
        let card = Self::card_fill(cx);
        let row_fill = if checking {
            card.blend(look::ink::wash(cx))
        } else if matched {
            card.blend(theme.info.opacity(0.08))
        } else {
            // Only these rows take the stronger tint while pressed.
            card.blend(look::ink::wash_strong(cx))
        };
        let row_detail = crate::common::readable(look::ink::subtle(cx), row_fill, cx);
        let cells = match (&self.request, checked) {
            (Some(req), true) => rule_cells(rule, &self.inputs, req),
            _ => vec![None; self.inputs.len()],
        };
        let failed_at = cells.iter().position(|c| *c != Some(true));
        let faded = checked && !matched;
        let at_cursor = self.cursor == ix && self.focus.is_focused(window);
        let ring = at_cursor && window.last_input_was_keyboard();
        let spoken = format!(
            "Rule {}{}",
            ix + 1,
            if matched {
                ", matched"
            } else if checked {
                ", did not match"
            } else {
                ""
            }
        );
        let row = h_flex()
            .id(self.key(format!("rule-{}", rule.id)))
            .test_support()
            .role(Role::Row)
            .aria_label(spoken)
            .aria_selected(at_cursor)
            .relative()
            .min_h(px(44.))
            .border_t_1()
            .border_color(look::ink::hairline(cx))
            .text_body_large()
            .cursor_pointer()
            .when(matched, |d| d.bg(theme.info.opacity(0.08)))
            .when(checking, |d| d.bg(look::ink::wash(cx)))
            .when(!matched && !checking, |d| {
                d.hover(|s| s.bg(look::ink::wash(cx)))
                    .active(|s| s.bg(look::ink::wash_strong(cx)))
            })
            .when(ring, |d| d.focus_ring_style(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = ix;
                this.card = if this.card == Some(ix) {
                    None
                } else {
                    Some(ix)
                };
                cx.notify();
            }))
            .when(matched, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(2.))
                        .bg(theme.info),
                )
            })
            .child(
                div()
                    .w(px(NUMBER_W))
                    .flex_none()
                    .text_center()
                    .text_size(px(12.))
                    .text_color(row_detail)
                    .child((ix + 1).to_string()),
            )
            .children(self.inputs.iter().enumerate().map(|(cix, input)| {
                let shown = shown_condition(rule.condition(&input.id));
                let any = rule.condition(&input.id).trim() == "-"
                    || rule.condition(&input.id).trim().is_empty();
                let mark = match (cells[cix], failed_at) {
                    (Some(ok), Some(fail)) if cix <= fail && !any => Some(ok),
                    (Some(ok), None) if !any => Some(ok),
                    _ => None,
                };
                let after_fail = failed_at.is_some_and(|f| cix > f);
                let dimmed = faded || after_fail;
                let fade = if dimmed { 0.55 } else { 1. };
                let cell_ink = if any {
                    look::ink::faint(cx).opacity(fade)
                } else if dimmed {
                    look::ink::muted(cx)
                } else {
                    look::ink::strong(cx)
                };
                let list = rule.condition(&input.id).trim().starts_with('"');
                let cell_fill = if list {
                    row_fill.blend(look::ink::wash(cx).opacity(fade))
                } else {
                    row_fill
                };
                h_flex()
                    .flex_1()
                    .min_w(px(INPUT_MIN))
                    .px(px(8.))
                    .py(px(10.))
                    .gap(px(6.))
                    .flex_wrap()
                    .text_color(crate::common::readable(cell_ink, cell_fill, cx))
                    .children(shown.into_iter().map(|piece| {
                        if list {
                            Self::chip(piece, fade, cx)
                        } else {
                            div().child(piece).into_any_element()
                        }
                    }))
                    .when_some(mark, |d, ok| d.child(Self::mark(ok, fade, cx)))
                    .into_any_element()
            }))
            .child(
                div()
                    .w(px(1.))
                    .flex_none()
                    .self_stretch()
                    .bg(look::ink::hairline(cx)),
            )
            .children(
                self.outputs
                    .iter()
                    .map(|out| self.render_output(rule, out, matched, cx)),
            )
            .when(notes, |d| {
                d.child(
                    div()
                        .w(px(NOTE_W))
                        .flex_none()
                        .px(px(8.))
                        .text_caption()
                        .text_color(row_detail)
                        .children(rule.note.clone()),
                )
            });
        v_flex()
            .child(row)
            .when(self.card == Some(ix), |d| {
                d.child(self.render_card(ix, rule, cx))
            })
            .into_any_element()
    }

    fn render_card(&self, ix: usize, rule: &DecisionRule, cx: &App) -> AnyElement {
        let req = self.request.as_ref();
        let cells = req.map(|r| rule_cells(rule, &self.inputs, r));
        v_flex()
            .id(self.key(format!("card-{}", rule.id)))
            .test_support()
            .role(Role::Group)
            .aria_label(format!("Rule {} card", ix + 1))
            .mx(px(NUMBER_W))
            .mb(px(10.))
            .p(px(12.))
            .gap(px(6.))
            .rounded(corner::container(cx))
            .bg(Self::card_fill(cx))
            .shadow(look::surface::floating(cx))
            .text_size(px(12.))
            .line_height(px(18.))
            .children(self.inputs.iter().enumerate().map(|(cix, input)| {
                let value = req
                    .and_then(|r| r.get(&input.id))
                    .map(|(_, _, shown)| shown.clone())
                    .unwrap_or_else(|| "no value".into());
                let outcome = cells.as_ref().and_then(|c| c[cix]);
                h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(88.))
                            .flex_none()
                            .text_color(look::ink::subtle(cx))
                            .child(input.label.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(look::ink::strong(cx))
                            .child(shown_condition(rule.condition(&input.id)).join(", ")),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(look::ink::muted(cx))
                            .child(value),
                    )
                    .child(match outcome {
                        Some(ok) => Self::mark(ok, 1., cx),
                        None => div().size(px(14.)).into_any_element(),
                    })
            }))
            .when_some(rule.note.clone(), |d, note| {
                d.child(
                    div()
                        .pt(px(4.))
                        .text_color(look::ink::muted(cx))
                        .child(note),
                )
            })
            .into_any_element()
    }

    fn render_request(&self, cx: &App) -> AnyElement {
        let Some(req) = &self.request else {
            return div()
                .p(px(12.))
                .text_body()
                .text_color(look::ink::subtle(cx))
                .child("Waiting for a request")
                .into_any_element();
        };
        h_flex()
            .id(self.key("request"))
            .role(Role::Group)
            .aria_label(format!("Request from {}", req.name))
            .flex_wrap()
            .justify_between()
            .p(px(12.))
            .gap(px(10.))
            .rounded(corner::xl(cx))
            .bg(look::ink::wash(cx))
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(Avatar::new().name(req.name.clone()).with_size(px(32.)))
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                div()
                                    .text_body_large()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(req.name.clone()),
                            )
                            .child(
                                h_flex()
                                    .gap(px(4.))
                                    .min_w_0()
                                    .text_caption()
                                    .text_color(crate::common::readable(
                                        look::ink::subtle(cx),
                                        Self::card_fill(cx).blend(look::ink::wash(cx)),
                                        cx,
                                    ))
                                    .when_some(req.source_icon.clone(), |d, path| {
                                        d.child(
                                            Icon::default()
                                                .path(path)
                                                .size(px(12.))
                                                .flex_none()
                                                .text_color(cx.theme().info),
                                        )
                                    })
                                    .child(
                                        div().truncate().child(
                                            [req.source.as_ref(), req.detail.as_ref()]
                                                .into_iter()
                                                .filter(|s| !s.is_empty())
                                                .collect::<Vec<_>>()
                                                .join("  ·  "),
                                        ),
                                    ),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(self.inputs.iter().filter_map(|input| {
                        let (_, _, shown) = req.get(&input.id)?;
                        Some(
                            h_flex()
                                .gap(px(6.))
                                .px(px(8.))
                                .rounded(corner::md(cx))
                                .bg(Self::card_fill(cx))
                                .shadow(look::surface::resting(cx))
                                .text_body()
                                .line_height(px(26.))
                                .child(
                                    div()
                                        .text_color(look::ink::subtle(cx))
                                        .child(input.label.clone()),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look::ink::strong(cx))
                                        .child(shown.clone()),
                                ),
                        )
                    })),
            )
            .into_any_element()
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let status = if self.request.is_none() {
            String::new()
        } else if !self.done {
            format!(
                "Checking rule {} of {}\u{2026}",
                (self.checked + 1).min(self.rules.len().max(1)),
                self.rules.len()
            )
        } else if self.matched.is_empty() {
            "No rule matched".to_string()
        } else {
            let words: Vec<String> = self.matched.iter().map(|m| (m + 1).to_string()).collect();
            if words.len() == 1 {
                format!("Rule {} matched", words[0])
            } else {
                format!("Rules {} matched", words.join(", "))
            }
        };
        let first = self.matched.first().and_then(|m| self.rules.get(*m));
        h_flex()
            .justify_between()
            .gap(px(12.))
            .flex_wrap()
            .child(
                h_flex()
                    .gap(px(8.))
                    .text_body()
                    .when_some(first.filter(|_| self.done), |d, rule| {
                        let ix = self.matched[0];
                        d.child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(format!("Rule {}", ix + 1)),
                        )
                        .child(
                            Icon::new(AssetIcon::ArrowRight)
                                .size(px(14.))
                                .text_color(look::ink::icon(cx)),
                        )
                        .children(self.outputs.iter().filter_map(|o| {
                            let (text, tone) = rule.output(&o.id)?;
                            let color = Self::tone_color(tone, cx).unwrap_or(look::ink::strong(cx));
                            Some(
                                div()
                                    .text_color(color)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(text.clone()),
                            )
                        }))
                    })
                    .child(
                        div()
                            .id(self.key("status"))
                            .test_support()
                            .role(Role::Status)
                            .aria_label(status.clone())
                            .text_size(px(12.))
                            .text_color(if self.done && !self.matched.is_empty() {
                                theme.success
                            } else {
                                look::ink::subtle(cx)
                            })
                            .child(status),
                    ),
            )
            .when(!self.history.is_empty(), |d| {
                d.child(
                    h_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_caption()
                                .text_color(look::ink::subtle(cx))
                                .child("Recent"),
                        )
                        .children(self.history.iter().map(|req| {
                            let id = req.id.clone();
                            let current = self.request.as_ref().is_some_and(|r| r.id == req.id);
                            div()
                                .id(self.key(format!("face-{}", req.id)))
                                .role(Role::Button)
                                .aria_label(format!("Check {} again", req.name))
                                .aria_selected(current)
                                .key_stop(cx)
                                .rounded_full_style(cx)
                                .p(px(1.))
                                .border_2()
                                .border_color(if current {
                                    cx.theme().primary
                                } else {
                                    cx.theme().primary.opacity(0.)
                                })
                                .pressable(true)
                                .hover(|s| s.opacity(0.8))
                                .active(|s| s.opacity(0.6))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(DecisionTableEvent::Pick(id.clone()))
                                }))
                                .child(Avatar::new().name(req.name.clone()).with_size(px(22.)))
                        })),
                )
            })
            .into_any_element()
    }
}

impl Render for DecisionTable {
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
        let notes = width >= WITH_NOTES && self.rules.iter().any(|r| r.note.is_some());
        let table_min = NUMBER_W
            + INPUT_MIN * self.inputs.len() as f32
            + 1.
            + OUTPUT_W * self.outputs.len() as f32
            + if notes { NOTE_W } else { 0. };
        let rules: Vec<AnyElement> = self
            .rules
            .iter()
            .enumerate()
            .map(|(ix, rule)| self.render_rule(ix, rule, notes, window, cx))
            .collect();
        let theme = cx.theme().clone();
        let head = h_flex()
            .min_h(px(48.))
            .text_body_large()
            .child(
                div()
                    .w(px(NUMBER_W))
                    .flex_none()
                    .text_center()
                    .text_size(px(12.))
                    .text_color(look::ink::subtle(cx))
                    .child(self.policy.letter()),
            )
            .children(self.inputs.iter().map(|input| {
                v_flex()
                    .flex_1()
                    .min_w(px(INPUT_MIN))
                    .px(px(8.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(input.label.clone()),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(look::ink::subtle(cx))
                            .child(input.kind.clone()),
                    )
            }))
            .child(
                div()
                    .w(px(1.))
                    .flex_none()
                    .self_stretch()
                    .bg(look::ink::hairline(cx)),
            )
            .children(self.outputs.iter().map(|out| {
                div()
                    .w(px(OUTPUT_W))
                    .flex_none()
                    .px(px(8.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look::ink::strong(cx))
                    .child(out.label.clone())
            }))
            .when(notes, |d| {
                d.child(
                    div()
                        .w(px(NOTE_W))
                        .flex_none()
                        .px(px(8.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look::ink::strong(cx))
                        .child("Note"),
                )
            });
        v_flex()
            .id(self.key("root"))
            .role(Role::Group)
            .aria_label(format!("Decision table {}", self.name))
            .relative()
            .w_full()
            .p(px(12.))
            .gap(px(12.))
            .rounded(corner::xl(cx))
            .bg(Self::card_fill(cx))
            .shadow(look::surface::resting(cx))
            .child(ruler)
            .child(
                h_flex()
                    .gap(px(8.))
                    .px(px(4.))
                    .child(
                        Icon::new(AssetIcon::DataTable)
                            .size(px(14.))
                            .text_color(theme.info),
                    )
                    .child(
                        div()
                            .text_body_large()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.name.clone()),
                    )
                    .when_some(self.version.clone(), |d, v| {
                        d.child(
                            div()
                                .px(px(5.))
                                .rounded(corner::sm(cx))
                                .border_1()
                                .border_color(look::ink::hairline(cx))
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .text_color(look::ink::subtle(cx))
                                .child(v),
                        )
                    })
                    .child(div().flex_1())
                    .when_some(self.agent.clone(), |d, agent| {
                        d.child(
                            h_flex()
                                .gap(px(6.))
                                .text_caption()
                                .text_color(look::ink::subtle(cx))
                                .child(
                                    div()
                                        .size(px(8.))
                                        .rounded(corner::xs(cx))
                                        .bg(theme.info)
                                        .when(!self.done && self.request.is_some(), |d| {
                                            d.opacity(0.6)
                                        }),
                                )
                                .child(agent),
                        )
                    })
                    .child(div().text_body().text_color(look::ink::subtle(cx)).child(
                        match self.rules.len() {
                            1 => "1 rule".to_string(),
                            n => format!("{n} rules"),
                        },
                    ))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .h(px(26.))
                            .px(px(6.))
                            .rounded(corner::lg(cx))
                            .border_1()
                            .border_color(look::ink::hairline(cx))
                            .text_body()
                            .text_color(look::ink::muted(cx))
                            .child(
                                div()
                                    .size(px(16.))
                                    .rounded(corner::sm(cx))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(look::ink::strong(cx))
                                    .text_color(Self::card_fill(cx))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(self.policy.letter()),
                            )
                            .child(self.policy.word()),
                    ),
            )
            .child(self.render_request(cx))
            .child(
                div()
                    .id(self.key("frame"))
                    .rounded(corner::container(cx))
                    .border_1()
                    .border_color(look::ink::hairline(cx))
                    .overflow_x_scroll()
                    .child(
                        v_flex()
                            .id(self.key("rules"))
                            .track_focus(&self.focus)
                            .role(Role::Table)
                            .aria_label(format!("{} rules", self.name))
                            .on_key_down(cx.listener(Self::on_key))
                            .min_w(px(table_min))
                            .child(head)
                            .children(rules),
                    ),
            )
            .child(
                div()
                    .mx(px(-12.))
                    .px(px(12.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .child(self.render_foot(cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(v: f64) -> Option<DecisionValue> {
        Some(DecisionValue::Num(v))
    }

    fn text(v: &str) -> Option<DecisionValue> {
        Some(DecisionValue::from(v))
    }

    #[test]
    fn conditions_read_the_usual_forms() {
        assert_eq!(condition_holds("-", None), Some(true));
        assert_eq!(condition_holds("> 500", num(240.).as_ref()), Some(false));
        assert_eq!(condition_holds("<= 50", num(50.).as_ref()), Some(true));
        assert_eq!(condition_holds("≤ 30", num(31.).as_ref()), Some(false));
        assert_eq!(condition_holds("[50..500]", num(500.).as_ref()), Some(true));
        assert_eq!(condition_holds("]50..500[", num(50.).as_ref()), Some(false));
        assert_eq!(
            condition_holds("\"Gold\", \"Platinum\"", text("Gold").as_ref()),
            Some(true)
        );
        assert_eq!(
            condition_holds("not(\"Basic\")", text("Basic").as_ref()),
            Some(false)
        );
        assert_eq!(condition_holds("12", num(12.).as_ref()), Some(true));
        assert_eq!(condition_holds("> 5", None), None);
        assert_eq!(condition_holds("> 5", text("x").as_ref()), None);
    }

    fn table() -> (Vec<DecisionInput>, Vec<DecisionRule>) {
        (
            vec![
                DecisionInput::new("amount", "Amount", "number"),
                DecisionInput::new("tier", "Tier", "string"),
            ],
            vec![
                DecisionRule::new("big").when("amount", "> 500"),
                DecisionRule::new("gold")
                    .when("amount", "[50..500]")
                    .when("tier", "\"Gold\""),
                DecisionRule::new("any"),
            ],
        )
    }

    #[test]
    fn first_stops_at_the_first_match_and_collect_takes_all() {
        let (inputs, rules) = table();
        let req = DecisionRequest::new("r", "Ana")
            .value("amount", 240., "$240")
            .value("tier", "Gold", "Gold");
        assert_eq!(decide(&rules, &inputs, &req, HitPolicy::First), vec![1]);
        assert_eq!(
            decide(&rules, &inputs, &req, HitPolicy::Collect),
            vec![1, 2]
        );
        assert_eq!(
            rule_cells(&rules[0], &inputs, &req),
            vec![Some(false), Some(true)]
        );
    }

    #[test]
    fn conditions_show_tidied() {
        assert_eq!(shown_condition("<= 50"), vec!["≤ 50".to_string()]);
        assert_eq!(
            shown_condition("\"Gold\", \"Platinum\""),
            vec!["Gold".to_string(), "Platinum".to_string()]
        );
        assert_eq!(shown_condition("-"), vec!["\u{2013}".to_string()]);
        assert_eq!(
            shown_condition("not(\"Basic\")"),
            vec!["not Basic".to_string()]
        );
    }
}
