// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run control composer: the chat composer for a running assistant, with a queue, Chat/Act, permissions, context and stop.
//!
//! Above the field, the exchange so far: the person's message as a bubble,
//! then the assistant's name, what it is doing and its reply as it writes,
//! with "Esc to stop" while it runs. Queued messages sit in a bar over the
//! field, the first marked Next, each with a button to take it back. While
//! a run is going Enter queues a message for the next step, and the round
//! button cuts in with it now; with nothing written the round button stops
//! the run. Under the field, a Chat/Act switch, a menu for when to ask
//! first, and a ring for how much of the context is used. The composer
//! holds only the text being written and its own menu; everything else
//! comes from its owner.

use std::f32::consts::{FRAC_PI_2, TAU};

use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex, look,
    input::{InputEvent, Textarea, TextareaState},
    v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Bounds, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, canvas, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, Tone, resting_shadow, wire_stroke};

/// Where the run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunPhase {
    /// Nothing running.
    Idle,
    /// Working.
    Running,
    /// Held.
    Paused,
    /// Stopped with a problem.
    Failed,
    /// Finished.
    Done,
}

impl RunPhase {
    fn word(self) -> &'static str {
        match self {
            Self::Idle => "Ready",
            Self::Running => "Writing",
            Self::Paused => "Paused",
            Self::Failed => "Stopped",
            Self::Done => "Done",
        }
    }

    fn live(self) -> bool {
        matches!(self, Self::Running | Self::Paused)
    }
}

/// Whether the assistant only talks or also acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposerMode {
    /// Answers only.
    Chat,
    /// Uses its tools.
    Act,
}

/// When the assistant stops to ask before a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskLevel {
    /// Before every step that changes something.
    AskFirst,
    /// Only before risky steps.
    AskWhenRisky,
    /// Never.
    RunFreely,
}

impl AskLevel {
    const ALL: [Self; 3] = [Self::AskFirst, Self::AskWhenRisky, Self::RunFreely];

    fn label(self) -> &'static str {
        match self {
            Self::AskFirst => "Ask first",
            Self::AskWhenRisky => "Ask when risky",
            Self::RunFreely => "Run freely",
        }
    }
}

/// What the composer reports.
#[derive(Debug, Clone, PartialEq)]
pub enum RunControlEvent {
    /// Send this now, interrupting the current step.
    Steer(SharedString),
    /// Send this after the current step.
    Queue(SharedString),
    /// Take a queued message back, by its id.
    Unqueue(SharedString),
    /// Stop the run.
    Stop,
    /// Hold the run.
    Pause,
    /// Carry on.
    Resume,
    /// Run the failed step again.
    Retry,
    /// Switch between chatting and acting.
    Mode(ComposerMode),
    /// Change when it asks first.
    Ask(AskLevel),
}

/// Which buttons a phase offers, in order.
pub fn controls_for(phase: RunPhase) -> &'static [RunControlEvent] {
    match phase {
        RunPhase::Running => &[RunControlEvent::Pause, RunControlEvent::Stop],
        RunPhase::Paused => &[RunControlEvent::Resume, RunControlEvent::Stop],
        RunPhase::Failed => &[RunControlEvent::Retry],
        RunPhase::Idle | RunPhase::Done => &[],
    }
}

/// The exchange shown above the field.
#[derive(Clone)]
struct Exchange {
    prompt: SharedString,
    agent: SharedString,
    reply: SharedString,
}

/// A composer for steering a run.
pub struct RunControlComposer {
    field: Entity<TextareaState>,
    phase: RunPhase,
    status: SharedString,
    queued: Vec<(SharedString, SharedString)>,
    exchange: Option<Exchange>,
    mode: ComposerMode,
    ask: AskLevel,
    context: Option<f32>,
    menu_open: bool,
    controls_focus: FocusHandle,
    _field_events: Subscription,
}

impl EventEmitter<RunControlEvent> for RunControlComposer {}

