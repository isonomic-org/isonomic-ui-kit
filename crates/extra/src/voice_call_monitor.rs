// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Voice call monitor: how a live voice call with an agent is going, and
//! where each answer's time went. The conversation surface itself, with the
//! microphone, is `voice_session`; this is the view for tuning its latency.
//!
//! The top shows the turn, its status and the last exchange word by word;
//! two lanes below draw how loud the person and the agent are, a bar every
//! 90ms, with a label in the gap where the agent took its time to answer.
//! The panel under it breaks the last answer's voice-to-voice time into its
//! parts against a budget. The footer counts the call time, the turns and the
//! median answer time, with Pause and Barge in.

use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, ThemeStyled as _, avatar::Avatar, h_flex, look, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Context, ElementId, EventEmitter, FocusHandle,
    Focusable, FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathBuilder, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledText, Task, TestSupportExt as _, Window, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::common::pixel_mark;

/// How often the lanes take a new bar.
pub const TICK: Duration = Duration::from_millis(90);
/// Width of a bar and the gap after it.
const BAR: f32 = 4.;
/// Narrower than this the names move above their lines.
const NARROW: f32 = 380.;
/// Where each lane's middle sits in the lanes' box.
const PERSON_Y: f32 = 10.;
const AGENT_Y: f32 = 62.;
const LANES_H: f32 = 72.;

/// Where the call is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceStatus {
    /// Setting up the call.
    #[default]
    Connecting,
    /// The person speaks.
    Listening,
    /// The agent works out its answer.
    Thinking,
    /// The agent speaks.
    Speaking,
    /// The call is over.
    Ended,
}

impl VoiceStatus {
    /// The status in words.
    pub fn word(self) -> &'static str {
        match self {
            VoiceStatus::Connecting => "Connecting",
            VoiceStatus::Listening => "Listening",
            VoiceStatus::Thinking => "Thinking",
            VoiceStatus::Speaking => "Speaking",
            VoiceStatus::Ended => "Ended",
        }
    }
}

/// Who spoke a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    /// The person on the call.
    Person,
    /// The agent.
    Agent,
}

/// Where an answer's time went, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoiceLatency {
    /// Telling that the person finished speaking.
    pub endpoint: u32,
    /// Turning their speech into text.
    pub transcribe: u32,
    /// The model's answer, to its first words.
    pub model: u32,
    /// Turning the answer into speech.
    pub voice: u32,
    /// Getting it there and back.
    pub network: u32,
}

impl VoiceLatency {
    /// The parts in order, with their names.
    pub fn parts(&self) -> [(&'static str, u32); 5] {
        [
            ("Endpoint", self.endpoint),
            ("Transcribe", self.transcribe),
            ("Model", self.model),
            ("Voice", self.voice),
            ("Network", self.network),
        ]
    }

    /// All of it.
    pub fn total(&self) -> u32 {
        self.parts().iter().map(|(_, ms)| ms).sum()
    }
}

/// One turn of the call.
#[derive(Debug, Clone)]
pub struct VoiceTurn {
    id: SharedString,
    speaker: Speaker,
    text: SharedString,
    spoken: Option<usize>,
    interrupted: bool,
    response_ms: Option<u32>,
    latency: Option<VoiceLatency>,
}

impl VoiceTurn {
    /// A turn the person said.
    pub fn person(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, Speaker::Person, text)
    }

    /// A turn the agent said.
    pub fn agent(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, Speaker::Agent, text)
    }

    fn new(id: impl Into<SharedString>, speaker: Speaker, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            speaker,
            text: text.into(),
            spoken: None,
            interrupted: false,
            response_ms: None,
            latency: None,
        }
    }

    /// How many of its words have been spoken so far; the rest show faint.
    pub fn spoken(mut self, words: usize) -> Self {
        self.spoken = Some(words);
        self
    }

    /// The person cut in before it ended.
    pub fn interrupted(mut self, interrupted: bool) -> Self {
        self.interrupted = interrupted;
        self
    }

    /// How long the agent took to answer, voice to voice, and where the
    /// time went.
    pub fn response(mut self, latency: VoiceLatency) -> Self {
        self.response_ms = Some(latency.total());
        self.latency = Some(latency);
        self
    }

    /// The turn's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// An item in the settings menu.
#[derive(Debug, Clone)]
pub struct VoiceSetting {
    id: SharedString,
    label: SharedString,
    icon: Option<AssetIcon>,
    checked: Option<bool>,
}

impl VoiceSetting {
    /// A setting with its id and label.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            checked: None,
        }
    }

    /// Its icon.
    pub fn icon(mut self, icon: AssetIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A setting that is on or off.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }
}

/// What the call tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum VoiceEvent {
    /// Pause was turned on or off.
    Pause(bool),
    /// Barge in was pressed.
    BargeIn,
    /// A setting was picked.
    Setting(SharedString),
}

/// The middle value of the agent's answer times.
pub fn p50(turns: &[VoiceTurn]) -> Option<u32> {
    let mut times: Vec<u32> = turns.iter().filter_map(|t| t.response_ms).collect();
    if times.is_empty() {
        return None;
    }
    times.sort_unstable();
    let n = times.len();
    Some(if n % 2 == 1 {
        times[n / 2]
    } else {
        (times[n / 2 - 1] + times[n / 2]) / 2
    })
}

/// "1,060 ms".
pub fn ms(value: u32) -> String {
    format!(
        "{} ms",
        isonomic_ui::component::rolling_number::group_thousands(u64::from(value))
    )
}

