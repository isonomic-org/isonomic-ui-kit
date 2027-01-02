// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guardrail funnel: the checks an agent's traffic passes through, as a
//! funnel. Each stage's band is as wide as what reached it; what it stopped
//! shows at the band's ends in the stage's colour, what it changed as a band
//! in the middle. Pick a stage to see what it caught.

use std::{rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{PressableExt as _, TestSupportExt as _, Transition, transition};
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, PressTintExt as _, Sizable as _, StyledExt as _, TextRole as _,
    button::Button, h_flex, look, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, BorderStyle, Bounds, ElementId, HighlightStyle,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, StyledText, Toggled, Window, canvas, div, point, prelude::FluentBuilder as _, px, quad,
};

use crate::common::{KeyStopExt as _, inset};

type RangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type StageHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ActionHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;

/// Height of a stage row and of its band.
const ROW: f32 = 52.;
const BAND: f32 = 22.;
/// Height of a card slot in the panel; there are always three.
const SLOT: f32 = 62.;
/// Width of the names column and the numbers column.
const NAMES: f32 = 188.;
const NUMBERS: f32 = 150.;

/// The small glyph before a stage's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageIcon {
    Requests,
    Input,
    Pii,
    Tool,
    Output,
    Delivered,
}

impl StageIcon {
    fn icon(self) -> CatalogIcon {
        match self {
            StageIcon::Requests => CatalogIcon::Inbox,
            StageIcon::Input => CatalogIcon::Security,
            StageIcon::Pii => CatalogIcon::ViewOff,
            StageIcon::Tool => CatalogIcon::Tools,
            StageIcon::Output => CatalogIcon::Chat,
            StageIcon::Delivered => CatalogIcon::Send,
        }
    }

    /// The glyph for a stage by where it sits in the funnel.
    fn by_position(ix: usize, count: usize) -> Self {
        match ix {
            0 => StageIcon::Requests,
            _ if ix + 1 == count => StageIcon::Delivered,
            _ if ix + 2 == count && ix >= 2 => StageIcon::Output,
            1 => StageIcon::Input,
            2 => StageIcon::Pii,
            3 => StageIcon::Tool,
            _ => StageIcon::Output,
        }
    }
}

/// Something a stage caught.
#[derive(Clone, Debug, PartialEq)]
pub struct GuardrailExample {
    id: SharedString,
    text: SharedString,
    matched: Option<SharedString>,
    replace: Option<SharedString>,
    rule: Option<SharedString>,
    at: Option<SharedString>,
    action: Option<SharedString>,
    resolved: Option<SharedString>,
}

impl GuardrailExample {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            matched: None,
            replace: None,
            rule: None,
            at: None,
            action: None,
            resolved: None,
        }
    }

    /// The part of the text the check matched, and the masked value shown in
    /// its place. The original text is never shown when a mask is given.
    pub fn matched(
        mut self,
        matched: impl Into<SharedString>,
        replace: impl Into<SharedString>,
    ) -> Self {
        self.matched = Some(matched.into());
        self.replace = Some(replace.into());
        self
    }

    /// The rule that fired, e.g. "Prompt injection".
    pub fn rule(mut self, rule: impl Into<SharedString>) -> Self {
        self.rule = Some(rule.into());
        self
    }

    /// When it happened, e.g. "2 min ago".
    pub fn at(mut self, at: impl Into<SharedString>) -> Self {
        self.at = Some(at.into());
        self
    }

    /// A button on the card, e.g. "Allow once".
    pub fn action(mut self, action: impl Into<SharedString>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Set once someone acted, e.g. "Allowed once"; the button goes.
    pub fn resolved(mut self, resolved: impl Into<SharedString>) -> Self {
        self.resolved = Some(resolved.into());
        self
    }
}

/// One row of what a stage is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct GuardrailPart {
    label: SharedString,
    value: f64,
    note: Option<SharedString>,
}

