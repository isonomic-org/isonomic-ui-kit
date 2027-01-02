// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Score rating: a row of stars for giving or showing a score, in whole or half steps, with an optional count of ratings beside it.
//!
//! Clicking a star sets the score; with half steps, the leading half of a star
//! sets half. Clicking the current score again clears it when clearing is
//! on. Read-only ratings draw the same stars without handlers, and a screen
//! reader hears the score as "3.5 out of 5".
//!
//! [`RatingCard`] puts the stars where they are usually asked for: under an
//! agent's answer, with a "Was this helpful?" vote, a "Rate this run" row
//! whose word follows the score ("Great"), and a footer with the average of
//! every rating so far.

use std::{rc::Rc, time::Duration};

use crate::common::{TrackPressExt as _, ease_out, over, press_state};

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{
    Keyframe, Keyframes, LayoutDirection, LogicalStyledExt as _, MotionTransform, Timing,
    animate_keyframes, transition,
};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TestSupportExt as _, Toggled, Transformation, Window, div, point,
    prelude::FluentBuilder as _, px, radians,
};

// A new choice restarts the shared keyframe player. Preselected and
// read-only scores mount at rest. Turning motion off also retires an
// in-flight choice so it cannot replay when motion is turned on again.
fn choice<T: Copy + PartialEq + 'static>(
    id: &ElementId,
    current: Option<T>,
    window: &mut Window,
    cx: &mut App,
) -> Option<usize> {
    let enabled = !cx.reduce_motion();
    let state = window.use_keyed_state((id.clone(), "choice"), cx, |_, _| (current, 0usize, false));
    let (previous, generation, active) = *state.read(cx);
    if previous != current || (active && !enabled) {
        let next = generation.wrapping_add(1);
        let animate = enabled && current.is_some();
        state.update(cx, |state, _| *state = (current, next, animate));
        animate.then_some(next)
    } else {
        active.then_some(generation)
    }
}

fn star_frames() -> Keyframes<f32> {
    Keyframes::try_new([
        Keyframe::new(0., 0.6).ease(ease_out()),
        Keyframe::new(0.55, 1.22).ease(ease_out()),
        Keyframe::new(1., 1.),
    ])
    .expect("ordered star keyframes")
}

fn thumb_frames() -> Keyframes<MotionTransform> {
    let pose = |scale, angle: f32| MotionTransform {
        scale: point(scale, scale),
        rotation_radians: angle.to_radians(),
        ..MotionTransform::identity()
    };
    Keyframes::try_new([
        Keyframe::new(0., pose(0.8, 0.)).ease(ease_out()),
        Keyframe::new(0.45, pose(1.18, 12.)).ease(ease_out()),
        Keyframe::new(1., MotionTransform::identity()),
    ])
    .expect("ordered vote keyframes")
}

const THUMB_SIZE: f32 = 18.;

fn thumb_transform(up: bool, pose: MotionTransform) -> Transformation {
    let direction = if up { -1. } else { 1. };
    let angle = direction * pose.rotation_radians;
    let (sin, cos) = angle.sin_cos();
    // Keep the thumb's base fixed as the tip swings. The SVG transform
    // pivots at the center, so compensate for the scale and the rotation.
    let x = -0.2 * THUMB_SIZE;
    let y = x * direction;
    let scale = pose.scale.x;
    Transformation::scale(isonomic_ui::size(scale, scale))
        .with_rotation(radians(angle))
        .with_translation(point(
            px(x - scale * (x * cos - y * sin)),
            px(y - scale * (x * sin + y * cos)),
        ))
}

/// How much of one star a score fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarFill {
    /// The whole star.
    Full,
    /// The leading half, on the right in right-to-left layouts.
    Half,
    /// None of it.
    Empty,
}

/// Round a score to the steps allowed and keep it between zero and `max`.
pub fn snap_score(raw: f32, max: u8, half_steps: bool) -> f32 {
    let snapped = if half_steps {
        (raw * 2.0).round() / 2.0
    } else {
        raw.round()
    };
    snapped.clamp(0.0, f32::from(max))
}

fn display_score(raw: f32, max: u8, half: bool, interactive: bool) -> f32 {
    if interactive {
        snap_score(raw, max, half)
    } else {
        raw.clamp(0., f32::from(max))
    }
}

