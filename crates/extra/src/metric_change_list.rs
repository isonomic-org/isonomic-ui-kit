// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Metric change list: a short recap of what moved over a period, one metric per row.

use std::time::Duration;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::{
    self, corner,
    spacing::{INLINE, PANEL},
};
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, StyledExt as _, h_flex, v_flex};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
    relative,
};

use crate::common::{Tone, ease_out, readable, resting_shadow};

/// Rows after this one appear together with it instead of waiting their turn.
const STAGGER_LIMIT: usize = 12;
const STAGGER_STEP_MS: f32 = 70.;
const ENTER_MS: f32 = 520.;
const HEAD_START_MS: f32 = 120.;
const ROW_HEIGHT: f32 = 52.;
const CARD_BORDER: f32 = 1.;

fn enter_delay(ix: usize) -> f32 {
    HEAD_START_MS + ix.min(STAGGER_LIMIT) as f32 * STAGGER_STEP_MS
}

/// Which way a metric moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrendDirection {
    /// The value went up.
    Up,
    /// The value went down.
    Down,
}

/// One metric and what happened to it, in words.
#[derive(Debug, Clone)]
pub struct MetricChange {
    label: SharedString,
    change: SharedString,
    tone: Tone,
    direction: Option<TrendDirection>,
}

impl MetricChange {
    /// Create a change, for example `MetricChange::new("Churn", "Down to 2.1%")`.
    pub fn new(label: impl Into<SharedString>, change: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            change: change.into(),
            tone: Tone::Neutral,
            direction: None,
        }
    }

    /// Say whether the change is good, bad or neither. Neutral shows a dash.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Point the arrow. A rise can be bad and a fall can be good, so this is
    /// separate from the tone. Defaults to down for a bad change and up otherwise.
    pub fn direction(mut self, direction: TrendDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// The arrow to draw, or `None` for the neutral dash.
    fn arrow(&self) -> Option<TrendDirection> {
        match self.tone {
            Tone::Neutral => None,
            Tone::Danger => Some(self.direction.unwrap_or(TrendDirection::Down)),
            _ => Some(self.direction.unwrap_or(TrendDirection::Up)),
        }
    }
}

/// A change in words for screen readers, such as "Churn: Down to 2.1%, falling, good".
pub fn spoken_change(change: &MetricChange) -> String {
    let way = match change.arrow() {
        None => "no change",
        Some(TrendDirection::Up) => "rising",
        Some(TrendDirection::Down) => "falling",
    };
    let verdict = match change.tone {
        Tone::Success => ", good",
        Tone::Warning => ", needs attention",
        Tone::Danger => ", bad",
        Tone::Neutral | Tone::Info => "",
    };
    format!("{}: {}, {way}{verdict}", change.label, change.change)
}

/// A card that lists what changed since last time.
#[derive(IntoElement)]
pub struct MetricChangeList {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    period: Option<SharedString>,
    icon: Option<Icon>,
    changes: Vec<MetricChange>,
    stacked: bool,
}

impl MetricChangeList {
    /// Create an empty list.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Changes".into(),
            period: None,
            icon: None,
            changes: Vec::new(),
            stacked: false,
        }
    }

    /// Set the heading. Defaults to "Changes".
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Small text at the end of the heading, such as "This week".
    pub fn period(mut self, period: impl Into<SharedString>) -> Self {
        self.period = Some(period.into());
        self
    }

    /// Replace the icon in front of the heading.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Add one change.
    pub fn change(mut self, change: MetricChange) -> Self {
        self.changes.push(change);
        self
    }

    /// Add several changes.
    pub fn changes(mut self, changes: impl IntoIterator<Item = MetricChange>) -> Self {
        self.changes.extend(changes);
        self
    }

    /// Keep each metric above its change even when both could fit side by side.
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }
}

