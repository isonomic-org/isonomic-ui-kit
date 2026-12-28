// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run status bar: one bar above the composer that says what the run is doing or how it ended, with the things to do about it.
//!
//! There are seven states. A run that is working, a run the person stopped,
//! a run that was cut short and can be continued, a run that failed, a
//! connection that is being restored, a chat that is closed, and a run that
//! finished. The bar owns no state: its owner picks the state, may change the
//! words, passes the buttons to show and is told when one is pressed. A
//! screen reader hears the bar as a status, and each button is an ordinary
//! button.
//!
//! Every state has the same quiet fill and edge except a failure, which is
//! pale red with red words.
//!
//! While it works, the bar can say which step the run is on ("Step 3 of 7"),
//! turn through a list of details on its second line, fading each one in,
//! count its own time from a start the owner gives, and offer Stop.
//!
//! [`AgentStatusLine`] is the compact card form for one agent at work: the
//! last few finished steps above, then three pulsing dots (or a mark once
//! it ends), the current step rolling up into place, a detail line sliding
//! in as it changes, the elapsed time and Stop.

pub use agent_line::{AgentLineState, AgentStatusLine, FinishedStep};

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    spinner::Spinner,
    v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Task, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::Tone;

/// What the bar is saying.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RunStatus {
    /// The run is working. Shown with a spinner and, when the owner gives
    /// it, the time it has taken so far.
    Running,
    /// The person stopped the run.
    Stopped,
    /// The run ended before it was finished, such as at a length limit. It
    /// can be continued.
    CutShort,
    /// The run failed. It can be tried again. This is the one state drawn
    /// in red.
    Failed,
    /// The connection dropped and is being restored. Nothing to do but wait.
    Reconnecting,
    /// The chat is closed and takes no more messages.
    Closed,
    /// The run finished.
    Done,
}

impl RunStatus {
    /// Every state, in the order above.
    pub const ALL: [RunStatus; 7] = [
        RunStatus::Running,
        RunStatus::Stopped,
        RunStatus::CutShort,
        RunStatus::Failed,
        RunStatus::Reconnecting,
        RunStatus::Closed,
        RunStatus::Done,
    ];

    /// The words shown when the owner gives none.
    pub fn default_message(self) -> &'static str {
        match self {
            Self::Running => "Working",
            Self::Stopped => "You stopped this response",
            Self::CutShort => "The answer was cut short.",
            Self::Failed => "Something went wrong.",
            Self::Reconnecting => "Reconnecting\u{2026}",
            Self::Closed => "This chat is closed.",
            Self::Done => "Done",
        }
    }

    /// The label of the one button [`RunStatusBar::on_action`] adds, for the
    /// states that have one.
    pub fn default_action(self) -> Option<&'static str> {
        match self {
            Self::CutShort => Some("Continue"),
            Self::Failed => Some("Try again"),
            Self::Running | Self::Stopped | Self::Reconnecting | Self::Closed | Self::Done => None,
        }
    }

    /// The meaning the state carries. Only a failure is coloured by it; the
    /// others share one quiet look.
    pub fn tone(self) -> Tone {
        match self {
            Self::Stopped | Self::Closed => Tone::Neutral,
            Self::CutShort => Tone::Warning,
            Self::Failed => Tone::Danger,
            Self::Running | Self::Reconnecting => Tone::Info,
            Self::Done => Tone::Success,
        }
    }

    /// The state's icon. The two states that are waiting on something show a
    /// spinner instead.
    /// A stopped run shows a filled stop mark, so it never reads as an
    /// empty checkbox.
    fn icon(self) -> Option<CatalogIcon> {
        match self {
            Self::Running | Self::Reconnecting => None,
            Self::Stopped => Some(CatalogIcon::StopFilledAlt),
            Self::CutShort => Some(IconName::TriangleAlert.into()),
            Self::Failed => Some(IconName::CircleAlert.into()),
            Self::Closed => Some(IconName::Info.into()),
            Self::Done => Some(IconName::CircleCheck.into()),
        }
    }
}

