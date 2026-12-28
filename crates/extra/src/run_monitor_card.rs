// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run monitor card: one live run in a compact card, with its spend, current step and controls.
//!
//! The header names the run and who runs it, with what it has spent, its
//! state and a button that folds the card to the header alone. Under it the
//! step it is on now with its time, a progress line, and a footer with Pause
//! and Cancel, how many steps are done and a link to the log. Pressing the
//! current step opens the steps already finished. Pause, resume, cancel,
//! folding and the log go to the owner.

use std::rc::Rc;

use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, Tone, resting_shadow};

/// Where the run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorState {
    /// Working.
    Running,
    /// Held by someone.
    Paused,
    /// Finished.
    Done,
    /// Stopped with a problem.
    Failed,
}

impl MonitorState {
    fn tone(self) -> Tone {
        match self {
            Self::Running => Tone::Info,
            Self::Paused => Tone::Warning,
            Self::Done => Tone::Success,
            Self::Failed => Tone::Danger,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Paused => "Paused",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }
}

/// A finished step.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedStep {
    /// What it did.
    pub label: SharedString,
    /// How long it took, in seconds.
    pub secs: u32,
    /// Whether it went well.
    pub ok: bool,
}

impl FinishedStep {
    /// Create a step that went well.
    pub fn new(label: impl Into<SharedString>, secs: u32) -> Self {
        Self {
            label: label.into(),
            secs,
            ok: true,
        }
    }

    /// Mark it as having gone wrong.
    pub fn failed(mut self) -> Self {
        self.ok = false;
        self
    }
}

/// Write seconds as a clock: "42s", "3:05", "1:02:09".
pub fn clock(secs: u32) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}:{:02}", secs / 60, secs % 60),
        _ => format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60),
    }
}

/// What share of the run is done, from 0 to 1, when the step count is known.
pub fn run_share(done: usize, planned: Option<usize>, state: MonitorState) -> Option<f32> {
    if state == MonitorState::Done {
        return Some(1.);
    }
    planned
        .filter(|planned| *planned > 0)
        .map(|planned| (done as f32 / planned as f32).min(1.))
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// One run, watched.
#[derive(IntoElement)]
pub struct RunMonitorCard {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    subtitle: Option<SharedString>,
    state: MonitorState,
    current: SharedString,
    current_secs: Option<u32>,
    elapsed_secs: u32,
    spent_cents: u32,
    budget_cents: Option<u32>,
    steps: Vec<FinishedStep>,
    planned: Option<usize>,
    folded: bool,
    on_fold: Option<Handler>,
    on_pause: Option<Handler>,
    on_stop: Option<Handler>,
    on_log: Option<Handler>,
}

impl RunMonitorCard {
    /// Create a card for a running run.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            subtitle: None,
            state: MonitorState::Running,
            current: SharedString::default(),
            current_secs: None,
            elapsed_secs: 0,
            spent_cents: 0,
            budget_cents: None,
            steps: Vec::new(),
            planned: None,
            folded: false,
            on_fold: None,
            on_pause: None,
            on_stop: None,
            on_log: None,
        }
    }

    /// A quiet line under the title, such as who runs it and where.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Set where the run is and what it's doing now.
    pub fn state(mut self, state: MonitorState, current: impl Into<SharedString>) -> Self {
        self.state = state;
        self.current = current.into();
        self
    }

    /// How long the current step has run, in seconds. The whole run's time by default.
    pub fn step_time(mut self, secs: u32) -> Self {
        self.current_secs = Some(secs);
        self
    }

    /// Set the time taken and the spend, in seconds and cents.
    pub fn usage(mut self, elapsed_secs: u32, spent_cents: u32) -> Self {
        self.elapsed_secs = elapsed_secs;
        self.spent_cents = spent_cents;
        self
    }

    /// Set a spending budget, in cents.
    pub fn budget(mut self, cents: u32) -> Self {
        self.budget_cents = Some(cents);
        self
    }

    /// Set the finished steps and, if known, how many are planned in all.
    pub fn steps(mut self, steps: Vec<FinishedStep>, planned: Option<usize>) -> Self {
        self.steps = steps;
        self.planned = planned;
        self
    }

    /// Fold the card to its header.
    pub fn folded(mut self, folded: bool) -> Self {
        self.folded = folded;
        self
    }

    /// Run when the card is folded or unfolded.
    pub fn on_fold(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_fold = Some(Rc::new(handler));
        self
    }

    /// Run when pause or resume is clicked.
    pub fn on_pause(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    /// Run when Cancel is clicked.
    pub fn on_stop(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(handler));
        self
    }

    /// Run when Log is clicked. Without it there is no Log link.
    pub fn on_log(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_log = Some(Rc::new(handler));
        self
    }
}