impl GuardrailPart {
    pub fn new(label: impl Into<SharedString>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            note: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// One stage of the funnel.
#[derive(Clone, Debug, PartialEq)]
pub struct GuardrailStage {
    id: SharedString,
    label: SharedString,
    hint: Option<SharedString>,
    passed: f64,
    blocked: f64,
    changed: f64,
    verb: SharedString,
    changed_verb: SharedString,
    color: Option<Hsla>,
    icon: Option<StageIcon>,
    examples: Vec<GuardrailExample>,
    parts: Vec<GuardrailPart>,
}

impl GuardrailStage {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, passed: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: None,
            passed: passed.max(0.),
            blocked: 0.,
            changed: 0.,
            verb: "blocked".into(),
            changed_verb: "redacted".into(),
            color: None,
            icon: None,
            examples: Vec::new(),
            parts: Vec::new(),
        }
    }

    /// What it checks, in a few words.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// How many it stopped.
    pub fn blocked(mut self, blocked: f64) -> Self {
        self.blocked = blocked.max(0.);
        self
    }

    /// How many it let through changed, e.g. redacted.
    pub fn changed(mut self, changed: f64) -> Self {
        self.changed = changed.max(0.);
        self
    }

    /// The word for what it stopped: "blocked", "denied", "rejected".
    pub fn verb(mut self, verb: impl Into<SharedString>) -> Self {
        self.verb = verb.into();
        self
    }

    /// The word for what it changed: "redacted" by default.
    pub fn changed_verb(mut self, verb: impl Into<SharedString>) -> Self {
        self.changed_verb = verb.into();
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn icon(mut self, icon: StageIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Up to three cards of what it caught.
    pub fn examples(mut self, examples: impl IntoIterator<Item = GuardrailExample>) -> Self {
        self.examples = examples.into_iter().take(3).collect();
        self
    }

    /// Up to three rows of what it is made of, shown when it has no
    /// examples.
    pub fn parts(mut self, parts: impl IntoIterator<Item = GuardrailPart>) -> Self {
        self.parts = parts.into_iter().take(3).collect();
        self
    }
}

/// "18,240".
pub fn format_count(count: f64) -> String {
    let digits = format!("{}", count.max(0.).round() as u64);
    let mut out = String::new();
    for (ix, ch) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// "8.8%", "0.4%", "12%".
pub fn format_share(part: f64, whole: f64) -> String {
    if whole <= 0. {
        return "0%".into();
    }
    let share = part / whole * 100.;
    if share < 10. {
        let text = format!("{share:.1}");
        format!("{}%", text.strip_suffix(".0").unwrap_or(&text))
    } else {
        format!("{}%", share.round())
    }
}

/// Each stage's band as shares of the widest: what reached it, what got
/// through, and what got through changed.
pub fn bands(stages: &[GuardrailStage]) -> Vec<(f32, f32, f32)> {
    let widest = stages
        .iter()
        .map(|s| s.passed + s.blocked)
        .fold(0., f64::max)
        .max(1e-9);
    stages
        .iter()
        .map(|s| {
            (
                ((s.passed + s.blocked) / widest) as f32,
                (s.passed / widest) as f32,
                (s.changed.min(s.passed) / widest) as f32,
            )
        })
        .collect()
}

/// A caught text as it may be shown: the match swapped for its mask.
pub fn masked_text(example: &GuardrailExample) -> String {
    match (&example.matched, &example.replace) {
        (Some(matched), Some(replace)) if !matched.is_empty() => {
            example.text.replace(matched.as_ref(), replace.as_ref())
        }
        _ => example.text.to_string(),
    }
}

/// The masked text with what was caught marked in the stage's colour.
fn caught_text(example: &GuardrailExample, tone: Hsla, cx: &App) -> StyledText {
    let text = masked_text(example);
    let needle = example.replace.clone().or_else(|| example.matched.clone());
    let marks: Vec<_> = needle
        .filter(|needle| !needle.is_empty())
        .into_iter()
        .flat_map(|needle| {
            text.match_indices(needle.as_ref())
                .map(|(at, found)| at..at + found.len())
                .collect::<Vec<_>>()
        })
        .map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(tone.opacity(0.16)),
                    color: Some(crate::common::readable(tone, tone.opacity(0.16), cx)),
                    ..Default::default()
                },
            )
        })
        .collect();
    StyledText::new(text).with_highlights(marks)
}