/// How long a run has taken, as minutes and seconds: "0:14", "12:05".
pub fn elapsed_words(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The step a run is on, as the bar shows it: "3/7", or "Step 3" with no
/// total.
fn step_badge(step: usize, of: Option<usize>) -> String {
    match of {
        Some(of) => format!("{step}/{of}"),
        None => format!("Step {step}"),
    }
}

/// The step in words for a screen reader: "Step 3 of 7".
fn step_words(step: usize, of: Option<usize>) -> String {
    match of {
        Some(of) => format!("Step {step} of {of}"),
        None => format!("Step {step}"),
    }
}

/// Which of `count` rotating details shows after `elapsed`, each one held
/// for `every`.
fn rotation_index(elapsed: Duration, every: Duration, count: usize) -> usize {
    if count == 0 || every.is_zero() {
        return 0;
    }
    (elapsed.as_millis() / every.as_millis()) as usize % count
}

/// The bar's own clock, which ticks while it counts time or turns details.
struct Clock {
    started: Instant,
    _ticker: Option<Task<()>>,
}

/// What a screen reader hears for the bar, such as "Something went wrong.
/// The model ran out of memory."
fn spoken(message: &str, detail: Option<&str>) -> String {
    match detail {
        Some(detail) if !detail.is_empty() => format!("{message} {detail}"),
        _ => message.to_string(),
    }
}

/// How a button in the bar looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RunStatusButtonStyle {
    /// The surface colour with a grey edge. For most buttons.
    #[default]
    Secondary,
    /// The ink colour. For the one button that carries on, such as Resume.
    Primary,
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ActionHandler = Rc<dyn Fn(&RunStatus, &mut Window, &mut App)>;

/// One button in the bar: Steer, Stop, Dismiss, Retry, Resume and the like.
#[derive(Clone)]
pub struct RunStatusButton {
    label: SharedString,
    style: RunStatusButtonStyle,
    busy: bool,
    on_click: Option<ClickHandler>,
}

impl RunStatusButton {
    /// Create a secondary button with a label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            style: RunStatusButtonStyle::Secondary,
            busy: false,
            on_click: None,
        }
    }

    /// Make it the primary button.
    pub fn primary(mut self) -> Self {
        self.style = RunStatusButtonStyle::Primary;
        self
    }

    /// Set how it looks.
    pub fn style(mut self, style: RunStatusButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Show it as working, and stop it being pressed again.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Hear when it is pressed.
    pub fn on_click(
        mut self,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }
}

/// The bar above the composer that says what the run is doing or how it ended.
#[derive(IntoElement)]
pub struct RunStatusBar {
    id: ElementId,
    style: StyleRefinement,
    status: RunStatus,
    message: Option<SharedString>,
    detail: Option<SharedString>,
    elapsed: Option<Duration>,
    buttons: Vec<RunStatusButton>,
    action_label: Option<SharedString>,
    action_busy: bool,
    on_action: Option<ActionHandler>,
    step: Option<(usize, Option<usize>)>,
    details: Vec<SharedString>,
    detail_every: Duration,
    since: Option<Instant>,
    on_stop: Option<ClickHandler>,
}

impl RunStatusBar {
    /// Create a bar in one state.
    pub fn new(id: impl Into<ElementId>, status: RunStatus) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            status,
            message: None,
            detail: None,
            elapsed: None,
            buttons: Vec::new(),
            action_label: None,
            action_busy: false,
            on_action: None,
            step: None,
            details: Vec::new(),
            detail_every: Duration::from_millis(2400),
            since: None,
            on_stop: None,
        }
    }

    /// Say which step the run is on, counted from 1, and of how many when
    /// that is known. It shows as "3/7" before the message, which can name
    /// the step, such as "Reading the ledger".
    pub fn step(mut self, step: usize, of: Option<usize>) -> Self {
        self.step = Some((step.max(1), of));
        self
    }

    /// While it works, turn through these details on the second line, one
    /// at a time, each fading in. They take the place of
    /// [`Self::detail`] while the run is working.
    pub fn rotating_details(
        mut self,
        details: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.details = details.into_iter().map(Into::into).collect();
        self
    }

    /// How long each rotating detail stays. 2.4 seconds by default.
    pub fn detail_every(mut self, every: Duration) -> Self {
        self.detail_every = every.max(Duration::from_millis(200));
        self
    }

    /// Count the time from this start by itself while it works, instead of
    /// being passed it with [`Self::elapsed`] on each draw.
    pub fn since(mut self, started: Instant) -> Self {
        self.since = Some(started);
        self
    }

    /// While it works, add a Stop button at the end of the bar.
    pub fn on_stop(
        mut self,
        on_stop: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_stop = Some(Rc::new(on_stop));
        self
    }

    /// Say it in other words than the state's own.
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Add a quieter second line, such as the reason a run failed. There is
    /// none unless this is called.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Say how long the run has taken. It follows the message after a dot:
    /// "Working · 0:14". The owner keeps the clock and passes the time on
    /// each draw.
    pub fn elapsed(mut self, elapsed: Duration) -> Self {
        self.elapsed = Some(elapsed);
        self
    }

    /// Add a button. Buttons show in the order they are added, at the end of
    /// the bar.
    pub fn button(mut self, button: RunStatusButton) -> Self {
        self.buttons.push(button);
        self
    }

    /// Add several buttons.
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = RunStatusButton>) -> Self {
        self.buttons.extend(buttons);
        self
    }

    /// Name the one button [`Self::on_action`] adds in other words than the
    /// state's own. Giving a label also gives that button to a state that
    /// has none of its own.
    pub fn action_label(mut self, label: impl Into<SharedString>) -> Self {
        self.action_label = Some(label.into());
        self
    }

    /// Show the [`Self::on_action`] button as working, and stop it being
    /// pressed again.
    pub fn action_busy(mut self, busy: bool) -> Self {
        self.action_busy = busy;
        self
    }

    /// A shorthand for one button: Continue for a run that was cut short,
    /// Try again for one that failed. It goes after any buttons added with
    /// [`Self::button`]. For more than one button, or other labels, pass
    /// buttons instead.
    pub fn on_action(
        mut self,
        on_action: impl Fn(&RunStatus, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(on_action));
        self
    }
}

