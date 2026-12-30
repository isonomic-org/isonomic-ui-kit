// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the voice call monitor.

use std::time::Duration;

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Task, Window, div, px,
};
use isonomic_ui_extra::voice_call_monitor::{
    VoiceCallMonitor, VoiceEvent, VoiceLatency, VoiceSetting, VoiceStatus, VoiceTurn,
};

/// A call about moving a train booking, played on a loop, and the same
/// call ended at phone width.
pub struct VoiceCallMonitorStory {
    live: Entity<VoiceCallMonitor>,
    done: Entity<VoiceCallMonitor>,
    last: SharedString,
    _events: Vec<Subscription>,
    _play: Task<()>,
}

const STEP: Duration = Duration::from_millis(90);

/// Who holds the floor in one stretch of the call.
#[derive(Clone, Copy)]
enum Beat {
    /// The person says turn `n`.
    Person(usize),
    /// The agent works out its answer.
    Think,
    /// The agent says turn `n`; `cut` means the person cuts in.
    Agent(usize, bool),
}

/// What each turn says, in order.
const LINES: [(&str, &str); 6] = [
    (
        "p1",
        "Hi, I need to move my train on Friday to the morning instead.",
    ),
    (
        "a1",
        "Sure. I can see the 17:40 to Leeds. There's a 08:10 and a 09:30 on Friday morning.",
    ),
    ("p2", "The 09:30, please. Is there a fee?"),
    (
        "a2",
        "No fee for this fare. I'll move you to the 09:30 and keep your seat in coach C, by the window if",
    ),
    ("p3", "Actually, an aisle seat is fine."),
    (
        "a3",
        "Done. Aisle seat 24 in coach C, 09:30 on Friday. The new ticket is in your email.",
    ),
];

/// Where the time went before each agent turn.
fn latency(n: usize) -> VoiceLatency {
    match n {
        1 => VoiceLatency {
            endpoint: 160,
            transcribe: 90,
            model: 240,
            voice: 110,
            network: 40,
        },
        3 => VoiceLatency {
            endpoint: 220,
            transcribe: 120,
            model: 560,
            voice: 150,
            network: 60,
        },
        _ => VoiceLatency {
            endpoint: 120,
            transcribe: 80,
            model: 210,
            voice: 100,
            network: 30,
        },
    }
}

/// The call, beat by beat, with each beat's length in steps.
fn script() -> Vec<(Beat, usize)> {
    vec![
        (Beat::Person(0), 30),
        (Beat::Think, latency(1).total() as usize / 90),
        (Beat::Agent(1, false), 44),
        (Beat::Person(2), 22),
        (Beat::Think, latency(3).total() as usize / 90),
        (Beat::Agent(3, true), 36),
        (Beat::Person(4), 18),
        (Beat::Think, latency(5).total() as usize / 90),
        (Beat::Agent(5, false), 40),
    ]
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// The turns once the call has reached `beat`, `step` steps into it.
fn turns_at(script: &[(Beat, usize)], beat: usize, step: usize) -> Vec<VoiceTurn> {
    let mut out = Vec::new();
    for (ix, (b, len)) in script.iter().enumerate().take(beat + 1) {
        let now = ix == beat;
        match *b {
            Beat::Person(n) => {
                let (id, text) = LINES[n];
                let mut turn = VoiceTurn::person(id, text);
                if now {
                    turn = turn.spoken(words(text) * (step + 1) / len);
                }
                out.push(turn);
            }
            Beat::Think => {}
            Beat::Agent(n, cut) => {
                let (id, text) = LINES[n];
                let mut turn = VoiceTurn::agent(id, text).response(latency(n));
                if now {
                    turn = turn.spoken(words(text) * (step + 1) / len);
                } else if cut {
                    turn = turn.interrupted(true);
                }
                out.push(turn);
            }
        }
    }
    out
}

/// Every turn, as the call ended.
fn all_turns() -> Vec<VoiceTurn> {
    let script = script();
    let last = script.len() - 1;
    let mut turns = turns_at(&script, last, script[last].1 - 1);
    if let Some(turn) = turns.last_mut() {
        *turn = turn.clone().spoken(usize::MAX);
    }
    turns
}

/// A speech-like level: syllables over a slower swell, never quite still.
fn voice(t: usize, seed: f32) -> f32 {
    let t = t as f32;
    let syllable = ((t * 1.7 + seed).sin() * 0.5 + 0.5).powf(1.6);
    let swell = (t * 0.23 + seed * 2.).sin() * 0.25 + 0.7;
    let gap = if ((t * 0.31 + seed).sin()) > 0.82 {
        0.15
    } else {
        1.
    };
    (0.12 + syllable * swell * gap).min(1.)
}

/// The levels a whole call leaves behind, for the ended card.
fn history() -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut t = 0;
    for (beat, len) in script() {
        for _ in 0..len {
            out.push(match beat {
                Beat::Person(_) => (voice(t, 0.4), 0.),
                Beat::Think => (0., 0.),
                Beat::Agent(..) => (0., voice(t, 1.3)),
            });
            t += 1;
        }
    }
    out
}