impl Focusable for RunControlComposer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl RunControlComposer {
    /// Create a composer.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx)
                .auto_grow(1, 6)
                .placeholder("Steer the assistant, or queue what's next\u{2026}");
            field.set_submit_on_enter(true, cx);
            field
        });
        let field_events =
            cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => this.send(false, window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            });
        Self {
            field,
            phase: RunPhase::Idle,
            status: SharedString::default(),
            queued: Vec::new(),
            exchange: None,
            mode: ComposerMode::Act,
            ask: AskLevel::AskFirst,
            context: None,
            menu_open: false,
            controls_focus: cx.focus_handle(),
            _field_events: field_events,
        }
    }

    /// Set where the run is and a line about what it's doing.
    pub fn set_phase(
        &mut self,
        phase: RunPhase,
        status: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.phase = phase;
        self.status = status.into();
        cx.notify();
    }

    /// Show these queued messages, each as id and text.
    pub fn set_queued(
        &mut self,
        queued: Vec<(SharedString, SharedString)>,
        cx: &mut Context<Self>,
    ) {
        self.queued = queued;
        cx.notify();
    }

    /// Show the exchange so far: the person's message, the assistant's name
    /// and its reply as written so far.
    pub fn set_exchange(
        &mut self,
        prompt: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        reply: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.exchange = Some(Exchange {
            prompt: prompt.into(),
            agent: agent.into(),
            reply: reply.into(),
        });
        cx.notify();
    }

    /// Set the Chat/Act switch and when it asks first.
    pub fn set_mode(&mut self, mode: ComposerMode, ask: AskLevel, cx: &mut Context<Self>) {
        self.mode = mode;
        self.ask = ask;
        cx.notify();
    }

    /// Set how much of the context window is used, from 0 to 1.
    pub fn set_context(&mut self, share: f32, cx: &mut Context<Self>) {
        self.context = Some(share.clamp(0., 1.));
        cx.notify();
    }

    fn send(&mut self, now: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value();
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        cx.emit(if now || !self.phase.live() {
            RunControlEvent::Steer(text.into())
        } else {
            RunControlEvent::Queue(text.into())
        });
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
        cx.notify();
    }
}

/// A thin ring for how much of the context is used.
fn context_ring(
    share: f32,
    track: isonomic_ui::Hsla,
    color: isonomic_ui::Hsla,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let r = (f32::from(bounds.size.width.min(bounds.size.height)) - 2.) / 2.;
            let (x, y) = (f32::from(bounds.center().x), f32::from(bounds.center().y));
            let arc = |share: f32| -> Vec<(f32, f32)> {
                let steps = ((share * 48.).ceil() as usize).max(2);
                (0..=steps)
                    .map(|s| {
                        let a = share * TAU * s as f32 / steps as f32 - FRAC_PI_2;
                        (x + r * a.cos(), y + r * a.sin())
                    })
                    .collect()
            };
            wire_stroke(&arc(1.), 1.75, track, window);
            if share > 0. {
                wire_stroke(&arc(share), 1.75, color, window);
            }
        },
    )
    .size(px(14.))
}