/// "02:05" for 125 seconds.
pub fn call_time(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// How an answer time stands against the budget: the words and whether it
/// is over.
pub fn against(value: u32, budget: u32) -> (String, bool) {
    if value > budget {
        (format!("{} over", ms(value - budget)), true)
    } else {
        (format!("{} under", ms(budget - value)), false)
    }
}

/// The last exchange: the last two turns, oldest first.
pub fn exchange(turns: &[VoiceTurn]) -> &[VoiceTurn] {
    &turns[turns.len().saturating_sub(2)..]
}

/// A part's share of the whole, rounded, as "53%".
pub fn share(part: u32, total: u32) -> String {
    if total == 0 {
        return "0%".into();
    }
    format!("{}%", (part as f32 * 100. / total as f32).round() as u32)
}

/// What a pause label reads as.
pub fn spoken_pause(latency: &VoiceLatency, budget: u32) -> String {
    let total = latency.total();
    let (verdict, _) = against(total, budget);
    let biggest = latency
        .parts()
        .into_iter()
        .max_by_key(|(_, ms)| *ms)
        .map(|(name, _)| name)
        .unwrap_or("Model");
    format!(
        "The agent took {}, {verdict}; most of it in {}",
        ms(total),
        biggest.to_lowercase()
    )
}

/// The byte range of the words not yet spoken.
fn unsaid(text: &str, spoken: usize) -> Option<std::ops::Range<usize>> {
    let mut seen = 0;
    let mut in_word = false;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            in_word = false;
        } else if !in_word {
            in_word = true;
            if seen == spoken {
                return Some(i..text.len());
            }
            seen += 1;
        }
    }
    None
}

/// A gap the agent took to answer, between two bars.
#[derive(Debug, Clone)]
struct Pause {
    from: u64,
    to: u64,
    turn: SharedString,
}

/// A live voice call with an agent.
pub struct VoiceCallMonitor {
    agent_id: SharedString,
    agent_name: SharedString,
    color: Option<Hsla>,
    title: Option<SharedString>,
    subtitle: Option<SharedString>,
    person: SharedString,
    status: VoiceStatus,
    turns: Vec<VoiceTurn>,
    levels: (f32, f32),
    bars: VecDeque<(f32, f32)>,
    ticks: u64,
    last_tick: Instant,
    last_voice: u64,
    pauses: Vec<Pause>,
    thinking_since: Option<(Instant, u64)>,
    budget: u32,
    paused: bool,
    elapsed_ms: u64,
    settings: Vec<(Option<SharedString>, Vec<VoiceSetting>)>,
    hot: Option<usize>,
    open_pause: Option<usize>,
    focus: FocusHandle,
    part_focus: Vec<FocusHandle>,
    width: Rc<std::cell::Cell<f32>>,
    _tick: Task<()>,
}

impl EventEmitter<VoiceEvent> for VoiceCallMonitor {}