/// How much of star `ix` (from 0) a score fills.
pub fn star_fill(score: f32, ix: usize) -> StarFill {
    let ix = ix as f32;
    if score >= ix + 1.0 {
        StarFill::Full
    } else if score >= ix + 0.5 {
        StarFill::Half
    } else {
        StarFill::Empty
    }
}

/// A score in words, such as "3.5 out of 5" or "Not rated".
pub fn spoken_score(score: f32, max: u8) -> String {
    if score <= 0.0 {
        return "Not rated".into();
    }
    let shown = if score.fract() == 0.0 {
        format!("{score:.0}")
    } else {
        format!("{score:.1}")
    };
    format!("{shown} out of {max}")
}

/// The word a "Rate this run" row shows for a score: "Poor" to "Excellent",
/// or nothing before a star is picked.
pub fn score_word(score: f32) -> &'static str {
    match score.round() as i32 {
        i32::MIN..=0 => "",
        1 => "Poor",
        2 => "Fair",
        3 => "Good",
        4 => "Great",
        _ => "Excellent",
    }
}

/// A count with thousands marked: "2,184".
pub fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The score a key sets from `score`: arrows step by a half or a whole star,
/// Home picks the first step, End fills, and Delete or Backspace clears.
pub fn keyed_score(score: f32, max: u8, half_steps: bool, key: &str) -> Option<f32> {
    let step = if half_steps { 0.5 } else { 1.0 };
    let next = match key {
        "right" | "up" => score + step,
        "left" | "down" => (score - step).max(step),
        "home" => step,
        "delete" | "backspace" => 0.0,
        "end" => f32::from(max),
        digit => {
            let n: u8 = digit.parse().ok()?;
            if digit.len() != 1 || n > max {
                return None;
            }
            f32::from(n)
        }
    };
    Some(snap_score(next, max, half_steps))
}

fn rating_key(
    score: f32,
    cursor: f32,
    max: u8,
    half: bool,
    clearable: bool,
    rtl: bool,
    key: &str,
) -> Option<f32> {
    // The row owns the single Tab stop. Its unfocused hit zones never
    // receive native keyboard clicks.
    if matches!(key, "space" | "enter") {
        return if score == 0. {
            let first = if half { 0.5 } else { 1.0 };
            Some(snap_score(cursor, max, half).max(first))
        } else {
            clearable.then_some(0.)
        };
    }
    let key = match (rtl, key) {
        (true, "left") => "right",
        (true, "right") => "left",
        _ => key,
    };
    keyed_score(score, max, half, key).filter(|next| clearable || *next > 0.)
}

type ScoreHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// A row of stars.
#[derive(IntoElement)]
pub struct ScoreRating {
    id: ElementId,
    style: StyleRefinement,
    score: f32,
    max: u8,
    half_steps: bool,
    clearable: bool,
    count: Option<usize>,
    label: SharedString,
    large: bool,
    on_change: Option<ScoreHandler>,
}

