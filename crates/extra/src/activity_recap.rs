// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Activity recap: what happened while you were away, as a timeline of activity over lanes of what needs you, what failed and what's done.
//!
//! A heading says since when, how long that is and counts what is done,
//! what needs the reader and what failed. Under it a smooth line draws how
//! busy each stretch was, with a dot on every stretch that has news: red
//! for a failure, amber for something to review. Below, three lanes hold
//! the items as cards, each with the action it calls for: Review and
//! Approve for what needs you, Retry for a failure, Undo for what's done.
//! Pointing at the timeline, or Left and Right while it has focus, picks a
//! stretch out and names its counts.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, Bounds, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, canvas, div, fill, point, prelude::FluentBuilder as _, px, size,
};

use crate::common::{Tone, dashed_line, resting_shadow, smooth_through};

/// One stretch of time on the timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct RecapBucket {
    /// Its label, such as "9 am".
    pub label: SharedString,
    /// Items finished.
    pub done: u32,
    /// Items that failed.
    pub failed: u32,
    /// Items waiting for review.
    pub review: u32,
}

impl RecapBucket {
    /// Create a bucket.
    pub fn new(label: impl Into<SharedString>, done: u32, failed: u32, review: u32) -> Self {
        Self {
            label: label.into(),
            done,
            failed,
            review,
        }
    }

    /// All its items.
    pub fn total(&self) -> u32 {
        self.done + self.failed + self.review
    }
}

/// Which lane an item sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecapLane {
    /// Waits on a person.
    Review,
    /// Went wrong.
    Failed,
    /// Finished.
    Done,
}

impl RecapLane {
    const ALL: [Self; 3] = [Self::Review, Self::Failed, Self::Done];

    fn title(self) -> &'static str {
        match self {
            Self::Review => "Needs you",
            Self::Failed => "Failed",
            Self::Done => "Done",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Review => IconName::User,
            Self::Failed => IconName::TriangleAlert,
            Self::Done => IconName::CircleCheck,
        }
    }

    /// The main action's words when the item names none.
    fn default_action(self) -> &'static str {
        match self {
            Self::Review => "Approve",
            Self::Failed => "Retry",
            Self::Done => "Undo",
        }
    }
}

/// One item in a lane.
#[derive(Debug, Clone, PartialEq)]
pub struct RecapItem {
    /// Identifies it.
    pub id: SharedString,
    /// Its lane.
    pub lane: RecapLane,
    /// What it is.
    pub title: SharedString,
    /// Who did it, or what went wrong, as written.
    pub meta: SharedString,
    /// When, as written, at the line's end.
    pub time: Option<SharedString>,
    /// How many things it covered, shown as a small count.
    pub count: Option<u32>,
    /// The main action's words, such as "Merge". Each lane has its own default.
    pub action: Option<SharedString>,
    /// The icon in front of the title, such as the app it came from.
    pub icon: Option<IconName>,
}