impl Focusable for VoiceCallMonitor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl VoiceCallMonitor {
    /// A call with this agent; its pixel mark comes from `agent_id`.
    pub fn new(
        agent_id: impl Into<SharedString>,
        agent_name: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        });
        Self {
            agent_id: agent_id.into(),
            agent_name: agent_name.into(),
            color: None,
            title: None,
            subtitle: None,
            person: "You".into(),
            status: VoiceStatus::Connecting,
            turns: Vec::new(),
            levels: (0., 0.),
            bars: VecDeque::new(),
            ticks: 0,
            last_tick: Instant::now(),
            last_voice: 0,
            pauses: Vec::new(),
            thinking_since: None,
            budget: 800,
            paused: false,
            elapsed_ms: 0,
            settings: Vec::new(),
            hot: None,
            open_pause: None,
            focus: cx.focus_handle(),
            part_focus: (0..5).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            width: Rc::new(std::cell::Cell::new(0.)),
            _tick: tick,
        }
    }

    /// The agent's voice color; blue when unset.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// The card's heading; the agent's name when unset.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// What the call is about.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The person's name.
    pub fn person(mut self, name: impl Into<SharedString>) -> Self {
        self.person = name.into();
        self
    }

    /// Where the call is.
    pub fn status(mut self, status: VoiceStatus) -> Self {
        self.status = status;
        self
    }

    /// The turns so far, oldest first.
    pub fn turns(mut self, turns: Vec<VoiceTurn>) -> Self {
        self.turns = turns;
        self
    }

    /// Voice to voice above this many milliseconds is over budget.
    pub fn budget(mut self, ms: u32) -> Self {
        self.budget = ms.max(1);
        self
    }

    /// Seconds the call has run.
    pub fn elapsed(mut self, seconds: u64) -> Self {
        self.elapsed_ms = seconds * 1000;
        self
    }

    /// A section of the settings menu.
    pub fn settings(mut self, title: Option<&str>, items: Vec<VoiceSetting>) -> Self {
        self.settings
            .push((title.map(|t| SharedString::from(t.to_string())), items));
        self
    }

    /// The last seconds before the card opened, one pair of levels per bar.
    pub fn history(mut self, levels: Vec<(f32, f32)>) -> Self {
        for pair in levels {
            self.push(pair);
        }
        self
    }

    /// Change where the call is.
    pub fn set_status(&mut self, status: VoiceStatus, cx: &mut Context<Self>) {
        if status == self.status {
            return;
        }
        if status == VoiceStatus::Thinking {
            self.thinking_since = Some((Instant::now(), self.ticks));
        }
        if status == VoiceStatus::Speaking
            && let Some(turn) = self
                .turns
                .iter()
                .rev()
                .find(|t| t.speaker == Speaker::Agent)
        {
            self.pauses.push(Pause {
                from: self.last_voice,
                to: self.ticks,
                turn: turn.id.clone(),
            });
        }
        if status != VoiceStatus::Thinking {
            self.thinking_since = None;
        }
        self.status = status;
        cx.notify();
    }

    /// Replace the turns.
    pub fn set_turns(&mut self, turns: Vec<VoiceTurn>, cx: &mut Context<Self>) {
        self.turns = turns;
        cx.notify();
    }

    /// How loud each side is right now, 0 to 1.
    pub fn set_levels(&mut self, person: f32, agent: f32) {
        self.levels = (person.clamp(0., 1.), agent.clamp(0., 1.));
    }

    /// Whether the call is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// The part of the latency bar that is lit, by hover or focus, if any.
    pub fn hot_part(&self, window: &Window) -> Option<usize> {
        self.hot
            .or_else(|| self.part_focus.iter().position(|h| h.is_focused(window)))
    }

    fn push(&mut self, pair: (f32, f32)) {
        self.bars.push_back(pair);
        while self.bars.len() > 400 {
            self.bars.pop_front();
        }
        self.ticks += 1;
        if pair.0 > 0.05 {
            self.last_voice = self.ticks;
        }
        self.pauses
            .retain(|p| p.to + 400 > self.ticks && p.from + 400 > self.ticks);
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.paused || self.status == VoiceStatus::Ended {
            return;
        }
        self.push(self.levels);
        self.last_tick = Instant::now();
        self.elapsed_ms += TICK.as_millis() as u64;
        cx.notify();
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.paused = !self.paused;
        cx.emit(VoiceEvent::Pause(self.paused));
        cx.notify();
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("voice-{}-{part}", self.agent_id).into())
    }

    fn agent_color(&self, cx: &App) -> Hsla {
        self.color.unwrap_or(cx.theme().info)
    }

    /// The colors of the five latency parts.
    fn part_colors(&self, cx: &App) -> [Hsla; 5] {
        let theme = cx.theme();
        [
            look::ink::faint_mark(cx),
            theme.chart_4,
            self.agent_color(cx),
            theme.chart_5,
            theme.chart_5.opacity(0.6),
        ]
    }

    /// The milliseconds the agent has been thinking.
    fn live_ms(&self) -> Option<u32> {
        self.thinking_since
            .map(|(since, _)| since.elapsed().as_millis().min(u128::from(u32::MAX)) as u32)
    }

    /// The agent turn the panel shows: the last one with its times.
    fn shown_turn(&self) -> Option<&VoiceTurn> {
        self.turns
            .iter()
            .rev()
            .find(|t| t.speaker == Speaker::Agent && t.latency.is_some())
    }
}

/// Where the live pause label sits on a track `track_w` wide: at `mid`, kept
/// between 30 and the end of the track. A track narrower than 30, as it is
/// before it is measured, has no room for it, so it is not drawn, the same as
/// the labels of earlier pauses that fall outside the track.
fn live_label_x(mid: f32, track_w: f32) -> Option<f32> {
    (track_w >= 30.).then(|| mid.clamp(30., track_w))
}

fn badge(word: impl Into<SharedString>, tone: Option<Hsla>, cx: &App) -> impl IntoElement {
    let (bg, fg) = match tone {
        Some(c) => (c.opacity(0.16), c),
        None => (look::ink::wash_strong(cx), look::ink::muted(cx)),
    };
    h_flex()
        .flex_none()
        .h(px(20.))
        .px(px(6.))
        .gap(px(5.))
        .rounded(corner::sm(cx))
        .bg(bg)
        .text_color(fg)
        .text_caption()
        .font_weight(FontWeight::MEDIUM)
        .child(word.into())
}

impl VoiceCallMonitor {
    fn speaker_lead(&self, speaker: Speaker, still: bool, cx: &App) -> AnyElement {
        match speaker {
            Speaker::Agent => pixel_mark(
                self.key("lead-mark"),
                &self.agent_id,
                self.agent_color(cx),
                false,
                still,
                3.,
            ),
            Speaker::Person => Avatar::new()
                .name(self.person.clone())
                .with_size(px(16.))
                .into_any_element(),
        }
    }

