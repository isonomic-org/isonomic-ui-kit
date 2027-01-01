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

/// An item in the settings menu.
#[derive(Debug, Clone)]
pub struct VoiceSetting {
    id: SharedString,
    label: SharedString,
    icon: Option<AssetIcon>,
    checked: Option<bool>,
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
    focus: FocusHandle,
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
    open_pause: Option<FocusHandle>,
    focus: FocusHandle,
    pause_button: FocusHandle,
    part_focus: Vec<FocusHandle>,
    rendered_details: Vec<FocusHandle>,
    width: Rc<std::cell::Cell<f32>>,
    _tick: Task<()>,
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
        .text_color(crate::common::readable(fg, bg, cx))
        .text_caption()
        .font_weight(FontWeight::MEDIUM)
        .child(word.into())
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

mod render;
mod render_lanes;
mod render_panel;
mod state;

#[cfg(test)]
mod tests;