impl Styled for RunStatusBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RunStatusBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_sm = corner::sm(cx);
        let corner_container = corner::container(cx);
        let status = self.status;
        let working = status == RunStatus::Running;
        // The clock ticks only while there is something to count or turn.
        let live = working && (self.since.is_some() || self.details.len() > 1);
        let clock = window.use_keyed_state((self.id.clone(), "clock"), cx, |_, _| Clock {
            started: Instant::now(),
            _ticker: None,
        });
        let started = clock.update(cx, |clock, cx| {
            match (live, clock._ticker.is_some()) {
                (true, false) => {
                    clock._ticker = Some(cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(500))
                                .await;
                            if this.update(cx, |_, cx| cx.notify()).is_err() {
                                break;
                            }
                        }
                    }))
                }
                (false, true) => clock._ticker = None,
                _ => {}
            }
            clock.started
        });
        let elapsed = match (self.elapsed, self.since) {
            (Some(elapsed), _) => Some(elapsed),
            (None, Some(since)) if working => Some(since.elapsed()),
            _ => None,
        };
        let rotating = (working && !self.details.is_empty()).then(|| {
            let ix = rotation_index(started.elapsed(), self.detail_every, self.details.len());
            (ix, self.details[ix].clone())
        });
        let detail = match &rotating {
            Some((_, detail)) => Some(detail.clone()),
            None => self.detail.clone(),
        };
        let still = cx.reduce_motion();
        let theme = cx.theme();
        let failed = status == RunStatus::Failed;
        // One quiet look for every state; a failure is pale red with red words.
        let (fill, edge, words_color) = if failed {
            (
                theme.danger.opacity(0.08),
                theme.danger.opacity(0.22),
                theme.danger,
            )
        } else {
            (theme.muted, theme.border, theme.foreground.opacity(0.85))
        };
        let quiet = theme.muted_foreground;

        let message: SharedString = self
            .message
            .unwrap_or_else(|| status.default_message().into());
        let message: SharedString = match elapsed {
            Some(elapsed) => format!("{message} \u{b7} {}", elapsed_words(elapsed)).into(),
            None => message,
        };
        let heard: String = match self.step {
            Some((step, of)) => format!("{}: {message}", step_words(step, of)),
            None => message.to_string(),
        };
        let words = spoken(&heard, detail.as_deref());

        // The shorthand button goes after the ones the owner passed, under
        // the id it has always had.
        let mut buttons: Vec<(SharedString, RunStatusButton)> = self
            .buttons
            .into_iter()
            .enumerate()
            .map(|(ix, button)| (format!("button-{ix}").into(), button))
            .collect();
        let action_label: Option<SharedString> = self
            .action_label
            .or_else(|| status.default_action().map(Into::into));
        if let Some(on_stop) = self.on_stop.filter(|_| working) {
            buttons.push((
                "stop".into(),
                RunStatusButton::new("Stop")
                    .on_click(move |event, window, cx| on_stop(event, window, cx)),
            ));
        }
        if let Some((on_action, label)) = self.on_action.zip(action_label) {
            buttons.push((
                "action".into(),
                RunStatusButton::new(label)
                    .busy(self.action_busy)
                    .on_click(move |_, window, cx| on_action(&status, window, cx)),
            ));
        }
        let id = self.id.clone();
        let buttons = buttons.into_iter().map(move |(name, button)| {
            let on_click = button.on_click;
            Button::new(ElementId::NamedChild(id.clone().into(), name))
                .map(|this| match button.style {
                    RunStatusButtonStyle::Primary => this.primary(),
                    RunStatusButtonStyle::Secondary => this.outline(),
                })
                .xsmall()
                .label(button.label)
                .loading(button.busy)
                .h(px(30.))
                .px_2p5()
                .rounded(corner_sm)
                .text_label_small()
                .when_some(on_click, |this, on_click| {
                    this.on_click(move |event, window, cx| on_click(event, window, cx))
                })
        });

        h_flex()
            .id(self.id.clone())
            .w_full()
            .min_h(px(44.))
            // In a narrow column the buttons drop to a line of their own
            // rather than squeezing the words.
            .flex_wrap()
            .gap_2()
            .pl_3()
            .pr_1p5()
            .py_1p5()
            .rounded(corner_container)
            .border_1()
            .border_color(edge)
            .bg(fill)
            .text_color(words_color)
            .text_body()
            .role(Role::Status)
            .aria_label(words)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size_4()
                    .map(|this| match status.icon() {
                        Some(icon) => this.child(Icon::new(icon).small()),
                        None => this.child(Spinner::new().xsmall()),
                    }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(140.))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .when_some(self.step, |this, (step, of)| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .px_1()
                                        .rounded(corner_sm)
                                        .bg(theme.foreground.opacity(0.06))
                                        .text_badge()
                                        .line_height(px(18.))
                                        .text_color(quiet)
                                        .child(step_badge(step, of)),
                                )
                            })
                            .child(div().min_w_0().font_medium().child(message)),
                    )
                    .when_some(detail, |this, detail| {
                        let line = div()
                            .truncate()
                            .text_caption()
                            .text_color(quiet)
                            .child(detail);
                        match rotating {
                            // Each new detail fades in under its own id.
                            Some((ix, _)) if !still => this.child(line.with_animation(
                                ElementId::NamedChild(
                                    self.id.clone().into(),
                                    format!("detail-{ix}").into(),
                                ),
                                Animation::new(Duration::from_millis(240)),
                                |this, delta| this.opacity(delta),
                            )),
                            _ => this.child(line),
                        }
                    }),
            )
            .child(h_flex().flex_none().ml_auto().gap_1p5().children(buttons))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_recoverable_states_have_a_shorthand_action() {
        let with_action: Vec<_> = RunStatus::ALL
            .into_iter()
            .filter(|status| status.default_action().is_some())
            .collect();
        assert_eq!(with_action, [RunStatus::CutShort, RunStatus::Failed]);
        assert_eq!(RunStatus::CutShort.default_action(), Some("Continue"));
        assert_eq!(RunStatus::Failed.default_action(), Some("Try again"));
    }

    #[test]
    fn each_state_has_its_own_words() {
        let mut words: Vec<_> = RunStatus::ALL
            .into_iter()
            .map(RunStatus::default_message)
            .collect();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), RunStatus::ALL.len());
        assert_eq!(
            RunStatus::Stopped.default_message(),
            "You stopped this response"
        );
    }

    #[test]
    fn the_tone_follows_what_the_state_means() {
        assert_eq!(RunStatus::Running.tone(), Tone::Info);
        assert_eq!(RunStatus::Stopped.tone(), Tone::Neutral);
        assert_eq!(RunStatus::CutShort.tone(), Tone::Warning);
        assert_eq!(RunStatus::Failed.tone(), Tone::Danger);
        assert_eq!(RunStatus::Reconnecting.tone(), Tone::Info);
        assert_eq!(RunStatus::Closed.tone(), Tone::Neutral);
        assert_eq!(RunStatus::Done.tone(), Tone::Success);
    }

    #[test]
    fn a_stopped_run_shows_a_filled_stop_not_an_empty_square() {
        assert_eq!(RunStatus::Stopped.icon(), Some(CatalogIcon::StopFilledAlt));
    }

    #[test]
    fn the_waiting_states_spin_and_the_rest_have_an_icon() {
        for status in RunStatus::ALL {
            let spins = matches!(status, RunStatus::Running | RunStatus::Reconnecting);
            assert_eq!(status.icon().is_none(), spins, "{status:?}");
        }
    }

    #[test]
    fn elapsed_time_reads_as_minutes_and_seconds() {
        assert_eq!(elapsed_words(Duration::from_secs(0)), "0:00");
        assert_eq!(elapsed_words(Duration::from_secs(14)), "0:14");
        assert_eq!(elapsed_words(Duration::from_secs(725)), "12:05");
        assert_eq!(elapsed_words(Duration::from_millis(59_900)), "0:59");
    }

    #[test]
    fn the_detail_is_spoken_after_the_message() {
        assert_eq!(
            spoken("Something went wrong.", None),
            "Something went wrong."
        );
        assert_eq!(
            spoken("Something went wrong.", Some("")),
            "Something went wrong."
        );
        assert_eq!(
            spoken(
                "Something went wrong.",
                Some("The model ran out of memory.")
            ),
            "Something went wrong. The model ran out of memory."
        );
    }

    #[test]
    fn the_step_reads_short_on_the_bar_and_whole_when_spoken() {
        assert_eq!(step_badge(3, Some(7)), "3/7");
        assert_eq!(step_badge(2, None), "Step 2");
        assert_eq!(step_words(3, Some(7)), "Step 3 of 7");
        assert_eq!(step_words(2, None), "Step 2");
    }

    #[test]
    fn details_turn_over_in_order_and_wrap() {
        let every = Duration::from_secs(2);
        assert_eq!(rotation_index(Duration::ZERO, every, 3), 0);
        assert_eq!(rotation_index(Duration::from_millis(1999), every, 3), 0);
        assert_eq!(rotation_index(Duration::from_secs(2), every, 3), 1);
        assert_eq!(rotation_index(Duration::from_secs(6), every, 3), 0);
        assert_eq!(rotation_index(Duration::from_secs(9), every, 0), 0);
        assert_eq!(rotation_index(Duration::from_secs(9), Duration::ZERO, 3), 0);
    }

    #[test]
    fn a_button_is_secondary_until_made_primary() {
        let button = RunStatusButton::new("Resume");
        assert_eq!(button.style, RunStatusButtonStyle::Secondary);
        assert_eq!(button.primary().style, RunStatusButtonStyle::Primary);
    }
}