    fn render_words(&self, still: bool, cx: &App) -> AnyElement {
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let lines = exchange(&self.turns);
        let faint = look::ink::faint(cx);
        v_flex()
            .id(self.key("words"))
            .role(Role::Log)
            .aria_label("Transcript")
            .mt(px(12.))
            .gap(px(4.))
            .min_h(px(64.))
            .when(lines.is_empty(), |this| {
                this.child(
                    div()
                        .text_color(look::ink::muted(cx))
                        .child(match self.status {
                            VoiceStatus::Connecting => "Connecting the call…",
                            _ => "Say something to start",
                        }),
                )
            })
            .children(lines.iter().map(|turn| {
                let name = match turn.speaker {
                    Speaker::Agent => self.agent_name.clone(),
                    Speaker::Person => self.person.clone(),
                };
                let mut text = StyledText::new(turn.text.clone());
                if let Some(range) = turn.spoken.and_then(|n| unsaid(&turn.text, n)) {
                    text = text.with_highlights(vec![(
                        range,
                        HighlightStyle {
                            color: Some(faint),
                            ..Default::default()
                        },
                    )]);
                }
                let speaker = h_flex()
                    .flex_none()
                    .gap(px(6.))
                    .h(px(if narrow { 16. } else { 20. }))
                    .pr(px(6.))
                    .text_size(px(if narrow { 11. } else { 12. }))
                    .text_color(look::ink::muted(cx))
                    .child(self.speaker_lead(turn.speaker, still, cx))
                    .child(div().min_w_0().truncate().child(name));
                let said = h_flex()
                    .flex_wrap()
                    .items_end()
                    .min_w_0()
                    .max_h(px(40.))
                    .overflow_hidden()
                    .child(div().text_color(cx.theme().foreground).child(text))
                    .when(turn.interrupted, |this| {
                        this.child(
                            div()
                                .ml(px(4.))
                                .h(px(18.))
                                .px(px(6.))
                                .rounded(corner::sm(cx))
                                .bg(look::ink::wash_strong(cx))
                                .text_size(px(11.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::muted(cx))
                                .child("Interrupted"),
                        )
                    });
                if narrow {
                    v_flex().child(speaker).child(said).into_any_element()
                } else {
                    h_flex()
                        .items_start()
                        .child(div().w(px(72.)).flex_none().child(speaker))
                        .child(div().flex_1().min_w_0().child(said))
                        .into_any_element()
                }
            }))
            .into_any_element()
    }

    fn render_lanes(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let name_w = if narrow { 22. } else { 72. };
        let track_w = (self.width.get() - 40. - name_w).max(0.);
        let person_ink = look::ink::muted(cx);
        let agent_ink = self.agent_color(cx);
        // The idle line: small light squares, two pixels across.
        let dot = {
            let mark = look::ink::faint_mark(cx);
            mark.alpha(mark.a * 0.4)
        };
        let bars: Vec<(f32, f32)> = self.bars.iter().copied().collect();
        let moving = !self.paused && self.status != VoiceStatus::Ended && !still;
        let last_tick = self.last_tick;
        let thinking = self.status == VoiceStatus::Thinking && !still;
        let started = Instant::now();
        let lanes = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let w = f32::from(bounds.size.width);
                let x0 = f32::from(bounds.origin.x);
                let y0 = f32::from(bounds.origin.y);
                // The lanes glide left between bars.
                let glide = if moving {
                    (last_tick.elapsed().as_secs_f32() / TICK.as_secs_f32()).min(1.) * BAR
                } else {
                    0.
                };
                let fade = |x: f32| (x / (w * 0.18)).clamp(0., 1.);
                let shine = if thinking {
                    Some((started.elapsed().as_secs_f32() / 1.2).fract() * w)
                } else {
                    None
                };
                for (lane_y, ink) in [(PERSON_Y, person_ink), (AGENT_Y, agent_ink)] {
                    let mut x = 0.;
                    while x < w {
                        let glow = shine
                            .filter(|_| lane_y == AGENT_Y)
                            .map_or(0., |s| (1. - (x - s).abs() / 40.).max(0.));
                        let color = if glow > 0. {
                            agent_ink.opacity(glow)
                        } else {
                            dot
                        };
                        let mut p = PathBuilder::fill();
                        p.add_polygon(
                            &[
                                point(px(x0 + x), px(y0 + lane_y - 1.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y - 1.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y + 1.)),
                                point(px(x0 + x), px(y0 + lane_y + 1.)),
                            ],
                            true,
                        );
                        if let Ok(p) = p.build() {
                            window.paint_path(p, color.opacity(color.a * fade(x)));
                        }
                        x += BAR;
                    }
                    let n = bars.len();
                    for (i, pair) in bars.iter().enumerate() {
                        let level = if lane_y == PERSON_Y { pair.0 } else { pair.1 };
                        if level < 0.04 {
                            continue;
                        }
                        let from_right = (n - 1 - i) as f32;
                        let x = w - BAR - from_right * BAR - glide + BAR;
                        if x < 0. || x > w {
                            continue;
                        }
                        // The newest bar grows in from the line.
                        let grow = if i == n - 1 && moving {
                            (last_tick.elapsed().as_secs_f32() / 0.25).min(1.)
                        } else {
                            1.
                        };
                        let h = (2. + level * 18.) * grow;
                        let mut p = PathBuilder::fill();
                        p.add_polygon(
                            &[
                                point(px(x0 + x), px(y0 + lane_y - h / 2.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y - h / 2.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y + h / 2.)),
                                point(px(x0 + x), px(y0 + lane_y + h / 2.)),
                            ],
                            true,
                        );
                        if let Ok(p) = p.build() {
                            window.paint_path(p, ink.opacity(ink.a * fade(x)));
                        }
                    }
                }
            },
        )
        .size_full();
        let lanes = div().absolute().top_0().left_0().size_full().child(lanes);
        let lanes = if moving || thinking {
            lanes
                .with_animation(
                    self.key("glide"),
                    Animation::new(Duration::from_secs(1)).repeat(),
                    |this, _| this,
                )
                .into_any_element()
        } else {
            lanes.into_any_element()
        };