impl Styled for MetricChangeList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for MetricChangeList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let dark = theme.is_dark();
        let tray = theme.background.blend(if dark {
            theme.popover.opacity(0.32)
        } else {
            theme.secondary_hover
        });
        let fill = if dark {
            look::mix(theme.popover, ink, 0.02)
        } else {
            theme.background
        };
        let accent = readable(theme.chart_1, tray, cx);
        let meta = readable(theme.muted_foreground, tray, cx);
        let quiet = readable(theme.muted_foreground, fill, cx);
        let line = theme.border;
        let radius = corner::panel(cx);
        let wash = theme.foreground.opacity(0.02);
        let animate = !cx.reduce_motion();
        let stacked = self.stacked;
        let inset = PANEL;
        let gap = PANEL;
        // Let flex layout choose the number of lines on the first frame
        // and on resize. Above 400 px the two columns share the space 2:3.
        let frame = (INLINE + px(CARD_BORDER)) * 2.;
        let available = px(401.) - frame - inset * 2. - gap;
        let label_basis = available * 0.4;
        let change_basis = available - label_basis;

        let mut hovers = (0..self.changes.len())
            .map(|ix| {
                look::tracked_hover_for(
                    ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("metric-hover-{ix}").into(),
                    ),
                    true,
                    Duration::from_millis(140),
                    window,
                    cx,
                )
            })
            .collect::<Vec<_>>()
            .into_iter();
        let rows = self.changes.into_iter().enumerate().map(|(ix, change)| {
            let arrow = change.arrow();
            let spoken = spoken_change(&change);
            let mark = match arrow {
                None => IconName::Minus,
                Some(TrendDirection::Up) => IconName::ArrowUp,
                Some(TrendDirection::Down) => IconName::ArrowDown,
            };
            // The hovers are built from the same rows, one per row.
            let (hover_fade, hover_on_hover) = hovers.next().expect("one hover per row");
            let row = div()
                .id(ix)
                .test_support()
                .role(Role::ListItem)
                .aria_label(spoken)
                .relative()
                .flex()
                .px(inset)
                .py(px(11.))
                .when(ix > 0, |row| row.border_t_1().border_color(line))
                .bg(crate::common::faded(wash, hover_fade))
                .on_hover(hover_on_hover)
                .map(|this| {
                    if stacked {
                        this.flex_col().gap_1()
                    } else {
                        this.flex_wrap()
                            .items_center()
                            .gap_x(gap)
                            .gap_y_1()
                            .min_h(px(ROW_HEIGHT))
                    }
                })
                .child(
                    div()
                        .font_medium()
                        .min_w_0()
                        .when(!stacked, |this| this.flex_basis(label_basis).flex_grow(2.))
                        .child(change.label),
                )
                .child(
                    h_flex()
                        .when(!stacked, |this| this.flex_basis(change_basis).flex_grow(3.))
                        .min_w_0()
                        .gap_2()
                        .when(stacked, |this| this.items_start())
                        .text_color(quiet)
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size_5()
                                .rounded(corner::md(cx))
                                .bg(change.tone.tint(cx))
                                .text_color(change.tone.color(cx))
                                .child(Icon::new(mark).size_3()),
                        )
                        .child(div().flex_1().min_w_0().child(change.change)),
                );

            if !animate {
                return row.into_any_element();
            }

            // Rows arrive one after another. Each waits its turn inside one
            // animation, so a row never flashes in before its delay is over.
            let delay = enter_delay(ix);
            let ease = ease_out();
            let total = delay + ENTER_MS;
            row.with_animation(
                ("enter", ix),
                Animation::new(Duration::from_millis(total as u64)),
                move |this, time| {
                    let progress = ((time * total - delay) / ENTER_MS).clamp(0., 1.);
                    let eased = ease.sample(progress);
                    this.opacity(eased).top(px(4. * (1. - eased)))
                },
            )
            .into_any_element()
        });

        let heading = match &self.period {
            Some(period) => format!("{}, {period}", self.title),
            None => self.title.to_string(),
        };
        v_flex()
            .id(self.id)
            .role(Role::List)
            .aria_label(heading)
            .w_full()
            .max_w(px(480.))
            .rounded(corner::outer(radius, INLINE))
            .p(INLINE)
            .bg(tray)
            .text_color(ink)
            .text_body_large()
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .pt(px(11.))
                    .pb(px(10.))
                    .px(px(18.))
                    .child(
                        h_flex()
                            .gap_2()
                            .min_w_0()
                            .font_medium()
                            .text_color(accent)
                            .child(
                                self.icon
                                    .unwrap_or_else(|| {
                                        Icon::new(isonomic_ui::assets::IconName::TextIndent)
                                    })
                                    .size_4()
                                    .flex_none()
                                    .text_color(accent),
                            )
                            .child(div().min_w_0().child(self.title)),
                    )
                    .when_some(self.period, |this, period| {
                        this.child(
                            div()
                                .max_w(relative(0.5))
                                .truncate()
                                .text_body()
                                .text_color(meta)
                                .child(period),
                        )
                    }),
            )
            .child(
                v_flex()
                    .overflow_hidden()
                    .rounded(radius)
                    .border(px(CARD_BORDER))
                    .border_color(line)
                    .bg(fill)
                    .shadow(resting_shadow(cx))
                    .children(rows),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn metric_rows_wrap_to_their_container_on_the_first_frame(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use isonomic_ui::{
            Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct Columns;
        impl Render for Columns {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let list = |id: &'static str, width, stacked| {
                    MetricChangeList::new(id)
                        .w(px(width))
                        .flex_none()
                        .stacked(stacked)
                        .change(MetricChange::new(id, "Up by 2").tone(Tone::Success))
                };
                v_flex()
                    .w(px(480.))
                    .child(list("Sales", 401., false))
                    .child(list("Profit", 400., false))
                    .child(list("Orders", 260., false))
                    .child(list("Visits", 480., true))
            }
        }

        cx.update(isonomic_ui::init);
        let (_, cx) = cx.add_window_view(|_, _| Columns);
        cx.update(|window, cx| {
            window.render_frame(cx);
            let row = |name: &str, width| {
                let line = window.find_by_label(&format!("{name}: Up by 2, rising, good"));
                assert_eq!(line.role(), Some(Role::ListItem));
                let size = line.bounds().size;
                assert_eq!(size.width, px(width) - (INLINE + px(CARD_BORDER)) * 2.);
                size.height
            };
            let side_by_side = row("Sales", 401.);
            let forced = row("Visits", 480.);
            assert_eq!(side_by_side, px(52.));
            assert_eq!(forced, px(66.));
            assert_eq!(row("Profit", 400.), forced);
            assert_eq!(row("Orders", 260.), forced);
        });
    }

    #[test]
    fn stagger_waits_for_the_header_and_caps_the_last_delay() {
        assert_eq!(enter_delay(0), 120.);
        assert_eq!(enter_delay(3) + ENTER_MS, 850.);
        assert_eq!(enter_delay(usize::MAX), enter_delay(STAGGER_LIMIT));
    }

    #[test]
    fn changes_read_in_words() {
        let churn = MetricChange::new("Churn", "Down to 2.1%")
            .tone(Tone::Success)
            .direction(TrendDirection::Down);
        assert_eq!(spoken_change(&churn), "Churn: Down to 2.1%, falling, good");
        assert_eq!(
            spoken_change(&MetricChange::new("Seats", "Same as last week")),
            "Seats: Same as last week, no change"
        );
    }

    #[test]
    fn a_neutral_change_draws_a_dash() {
        let change = MetricChange::new("Seats", "Unchanged at 40");
        assert_eq!(change.arrow(), None);
        // A direction does not turn a neutral change into an arrow.
        assert_eq!(change.direction(TrendDirection::Up).arrow(), None);
    }

    #[test]
    fn the_arrow_defaults_from_the_tone() {
        let good = MetricChange::new("Signups", "Up 8%").tone(Tone::Success);
        let bad = MetricChange::new("Refunds", "Up 3%").tone(Tone::Danger);
        assert_eq!(good.arrow(), Some(TrendDirection::Up));
        assert_eq!(bad.arrow(), Some(TrendDirection::Down));
    }

    #[test]
    fn direction_is_independent_of_tone() {
        let falling_and_good = MetricChange::new("Churn", "Down to 2%")
            .tone(Tone::Success)
            .direction(TrendDirection::Down);
        let rising_and_bad = MetricChange::new("Tickets", "Up 14%")
            .tone(Tone::Danger)
            .direction(TrendDirection::Up);
        assert_eq!(falling_and_good.arrow(), Some(TrendDirection::Down));
        assert_eq!(rising_and_bad.arrow(), Some(TrendDirection::Up));
    }
}