impl ScoreRating {
    /// Create a rating showing `score` out of five.
    pub fn new(id: impl Into<ElementId>, score: f32) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            score,
            max: 5,
            half_steps: false,
            clearable: true,
            count: None,
            label: "Rating".into(),
            large: false,
            on_change: None,
        }
    }

    /// Use this many stars.
    pub fn max(mut self, max: u8) -> Self {
        self.max = max.max(1);
        self
    }

    /// Allow half stars.
    pub fn half_steps(mut self, on: bool) -> Self {
        self.half_steps = on;
        self
    }

    /// Permit clearing with a second click, zero, Delete or Backspace. On by default.
    pub fn clearable(mut self, on: bool) -> Self {
        self.clearable = on;
        self
    }

    /// Show how many ratings the score is drawn from.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Name an interactive group of stars for screen readers.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Draw larger stars, for a form.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Run with the new score when a star is clicked. Without it the rating is read-only.
    pub fn on_change(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for ScoreRating {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ScoreRating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self.on_change.is_some().then(|| {
            window
                .use_keyed_state(
                    ElementId::NamedChild(self.id.clone().into(), "focus".into()),
                    cx,
                    |_, cx| cx.focus_handle().tab_stop(true),
                )
                .read(cx)
                .clone()
        });
        let focused = focus.as_ref().is_some_and(|f| f.is_focused(window));
        let keyboard = window.last_input_was_keyboard();
        // Clearing a radio leaves focus on that radio until the group loses
        // focus. The next entry starts at the selected step or the first one.
        let cursor = window.use_keyed_state((self.id.clone(), "cursor"), cx, |_, _| 0.0_f32);
        if !focused && *cursor.read(cx) != 0. {
            cursor.update(cx, |cursor, _| *cursor = 0.);
        }
        // The score under the pointer, shown in place of the real one.
        let preview = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "preview".into()),
            cx,
            |_, _| None::<f32>,
        );
        let pointed = preview.read(cx).filter(|_| self.on_change.is_some());
        let interactive = self.on_change.is_some();
        let score = display_score(self.score, self.max, self.half_steps, interactive);
        let selected = (interactive && score > 0.).then_some(score);
        let generation = interactive
            .then(|| choice(&self.id, selected, window, cx))
            .flatten();
        let frames = generation.map(|_| star_frames());
        let held = interactive.then(|| press_state((self.id.clone(), "held").into(), window, cx));
        let pressed = held.as_ref().is_some_and(|s| *s.read(cx));
        let still = cx.reduce_motion();
        let mut scales = Vec::new();
        if interactive {
            for ix in 0..usize::from(self.max) {
                let hovered = pointed.is_some_and(|value| value.ceil() as usize == ix + 1);
                let target = if still || !hovered {
                    1.
                } else if pressed {
                    0.90
                } else {
                    1.12
                };
                let hover = transition(
                    (self.id.clone(), format!("hover-{ix}")),
                    target,
                    over(160, ease_out()),
                    window,
                    cx,
                );
                let scale = if let (Some(change), Some(track)) = (generation, frames.as_ref())
                    && (ix as f32) < score
                {
                    animate_keyframes(
                        (self.id.clone(), format!("star-{change}-{ix}")),
                        track,
                        Timing::new(Duration::from_millis(420))
                            .delay(Duration::from_millis(ix as u64 * 40).into()),
                        window,
                        cx,
                    )
                    .value
                } else {
                    hover
                };
                scales.push(scale);
            }
        }
        let theme = cx.theme();
        let lit = theme.yellow;
        let unlit = theme.muted_foreground.opacity(0.22);
        let quiet = theme.muted_foreground;
        // Clip the stars to the configured step. Keep the reported average
        // separate so 4.6 is not read or printed as 4.5.
        let current = if score > 0. {
            score
        } else {
            let first = if self.half_steps { 0.5 } else { 1.0 };
            snap_score(*cursor.read(cx), self.max, self.half_steps).max(first)
        };
        let size = if self.large { px(26.) } else { px(20.) };
        let rtl = LayoutDirection::global(cx).is_rtl();
        // Keep the glyph and its clipping box independent of the hit area.
        let target = if interactive { size + px(6.) } else { size };
        let shown = pointed.unwrap_or_else(|| snap_score(score, self.max, self.half_steps));

        let stars = (0..usize::from(self.max)).map(|ix| {
            let fill = star_fill(shown, ix);
            let zone = |part: &str, value: f32, left: bool| {
                let change = self.on_change.clone();
                let preview = preview.clone();
                let cursor = cursor.clone();
                let focus = focus.clone();
                let next = if self.clearable && (value - score).abs() < f32::EPSILON {
                    0.0
                } else {
                    value
                };
                div()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("star-{ix}-{part}").into(),
                    ))
                    .test_support()
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(if self.half_steps { target / 2. } else { target })
                    .when(left != rtl, |this| this.left_0())
                    .when(left == rtl, |this| this.right_0())
                    .cursor_pointer()
                    .when_some(held.clone(), |this, state| this.track_press(state))
                    .rounded(corner::xs(cx))
                    .hover(|this| this.bg(lit.opacity(0.14)))
                    .active(|this| this.bg(lit.opacity(0.28)))
                    .on_hover(move |over, _, cx| {
                        preview.update(cx, |preview, cx| {
                            // Leaving one star may be heard after entering the next.
                            let next = if *over { Some(value) } else { None };
                            if *over || *preview == Some(value) {
                                *preview = next;
                                cx.notify();
                            }
                        });
                    })
                    .role(Role::RadioButton)
                    .when(focused && current == value, |this| {
                        this.aria_active_descendant().when(keyboard, |this| {
                            // The transparent hit area sits over the star. Keep its
                            // focus ring inside the edge so it cannot cover the glyph.
                            this.shadow(vec![crate::common::focus_ring_shadow(true, cx)])
                        })
                    })
                    .aria_toggled(if score == value {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .aria_label(format!("Rate {}", spoken_score(value, self.max)))
                    .on_click(move |_, window, cx| {
                        if let Some(change) = &change {
                            if let Some(focus) = &focus {
                                focus.focus(window, cx);
                            }
                            cursor.update(cx, |cursor, _| *cursor = value);
                            change(next, window, cx);
                        }
                    })
            };
            // Scale both layers around the same center while preserving
            // the full pointer target and the leading half-star clip.
            let size = size * scales.get(ix).copied().unwrap_or(1.);
            let glyph = div()
                .relative()
                .size(size)
                .flex_none()
                .child(
                    Icon::new(AssetIcon::StarFilled)
                        .with_size(size)
                        .text_color(unlit),
                )
                .when(fill != StarFill::Empty, |this| {
                    this.child(
                        div()
                            .absolute()
                            .top_0()
                            .when(!rtl, |this| this.left_0())
                            .when(rtl, |this| this.right_0())
                            .flex_row_dir(cx)
                            .justify_flex_start()
                            .h_full()
                            .w(if fill == StarFill::Full {
                                size
                            } else {
                                size / 2.
                            })
                            .overflow_hidden()
                            .child(
                                Icon::new(AssetIcon::StarFilled)
                                    .with_size(size)
                                    .flex_none()
                                    .text_color(lit),
                            ),
                    )
                });
            h_flex()
                .relative()
                .size(target)
                .flex_none()
                .justify_center()
                .child(glyph)
                .when(interactive && self.half_steps, |this| {
                    this.child(zone("half", ix as f32 + 0.5, true)).child(zone(
                        "whole",
                        ix as f32 + 1.0,
                        false,
                    ))
                })
                .when(interactive && !self.half_steps, |this| {
                    this.child(zone("whole", ix as f32 + 1.0, true))
                })
        });

        h_flex()
            .id(self.id.clone())
            .test_support()
            .flex_row_dir(cx)
            .min_w_0()
            // Let the surrounding label give way before breaking a strip.
            // The maximum still bounds long scales in a narrow container.
            .when(interactive, |this| this.flex_shrink_0())
            .max_w_full()
            .flex_wrap()
            .gap(px(2.))
            .role(if interactive {
                Role::RadioGroup
            } else {
                Role::Image
            })
            .when_some(focus.as_ref(), |this, focus| this.track_focus(focus))
            .when_some(self.on_change.clone(), |this, change| {
                let (max, half, clearable) = (self.max, self.half_steps, self.clearable);
                let preview = preview.clone();
                let cursor = cursor.clone();
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    if event.is_held && matches!(event.keystroke.key.as_str(), "space" | "enter") {
                        cx.stop_propagation();
                        return;
                    }
                    if let Some(next) = rating_key(
                        score,
                        current,
                        max,
                        half,
                        clearable,
                        rtl,
                        event.keystroke.key.as_str(),
                    ) {
                        cx.stop_propagation();
                        cursor.update(cx, |cursor, _| {
                            *cursor = if next > 0. { next } else { current };
                        });
                        // The keys win over the pointer: drop its preview so
                        // the new score shows even under a resting pointer.
                        preview.update(cx, |preview, cx| {
                            if preview.take().is_some() {
                                cx.notify();
                            }
                        });
                        change(next, window, cx);
                    }
                })
            })
            .aria_label(match (interactive, self.count) {
                (true, _) => self.label.clone(),
                (false, Some(count)) => {
                    format!("{}, from {count} ratings", spoken_score(score, self.max)).into()
                }
                (false, None) => spoken_score(score, self.max).into(),
            })
            .children(stars)
            .when_some(self.count, |this, count| {
                this.child(div().ml_1().text_body().text_color(quiet).child(format!(
                    "{} ({count})",
                    if score > 0.0 {
                        format!("{score:.1}")
                    } else {
                        "\u{2013}".into()
                    }
                )))
            })
            .refine_style(&self.style)
    }
}