        // The pause labels: done ones where the gap was, the live one at the
        // front while the agent thinks.
        let x_of = |tick: u64, ticks: u64| track_w - (ticks.saturating_sub(tick)) as f32 * BAR;
        let mut labels: Vec<AnyElement> = Vec::new();
        let ticks = self.ticks;
        for (ix, pause) in self.pauses.clone().into_iter().enumerate() {
            let Some(turn) = self.turns.iter().find(|t| t.id == pause.turn) else {
                continue;
            };
            let (Some(total), Some(latency)) = (turn.response_ms, turn.latency) else {
                continue;
            };
            let mid = (x_of(pause.from, ticks) + x_of(pause.to, ticks)) / 2.;
            if mid < 30. || mid > track_w {
                continue;
            }
            let slow = total > self.budget;
            labels.push(self.render_pause_label(
                ix,
                mid,
                total,
                Some(latency),
                slow,
                false,
                window,
                cx,
            ));
        }
        if let (Some(live), Some((_, from))) = (self.live_ms(), self.thinking_since)
            && let Some(x) = live_label_x(
                (x_of(self.last_voice.min(from), ticks) + track_w) / 2.,
                track_w,
            )
        {
            labels.push(self.render_pause_label(
                usize::MAX,
                x,
                live,
                None,
                live > self.budget,
                true,
                window,
                cx,
            ));
        }