/// The stage whose catches show first: the first that caught something.
pub fn first_catch(stages: &[GuardrailStage]) -> usize {
    stages
        .iter()
        .position(|s| s.blocked > 0. || s.changed > 0.)
        .unwrap_or(0)
}

fn mark_bits(name: &str) -> [bool; 9] {
    let mut hash: u32 = 2_166_136_261;
    for byte in name.bytes() {
        hash = (hash ^ byte as u32).wrapping_mul(16_777_619);
    }
    let mut bits = [false; 9];
    for row in 0..3 {
        for col in 0..2 {
            let on = hash >> (row * 2 + col) & 1 == 1;
            bits[row * 3 + col] = on;
            bits[row * 3 + 2 - col] = on;
        }
    }
    if !bits.iter().any(|b| *b) {
        bits[4] = true;
    }
    bits
}

/// The guardrails an agent's traffic passes through, as a funnel.
#[derive(IntoElement)]
pub struct GuardrailFunnel {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    agent: Option<SharedString>,
    stages: Vec<GuardrailStage>,
    ranges: Vec<SharedString>,
    range: Option<SharedString>,
    on_range_change: Option<RangeHandler>,
    live: bool,
    default_stage: Option<SharedString>,
    on_stage_change: Option<StageHandler>,
    on_action: Option<ActionHandler>,
}

impl GuardrailFunnel {
    pub fn new(id: impl Into<ElementId>, stages: impl IntoIterator<Item = GuardrailStage>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Guardrails".into(),
            agent: None,
            stages: stages.into_iter().collect(),
            ranges: Vec::new(),
            range: None,
            on_range_change: None,
            live: false,
            default_stage: None,
            on_stage_change: None,
            on_action: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// A tag beside the title with the agent's mark.
    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// Time ranges to switch between; the switch shows with two or more.
    pub fn ranges(mut self, ranges: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.ranges = ranges.into_iter().map(Into::into).collect();
        self
    }

    pub fn range(mut self, range: impl Into<SharedString>) -> Self {
        self.range = Some(range.into());
        self
    }

    pub fn on_range_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_range_change = Some(Rc::new(handler));
        self
    }

    /// A live dot in the bar.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn default_stage(mut self, id: impl Into<SharedString>) -> Self {
        self.default_stage = Some(id.into());
        self
    }

    pub fn on_stage_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_stage_change = Some(Rc::new(handler));
        self
    }

    /// Called with the stage and example when a card's button is used.
    pub fn on_action(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }
}

impl Styled for GuardrailFunnel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct Ui {
    picked: Option<usize>,
    focused: Option<usize>,
    hovered: Option<usize>,
}