/// The compact card form: one agent's step, recent steps, time and Stop.
mod agent_line {
    use std::{
        rc::Rc,
        time::{Duration, Instant},
    };

    use isonomic_ui::assets::IconName as CatalogIcon;
    use isonomic_ui::component::TextRole as _;
    use isonomic_ui::component::ThemeStyled as _;
    use isonomic_ui::component::{
        ActiveTheme as _, Icon, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        rolling_number::RollingNumber,
        v_flex,
    };
    use isonomic_ui::{
        Animation, AnimationExt as _, AnyElement, App, ClickEvent, ElementId, Hsla,
        InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
        StatefulInteractiveElement as _, StyleRefinement, Styled, Task, Window, div,
        prelude::FluentBuilder as _, px,
    };

    use crate::common::{panel, shell};

    /// The strong ease-out new lines land on.
    fn landed(time: f32) -> f32 {
        1. - (1. - time).powi(3)
    }

    /// How long a new step or detail takes to land.
    const ENTER: Duration = Duration::from_millis(240);
    /// One beat of the working dots.
    const BEAT: Duration = Duration::from_millis(1000);
    /// How far each working dot trails the one before it, as a share of a beat.
    const TRAIL: f32 = 0.16;
    /// How far a new detail slides in.
    const SLIDE: f32 = 6.;