        let name = |speaker: Speaker, y: f32| {
            let label = match speaker {
                Speaker::Agent => self.agent_name.clone(),
                Speaker::Person => self.person.clone(),
            };
            h_flex()
                .absolute()
                .left_0()
                .top(px(y - 8.))
                .max_w(px(66.))
                .gap(px(6.))
                .text_body()
                .text_color(look::ink::muted(cx))
                .child(self.speaker_lead(speaker, still, cx))
                .when(!narrow, |this| {
                    this.child(div().min_w_0().truncate().child(label))
                })
        };
        let _ = theme;
        h_flex()
            .relative()
            .mt(px(16.))
            .h(px(LANES_H))
            .child(name(Speaker::Person, PERSON_Y))
            .child(name(Speaker::Agent, AGENT_Y))
            .child(
                div()
                    .relative()
                    .ml(px(name_w))
                    .flex_1()
                    .h_full()
                    .child(lanes)
                    .children(labels),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_pause_label(
        &mut self,
        ix: usize,
        x: f32,
        total: u32,
        latency: Option<VoiceLatency>,
        slow: bool,
        live: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let red = theme.danger;
        let blue = self.agent_color(cx);
        let open = self.open_pause == Some(ix) && latency.is_some();
        let entity = cx.entity().downgrade();
        let (fg, bg) = if slow {
            (red, red.opacity(0.14))
        } else if live {
            (blue, theme.transparent)
        } else {
            (look::ink::muted(cx), theme.transparent)
        };
        let colors = self.part_colors(cx);
        let budget = self.budget;
        let tag = latency.filter(|_| open).map(|latency| {
            let total = latency.total();
            let (verdict, _) = against(total, budget);
            deferred(
                v_flex()
                    .absolute()
                    .bottom(px(26.))
                    .left(px(-92. + 20.))
                    .w(px(184.))
                    .pt(px(7.))
                    .px(px(10.))
                    .pb(px(8.))
                    .rounded(corner::lg(cx))
                    .bg(theme.foreground)
                    .text_color(theme.background)
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .shadow(look::surface::floating(cx))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(div().font_weight(FontWeight::MEDIUM).child(ms(total)))
                            .child(div().opacity(0.66).child(verdict)),
                    )
                    .child(
                        v_flex()
                            .mt(px(6.))
                            .pt(px(6.))
                            .gap(px(3.))
                            .border_t(px(0.5))
                            .border_color(theme.background.opacity(0.2))
                            .children(latency.parts().into_iter().enumerate().map(
                                |(i, (name, value))| {
                                    h_flex()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .size(px(6.))
                                                .rounded(corner::hair(cx))
                                                .bg(colors[i]),
                                        )
                                        .child(div().flex_1().opacity(0.72).child(name))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(share(value, total)),
                                        )
                                },
                            )),
                    ),
            )
            .with_priority(1)
        });
        let hover_entity = entity;
        div()
            .absolute()
            .top(px((PERSON_Y + AGENT_Y) / 2. - 9.))
            .left(px(x - 34.))
            .w(px(68.))
            .flex()
            .justify_center()
            .child(
                div()
                    .id(self.key(format!("pause-{ix}")))
                    .when(latency.is_some(), |this| {
                        this.role(Role::Button).aria_label(
                            latency
                                .map(|l| spoken_pause(&l, budget))
                                .unwrap_or_default(),
                        )
                    })
                    .relative()
                    .h(px(18.))
                    .px(px(5.))
                    .rounded(corner::sm(cx))
                    .bg(bg)
                    .text_color(fg)
                    .text_size(px(11.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .on_hover(move |hovered, _, cx| {
                        let hovered = *hovered;
                        _ = hover_entity.update(cx, |this, cx| {
                            if hovered {
                                this.open_pause = Some(ix);
                            } else if this.open_pause == Some(ix) {
                                this.open_pause = None;
                            }
                            cx.notify();
                        });
                    })
                    .child(ms(total))
                    .children(tag),
            )
            .into_any_element()
    }

    fn render_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let live = self.live_ms();
        let shown = self.shown_turn().cloned();
        let latency = shown.as_ref().and_then(|t| t.latency);
        let big = live.or(shown.as_ref().and_then(|t| t.response_ms));
        let colors = self.part_colors(cx);
        let budget = self.budget;
        let verdict = match (live, big) {
            (Some(_), _) => Some(badge("Measuring", None, cx).into_any_element()),
            (None, Some(value)) => {
                let (words, over) = against(value, budget);
                Some(
                    badge(
                        words,
                        Some(if over { theme.danger } else { theme.success }),
                        cx,
                    )
                    .into_any_element(),
                )
            }
            _ => None,
        };
        let total = latency.map_or(0, |l| l.total());
        let scale = (budget as f32 * 1.25).max(total as f32).max(1.);
        let waiting = live.is_some();
        let hot = self.hot_part(window);
        let icons = [
            AssetIcon::RadioButton,
            AssetIcon::TextAlignLeft,
            AssetIcon::Chip,
            AssetIcon::VolumeUp,
            AssetIcon::Earth,
        ];
        let bar = h_flex()
            .id(self.key("bar"))
            .role(Role::Image)
            .aria_label(match latency {
                Some(l) => l
                    .parts()
                    .iter()
                    .map(|(n, v)| format!("{n} {}", ms(*v)))
                    .collect::<Vec<_>>()
                    .join(", "),
                None => "No answer yet".into(),
            })
            .relative()
            .mt(px(14.))
            .h(px(6.))
            .gap(px(2.))
            .rounded(corner::xs(cx))
            .bg(look::ink::wash(cx))
            .when(waiting, |this| this.opacity(0.45))
            .children(latency.into_iter().flat_map(|l| l.parts()).enumerate().map(
                |(i, (_, value))| {
                    div()
                        .flex_none()
                        .h_full()
                        .w(relative_w(value as f32 / scale))
                        .rounded(corner::xs(cx))
                        .bg(colors[i])
                        .when(hot.is_some_and(|h| h != i), |this| this.opacity(0.28))
                },
            ))
            .child(
                div()
                    .absolute()
                    .top(px(-3.))
                    .bottom(px(-3.))
                    .left(relative_w(budget as f32 / scale))
                    .w(px(1.))
                    .bg(look::ink::faint_mark(cx)),
            );
        let legend = latency.map(|l| {
            let mut items = Vec::new();
            for (i, (name, value)) in l.parts().into_iter().enumerate() {
                let handle = self.part_focus[i].clone();
                let focused = handle.is_focused(window);
                let entity = cx.entity().downgrade();
                items.push(
                    h_flex()
                        .id(self.key(format!("part-{name}")))
                        .test_support()
                        .track_focus(&handle)
                        .role(Role::Group)
                        .aria_label(format!("{name}, {}", ms(value)))
                        .gap(px(8.))
                        .min_w_0()
                        .py(px(4.))
                        .px(px(6.))
                        .mx(px(-6.))
                        .my(px(-4.))
                        .rounded(corner::md(cx))
                        .when(hot == Some(i), |this| this.bg(look::ink::wash(cx)))
                        .when(hot.is_some_and(|h| h != i), |this| this.opacity(0.28))
                        .when(focused, |this| this.focus_ring_style(window, cx))
                        .on_hover(move |hovered, _, cx| {
                            let hovered = *hovered;
                            _ = entity.update(cx, |this, cx| {
                                if hovered {
                                    this.hot = Some(i);
                                } else if this.hot == Some(i) {
                                    this.hot = None;
                                }
                                cx.notify();
                            });
                        })
                        .child(Icon::new(icons[i]).size(px(16.)).text_color(if i == 0 {
                            look::ink::muted(cx)
                        } else {
                            colors[i]
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(look::ink::muted(cx))
                                .child(name),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(ms(value)),
                        ),
                );
            }
            let cols = if narrow { 2 } else { 3 };
            let mut rows = Vec::new();
            let mut it = items.into_iter().peekable();
            while it.peek().is_some() {
                let row: Vec<_> = it.by_ref().take(cols).collect();
                let pad = cols - row.len();
                rows.push(
                    h_flex()
                        .gap(px(if narrow { 12. } else { 20. }))
                        .children(row.into_iter().map(|item| grow_cell(item)))
                        .children((0..pad).map(|_| grow_cell(div()))),
                );
            }
            v_flex()
                .mt(px(16.))
                .gap(px(10.))
                .when(waiting, |this| this.opacity(0.45))
                .children(rows)
        });
        v_flex()
            .py(px(if narrow { 18. } else { 28. }))
            .px(px(if narrow { 14. } else { 20. }))
            .pb(px(if narrow { 18. } else { 30. }))
            .border_t(px(0.5))
            .border_color(look::ink::hairline(cx))
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(big.map_or("—".into(), |b| {
                                        isonomic_ui::component::rolling_number::group_thousands(
                                            u64::from(b),
                                        )
                                    })),
                            )
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(look::ink::muted(cx))
                                    .child("ms"),
                            )
                            .when(!narrow, |this| {
                                this.child(
                                    div()
                                        .ml(px(6.))
                                        .text_body()
                                        .text_color(look::ink::muted(cx))
                                        .child("voice to voice"),
                                )
                            }),
                    )
                    .children(verdict.map(|v| div().mt(px(4.)).child(v))),
            )
            .child(bar)
            .children(legend)
            .when(latency.is_none() && live.is_none(), |this| {
                this.child(
                    div()
                        .mt(px(16.))
                        .h(px(42.))
                        .text_caption()
                        .text_color(look::ink::muted(cx))
                        .child("Where the time goes shows after the agent's first answer"),
                )
            })
            .into_any_element()
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let agent_turns = self.turns.len();
        let stat = |icon: AssetIcon, text: String| {
            h_flex()
                .flex_none()
                .h(px(22.))
                .pl(px(6.))
                .pr(px(7.))
                .gap(px(5.))
                .rounded(corner::md(cx))
                .bg(look::ink::wash_strong(cx))
                .text_caption()
                .text_color(look::ink::muted(cx))
                .when(!narrow, |this| this.child(Icon::new(icon).size(px(14.))))
                .child(text)
        };
        let ended = self.status == VoiceStatus::Ended;
        h_flex()
            .flex_wrap()
            .gap(px(8.))
            .min_h(px(if narrow { 52. } else { 64. }))
            .py(px(if narrow { 12. } else { 0. }))
            .pl(px(if narrow { 14. } else { 20. }))
            .pr(px(if narrow { 10. } else { 14. }))
            .border_t(px(0.5))
            .border_color(look::ink::hairline(cx))
            .child(
                h_flex()
                    .gap(px(if narrow { 4. } else { 6. }))
                    .min_w_0()
                    .overflow_hidden()
                    .child(stat(AssetIcon::Time, call_time(self.elapsed_ms / 1000)))
                    .child(stat(
                        AssetIcon::Chat,
                        format!(
                            "{agent_turns} {}",
                            if agent_turns == 1 { "turn" } else { "turns" }
                        ),
                    ))
                    .children(
                        p50(&self.turns).map(|p| stat(AssetIcon::Meter, format!("P50 {}", ms(p)))),
                    ),
            )
            // An ended call has nothing to pause or cut into, so its
            // controls leave rather than sit there greyed out.
            .when(!ended, |this| {
                this.child(
                    h_flex()
                        .ml_auto()
                        .flex_none()
                        .gap(px(6.))
                        .child(
                            Button::new(self.key("pause"))
                                .small()
                                .outline()
                                .toggled(self.paused)
                                .icon(Icon::new(if self.paused {
                                    AssetIcon::Play
                                } else {
                                    AssetIcon::Pause
                                }))
                                .label(if self.paused { "Resume" } else { "Pause" })
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx))),
                        )
                        .child(
                            Button::new(self.key("barge"))
                                .small()
                                .primary()
                                .icon(Icon::new(AssetIcon::Microphone))
                                .label("Barge in")
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(VoiceEvent::BargeIn))),
                        ),
                )
            })
            .into_any_element()
    }
}