type VoteHandler = Rc<dyn Fn(Option<bool>, &mut Window, &mut App)>;

/// An agent's answer with the stars under it: a header with the agent and
/// when it answered, the answer, a "Was this helpful?" vote, a "Rate this
/// run" row and the average of every rating so far.
#[derive(IntoElement)]
pub struct RatingCard {
    id: ElementId,
    style: StyleRefinement,
    agent: SharedString,
    when: Option<SharedString>,
    body: Option<SharedString>,
    vote: Option<bool>,
    on_vote: Option<VoteHandler>,
    score: f32,
    on_change: Option<ScoreHandler>,
    average: Option<(f32, usize)>,
    noun: (SharedString, SharedString),
}

impl RatingCard {
    /// A card for the answer of `agent`.
    pub fn new(id: impl Into<ElementId>, agent: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            agent: agent.into(),
            when: None,
            body: None,
            vote: None,
            on_vote: None,
            score: 0.0,
            on_change: None,
            average: None,
            noun: ("run".into(), "runs".into()),
        }
    }

    /// How long ago the agent answered ("2m").
    pub fn when(mut self, when: impl Into<SharedString>) -> Self {
        self.when = Some(when.into());
        self
    }

    /// The answer being rated.
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// The "Was this helpful?" vote: yes, no, or not cast.
    pub fn vote(mut self, vote: Option<bool>) -> Self {
        self.vote = vote;
        self
    }

    /// Called with the new vote; pressing the cast one again takes it back.
    pub fn on_vote(
        mut self,
        handler: impl Fn(Option<bool>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_vote = Some(Rc::new(handler));
        self
    }

    /// The score given to this run, 0 for none yet.
    pub fn score(mut self, score: f32) -> Self {
        self.score = score;
        self
    }

    /// Called with the new score when a star is picked.
    pub fn on_change(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The average of every rating so far and how many there are.
    pub fn average(mut self, average: f32, count: usize) -> Self {
        self.average = Some((average, count));
        self
    }

    /// What is rated, one and many: "run", "runs" by default.
    pub fn noun(mut self, one: impl Into<SharedString>, many: impl Into<SharedString>) -> Self {
        self.noun = (one.into(), many.into());
        self
    }
}

impl Styled for RatingCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RatingCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let targets = window
            .use_keyed_state((self.id.clone(), "vote-focus"), cx, |_, cx| {
                [cx.focus_handle(), cx.focus_handle()]
            })
            .read(cx)
            .clone();
        let pose = self
            .on_vote
            .as_ref()
            .and_then(|_| choice(&self.id, self.vote, window, cx))
            .map(|change| {
                animate_keyframes(
                    (self.id.clone(), format!("thumb-{change}")),
                    &thumb_frames(),
                    Timing::new(Duration::from_millis(460)),
                    window,
                    cx,
                )
                .value
            });
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let ink = theme.foreground;
        let brand = theme.chart_1;
        let hairline = look::ink::hairline(cx);
        let part = |name: &str| ElementId::NamedChild(self.id.clone().into(), name.into());
        let vote = self.vote;
        let thumb = |up: bool| {
            let handler = self.on_vote.clone();
            let cast = vote == Some(up);
            let focus = targets[usize::from(!up)].clone();
            Button::new(part(if up { "helpful-yes" } else { "helpful-no" }))
                .role(Role::RadioButton)
                .track_focus(&focus)
                .tab_stop(vote.unwrap_or(true) == up)
                .ghost()
                .large()
                .icon_size(px(THUMB_SIZE))
                .icon(
                    Icon::new(if up {
                        IconName::ThumbsUp
                    } else {
                        IconName::ThumbsDown
                    })
                    .when_some(pose.filter(|_| cast), |icon, motion| {
                        icon.transform(thumb_transform(up, motion))
                    }),
                )
                .selected(cast)
                .toggled(cast)
                .accessibility_label(if up { "Helpful" } else { "Not helpful" })
                .when(!cast, |this| this.text_color(quiet))
                .on_click(move |_, window, cx| {
                    focus.focus(window, cx);
                    if let Some(handler) = &handler {
                        handler(if cast { None } else { Some(up) }, window, cx);
                    }
                })
        };
        let thumbs = h_flex()
            .id(part("votes"))
            .test_support()
            .role(Role::RadioGroup)
            .aria_label("Was this helpful?")
            .flex_row_dir(cx)
            .gap(px(2.))
            .child(thumb(true))
            .child(thumb(false))
            .when_some(self.on_vote.clone(), |this, handler| {
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let next = match event.keystroke.key.as_str() {
                        "left" | "right" | "up" | "down" => Some(targets[1].is_focused(window)),
                        "home" => Some(true),
                        "end" => Some(false),
                        "delete" | "backspace" => None,
                        _ => return,
                    };
                    cx.stop_propagation();
                    if let Some(up) = next {
                        targets[usize::from(!up)].focus(window, cx);
                    }
                    if next != vote {
                        handler(next, window, cx);
                    }
                })
            });
        let score = snap_score(self.score, 5, false);
        // Reserve the widest score word even when the rating is clear. The
        // buttons must stay under the pointer for a second click to clear.
        let mut result = div().text_body().text_right().text_color(quiet);
        let mut text = window.text_style();
        text.refine(&self.style.text);
        text.refine(&result.style().text);
        let size = text.font_size.to_pixels(window.rem_size());
        let reserve = (1..=5)
            .map(|value| {
                let word = score_word(value as f32);
                let run = text.to_run(word.len());
                window
                    .text_system()
                    .shape_line(word.into(), size, &[run], None)
                    .width
                    .ceil()
            })
            .fold(px(0.), |width, next| width.max(next));
        let mut stars = ScoreRating::new(part("rate"), score)
            .accessibility_label(format!("Rate this {}", self.noun.0));
        if let Some(change) = self.on_change.clone() {
            stars = stars.on_change(move |score, window, cx| change(score, window, cx));
        }

        v_flex()
            .id(self.id.clone())
            .w(px(404.))
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(hairline)
            .bg(theme.background)
            .shadow(look::surface::resting(cx))
            .role(Role::Group)
            .aria_label(format!("Rate the answer of {}", self.agent))
            .child(
                v_flex()
                    .gap_2()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Icon::new(IconName::LayoutDashboard)
                                    .with_size(px(14.))
                                    .text_color(brand),
                            )
                            .child(
                                div()
                                    .text_body()
                                    .font_medium()
                                    .text_color(ink)
                                    .child(self.agent.clone()),
                            )
                            .when_some(self.when.clone(), |this, when| {
                                this.child(div().text_caption().text_color(quiet).child(when))
                            }),
                    )
                    .when_some(self.body.clone(), |this, body| {
                        this.child(
                            div()
                                .text_body()
                                .line_height(px(20.))
                                .text_color(quiet)
                                .child(body),
                        )
                    })
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child("Was this helpful?"),
                            )
                            .child(thumbs),
                    ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(hairline)
                    .child(
                        div()
                            .w(px(150.))
                            .min_w_0()
                            .text_body()
                            .font_medium()
                            .text_color(ink)
                            .child(format!("Rate this {}", self.noun.0)),
                    )
                    .child(stars)
                    .child(result.flex_1().min_w(reserve).child(score_word(score))),
            )
            .when_some(self.average, |this, (average, count)| {
                this.child(
                    h_flex()
                        .gap_2()
                        .px_4()
                        .py_3()
                        .border_t_1()
                        .border_color(hairline)
                        .child(ScoreRating::new(part("average"), average).half_steps(true))
                        .child(
                            h_flex()
                                .gap_1()
                                .text_caption()
                                .child(
                                    div()
                                        .font_medium()
                                        .text_color(ink)
                                        .child(format!("{average:.1}")),
                                )
                                .child(div().text_color(quiet).child(format!(
                                    "\u{00b7} {} {} rated",
                                    grouped(count),
                                    self.noun.1
                                ))),
                        ),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn clearing_then_activating_keeps_the_focused_star(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{Context, Render, test::TestWindowExt as _};

        struct Rating(f32);
        impl Render for Rating {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let view = cx.entity();
                ScoreRating::new("rating", self.0).on_change(move |next, _, cx| {
                    view.update(cx, |this, cx| {
                        this.0 = next;
                        cx.notify();
                    });
                })
            }
        }
        cx.update(isonomic_ui::init);
        let (rating, cx) = cx.add_window_view(|_, _| Rating(4.));
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.focus_next(cx);
            window.render_frame(cx);
            for (key, score) in [("end", 5.), ("enter", 0.), ("space", 5.)] {
                window.press(key, cx);
                assert_eq!(rating.read(cx).0, score, "after {key}");
            }
        });
    }

    #[test]
    fn reported_averages_keep_their_precision_without_changing_hit_steps() {
        for (average, step) in [(4.6, 4.5), (3.9, 4.)] {
            let value = display_score(average, 5, true, false);
            assert_eq!(spoken_score(value, 5), format!("{average} out of 5"));
            assert_eq!(display_score(average, 5, true, true), step);
            assert_eq!(snap_score(value, 5, true), step);
        }
        assert_eq!(display_score(5.4, 5, true, false), 5.);
        assert_eq!(display_score(-1., 5, true, false), 0.);
    }

    #[test]
    fn feedback_reaches_its_peak_and_settles() {
        let stars = star_frames();
        assert_eq!(stars.sample(0.), 0.6);
        assert_eq!(stars.sample(0.55), 1.22);
        assert_eq!(stars.sample(1.), 1.);
        let vote = thumb_frames();
        assert_eq!(vote.sample(0.).scale.x, 0.8);
        let peak = vote.sample(0.45);
        assert_eq!(peak.scale.x, 1.18);
        assert_ne!(thumb_transform(true, peak), thumb_transform(false, peak));
        for up in [true, false] {
            assert_eq!(
                thumb_transform(up, vote.sample(1.)),
                Transformation::default()
            );
        }
    }

    #[test]
    fn scores_snap_and_fill() {
        assert_eq!(snap_score(3.3, 5, true), 3.5);
        assert_eq!(snap_score(3.3, 5, false), 3.0);
        assert_eq!(snap_score(9.0, 5, false), 5.0);
        assert_eq!(star_fill(3.5, 2), StarFill::Full);
        assert_eq!(star_fill(3.5, 3), StarFill::Half);
        assert_eq!(star_fill(3.5, 4), StarFill::Empty);
        assert_eq!(spoken_score(3.5, 5), "3.5 out of 5");
        assert_eq!(spoken_score(4.0, 5), "4 out of 5");
        assert_eq!(spoken_score(0.0, 5), "Not rated");
        assert_eq!(keyed_score(3.0, 5, true, "right"), Some(3.5));
        assert_eq!(keyed_score(3.0, 5, false, "left"), Some(2.0));
        assert_eq!(keyed_score(5.0, 5, false, "right"), Some(5.0));
        assert_eq!(keyed_score(2.0, 5, false, "home"), Some(1.0));
        assert_eq!(keyed_score(2.0, 5, false, "end"), Some(5.0));
        assert_eq!(keyed_score(2.0, 5, false, "4"), Some(4.0));
        assert_eq!(keyed_score(2.0, 5, false, "7"), None);
        assert_eq!(keyed_score(2.0, 5, false, "x"), None);
    }

    #[test]
    fn keyboard_tracks_direction_first_step_and_clearing_policy() {
        for key in ["delete", "backspace", "0"] {
            assert_eq!(rating_key(3., 0., 5, false, true, false, key), Some(0.));
            assert_eq!(rating_key(3., 0., 5, false, false, false, key), None);
        }
        assert_eq!(rating_key(0., 0., 5, false, true, false, "down"), Some(1.));
        assert_eq!(rating_key(1., 0., 5, false, true, false, "left"), Some(1.));
        assert_eq!(rating_key(3., 0., 5, true, true, true, "home"), Some(0.5));
        assert_eq!(rating_key(3., 0., 5, true, true, true, "left"), Some(3.5));
        assert_eq!(rating_key(3., 0., 5, true, true, true, "right"), Some(2.5));
        assert_eq!(rating_key(3., 0., 5, true, true, true, "up"), Some(3.5));
    }

    #[test]
    fn activation_uses_the_row_score_and_respects_clearing() {
        for key in ["space", "enter"] {
            for rtl in [false, true] {
                assert_eq!(rating_key(0., 0., 5, false, true, rtl, key), Some(1.));
                assert_eq!(rating_key(0., 0., 5, true, false, rtl, key), Some(0.5));
                assert_eq!(rating_key(3.5, 0., 5, true, true, rtl, key), Some(0.));
                assert_eq!(rating_key(4., 0., 5, false, false, rtl, key), None);
            }
        }
    }

    #[test]
    fn cleared_star_keeps_its_position_for_activation_only() {
        for rtl in [false, true] {
            for key in ["enter", "space"] {
                assert_eq!(rating_key(0., 5., 5, false, true, rtl, key), Some(5.));
                assert_eq!(rating_key(0., 2.5, 5, true, true, rtl, key), Some(2.5));
                assert_eq!(rating_key(0., 5., 3, true, true, rtl, key), Some(3.));
            }
            assert_eq!(rating_key(0., 5., 5, false, true, rtl, "up"), Some(1.));
        }
    }

    #[isonomic_ui::test]
    fn thumbs_and_stars_are_single_stops_and_space_restores_the_cleared_radio(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use isonomic_ui::{
            Context, Render, size,
            test::{TestQueryExt as _, TestWindowExt as _},
        };
        struct View(Option<bool>, f32);
        impl Render for View {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let vote = cx.entity();
                let stars = cx.entity();
                RatingCard::new("card", "Editor")
                    .w(px(328.))
                    .vote(self.0)
                    .on_vote(move |next, _, cx| {
                        vote.update(cx, |this, cx| {
                            this.0 = next;
                            cx.notify();
                        });
                    })
                    .score(self.1)
                    .on_change(move |next, _, cx| {
                        stars.update(cx, |this, cx| {
                            this.1 = next;
                            cx.notify();
                        });
                    })
            }
        }
        cx.update(isonomic_ui::init);
        let (_, cx) = cx.add_window_view(|_, _| View(None, 4.));
        cx.update(|window, cx| {
            window.render_frame(cx);
            let group = window.find_by_label("Was this helpful?");
            assert_eq!(group.role(), Some(Role::RadioGroup));
            assert_eq!(group.bounds().size, size(px(66.), px(32.)));
            window.focus_next(cx);
            window.render_frame(cx);
            let yes = window.find_by_label("Helpful");
            assert_eq!(yes.role(), Some(Role::RadioButton));
            assert_eq!(yes.focused(), Some(true));
            window.press("right", cx);
            assert_eq!(window.find_by_label("Not helpful").checked(), Some(true));
            window.focus_next(cx);
            window.render_frame(cx);
            let group = window.find_by_label("Rate this run");
            assert_eq!(group.role(), Some(Role::RadioGroup));
            assert_eq!(group.focused(), Some(true));
            let last = "Rate 5 out of 5";
            assert_eq!(
                window.find_by_label(last).bounds().size,
                size(px(26.), px(26.))
            );
            for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                direction.set_global(cx);
                window.press("end", cx);
                assert_eq!(window.find_by_label(last).checked(), Some(true));
                let hit = window.find_by_label(last).bounds();
                window.press("enter", cx);
                assert_eq!(window.find_by_label(last).bounds(), hit);
                assert_eq!(window.find_by_label(last).checked(), Some(false));
                window.press("space", cx);
                assert_eq!(window.find_by_label(last).checked(), Some(true));
                window.press("delete", cx);
                window.press("up", cx);
                assert_eq!(
                    window.find_by_label("Rate 1 out of 5").checked(),
                    Some(true)
                );
            }
        });
    }

    #[test]
    fn words_and_counts_read_well() {
        assert_eq!(score_word(0.0), "");
        assert_eq!(score_word(4.0), "Great");
        assert_eq!(score_word(5.0), "Excellent");
        assert_eq!(grouped(2184), "2,184");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000_000), "1,000,000");
    }
}