impl Render for RunControlComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let primary = theme.primary;
        let on_primary = theme.primary_foreground;
        let danger = Tone::Danger.color(cx);
        let phase = self.phase;
        let live = phase.live();
        let has_text = !self.field.read(cx).value().trim().is_empty();
        let id = |name: &str| ElementId::Name(format!("run-composer-{name}").into());

        // Pause shows whenever the keyboard is in the composer or on the
        // controls, not only under the pointer.
        let focus_inside = self.controls_focus.contains_focused(window, cx)
            || self.field.focus_handle(cx).contains_focused(window, cx);

        // The exchange so far.
        let exchange = self.exchange.clone().map(|ex| {
            let controls: Vec<_> = controls_for(phase)
                .iter()
                .filter(|event| **event != RunControlEvent::Stop)
                .map(|event| {
                    let (icon, label) = match event {
                        RunControlEvent::Pause => (IconName::Pause, "Pause"),
                        RunControlEvent::Resume => (IconName::Play, "Resume"),
                        _ => (IconName::RefreshCw, "Retry"),
                    };
                    let event = event.clone();
                    Button::new(id(&format!("phase-{label}")))
                        .xsmall()
                        .ghost()
                        .icon(icon)
                        .label(label)
                        .accessibility_label(format!("{label} the run"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
                })
                .collect();
            v_flex()
                .gap_3()
                .px_4()
                .pt_4()
                .pb_2()
                .child(
                    h_flex().justify_end().child(
                        div()
                            .max_w(relative(0.8))
                            .px_3()
                            .py_2()
                            .rounded(radius_lg)
                            .bg(chip)
                            .line_height(relative(1.45))
                            .child(ex.prompt),
                    ),
                )
                .child(
                    v_flex()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .group("run-composer-head")
                                .gap_2()
                                .child(
                                    Icon::new(IconName::LayoutDashboard)
                                        .small()
                                        .text_color(quiet),
                                )
                                .child(div().font_medium().child(ex.agent))
                                .child(
                                    div()
                                        .text_color(if phase == RunPhase::Failed {
                                            danger
                                        } else {
                                            quiet
                                        })
                                        .child(if self.status.is_empty() {
                                            phase.word().to_string()
                                        } else {
                                            format!("{} \u{b7} {}", phase.word(), self.status)
                                        }),
                                )
                                .child(div().flex_1())
                                // Pause stays out of sight while the run goes,
                                // until the header is pointed at or the
                                // composer has focus.
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .track_focus(&self.controls_focus)
                                        .when(phase == RunPhase::Running && !focus_inside, |this| {
                                            this.opacity(0.)
                                                .group_hover("run-composer-head", |this| {
                                                    this.opacity(1.)
                                                })
                                        })
                                        .children(controls),
                                ),
                        )
                        .child(
                            h_flex()
                                .pl(px(24.))
                                .items_center()
                                .gap_1()
                                .child(div().line_height(relative(1.5)).child(ex.reply))
                                .when(phase == RunPhase::Running, |this| {
                                    this.child(
                                        div()
                                            .w(px(7.))
                                            .h(px(15.))
                                            .rounded(corner::xs(cx))
                                            .bg(quiet.opacity(0.5)),
                                    )
                                }),
                        ),
                )
                .when(phase == RunPhase::Running, |this| {
                    this.child(
                        h_flex()
                            .pl(px(24.))
                            .pt_6()
                            .gap_1p5()
                            .text_body()
                            .text_color(quiet)
                            .child(
                                div()
                                    .px_1()
                                    .rounded(corner::sm(cx))
                                    .border_1()
                                    .border_color(line)
                                    .child("Esc"),
                            )
                            .child("to stop"),
                    )
                })
        });

        // The queue bar.
        let queue = (!self.queued.is_empty()).then(|| {
            v_flex().mx_1().rounded_t(radius_lg).bg(chip).children(
                self.queued.iter().enumerate().map(|(ix, (qid, text))| {
                    let qid = qid.clone();
                    h_flex()
                        .gap_2()
                        .h(px(36.))
                        .px_3()
                        .when(ix > 0, |this| this.border_t_1().border_color(line))
                        .child(Icon::new(IconName::Menu).xsmall().text_color(quiet))
                        .child(div().flex_1().min_w_0().truncate().child(text.clone()))
                        .child(div().text_body().text_color(quiet).child(if ix == 0 {
                            "Next"
                        } else {
                            "Later"
                        }))
                        .child(
                            Button::new(id(&format!("unqueue-{qid}")))
                                .xsmall()
                                .ghost()
                                .icon(IconName::Close)
                                .accessibility_label(format!("Take back: {text}"))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(RunControlEvent::Unqueue(qid.clone()))
                                })),
                        )
                }),
            )
        });

        // The Chat/Act switch.
        let mode = self.mode;
        let segment = |m: ComposerMode, label: &'static str, cx: &mut Context<Self>| {
            let on = mode == m;
            div()
                .id(id(&format!("mode-{label}")))
                .flex()
                .items_center()
                .h(px(24.))
                .px_2p5()
                .rounded(corner::sm(cx))
                .cursor_pointer()
                .role(Role::RadioButton)
                .aria_label(label)
                .aria_selected(on)
                .key_stop(cx)
                .map(|this| {
                    if on {
                        this.bg(fill)
                            .press_tint_on(fill, cx)
                            .shadow(resting_shadow(cx))
                            .text_color(ink)
                    } else {
                        this.press_tint(cx).text_color(quiet)
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.mode != m {
                        this.mode = m;
                        cx.emit(RunControlEvent::Mode(m));
                        cx.notify();
                    }
                }))
                .child(label)
        };
        let switch = h_flex()
            .id(id("mode"))
            .aria_label("Chat or act")
            .p_0p5()
            .gap_0p5()
            .rounded(radius)
            .bg(chip)
            .role(Role::RadioGroup)
            .child(segment(ComposerMode::Chat, "Chat", cx))
            .child(segment(ComposerMode::Act, "Act", cx));

        // When to ask first: a button and its menu.
        let ask = self.ask;
        let menu_open = self.menu_open;
        let ask_button = div()
            .id(id("ask"))
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(26.))
            .px_2()
            .rounded(corner::md(cx))
            .cursor_pointer()
            .press_tint(cx)
            .key_stop(cx)
            .role(Role::Button)
            .aria_label(format!("When to ask first: {}", ask.label()))
            .aria_expanded(menu_open)
            .text_color(quiet)
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu_open = !this.menu_open;
                cx.notify();
            }))
            .child(Icon::new(isonomic_ui::assets::IconName::ShieldAlert).xsmall())
            .child(ask.label())
            .child(Icon::new(IconName::ChevronDown).xsmall());
        let menu = menu_open.then(|| {
            v_flex()
                .id(id("ask-menu"))
                .absolute()
                .bottom(px(32.))
                .left_0()
                .w(px(180.))
                .p_1()
                .popover_style(cx)
                .role(Role::Menu)
                .aria_label("When to ask first")
                .children(AskLevel::ALL.into_iter().map(|level| {
                    let on = level == ask;
                    div()
                        .id(id(&format!("ask-{}", level.label())))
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
                        .aria_label(level.label())
                        .aria_selected(on)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.menu_open = false;
                            if this.ask != level {
                                this.ask = level;
                                cx.emit(RunControlEvent::Ask(level));
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(14.))
                                .when(on, |this| this.child(Icon::new(IconName::Check).xsmall())),
                        )
                        .child(level.label())
                }))
        });

        let context = self.context.map(|share| {
            h_flex()
                .gap_1p5()
                .text_color(quiet)
                .child(context_ring(
                    share,
                    line,
                    if share > 0.85 { danger } else { quiet },
                ))
                .child(format!("{}%", (share * 100.).round()))
        });

        // The round button: steer now with text, stop while live, send otherwise.
        let (round_icon, round_name) = if has_text {
            (IconName::ArrowUp, if live { "Steer now" } else { "Send" })
        } else if live {
            (IconName::Square, "Stop the run")
        } else {
            (IconName::ArrowUp, "Send")
        };
        let round_enabled = has_text || live;
        let round = div()
            .id(id("round"))
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.))
            .rounded_full_style(cx)
            .bg(if round_enabled { primary } else { chip })
            .text_color(if round_enabled { on_primary } else { quiet })
            .when(round_enabled, |this| {
                this.cursor_pointer().press_tint_on(primary, cx)
            })
            .key_stop(cx)
            .role(Role::Button)
            .aria_label(round_name)
            .on_click(cx.listener(move |this, _, window, cx| {
                if has_text {
                    this.send(true, window, cx);
                } else if live {
                    cx.emit(RunControlEvent::Stop);
                }
            }))
            .child(if round_icon == IconName::Square {
                div()
                    .size(px(9.))
                    .rounded(corner::xs(cx))
                    .bg(on_primary)
                    .into_any_element()
            } else {
                Icon::new(round_icon).small().into_any_element()
            });

        let field_box = v_flex()
            .mx_1()
            .mb_1()
            .rounded(radius_lg)
            .border_1()
            .border_color(look::ink::hairline(cx))
            .bg(fill)
            .when(queue.is_none(), |this| this.mt_1())
            .child(
                div().px_3().pt_2p5().child(
                    Textarea::new(&self.field)
                        .appearance(false)
                        .text_body_large()
                        .aria_label("Message for the run"),
                ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .px_2()
                    .pb_2()
                    .pt_1()
                    .child(switch)
                    .child(div().relative().child(ask_button).children(menu))
                    .child(div().flex_1())
                    .children(context)
                    .child(round),
            );

        v_flex()
            .id("run-control-composer")
            .w_full()
            .max_w(px(560.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body_large()
            .shadow(resting_shadow(cx))
            .on_key_down(
                cx.listener(move |this, event: &isonomic_ui::KeyDownEvent, _, cx| {
                    if event.keystroke.key != "escape" {
                        return;
                    }
                    if this.menu_open {
                        this.menu_open = false;
                        cx.notify();
                        cx.stop_propagation();
                    } else if this.phase == RunPhase::Running {
                        cx.emit(RunControlEvent::Stop);
                        cx.stop_propagation();
                    }
                }),
            )
            .children(exchange)
            .children(queue)
            .child(field_box)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_phase_offers_its_controls() {
        assert_eq!(
            controls_for(RunPhase::Running),
            &[RunControlEvent::Pause, RunControlEvent::Stop]
        );
        assert_eq!(controls_for(RunPhase::Failed), &[RunControlEvent::Retry]);
        assert!(controls_for(RunPhase::Done).is_empty());
    }
}