/// A width as a share of the parent.
fn relative_w(share: f32) -> isonomic_ui::DefiniteLength {
    isonomic_ui::relative(share.clamp(0., 1.))
}

/// A legend cell that takes an equal share of its row.
fn grow_cell(el: impl IntoElement) -> AnyElement {
    let mut cell = div().child(el);
    cell.style().flex_grow = Some(1.);
    cell.style().flex_basis = Some(px(0.).into());
    cell.style().min_size.width = Some(px(0.).into());
    cell.into_any_element()
}

impl Render for VoiceCallMonitor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let busy =
            matches!(self.status, VoiceStatus::Thinking | VoiceStatus::Speaking) && !self.paused;
        let tone = match self.status {
            VoiceStatus::Listening => Some(theme.success),
            VoiceStatus::Thinking | VoiceStatus::Speaking => Some(self.agent_color(cx)),
            _ => None,
        };
        let settings = self.settings.clone();
        let entity = cx.entity().downgrade();
        let words = self.render_words(still, cx);
        let lanes = self.render_lanes(still, window, cx);
        let panel = self.render_panel(window, cx);
        let foot = self.render_foot(cx);
        let measured = self.width.clone();
        let ruler_entity = entity.clone();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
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
        let announce = self
            .turns
            .iter()
            .rev()
            .find(|t| t.spoken.is_none())
            .map(|t| {
                let who = match t.speaker {
                    Speaker::Agent => &self.agent_name,
                    Speaker::Person => &self.person,
                };
                format!("{who}: {}", t.text)
            });
        let turn_no = self.turns.len().max(1);
        v_flex()
            .id(self.key("root"))
            .role(Role::Region)
            .aria_label(format!("Voice call with {}", self.agent_name))
            .track_focus(&self.focus)
            .relative()
            .w_full()
            .rounded(corner::xl(cx))
            .bg(theme.background)
            .shadow(look::surface::resting(cx))
            .text_body_large()
            .text_color(theme.foreground)
            .child(ruler)
            .child(
                h_flex()
                    .h(px(28.))
                    .mt(px(if narrow { 12. } else { 16. }))
                    .ml(px(if narrow { 14. } else { 20. }))
                    .mr(px(if narrow { 8. } else { 14. }))
                    .gap(px(8.))
                    .child(pixel_mark(
                        self.key("mark"),
                        &self.agent_id,
                        self.agent_color(cx),
                        busy,
                        still,
                        3.,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.title.clone().unwrap_or(self.agent_name.clone())),
                    )
                    .when(!narrow, |this| {
                        this.children(self.subtitle.clone().map(|s| {
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(look::ink::muted(cx))
                                .child(s)
                        }))
                    })
                    .when(!settings.is_empty(), |this| {
                        this.child(
                            div().ml_auto().child(
                                Button::new(self.key("settings"))
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(AssetIcon::SettingsAdjust))
                                    .accessibility_label("Call settings")
                                    .dropdown_menu(move |mut menu, _, _| {
                                        for (si, (title, items)) in settings.iter().enumerate() {
                                            if si > 0 {
                                                menu = menu.separator();
                                            }
                                            if let Some(title) = title {
                                                menu = menu.label(title.clone());
                                            }
                                            for item in items {
                                                let id = item.id.clone();
                                                let entity = entity.clone();
                                                let mut entry =
                                                    PopupMenuItem::new(item.label.clone())
                                                        .on_click(move |_, _, cx| {
                                                            let id = id.clone();
                                                            _ = entity.update(cx, |_, cx| {
                                                                cx.emit(VoiceEvent::Setting(id))
                                                            });
                                                        });
                                                if let Some(icon) = item.icon {
                                                    entry = entry.icon(Icon::new(icon));
                                                }
                                                if let Some(on) = item.checked {
                                                    entry = entry.checked(on);
                                                }
                                                menu = menu.item(entry);
                                            }
                                        }
                                        menu
                                    }),
                            ),
                        )
                    }),
            )
            .child(
                v_flex()
                    .pt(px(if narrow { 14. } else { 18. }))
                    .px(px(if narrow { 14. } else { 20. }))
                    .pb(px(if narrow { 18. } else { 30. }))
                    .child(
                        h_flex()
                            .h(px(20.))
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(format!("Turn {turn_no}")),
                            )
                            .child(
                                div()
                                    .id(self.key("status"))
                                    .role(Role::Status)
                                    .aria_label(if self.paused {
                                        "Paused"
                                    } else {
                                        self.status.word()
                                    })
                                    .child(badge(
                                        if self.paused {
                                            "Paused"
                                        } else {
                                            self.status.word()
                                        },
                                        if self.paused { None } else { tone },
                                        cx,
                                    )),
                            ),
                    )
                    .child(words)
                    .child(lanes),
            )
            .child(panel)
            .child(foot)
            .children(announce.map(|text| {
                div()
                    .id(self.key("announce"))
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .absolute()
                    .size(px(1.))
                    .overflow_hidden()
                    .opacity(0.)
                    .child(text)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::{AppContext as _, Entity, TestAppContext};

    fn lat(model: u32) -> VoiceLatency {
        VoiceLatency {
            endpoint: 180,
            transcribe: 70,
            model,
            voice: 120,
            network: 45,
        }
    }

    #[test]
    fn answer_times_add_up_and_take_a_median() {
        assert_eq!(lat(210).total(), 625);
        let turns = vec![
            VoiceTurn::person("1", "Hi"),
            VoiceTurn::agent("2", "Hello").response(lat(210)),
            VoiceTurn::person("3", "Refund?"),
            VoiceTurn::agent("4", "Sure").response(lat(645)),
            VoiceTurn::agent("5", "Done").response(lat(300)),
        ];
        assert_eq!(p50(&turns), Some(715));
        assert_eq!(p50(&turns[..2]), Some(625));
        assert_eq!(p50(&[]), None);
        assert_eq!(exchange(&turns).len(), 2);
        assert_eq!(exchange(&turns)[0].id().as_ref(), "4");
    }

    #[test]
    fn times_read_against_the_budget() {
        assert_eq!(against(625, 800), ("175 ms under".into(), false));
        assert_eq!(against(1060, 800), ("260 ms over".into(), true));
        assert_eq!(ms(1060), "1,060 ms");
        assert_eq!(call_time(125), "02:05");
        assert_eq!(share(210, 625), "34%");
        assert_eq!(
            spoken_pause(&lat(645), 800),
            "The agent took 1,060 ms, 260 ms over; most of it in model"
        );
    }

    #[test]
    fn the_live_pause_label_stays_on_the_track() {
        assert_eq!(live_label_x(80., 200.), Some(80.));
        assert_eq!(live_label_x(10., 200.), Some(30.));
        assert_eq!(live_label_x(250., 200.), Some(200.));
        assert_eq!(live_label_x(15., 30.), Some(30.));
        // Before the track is measured it is 0 wide, and a narrow monitor
        // leaves it under 30: no room for the label.
        assert_eq!(live_label_x(0., 0.), None);
        assert_eq!(live_label_x(12., 24.), None);
    }

    /// A monitor `width` wide whose agent is thinking.
    struct Narrow(Entity<VoiceCallMonitor>, f32);

    impl Render for Narrow {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(self.1)).h(px(400.)).child(self.0.clone())
        }
    }

    /// The first frames of a thinking agent: the track is 0 wide on the
    /// first, and stays under 30 in a monitor that narrow.
    #[isonomic_ui::test]
    fn a_thinking_agent_draws_before_the_track_is_wide_enough(cx: &mut TestAppContext) {
        cx.update(isonomic_ui::init);
        for width in [0., 60., 90., 400.] {
            let (_, cx) = cx.add_window_view(|_, cx| {
                let monitor = cx.new(|cx| {
                    let mut monitor = VoiceCallMonitor::new("agent", "Agent", cx)
                        .status(VoiceStatus::Listening)
                        .turns(vec![VoiceTurn::person("1", "Hi")]);
                    monitor.set_status(VoiceStatus::Thinking, cx);
                    monitor
                });
                Narrow(monitor, width)
            });
            for _ in 0..3 {
                cx.run_until_parked();
                cx.update(|window, cx| window.draw(cx).clear(cx));
            }
        }
    }

    #[test]
    fn unsaid_words_start_after_the_spoken_ones() {
        assert_eq!(unsaid("one two  three", 2), Some(9..14));
        assert_eq!(unsaid("one two", 2), None);
        assert_eq!(unsaid("one two", 0), Some(0..7));
    }
}
