// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Score rating: a row of stars for giving or showing a score, in whole or half steps, with an optional count of ratings beside it.
//!
//! Clicking a star sets the score; with half steps, the left half of a star
//! sets half. Clicking the current score again clears it when clearing is
//! on. Read-only ratings draw the same stars without handlers, and a screen
//! reader hears the score as "3.5 out of 5".
//!
//! [`RatingCard`] puts the stars where they are usually asked for: under an
//! agent's answer, with a "Was this helpful?" vote, a "Rate this run" row
//! whose word follows the score ("Great"), and a footer with the average of
//! every rating so far.

use std::rc::Rc;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

/// How much of one star a score fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarFill {
    /// The whole star.
    Full,
    /// The left half.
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
/// Home clears, End fills, and a digit picks that many stars.
pub fn keyed_score(score: f32, max: u8, half_steps: bool, key: &str) -> Option<f32> {
    let step = if half_steps { 0.5 } else { 1.0 };
    let next = match key {
        "right" | "up" => score + step,
        "left" | "down" => score - step,
        "home" => 0.0,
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

    /// Whether clicking the current score clears it. On by default.
    pub fn clearable(mut self, on: bool) -> Self {
        self.clearable = on;
        self
    }

    /// Show how many ratings the score is drawn from.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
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
        let focused = focus.as_ref().is_some_and(|f| f.is_focused(window))
            && window.last_input_was_keyboard();
        // The score under the pointer, shown in place of the real one.
        let preview = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "preview".into()),
            cx,
            |_, _| None::<f32>,
        );
        let pointed = preview.read(cx).filter(|_| self.on_change.is_some());
        let theme = cx.theme();
        let lit = theme.yellow;
        let unlit = theme.muted_foreground.opacity(0.22);
        let quiet = theme.muted_foreground;
        let score = snap_score(self.score, self.max, self.half_steps);
        let size = if self.large { px(20.) } else { px(14.) };
        let interactive = self.on_change.is_some();
        let shown = pointed.unwrap_or(score);

        let stars = (0..usize::from(self.max)).map(|ix| {
            let fill = star_fill(shown, ix);
            let zone = |part: &str, value: f32, left: bool| {
                let change = self.on_change.clone();
                let preview = preview.clone();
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
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(if self.half_steps { size / 2. } else { size })
                    .when(left, |this| this.left_0())
                    .when(!left, |this| this.right_0())
                    .cursor_pointer()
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
                    .aria_label(format!("Rate {}", spoken_score(value, self.max)))
                    .on_click(move |_, window, cx| {
                        if let Some(change) = &change {
                            change(next, window, cx);
                        }
                    })
            };
            div()
                .relative()
                .size(size)
                .flex_none()
                .child(
                    Icon::new(AssetIcon::StarRounded)
                        .with_size(size)
                        .text_color(unlit),
                )
                .when(fill != StarFill::Empty, |this| {
                    this.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .h_full()
                            .w(if fill == StarFill::Full {
                                size
                            } else {
                                size / 2.
                            })
                            .overflow_hidden()
                            .child(
                                Icon::new(AssetIcon::StarRounded)
                                    .with_size(size)
                                    .text_color(lit),
                            ),
                    )
                })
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
            .when(self.large, |this| this.gap(px(6.)))
            .when(!self.large, |this| this.gap(px(1.)))
            .role(if interactive {
                Role::Slider
            } else {
                Role::Image
            })
            .when(interactive, |this| {
                this.aria_numeric_value(f64::from(score))
                    .aria_min_numeric_value(0.0)
                    .aria_max_numeric_value(f64::from(self.max))
                    .aria_numeric_value_step(if self.half_steps { 0.5 } else { 1.0 })
            })
            .when_some(focus, |this, focus| this.track_focus(&focus))
            .when(focused, |this| {
                this.rounded(corner::sm(cx))
                    .shadow(vec![crate::common::focus_ring_shadow(false, cx)])
            })
            .when_some(self.on_change.clone(), |this, change| {
                let (max, half) = (self.max, self.half_steps);
                let preview = preview.clone();
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if let Some(next) = keyed_score(score, max, half, event.keystroke.key.as_str())
                    {
                        cx.stop_propagation();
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
            .aria_label(match self.count {
                Some(count) => format!("{}, from {count} ratings", spoken_score(score, self.max)),
                None => spoken_score(score, self.max),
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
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
            Button::new(part(if up { "helpful-yes" } else { "helpful-no" }))
                .ghost()
                .xsmall()
                .icon(if up {
                    IconName::ThumbsUp
                } else {
                    IconName::ThumbsDown
                })
                .selected(cast)
                .accessibility_label(if up { "Helpful" } else { "Not helpful" })
                .when(!cast, |this| this.text_color(quiet))
                .on_click(move |_, window, cx| {
                    if let Some(handler) = &handler {
                        handler(if cast { None } else { Some(up) }, window, cx);
                    }
                })
        };
        let score = snap_score(self.score, 5, false);
        let mut stars = ScoreRating::new(part("rate"), score).large();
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
                            .child(h_flex().gap_0p5().child(thumb(true)).child(thumb(false))),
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
                            .text_body()
                            .font_medium()
                            .text_color(ink)
                            .child(format!("Rate this {}", self.noun.0)),
                    )
                    .child(stars)
                    .child(
                        div()
                            .flex_1()
                            .text_right()
                            .text_body()
                            .text_color(quiet)
                            .child(score_word(score)),
                    ),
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
        assert_eq!(keyed_score(2.0, 5, false, "home"), Some(0.0));
        assert_eq!(keyed_score(2.0, 5, false, "end"), Some(5.0));
        assert_eq!(keyed_score(2.0, 5, false, "4"), Some(4.0));
        assert_eq!(keyed_score(2.0, 5, false, "7"), None);
        assert_eq!(keyed_score(2.0, 5, false, "x"), None);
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