impl RecapItem {
    /// Create an item.
    pub fn new(
        id: impl Into<SharedString>,
        lane: RecapLane,
        title: impl Into<SharedString>,
        meta: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            lane,
            title: title.into(),
            meta: meta.into(),
            time: None,
            count: None,
            action: None,
            icon: None,
        }
    }

    /// Say when it happened.
    pub fn time(mut self, time: impl Into<SharedString>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// Say how many things it covered.
    pub fn count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    /// Name the main action, for an item that needs you.
    pub fn action(mut self, action: impl Into<SharedString>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Set the icon in front of the title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Totals across buckets: done, failed, review.
pub fn recap_totals(buckets: &[RecapBucket]) -> (u32, u32, u32) {
    buckets.iter().fold((0, 0, 0), |(d, f, r), b| {
        (d + b.done, f + b.failed, r + b.review)
    })
}

/// The stretch an arrow key moves the pick to, or `None` when it stays.
fn step_pick(picked: Option<usize>, count: usize, key: &str) -> Option<Option<usize>> {
    if count == 0 {
        return None;
    }
    let next = match (key, picked) {
        ("right", None) | ("home", _) => Some(0),
        ("left", None) | ("end", _) => Some(count - 1),
        ("right", Some(ix)) => Some((ix + 1).min(count - 1)),
        ("left", Some(ix)) => Some(ix.saturating_sub(1)),
        ("escape", Some(_)) => None,
        _ => return None,
    };
    (next != picked).then_some(next)
}

type ItemHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type BucketHandler = Rc<dyn Fn(Option<usize>, &mut Window, &mut App)>;

/// What happened over a stretch of time, then by outcome.
#[derive(IntoElement)]
pub struct ActivityRecap {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    since: Option<SharedString>,
    span: Option<SharedString>,
    buckets: Vec<RecapBucket>,
    items: Vec<RecapItem>,
    picked: Option<usize>,
    on_pick: Option<BucketHandler>,
    on_open: Option<ItemHandler>,
    on_act: Option<ItemHandler>,
}

impl ActivityRecap {
    /// Create a recap.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        buckets: Vec<RecapBucket>,
        items: Vec<RecapItem>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            since: None,
            span: None,
            buckets,
            items,
            picked: None,
            on_pick: None,
            on_open: None,
            on_act: None,
        }
    }

    /// Say since when, such as "Since 6:40 pm", and how long that is, such as "13h 30m".
    pub fn since(mut self, since: impl Into<SharedString>, span: impl Into<SharedString>) -> Self {
        self.since = Some(since.into());
        self.span = Some(span.into());
        self
    }

    /// The stretch picked out, if any.
    pub fn picked(mut self, ix: Option<usize>) -> Self {
        self.picked = ix;
        self
    }

    /// Run when the pointer or the arrow keys pick a stretch, or let it go.
    pub fn on_pick(
        mut self,
        handler: impl Fn(Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }

    /// Run when Review is pressed on an item that needs you.
    pub fn on_open(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Run when an item's main action is pressed: Approve, Retry or Undo.
    pub fn on_act(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_act = Some(Rc::new(handler));
        self
    }
}

impl Styled for ActivityRecap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ActivityRecap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state((self.id.clone(), "timeline-focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let ring = focus.is_focused(window) && window.last_input_was_keyboard();
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill_color = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let danger = Tone::Danger.color(cx);
        let warning = theme.warning;
        let success = Tone::Success.color(cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let count_in = |lane: RecapLane| self.items.iter().filter(|i| i.lane == lane).count();
        let (done_n, review_n, failed_n) = (
            count_in(RecapLane::Done),
            count_in(RecapLane::Review),
            count_in(RecapLane::Failed),
        );
        let tally = |icon: IconName, n: usize, word: &'static str| {
            h_flex()
                .gap_1()
                .text_color(quiet)
                .child(Icon::new(icon).xsmall())
                .child(div().text_color(ink).font_medium().child(n.to_string()))
                .child(word)
        };
        let header = h_flex()
            .items_start()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_title().child(self.title.clone()))
                    .when(self.since.is_some() || self.span.is_some(), |this| {
                        this.child(
                            h_flex()
                                .gap_2()
                                .text_color(quiet)
                                .children(self.since.clone())
                                .children(self.span.clone().map(|span| {
                                    div()
                                        .px_1p5()
                                        .rounded(corner::sm(cx))
                                        .bg(chip)
                                        .text_caption()
                                        .text_color(ink)
                                        .child(span)
                                })),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_3()
                    .pt_1()
                    .child(tally(IconName::CircleCheck, done_n, "done"))
                    .child(tally(IconName::User, review_n, "need you"))
                    .child(tally(IconName::TriangleAlert, failed_n, "failed")),
            );

        // The timeline: a smooth line of how busy each stretch was.
        let buckets = Rc::new(self.buckets.clone());
        let count = buckets.len();
        let picked = self.picked.filter(|ix| *ix < count);
        let timeline = (count > 1).then(|| {
            let peak = buckets
                .iter()
                .map(RecapBucket::total)
                .max()
                .unwrap_or(0)
                .max(1);
            let drawn = buckets.clone();
            let plot = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    let origin = bounds.origin;
                    let n = drawn.len();
                    let x = |i: usize| i as f32 / (n - 1) as f32 * w;
                    let y = |v: u32| h - 6. - v as f32 / peak as f32 * (h - 16.);
                    for row in 0..=3 {
                        let gy = row as f32 / 3. * (h - 1.);
                        dashed_line(origin, (0., gy), (w, gy), line.opacity(0.6), window);
                    }
                    for i in 0..n {
                        let gx = x(i);
                        let mut grid = PathBuilder::stroke(px(1.));
                        grid.move_to(origin + point(px(gx), px(0.)));
                        grid.line_to(origin + point(px(gx), px(h)));
                        if let Ok(path) = grid.build() {
                            window.paint_path(path, line.opacity(0.35));
                        }
                    }
                    let points: Vec<(f32, f32)> = drawn
                        .iter()
                        .enumerate()
                        .map(|(i, b)| (x(i), y(b.total())))
                        .collect();
                    if let Some(ix) = picked {
                        window.paint_quad(fill(
                            Bounds::new(
                                origin + point(px(x(ix) - 0.5), px(0.)),
                                size(px(1.), px(h)),
                            ),
                            ink.opacity(0.4),
                        ));
                    }
                    let mut area = PathBuilder::fill();
                    area.move_to(origin + point(px(0.), px(h)));
                    area.line_to(origin + point(px(points[0].0), px(points[0].1)));
                    smooth_through(&points, origin, &mut area);
                    area.line_to(origin + point(px(w), px(h)));
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, ink.opacity(0.05));
                    }
                    let mut edge = PathBuilder::stroke(px(1.5));
                    edge.move_to(origin + point(px(points[0].0), px(points[0].1)));
                    smooth_through(&points, origin, &mut edge);
                    if let Ok(path) = edge.build() {
                        window.paint_path(path, quiet);
                    }
                    for (i, b) in drawn.iter().enumerate() {
                        let total = b.total();
                        let before = i.checked_sub(1).map_or(0, |j| drawn[j].total());
                        let after = drawn.get(i + 1).map_or(0, RecapBucket::total);
                        let peak_here = total > 0 && total >= before && total >= after;
                        let color = if b.failed > 0 {
                            danger
                        } else if b.review > 0 {
                            warning
                        } else if peak_here {
                            quiet
                        } else {
                            continue;
                        };
                        let r = if picked == Some(i) { 4.5 } else { 3.5 };
                        let (px_, py) = points[i];
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    origin + point(px(px_ - r), px(py - r)),
                                    size(px(r * 2.), px(r * 2.)),
                                ),
                                color,
                            )
                            .corner_radii(px(r)),
                        );
                    }
                },
            )
            .absolute()
            .inset_0();
            // Columns over the line, one per stretch, for the pointer.
            let columns = h_flex().absolute().inset_0().children((0..count).map(|ix| {
                let on_pick = self.on_pick.clone();
                div()
                    .id(child_id(format!("stretch-{ix}")))
                    .flex_1()
                    .h_full()
                    .on_hover(move |hovered, window, cx| {
                        if let Some(handler) = &on_pick {
                            handler(hovered.then_some(ix), window, cx);
                        }
                    })
            }));
            let words = match picked.and_then(|ix| buckets.get(ix)) {
                Some(b) => format!(
                    "{}: {} done, {} failed, {} to review",
                    b.label, b.done, b.failed, b.review
                ),
                None => String::new(),
            };
            let on_key = self.on_pick.clone();
            let key_focus = focus.clone();
            v_flex()
                .gap_1()
                .child(
                    div()
                        .id(child_id("timeline".into()))
                        .track_focus(&focus)
                        .role(Role::Image)
                        .aria_label(format!(
                            "Activity over {count} stretches{}",
                            if words.is_empty() {
                                String::new()
                            } else {
                                format!(". {words}")
                            }
                        ))
                        .relative()
                        .h(px(96.))
                        .rounded(corner::sm(cx))
                        .when(ring, |this| this.focus_ring_style(window, cx))
                        .on_key_down(move |event, window, cx| {
                            if !key_focus.is_focused(window) {
                                return;
                            }
                            let key = event.keystroke.key.as_str();
                            match (step_pick(picked, count, key), &on_key) {
                                (Some(next), Some(handler)) => {
                                    handler(next, window, cx);
                                    cx.stop_propagation();
                                }
                                // With nothing picked, Escape leaves the
                                // timeline and passes on.
                                _ if key == "escape" && !event.keystroke.modifiers.modified() => {
                                    window.blur(cx);
                                }
                                _ => {}
                            }
                        })
                        .child(plot)
                        .child(columns),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .text_caption()
                        .text_color(quiet)
                        .child(buckets[0].label.clone())
                        .child(
                            div()
                                .flex_1()
                                .text_center()
                                .text_color(ink)
                                .truncate()
                                .child(words),
                        )
                        .child(buckets[count - 1].label.clone()),
                )
        });

        // The lanes.
        let lane = |lane: RecapLane, cx: &App| {
            let items: Vec<&RecapItem> = self.items.iter().filter(|i| i.lane == lane).collect();
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .p_1p5()
                .rounded(radius_lg)
                .bg(chip)
                .child(
                    h_flex()
                        .gap_2()
                        .px_1p5()
                        .pt_1()
                        .text_color(quiet)
                        .child(Icon::new(lane.icon()).xsmall())
                        .child(div().flex_1().child(lane.title()))
                        .child(
                            div()
                                .px_1p5()
                                .rounded(corner::sm(cx))
                                .bg(cx.theme().chart_5.opacity(0.12))
                                .text_color(ink)
                                .text_caption()
                                .child(items.len().to_string()),
                        ),
                )
                .when(items.is_empty(), |this| {
                    this.child(
                        div()
                            .px_1p5()
                            .py_3()
                            .text_caption()
                            .text_color(quiet)
                            .child("Nothing here"),
                    )
                })
                .children(items.into_iter().map(|item| {
                    let act_label: SharedString = item
                        .action
                        .clone()
                        .unwrap_or_else(|| lane.default_action().into());
                    let act = {
                        let on_act = self.on_act.clone();
                        let id = item.id.clone();
                        Button::new(child_id(format!("act-{}", item.id)))
                            .small()
                            .map(|b| match lane {
                                RecapLane::Done => b.ghost(),
                                _ => b.outline(),
                            })
                            .label(act_label.clone())
                            .accessibility_label(format!("{act_label}: {}", item.title))
                            .on_click(move |_, window, cx| {
                                if let Some(handler) = &on_act {
                                    handler(&id, window, cx);
                                }
                            })
                    };
                    let review = (lane == RecapLane::Review).then(|| {
                        let on_open = self.on_open.clone();
                        let id = item.id.clone();
                        Button::new(child_id(format!("open-{}", item.id)))
                            .small()
                            .ghost()
                            .label("Review")
                            .accessibility_label(format!("Review: {}", item.title))
                            .on_click(move |_, window, cx| {
                                if let Some(handler) = &on_open {
                                    handler(&id, window, cx);
                                }
                            })
                    });
                    v_flex()
                        .gap_1()
                        .p_2p5()
                        .rounded(radius)
                        .bg(fill_color)
                        .shadow(resting_shadow(cx))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Icon::new(item.icon.clone().unwrap_or(IconName::Bot))
                                        .xsmall()
                                        .flex_none()
                                        .text_color(quiet),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .font_medium()
                                        .child(item.title.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .pl(px(20.))
                                .text_caption()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(if lane == RecapLane::Failed {
                                            danger
                                        } else {
                                            quiet
                                        })
                                        .child(item.meta.clone()),
                                )
                                .children(item.count.map(|n| {
                                    div()
                                        .flex_none()
                                        .px_1()
                                        .rounded(corner::sm(cx))
                                        .bg(chip)
                                        .child(n.to_string())
                                }))
                                .children(
                                    item.time
                                        .clone()
                                        .map(|t| div().flex_none().text_color(quiet).child(t)),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .pt_1()
                                .when(lane == RecapLane::Done, |this| {
                                    this.child(
                                        div()
                                            .px_1p5()
                                            .rounded(corner::sm(cx))
                                            .bg(success.opacity(0.12))
                                            .text_caption()
                                            .text_color(success)
                                            .child("Done"),
                                    )
                                })
                                .child(div().flex_1())
                                .children(review)
                                .child(act),
                        )
                }))
        };

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(820.))
            .gap_4()
            .p_4()
            .rounded(radius_lg)
            .bg(fill_color)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .child(header)
            .children(timeline)
            .child(
                h_flex()
                    .items_stretch()
                    .gap_2()
                    .children(RecapLane::ALL.into_iter().map(|l| lane(l, cx))),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_add_across_buckets() {
        let buckets = vec![
            RecapBucket::new("9", 4, 1, 0),
            RecapBucket::new("10", 2, 0, 3),
        ];
        assert_eq!(recap_totals(&buckets), (6, 1, 3));
        assert_eq!(buckets[1].total(), 5);
    }

    #[test]
    fn arrows_walk_the_stretches_and_escape_lets_go() {
        assert_eq!(step_pick(None, 4, "right"), Some(Some(0)));
        assert_eq!(step_pick(None, 4, "left"), Some(Some(3)));
        assert_eq!(step_pick(Some(3), 4, "right"), None);
        assert_eq!(step_pick(Some(2), 4, "left"), Some(Some(1)));
        assert_eq!(step_pick(Some(2), 4, "escape"), Some(None));
        assert_eq!(step_pick(None, 4, "escape"), None);
        assert_eq!(step_pick(None, 0, "right"), None);
    }
}