impl RenderOnce for GuardrailFunnel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let stages = Rc::new(self.stages.clone());
        let count = stages.len();
        let start = self
            .default_stage
            .as_ref()
            .and_then(|id| stages.iter().position(|s| &s.id == id))
            .unwrap_or_else(|| first_catch(&stages));
        let ui = window.use_keyed_state(part("ui".into()), cx, move |_, _| Ui {
            picked: Some(start),
            focused: None,
            hovered: None,
        });
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let picked = ui.read(cx).picked.filter(|ix| *ix < count);
        let focused = ui.read(cx).focused.filter(|ix| *ix < count);
        let hovered = ui.read(cx).hovered.filter(|ix| *ix < count);
        let shown = hovered.or(focused).or(picked);

        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line = ink.opacity(0.1);
        // Each check between the ends takes its own colour in turn.
        let palette = look::vivid_palette(cx);
        let tones: Vec<Hsla> = stages
            .iter()
            .enumerate()
            .map(|(ix, s)| {
                s.color
                    .unwrap_or(palette[ix.saturating_sub(1) % palette.len()])
            })
            .collect();
        let total = stages.first().map_or(0., |s| s.passed + s.blocked);

        // Bands ease to new widths.
        let ease = Transition::new(Duration::from_millis(420));
        let widths: Vec<(f32, f32, f32)> = bands(&stages)
            .into_iter()
            .enumerate()
            .map(|(ix, (all, through, changed))| {
                let mut eased = |name: &str, value: f32| {
                    transition(
                        part(format!("{name}-{ix}")),
                        value,
                        ease.clone(),
                        window,
                        cx,
                    )
                };
                (
                    eased("all", all),
                    eased("through", through),
                    eased("changed", changed),
                )
            })
            .collect();

        let describe = |ix: usize| -> String {
            let s = &stages[ix];
            let mut words = s.label.to_string();
            if let Some(hint) = &s.hint {
                words.push_str(&format!(", checks {hint}"));
            }
            words.push_str(&format!(", {} through", format_count(s.passed)));
            if s.blocked > 0. {
                words.push_str(&format!(
                    ", {} {}, {} of all",
                    format_count(s.blocked),
                    s.verb,
                    format_share(s.blocked, total)
                ));
            }
            if s.changed > 0. {
                words.push_str(&format!(
                    ", {} {}, {} of all",
                    format_count(s.changed),
                    s.changed_verb,
                    format_share(s.changed, total)
                ));
            }
            words
        };

        // The funnel, drawn over the rows' middle column.
        let funnel = {
            let tones = tones.clone();
            // Pointing at or stepping onto a stage brings its band forward;
            // a picked stage alone leaves every band as it is.
            let lit = hovered.or(focused);
            let (flow, done, paper) = (theme.info, theme.green, theme.background);
            let still = cx.reduce_motion();
            div().absolute().inset_0().with_animation(
                part("sheen".into()),
                Animation::new(Duration::from_millis(7_000)).repeat(),
                move |this, t| {
                    let widths = widths.clone();
                    let tones = tones.clone();
                    this.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, _, window, _| {
                                let w = bounds.size.width.to_f64() as f32;
                                let mid = w / 2.;
                                let at = |(x, y): (f32, f32)| {
                                    point(bounds.left() + px(x), bounds.top() + px(y))
                                };
                                let n = widths.len();
                                // The taper from each stage to the next.
                                for ix in 1..n {
                                    let a = widths[ix - 1].1 * w / 2.;
                                    let b = widths[ix].0 * w / 2.;
                                    let top = (ix - 1) as f32 * ROW + (ROW + BAND) / 2.;
                                    let next_top = ix as f32 * ROW + (ROW - BAND) / 2.;
                                    let mut p = PathBuilder::fill();
                                    p.move_to(at((mid - a + 3., top)));
                                    p.line_to(at((mid + a - 3., top)));
                                    p.line_to(at((mid + b - 3., next_top)));
                                    p.line_to(at((mid - b + 3., next_top)));
                                    p.close();
                                    if let Ok(p) = p.build() {
                                        window.paint_path(p, flow.opacity(0.07));
                                    }
                                }
                                // A band with round ends, as soft as its fill.
                                let mut band =
                                    |half: f32, y0: f32, y1: f32, color: Hsla, edge: Hsla| {
                                        if half < 0.5 {
                                            return;
                                        }
                                        window.paint_quad(quad(
                                            Bounds::from_corners(
                                                at((mid - half, y0)),
                                                at((mid + half, y1)),
                                            ),
                                            px(6.),
                                            color,
                                            px(1.),
                                            edge,
                                            BorderStyle::Solid,
                                        ));
                                    };
                                for (ix, &(all, through, changed)) in widths.iter().enumerate() {
                                    let top = ix as f32 * ROW + (ROW - BAND) / 2.;
                                    let bottom = top + BAND;
                                    let strong = lit.is_none_or(|l| l == ix);
                                    let fade = if strong { 1. } else { 0.55 };
                                    let tone = tones[ix];
                                    let half_all = all * w / 2.;
                                    let half_through = through * w / 2.;
                                    let first = ix == 0;
                                    let last = ix + 1 == n;
                                    // What reached the stage, in its colour where
                                    // some was stopped, and what went on over it.
                                    if half_all - half_through > 0.5 {
                                        band(
                                            half_all,
                                            top,
                                            bottom,
                                            tone.opacity(0.24 * fade),
                                            tone.opacity(0.4 * fade),
                                        );
                                    }
                                    let body = if last && !first { done } else { flow };
                                    band(
                                        half_through,
                                        top,
                                        bottom,
                                        paper.blend(body.opacity(0.1 * fade)),
                                        body.opacity(0.18 * fade),
                                    );
                                    if changed > 0. {
                                        band(
                                            changed * w / 2.,
                                            top + 4.,
                                            bottom - 4.,
                                            tone.opacity(0.4 * fade),
                                            tone.opacity(0.5 * fade),
                                        );
                                    }
                                    // A slow sheen, one stage after another.
                                    let slot = t * n as f32;
                                    if !still && slot.floor() as usize == ix {
                                        let f = slot.fract();
                                        let strength = (f * std::f32::consts::PI).sin();
                                        band(
                                            half_through * f,
                                            top,
                                            bottom,
                                            body.opacity(0.14 * strength),
                                            isonomic_ui::transparent_black(),
                                        );
                                    }
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                },
            )
        };

        let rows: Vec<AnyElement> = stages
            .iter()
            .enumerate()
            .map(|(ix, s)| {
                let icon = s.icon.unwrap_or(StageIcon::by_position(ix, count));
                let here = focused == Some(ix);
                let is_picked = picked == Some(ix);
                let ui_hover = ui.clone();
                let ui_click = ui.clone();
                let handler = self.on_stage_change.clone();
                let id = s.id.clone();
                let focus = focus.clone();
                // What the check did, or what it looks for when it did nothing.
                let label = crate::common::control_label(quiet, cx);
                let under = if s.blocked > 0. {
                    Some((
                        SharedString::from(format!("{} {}", format_count(s.blocked), s.verb)),
                        label,
                    ))
                } else if s.changed > 0. {
                    Some((
                        format!("{} {}", format_count(s.changed), s.changed_verb).into(),
                        label,
                    ))
                } else {
                    s.hint.clone().map(|hint| (hint, label))
                };
                h_flex()
                    .id(part(format!("stage-{ix}")))
                    .h(px(ROW))
                    .gap_3()
                    .px_2()
                    .rounded(corner::container(cx))
                    .when(is_picked, |this| {
                        this.bg(ink.opacity(0.06))
                            .press_tint_on(ink.opacity(0.06), cx)
                    })
                    .when(!is_picked, |this| this.press_tint(cx))
                    .when(here, |this| this.border_1().border_color(theme.blue))
                    .cursor_pointer()
                    .role(Role::ListItem)
                    .aria_label(describe(ix))
                    .aria_selected(is_picked)
                    .on_hover(move |inside, _, cx| {
                        ui_hover.update(cx, |ui, cx| {
                            if *inside {
                                ui.hovered = Some(ix);
                            } else if ui.hovered == Some(ix) {
                                ui.hovered = None;
                            }
                            cx.notify();
                        })
                    })
                    .on_click(move |_, window, cx| {
                        ui_click.update(cx, |ui, cx| {
                            ui.picked = Some(ix);
                            ui.focused = Some(ix);
                            cx.notify();
                        });
                        focus.focus(window, cx);
                        if let Some(handler) = &handler {
                            handler(&id, window, cx);
                        }
                    })
                    .child(
                        h_flex()
                            .w(px(NAMES - 16.))
                            .flex_none()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    // The ends take their band's colour: what
                                    // came in, and what was delivered.
                                    .text_color(if ix == 0 {
                                        theme.info
                                    } else if ix + 1 == count {
                                        theme.green
                                    } else {
                                        tones[ix]
                                    })
                                    .child(Icon::new(icon.icon()).size(px(14.))),
                            )
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_label()
                                            .text_color(ink)
                                            .child(s.label.clone()),
                                    )
                                    .children(under.map(|(hint, tone)| {
                                        div().truncate().text_caption().text_color(tone).child(hint)
                                    })),
                            ),
                    )
                    .child(div().flex_1())
                    .child(
                        v_flex()
                            .w(px(NUMBERS))
                            .flex_none()
                            .items_end()
                            .child(
                                div()
                                    .text_label()
                                    .text_color(ink)
                                    .child(format_count(s.passed)),
                            )
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(label)
                                    .child(format_share(s.passed, total)),
                            ),
                    )
                    .into_any_element()
            })
            .collect();

        let list = {
            let handler = self.on_stage_change.clone();
            let ids: Vec<SharedString> = stages.iter().map(|s| s.id.clone()).collect();
            div()
                .id(part("stages".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::ListBox)
                .aria_label(format!("{} stages", self.title))
                // The run's totals, which the header no longer writes, are
                // read out with the list, then the focused stage.
                .aria_description({
                    let totals = format!(
                        "{} in \u{b7} {} out",
                        format_count(stages.first().map_or(0., |s| s.passed + s.blocked)),
                        format_count(stages.last().map_or(0., |s| s.passed))
                    );
                    match focused.map(describe) {
                        Some(words) => format!("{totals}. {words}"),
                        None => totals,
                    }
                })
                .relative()
                .rounded(corner::container(cx))
                .focus_visible(|this| this.bg(ink.opacity(0.02)))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    // With no stages there is nothing to move to or pick.
                    if count == 0 {
                        return;
                    }
                    let mut chosen = None;
                    let handled = ui.update(cx, |ui, cx| {
                        let at = ui.focused.or(ui.picked).unwrap_or(0).min(count - 1);
                        match key {
                            "up" => ui.focused = Some(at.saturating_sub(1)),
                            "down" => ui.focused = Some((at + 1).min(count - 1)),
                            "home" => ui.focused = Some(0),
                            "end" => ui.focused = Some(count - 1),
                            "enter" | "space" => {
                                ui.picked = Some(at);
                                ui.focused = Some(at);
                                chosen = Some(at);
                            }
                            // Escape lets go of the focused stage; with none
                            // focused it is left for whatever holds the funnel.
                            "escape" if ui.focused.is_some() => ui.focused = None,
                            _ => return false,
                        }
                        cx.notify();
                        true
                    });
                    if !handled {
                        return;
                    }
                    if let (Some(at), Some(handler)) = (chosen, &handler)
                        && let Some(id) = ids.get(at)
                    {
                        handler(id, window, cx);
                    }
                    cx.stop_propagation();
                })
                .child(v_flex().children(rows))
                // Over the rows, so a picked row's tint never greys its band.
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(NAMES + 8.))
                        .right(px(NUMBERS + 24.))
                        .child(funnel),
                )
        };

        // What the shown stage caught, in three fixed slots.
        let catches = shown.map(|ix| {
            let s = &stages[ix];
            let tone = tones[ix];
            let slots: Vec<AnyElement> = if !s.examples.is_empty() {
                (0..3)
                    .map(|slot| match s.examples.get(slot) {
                        Some(example) => {
                            let action = example
                                .resolved
                                .is_none()
                                .then(|| example.action.clone())
                                .flatten();
                            let button =
                                action.zip(self.on_action.clone()).map(|(label, handler)| {
                                    let stage = s.id.clone();
                                    let example_id = example.id.clone();
                                    Button::new(part(format!("act-{ix}-{slot}")))
                                        .outline()
                                        .small()
                                        .label(label)
                                        .on_click(move |_, window, cx| {
                                            handler(&stage, &example_id, window, cx)
                                        })
                                });
                            h_flex()
                                .h(px(SLOT))
                                .gap_3()
                                .px_3()
                                .rounded(corner::container(cx))
                                .bg(cx.theme().background)
                                .shadow(look::surface::resting(cx))
                                .child(
                                    div().flex_none().text_color(tone).child(
                                        Icon::new(
                                            s.icon
                                                .unwrap_or(StageIcon::by_position(ix, count))
                                                .icon(),
                                        )
                                        .size(px(16.)),
                                    ),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .truncate()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_caption()
                                                .text_color(ink)
                                                .child(caught_text(example, tone, cx)),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .text_caption()
                                                .text_color(quiet)
                                                .children(
                                                    example
                                                        .rule
                                                        .clone()
                                                        .map(|rule| div().truncate().child(rule)),
                                                )
                                                .children(example.at.clone().map(|at| {
                                                    div()
                                                        .flex_none()
                                                        .text_color(crate::common::readable(
                                                            quiet.opacity(0.8),
                                                            theme.background,
                                                            cx,
                                                        ))
                                                        .child(at)
                                                })),
                                        ),
                                )
                                .children(button)
                                .children(example.resolved.clone().map(|done| {
                                    div()
                                        .flex_none()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(done)
                                }))
                                .into_any_element()
                        }
                        // An empty slot keeps the panel's height steady.
                        None => div().h(px(SLOT)).into_any_element(),
                    })
                    .collect()
            } else if !s.parts.is_empty() {
                let whole = s.passed.max(1e-9);
                s.parts
                    .iter()
                    .map(|p| {
                        let share = (p.value / whole).clamp(0., 1.) as f32;
                        v_flex()
                            .h(px(SLOT))
                            .justify_center()
                            .gap_1()
                            .px_3()
                            .rounded(corner::container(cx))
                            .border_1()
                            .border_color(line)
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_label()
                                            .text_color(ink)
                                            .child(p.label.clone()),
                                    )
                                    .children(p.note.clone().map(|note| {
                                        div()
                                            .flex_none()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child(note)
                                    }))
                                    .child(div().flex_none().text_caption().text_color(ink).child(
                                        format!(
                                            "{} · {}",
                                            format_count(p.value),
                                            format_share(p.value, whole)
                                        ),
                                    )),
                            )
                            .child(
                                inset(cx).h(px(6.)).rounded_full_style(cx).child(
                                    div()
                                        .h_full()
                                        .w(isonomic_ui::relative(share))
                                        .rounded_full_style(cx)
                                        .bg(tone.opacity(0.8)),
                                ),
                            )
                            .into_any_element()
                    })
                    .collect()
            } else {
                vec![
                    div()
                        .h(px(SLOT))
                        .flex()
                        .items_center()
                        .px_3()
                        .text_caption()
                        .text_color(quiet)
                        .child("Nothing caught here")
                        .into_any_element(),
                ]
            };
            v_flex()
                .id(part("catches".into()))
                .role(Role::Status)
                .aria_label(format!("What {} caught", s.label))
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .pt_2()
                        .child(div().text_label().child(s.label.clone()))
                        .children(s.hint.clone().map(|hint| {
                            div()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(quiet)
                                .child(hint)
                        })),
                )
                .children(slots)
        });

        let head = {
            let mark = self.agent.clone().map(|agent| {
                let bits = mark_bits(&agent);
                let blue = theme.blue;
                let mark = div().flex_none().size(px(12.)).flex().flex_wrap().children(
                    bits.into_iter()
                        .map(move |on| div().size(px(4.)).when(on, |this| this.bg(blue))),
                );
                let mark: AnyElement = if self.live {
                    mark.with_animation(
                        part("twinkle".into()),
                        Animation::new(Duration::from_millis(1_600)).repeat(),
                        |this, t| this.opacity(0.5 + 0.5 * (t * std::f32::consts::TAU).cos().abs()),
                    )
                    .into_any_element()
                } else {
                    mark.into_any_element()
                };
                h_flex()
                    .gap_1p5()
                    .flex_none()
                    .child(mark)
                    .child(div().child(agent))
            });
            mark.map(|mark| {
                mark.h(px(22.))
                    .px_1p5()
                    .rounded(corner::md(cx))
                    .bg(look::ink::wash(cx))
                    .text_caption()
                    .text_color(ink)
            })
        };
        let range_on = look::ink::wash_strong(cx);
        let switch = (self.ranges.len() >= 2).then(|| {
            let current = self.range.clone().or_else(|| self.ranges.first().cloned());
            h_flex()
                .id(part("ranges".into()))
                .role(Role::RadioGroup)
                .aria_label("Time range")
                .gap_0p5()
                .children(self.ranges.iter().enumerate().map(|(n, range)| {
                    let handler = self.on_range_change.clone();
                    let range_id = range.clone();
                    let on = current.as_ref() == Some(range);
                    div()
                        .id(part(format!("range-{n}")))
                        .role(Role::RadioButton)
                        .aria_label(range.clone())
                        .aria_toggled(if on { Toggled::True } else { Toggled::False })
                        .h(px(22.))
                        .px_2()
                        .flex()
                        .items_center()
                        .rounded(corner::md(cx))
                        .text_caption()
                        .when(on, |this| {
                            this.bg(range_on)
                                .text_color(ink)
                                .font_medium()
                                .press_tint_on(range_on, cx)
                        })
                        .when(!on, |this| this.text_color(quiet).press_tint(cx))
                        .key_stop_inside(cx)
                        .pressable(true)
                        .child(range.clone())
                        .on_click(move |_, window, cx| {
                            if let Some(handler) = &handler {
                                handler(&range_id, window, cx);
                            }
                        })
                }))
                .into_any_element()
        });

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(560.))
            .p_4()
            .gap_3()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(line)
            .bg(theme.background)
            .shadow(look::surface::resting(cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_none().text_title().child(self.title.clone()))
                    .children(head)
                    .child(div().flex_1())
                    .when(self.live, |this| {
                        this.child(
                            h_flex()
                                .flex_none()
                                .gap_1p5()
                                .text_caption()
                                .text_color(ink)
                                .child(div().size(px(6.)).rounded_full_style(cx).bg(theme.green))
                                .child("Live"),
                        )
                    })
                    .children(switch),
            )
            .child(list)
            .child(div().h(px(1.)).bg(line))
            .children(catches)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stages() -> Vec<GuardrailStage> {
        vec![
            GuardrailStage::new("requests", "Requests", 18_240.),
            GuardrailStage::new("input", "Input check", 16_636.).blocked(1_604.),
            GuardrailStage::new("pii", "PII redacted", 16_636.).changed(2_931.),
            GuardrailStage::new("tool", "Tool call allowed", 15_724.)
                .blocked(912.)
                .verb("denied"),
            GuardrailStage::new("delivered", "Delivered", 15_724.),
        ]
    }

    #[test]
    fn bands_are_shares_of_the_widest() {
        let b = bands(&stages());
        assert_eq!(b[0].0, 1.);
        assert_eq!(b[1].0, 1.);
        assert!((b[1].1 - 16_636. / 18_240.).abs() < 1e-6);
        assert!(b[2].2 > 0. && b[2].2 < b[2].1);
        assert!(b[4].0 < b[3].0);
    }

    #[test]
    fn counts_shares_and_masks() {
        assert_eq!(format_count(18_240.), "18,240");
        assert_eq!(format_count(912.), "912");
        assert_eq!(format_count(1_234_567.), "1,234,567");
        assert_eq!(format_share(1_604., 18_240.), "8.8%");
        assert_eq!(format_share(2_931., 18_240.), "16%");
        assert_eq!(format_share(1., 0.), "0%");
        let example = GuardrailExample::new("e", "Card 4242 4242 4242 4242 was declined")
            .matched("4242 4242 4242 4242", "•••• 4242");
        assert_eq!(masked_text(&example), "Card •••• 4242 was declined");
        assert_eq!(first_catch(&stages()), 1);
        assert_eq!(first_catch(&[GuardrailStage::new("a", "A", 1.)]), 0);
    }

    #[test]
    fn icons_follow_position() {
        assert_eq!(StageIcon::by_position(0, 6), StageIcon::Requests);
        assert_eq!(StageIcon::by_position(5, 6), StageIcon::Delivered);
        assert_eq!(StageIcon::by_position(2, 6), StageIcon::Pii);
        assert_eq!(StageIcon::by_position(4, 6), StageIcon::Output);
        assert_eq!(StageIcon::by_position(2, 4), StageIcon::Output);
        assert_eq!(StageIcon::by_position(1, 4), StageIcon::Input);
    }
}