impl Styled for RunMonitorCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Spend in dollars: three places under a dollar, two above.
fn money(cents: u32) -> String {
    if cents < 100 {
        format!("${:.3}", cents as f32 / 100.)
    } else {
        format!("${}.{:02}", cents / 100, cents % 100)
    }
}

/// The two-letter mark for a run's tile, from its title.
fn initials(title: &str) -> String {
    title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

impl RenderOnce for RunMonitorCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open_steps = window.use_keyed_state((self.id.clone(), "steps-open"), cx, |_, _| false);
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let tone = self.state.tone();
        let tone_color = tone.color(cx);
        let danger = Tone::Danger.color(cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let live = matches!(self.state, MonitorState::Running | MonitorState::Paused);
        let share = run_share(self.steps.len(), self.planned, self.state);
        let over_budget = self.budget_cents.is_some_and(|b| self.spent_cents > b);
        let steps_open = *open_steps.read(cx);

        let fold = {
            let on_fold = self.on_fold.clone();
            Button::new(child_id("fold".into()))
                .ghost()
                .xsmall()
                .icon(IconName::ChevronsUpDown)
                .accessibility_label(if self.folded {
                    "Open the run card"
                } else {
                    "Fold the run card"
                })
                .on_click(move |_, window, cx| {
                    if let Some(handler) = &on_fold {
                        handler(window, cx);
                    }
                })
        };
        let header = h_flex()
            .gap_2p5()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(28.))
                    .rounded(corner::md(cx))
                    .bg(chip)
                    .text_caption()
                    .font_medium()
                    .child(initials(&self.title)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().font_medium().child(self.title.clone()))
                    .children(
                        self.subtitle
                            .clone()
                            .map(|s| div().truncate().text_caption().text_color(quiet).child(s)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(if over_budget { danger } else { ink })
                    .child(money(self.spent_cents)),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .px_1p5()
                    .rounded(corner::sm(cx))
                    .bg(tone.tint(cx))
                    .text_caption()
                    .text_color(tone_color)
                    .child(div().size(px(6.)).rounded(corner::hair(cx)).bg(tone_color))
                    .child(self.state.word()),
            )
            .child(fold);

        let progress = div()
            .h(px(4.))
            .w_full()
            .rounded_full_style(cx)
            .bg(chip)
            .child(
                div()
                    .h_full()
                    .rounded_full_style(cx)
                    .w(relative(share.unwrap_or(0.)))
                    .bg(match self.state {
                        MonitorState::Failed => danger,
                        MonitorState::Done => tone_color,
                        _ => ink.opacity(0.35),
                    }),
            );

        let body = (!self.folded).then(|| {
            let current_icon = match self.state {
                MonitorState::Running => IconName::LoaderCircle,
                MonitorState::Paused => IconName::Pause,
                MonitorState::Done => IconName::CircleCheck,
                MonitorState::Failed => IconName::CircleX,
            };
            let toggle = open_steps.clone();
            let current = h_flex()
                .id(child_id("current".into()))
                .gap_2()
                .h(px(36.))
                .px_2p5()
                .rounded(radius)
                .bg(chip)
                .cursor_pointer()
                .press_tint_on(chip, cx)
                .key_stop(cx)
                .role(Role::Button)
                .aria_label(format!(
                    "{}: {}. {} the finished steps",
                    self.state.word(),
                    self.current,
                    if steps_open { "Hide" } else { "Show" }
                ))
                .aria_expanded(steps_open)
                .on_click(move |_, _, cx| {
                    toggle.update(cx, |open, cx| {
                        *open = !*open;
                        cx.notify();
                    })
                })
                .child(Icon::new(current_icon).small().flex_none().text_color(
                    if self.state == MonitorState::Failed {
                        danger
                    } else {
                        quiet
                    },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(self.current.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(quiet)
                        .child(clock_short(self.current_secs.unwrap_or(self.elapsed_secs))),
                );
            let finished =
                steps_open.then(|| {
                    v_flex()
                        .gap_1()
                        .px_1()
                        .when(self.steps.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child("No steps finished yet"),
                            )
                        })
                        .children(self.steps.iter().rev().map(|step| {
                            h_flex()
                                .gap_2()
                                .text_caption()
                                .child(
                                    Icon::new(if step.ok {
                                        IconName::Check
                                    } else {
                                        IconName::Close
                                    })
                                    .xsmall()
                                    .text_color(if step.ok { quiet } else { danger }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(step.label.clone()),
                                )
                                .child(div().text_color(quiet).child(clock(step.secs)))
                        }))
                });
            let control = |id: &'static str,
                           icon: IconName,
                           label: &'static str,
                           name: String,
                           handler: Option<Handler>| {
                div()
                    .id(child_id(id.into()))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(26.))
                    .px_2()
                    .rounded(corner::md(cx))
                    .bg(chip)
                    .cursor_pointer()
                    .press_tint_on(chip, cx)
                    .key_stop(cx)
                    .role(Role::Button)
                    .aria_label(name)
                    .on_click(move |_, window, cx| {
                        if let Some(handler) = &handler {
                            handler(window, cx);
                        }
                    })
                    .child(Icon::new(icon).xsmall().text_color(quiet))
                    .child(label)
            };
            let paused = self.state == MonitorState::Paused;
            let count = match self.planned {
                Some(planned) => format!("{}/{planned}", self.steps.len()),
                None => format!("{} done", self.steps.len()),
            };
            let log = self.on_log.clone().map(|handler| {
                div()
                    .id(child_id("log".into()))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(26.))
                    .px_1p5()
                    .rounded(corner::md(cx))
                    .cursor_pointer()
                    .press_tint(cx)
                    .key_stop(cx)
                    .role(Role::Link)
                    .aria_label("Open the run's log")
                    .on_click(move |_, window, cx| handler(window, cx))
                    .child("Log")
                    .child(Icon::new(IconName::ExternalLink).xsmall().text_color(quiet))
            });
            let footer = h_flex()
                .gap_1p5()
                .when(live, |this| {
                    this.child(control(
                        "pause",
                        if paused {
                            IconName::Play
                        } else {
                            IconName::Pause
                        },
                        if paused { "Resume" } else { "Pause" },
                        format!("{} {}", if paused { "Resume" } else { "Pause" }, self.title),
                        self.on_pause.clone(),
                    ))
                    .child(control(
                        "cancel",
                        IconName::Close,
                        "Cancel",
                        format!("Cancel {}", self.title),
                        self.on_stop.clone(),
                    ))
                })
                .when(!live, |this| {
                    this.child(div().text_caption().text_color(quiet).child(format!(
                        "{} in {}",
                        self.state.word(),
                        clock(self.elapsed_secs)
                    )))
                })
                .child(div().flex_1())
                .child(div().text_caption().text_color(quiet).child(count))
                .children(log);
            v_flex()
                .gap_2p5()
                .child(current)
                .children(finished)
                .child(progress)
                .child(footer)
        });

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(360.))
            .gap_2p5()
            .p_3()
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .line_height(relative(1.35))
            .shadow(resting_shadow(cx))
            .child(header)
            .when(self.folded, |this| {
                this.child(
                    div()
                        .h(px(3.))
                        .w_full()
                        .rounded_full_style(cx)
                        .bg(chip)
                        .child(
                            div()
                                .h_full()
                                .rounded_full_style(cx)
                                .w(relative(share.unwrap_or(0.)))
                                .bg(ink.opacity(0.35)),
                        ),
                )
            })
            .children(body)
            .refine_style(&self.style)
    }
}

/// The current step's time as a stopwatch: "0:01", "3:05".
fn clock_short(secs: u32) -> String {
    if secs >= 3600 {
        clock(secs)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_read_naturally() {
        assert_eq!(clock(42), "42s");
        assert_eq!(clock(185), "3:05");
        assert_eq!(clock(3729), "1:02:09");
    }

    #[test]
    fn share_is_known_only_with_a_plan() {
        assert_eq!(run_share(3, Some(6), MonitorState::Running), Some(0.5));
        assert_eq!(run_share(3, None, MonitorState::Running), None);
        assert_eq!(run_share(3, None, MonitorState::Done), Some(1.));
        assert_eq!(run_share(9, Some(6), MonitorState::Running), Some(1.));
    }

    #[test]
    fn small_spends_keep_three_places_and_tiles_take_initials() {
        assert_eq!(money(8), "$0.080");
        assert_eq!(money(1_250), "$12.50");
        assert_eq!(clock_short(1), "0:01");
        assert_eq!(initials("Reconcile March"), "RM");
    }
}