    /// Where the agent stands.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum AgentLineState {
        /// Still working: three pulsing dots, and Stop.
        #[default]
        Working,
        /// Finished well.
        Done,
        /// Stopped by the person.
        Stopped,
        /// Ended with an error.
        Failed,
    }

    impl AgentLineState {
        /// The word put before the step once the run has ended.
        pub fn ended_word(self) -> Option<&'static str> {
            match self {
                Self::Working => None,
                Self::Done => Some("Done"),
                Self::Stopped => Some("Stopped"),
                Self::Failed => Some("Failed"),
            }
        }
    }

    /// Elapsed time as the line shows it: "14s", then "2m 05s".
    pub fn agent_elapsed(time: Duration) -> String {
        let s = time.as_secs();
        if s < 60 {
            format!("{s}s")
        } else {
            format!("{}m {:02}s", s / 60, s % 60)
        }
    }

    /// The main line: the step while working, "Done · step" after.
    pub fn agent_headline(state: AgentLineState, label: &str) -> String {
        match state.ended_word() {
            None => label.to_string(),
            Some(word) => format!("{word} \u{b7} {label}"),
        }
    }

    /// What a screen reader hears: the step while working, "Done: step" after.
    pub fn agent_spoken(state: AgentLineState, label: &str) -> String {
        match state.ended_word() {
            None => label.to_string(),
            Some(word) => format!("{word}: {label}"),
        }
    }

    /// The last `max` of `count` finished steps, as a range to show.
    pub fn recent_steps(count: usize, max: usize) -> std::ops::Range<usize> {
        count.saturating_sub(max)..count
    }

    /// How bright and how large working dot `ix` is at `time` (0 to 1 of a
    /// beat): it swells from a quarter to full and back.
    pub fn dot_pulse(time: f32, ix: usize) -> (f32, f32) {
        let phase = (time - ix as f32 * TRAIL).rem_euclid(1.);
        let wave = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
        (0.25 + 0.75 * wave, 0.8 + 0.2 * wave)
    }

    /// A step the agent has finished.
    #[derive(Debug, Clone)]
    pub struct FinishedStep {
        id: SharedString,
        label: SharedString,
        took: Option<Duration>,
    }

    impl FinishedStep {
        /// A finished step, by a stable id.
        pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
            Self {
                id: id.into(),
                label: label.into(),
                took: None,
            }
        }

        /// How long the step took.
        pub fn took(mut self, took: Duration) -> Self {
            self.took = Some(took);
            self
        }
    }

    type StopHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

    /// Keeps the clock ticking while the line counts its own time.
    struct Ticker {
        _task: Option<Task<()>>,
    }

    /// The text last seen on a line, so only a change slides in and the
    /// first frame stays put.
    #[derive(Default)]
    pub(super) struct Seen {
        text: Option<SharedString>,
        moved: bool,
        count: usize,
    }

    impl Seen {
        /// Take in this frame's text; returns the id suffix to animate
        /// under, or `None` while the first text is still showing.
        pub(super) fn take(&mut self, text: &SharedString) -> Option<usize> {
            match &self.text {
                None => {
                    self.text = Some(text.clone());
                    None
                }
                Some(old) if old == text => self.moved.then_some(self.count),
                Some(_) => {
                    self.text = Some(text.clone());
                    self.moved = true;
                    self.count += 1;
                    Some(self.count)
                }
            }
        }
    }

    /// One agent's current step, recent steps, time and Stop.
    #[derive(IntoElement)]
    pub struct AgentStatusLine {
        id: ElementId,
        style: StyleRefinement,
        label: SharedString,
        detail: Option<SharedString>,
        state: AgentLineState,
        steps: Vec<FinishedStep>,
        max_steps: usize,
        elapsed: Option<Duration>,
        since: Option<Instant>,
        on_stop: Option<StopHandler>,
    }

    impl AgentStatusLine {
        /// A line for an agent working on `label`.
        pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
            Self {
                id: id.into(),
                style: StyleRefinement::default(),
                label: label.into(),
                detail: None,
                state: AgentLineState::Working,
                steps: Vec::new(),
                max_steps: 3,
                elapsed: None,
                since: None,
                on_stop: None,
            }
        }

        /// A quieter second line, such as the file or command at hand.
        /// Shown only while working.
        pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
            self.detail = Some(detail.into());
            self
        }

        /// Where the agent stands. Working by default.
        pub fn state(mut self, state: AgentLineState) -> Self {
            self.state = state;
            self
        }

        /// Steps already finished, oldest first.
        pub fn steps(mut self, steps: Vec<FinishedStep>) -> Self {
            self.steps = steps;
            self
        }

        /// How many finished steps to show. Three by default; 0 hides them.
        pub fn max_steps(mut self, max: usize) -> Self {
            self.max_steps = max;
            self
        }

        /// The time so far, kept by the owner.
        pub fn elapsed(mut self, elapsed: Duration) -> Self {
            self.elapsed = Some(elapsed);
            self
        }

        /// Count the time from `started` while working, ticking every second.
        pub fn since(mut self, started: Instant) -> Self {
            self.since = Some(started);
            self
        }

        /// Show Stop while working.
        pub fn on_stop(
            mut self,
            handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.on_stop = Some(Rc::new(handler));
            self
        }
    }

    impl Styled for AgentStatusLine {
        fn style(&mut self) -> &mut StyleRefinement {
            &mut self.style
        }
    }

    /// The mark at the start of the panel: dots while working, a disc after.
    fn indicator(id: &ElementId, state: AgentLineState, still: bool, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let disc = |fill: Hsla, ink: Hsla, icon: CatalogIcon, size: f32| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(20.))
                .rounded_full_style(cx)
                .bg(fill)
                .text_color(ink)
                .child(Icon::new(icon).size(px(size)))
                .into_any_element()
        };
        let mark = match state {
            AgentLineState::Working => {
                let brand = theme.info;
                h_flex()
                    .gap(px(3.))
                    .children((0..3).map(|ix| {
                        let dot = div().size(px(5.)).rounded_full_style(cx).bg(brand);
                        if still {
                            dot.into_any_element()
                        } else {
                            dot.with_animation(
                                ElementId::NamedChild(
                                    id.clone().into(),
                                    format!("dot-{ix}").into(),
                                ),
                                Animation::new(BEAT).repeat(),
                                move |this, time| {
                                    let (shown, scale) = dot_pulse(time, ix);
                                    this.opacity(shown).size(px(5. * scale))
                                },
                            )
                            .into_any_element()
                        }
                    }))
                    .into_any_element()
            }
            AgentLineState::Done => disc(
                theme.success.opacity(0.15),
                theme.success,
                CatalogIcon::Checkmark,
                12.,
            ),
            AgentLineState::Stopped => disc(
                theme.foreground.opacity(0.08),
                theme.muted_foreground,
                CatalogIcon::StopFilled,
                10.,
            ),
            AgentLineState::Failed => disc(
                theme.danger.opacity(0.15),
                theme.danger,
                CatalogIcon::WarningFilled,
                12.,
            ),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(20.))
            .child(mark)
            .into_any_element()
    }

    impl RenderOnce for AgentStatusLine {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let part = |name: &str| ElementId::NamedChild(self.id.clone().into(), name.into());
            let working = self.state == AgentLineState::Working;
            let still = cx.reduce_motion();

            // Tick every second while counting from a start.
            let live = working && self.since.is_some() && self.elapsed.is_none();
            let ticker = window.use_keyed_state(part("ticker"), cx, |_, _| Ticker { _task: None });
            ticker.update(cx, |ticker, cx| match (live, ticker._task.is_some()) {
                (true, false) => {
                    ticker._task = Some(cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor().timer(Duration::from_secs(1)).await;
                            if this.update(cx, |_, cx| cx.notify()).is_err() {
                                break;
                            }
                        }
                    }))
                }
                (false, true) => ticker._task = None,
                _ => {}
            });
            // The time freezes where it was when the run ends.
            let frozen = window.use_keyed_state(part("frozen"), cx, |_, _| None::<Duration>);
            let elapsed = match (self.elapsed, self.since) {
                (Some(elapsed), _) => elapsed,
                (None, Some(since)) if working => {
                    let now = since.elapsed();
                    frozen.update(cx, |frozen, _| *frozen = Some(now));
                    now
                }
                _ => frozen.read(cx).unwrap_or_default(),
            };

            let headline: SharedString = agent_headline(self.state, &self.label).into();
            let head_seen = window.use_keyed_state(part("head-seen"), cx, |_, _| Seen::default());
            let head_turn = head_seen.update(cx, |seen, _| seen.take(&headline));
            let detail = self.detail.clone().filter(|_| working);
            let detail_seen =
                window.use_keyed_state(part("detail-seen"), cx, |_, _| Seen::default());
            let detail_turn = detail
                .as_ref()
                .and_then(|detail| detail_seen.update(cx, |seen, _| seen.take(detail)));

            let mark = indicator(&self.id, self.state, still, cx);
            let theme = cx.theme();
            let quiet = theme.muted_foreground;
            let ok = theme.success;
            let mono = theme.mono_font_family.clone();

            let shown = recent_steps(self.steps.len(), self.max_steps);
            let steps = (!shown.is_empty()).then(|| {
                v_flex()
                    .id(part("steps"))
                    .role(Role::List)
                    .aria_label("Finished steps")
                    .px_2()
                    .pt(px(6.))
                    .pb_1()
                    .children(self.steps[shown].iter().map(|step| {
                        h_flex()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("step-{}", step.id).into(),
                            ))
                            .role(Role::ListItem)
                            .aria_label(match step.took {
                                Some(took) => {
                                    format!("Done: {}, {}", step.label, agent_elapsed(took))
                                }
                                None => format!("Done: {}", step.label),
                            })
                            .gap_3()
                            .px(px(6.))
                            .py(px(6.))
                            .text_body()
                            .text_color(quiet)
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(20.))
                                    .text_color(ok)
                                    .child(Icon::new(CatalogIcon::Checkmark).size(px(14.))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(step.label.clone()),
                            )
                            .when_some(step.took, |this, took| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .font_family(mono.clone())
                                        .text_size(px(12.))
                                        .child(agent_elapsed(took)),
                                )
                            })
                    }))
            });

            let head_line = div().relative().truncate().child(headline.clone());
            let head_line = match head_turn {
                Some(turn) if !still => head_line
                    .with_animation(
                        part(&format!("head-{turn}")),
                        Animation::new(ENTER),
                        |this, time| {
                            let time = landed(time);
                            this.top(px(20. * (1. - time))).opacity(time)
                        },
                    )
                    .into_any_element(),
                _ => head_line.into_any_element(),
            };
            let detail_line = detail.map(|detail| {
                let line = div()
                    .relative()
                    .truncate()
                    .font_family(mono.clone())
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(quiet)
                    .child(detail);
                let line = match detail_turn {
                    Some(turn) if !still => line
                        .with_animation(
                            part(&format!("detail-{turn}")),
                            Animation::new(ENTER),
                            |this, time| {
                                let time = landed(time);
                                this.left(px(SLIDE * (1. - time))).opacity(time)
                            },
                        )
                        .into_any_element(),
                    _ => line.into_any_element(),
                };
                div().h(px(18.)).overflow_hidden().child(line)
            });

            let stop = self.on_stop.clone().filter(|_| working).map(|stop| {
                Button::new(part("stop"))
                    .secondary()
                    .rounded_full_style(cx)
                    .icon(Icon::new(CatalogIcon::StopFilledAlt))
                    .label("Stop")
                    .accessibility_label("Stop agent")
                    .px_3()
                    .on_click(move |event, window, cx| stop(event, window, cx))
            });

            shell(cx)
                .id(self.id.clone())
                .max_w(px(448.))
                .role(Role::Status)
                .aria_label(agent_spoken(self.state, &self.label))
                .children(steps)
                .child(
                    panel(cx)
                        .flex()
                        .items_center()
                        .gap_3()
                        .py(px(10.))
                        .pl(px(14.))
                        .pr(px(10.))
                        .child(mark)
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .h(px(20.))
                                        .overflow_hidden()
                                        .text_size(px(14.))
                                        .line_height(px(20.))
                                        .font_medium()
                                        .child(head_line),
                                )
                                .children(detail_line),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font_family(mono)
                                .text_size(px(12.))
                                .text_color(quiet)
                                .child(
                                    RollingNumber::new(part("time"), agent_elapsed(elapsed))
                                        .line_height(px(16.)),
                                ),
                        )
                        .children(stop),
                )
                .refine_style(&self.style)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn time_reads_in_seconds_then_minutes_and_padded_seconds() {
            assert_eq!(agent_elapsed(Duration::from_millis(900)), "0s");
            assert_eq!(agent_elapsed(Duration::from_secs(14)), "14s");
            assert_eq!(agent_elapsed(Duration::from_secs(60)), "1m 00s");
            assert_eq!(agent_elapsed(Duration::from_secs(125)), "2m 05s");
        }

        #[test]
        fn an_ended_run_names_how_it_ended() {
            assert_eq!(
                agent_headline(AgentLineState::Working, "Reading"),
                "Reading"
            );
            assert_eq!(
                agent_headline(AgentLineState::Done, "Reading"),
                "Done \u{b7} Reading"
            );
            assert_eq!(
                agent_spoken(AgentLineState::Failed, "Reading"),
                "Failed: Reading"
            );
            assert_eq!(
                agent_spoken(AgentLineState::Stopped, "Reading"),
                "Stopped: Reading"
            );
        }

        #[test]
        fn only_the_latest_steps_show() {
            assert_eq!(recent_steps(5, 3), 2..5);
            assert_eq!(recent_steps(2, 3), 0..2);
            assert_eq!(recent_steps(4, 0), 4..4);
        }

        #[test]
        fn working_dots_pulse_one_after_another() {
            let (low, small) = dot_pulse(0., 0);
            assert!((low - 0.25).abs() < 1e-4 && (small - 0.8).abs() < 1e-4);
            let (high, full) = dot_pulse(0.5, 0);
            assert!((high - 1.).abs() < 1e-4 && (full - 1.).abs() < 1e-4);
            // The second dot trails the first.
            assert!(dot_pulse(0.3, 1).0 < dot_pulse(0.3, 0).0);
        }

        #[test]
        fn a_line_slides_only_when_its_text_changes() {
            let mut seen = Seen::default();
            let a = SharedString::from("a");
            let b = SharedString::from("b");
            assert_eq!(seen.take(&a), None);
            assert_eq!(seen.take(&a), None);
            assert_eq!(seen.take(&b), Some(1));
            assert_eq!(seen.take(&b), Some(1));
            assert_eq!(seen.take(&a), Some(2));
        }
    }
}