fn settings(view: VoiceCallMonitor) -> VoiceCallMonitor {
    view.settings(
        Some("Voice"),
        vec![
            VoiceSetting::new("calm", "Calm")
                .icon(AssetIcon::VolumeUp)
                .checked(true),
            VoiceSetting::new("bright", "Bright").icon(AssetIcon::VolumeUp),
        ],
    )
    .settings(
        Some("Turn taking"),
        vec![
            VoiceSetting::new("interrupt", "Let me cut in").checked(true),
            VoiceSetting::new("captions", "Show captions").checked(true),
        ],
    )
}

/// Replay the same call without wall-clock ticks. Keep enough of each
/// waveform to fit both the over-budget and final pauses in the lanes.
fn completed_call(
    mut view: VoiceCallMonitor,
    cx: &mut Context<VoiceCallMonitor>,
) -> VoiceCallMonitor {
    let script = script();
    let mut levels = history().into_iter();
    for (ix, &(beat, len)) in script.iter().enumerate() {
        let status = match beat {
            Beat::Person(_) => VoiceStatus::Listening,
            Beat::Think => VoiceStatus::Thinking,
            Beat::Agent(..) => VoiceStatus::Speaking,
        };
        view.set_turns(turns_at(&script, ix, len - 1), cx);
        view.set_status(status, cx);
        let mut bars: Vec<_> = levels.by_ref().take(len).collect();
        bars.truncate(20);
        view = view.history(bars);
    }
    view.turns(all_turns())
        .elapsed(71)
        .status(VoiceStatus::Ended)
}

impl VoiceCallMonitorStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let hold = std::env::var("QA_VOICE_PAUSES").as_deref() == Ok("1");
            let live = cx.new(|cx| {
                let view = settings(
                    VoiceCallMonitor::new("rail-2", "Ava", cx)
                        .title("Booking agent")
                        .subtitle("Rail bookings · Calm voice")
                        .person("Jonah")
                        .status(VoiceStatus::Listening)
                        .budget(800),
                );
                if hold {
                    completed_call(view, cx)
                } else {
                    view
                }
            });
            let done = cx.new(|cx| {
                let theme = cx.theme().clone();
                settings(
                    VoiceCallMonitor::new("rail-2-done", "Ava", cx)
                        .color(theme.chart_2)
                        .title("Booking agent")
                        .subtitle("Call ended")
                        .person("Jonah")
                        .turns(all_turns())
                        .history(history())
                        .elapsed(71)
                        .status(VoiceStatus::Ended),
                )
            });
            let events = [&live, &done]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, _, event: &VoiceEvent, _, cx| {
                            this.last = match event {
                                VoiceEvent::Pause(true) => "Paused the call".into(),
                                VoiceEvent::Pause(false) => "Resumed the call".into(),
                                VoiceEvent::BargeIn => "Barge in pressed".into(),
                                VoiceEvent::Setting(id) => format!("Setting {id} picked"),
                            }
                            .into();
                            cx.notify();
                        },
                    )
                })
                .collect();
            let target = live.downgrade();
            let play = cx.spawn(async move |_, cx| {
                if hold {
                    return;
                }
                let script = script();
                let (mut beat, mut step, mut t) = (0, 0, 0);
                loop {
                    cx.background_executor().timer(STEP).await;
                    let paused = target.update(cx, |view, _| view.is_paused());
                    match paused {
                        Ok(true) => continue,
                        Ok(false) => {}
                        Err(_) => break,
                    }
                    step += 1;
                    t += 1;
                    if step >= script[beat].1 {
                        step = 0;
                        beat += 1;
                    }
                    let restart = beat >= script.len();
                    if restart {
                        beat = 0;
                    }
                    let (now, _) = script[beat];
                    let alive = target.update(cx, |view, cx| {
                        let (status, levels) = match now {
                            Beat::Person(_) => (VoiceStatus::Listening, (voice(t, 0.4), 0.)),
                            Beat::Think => (VoiceStatus::Thinking, (0., 0.)),
                            Beat::Agent(..) => (VoiceStatus::Speaking, (0., voice(t, 1.3))),
                        };
                        if step == 0 {
                            view.set_turns(turns_at(&script, beat, step), cx);
                            view.set_status(status, cx);
                        } else if !matches!(now, Beat::Think) {
                            view.set_turns(turns_at(&script, beat, step), cx);
                        }
                        view.set_levels(levels.0, levels.1);
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            });
            Self {
                live,
                done,
                last: "Hover or Tab to a part of the answer time to light it.".into(),
                _events: events,
                _play: play,
            }
        })
    }
}

impl Story for VoiceCallMonitorStory {
    fn title() -> &'static str {
        "Voice call monitor"
    }

    fn description() -> &'static str {
        "Watching a live voice call: who is talking, the last exchange, and where each answer's time went against a budget."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for VoiceCallMonitorStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(40.))
            .pb(px(160.))
            .child(div().max_w(px(480.)).child(self.live.clone()))
            .child(div().max_w(px(360.)).child(self.done.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
