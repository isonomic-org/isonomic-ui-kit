// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent time split: where an agent's time went (working, tool calls,
//! waiting on a person, idle) as a strip of thin ticks under the total, with
//! every part's time and share below.

use std::{rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{Transition, transition};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, px,
};

use crate::common::{panel, shell, shell_header};

type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type DurationFormat = Rc<dyn Fn(u64) -> String>;

/// The most parts shown by name; the rest share one "Other (n)".
const MAX_PARTS: usize = 4;
/// Share of the strip a part keeps while another is pointed at.
const STEPPED_BACK: f32 = 0.28;

/// One part of the agent's time.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeSlice {
    pub id: SharedString,
    pub label: SharedString,
    /// Milliseconds spent in this part.
    pub ms: f64,
    /// Overrides the part's palette colour.
    pub color: Option<Hsla>,
}

impl TimeSlice {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, ms: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ms,
            color: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// "38h 48m", "12m 5s", "4d 12h" past 100 hours.
pub fn format_duration(ms: u64) -> String {
    let seconds = ms / 1000;
    let (days, hours, minutes, secs) = (
        seconds / 86_400,
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60,
    );
    if hours >= 100 {
        format!("{days}d {}h", hours % 24)
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {secs}s")
    } else if seconds > 0 {
        format!("{secs}s")
    } else {
        format!("{ms}ms")
    }
}

/// Broken or negative times count as nothing.
fn clean(ms: f64) -> f64 {
    if ms.is_finite() && ms > 0. { ms } else { 0. }
}

/// Keeps the three largest parts when there are more than four, folding the
/// rest into one "Other (n)" that comes last. Order is otherwise kept.
pub fn fold_parts(slices: &[TimeSlice]) -> Vec<TimeSlice> {
    let slices: Vec<TimeSlice> = slices
        .iter()
        .map(|slice| TimeSlice {
            ms: clean(slice.ms),
            ..slice.clone()
        })
        .collect();
    if slices.len() <= MAX_PARTS {
        return slices;
    }
    let mut by_size: Vec<usize> = (0..slices.len()).collect();
    by_size.sort_by(|a, b| slices[*b].ms.total_cmp(&slices[*a].ms).then(a.cmp(b)));
    let kept: Vec<usize> = by_size[..MAX_PARTS - 1].to_vec();
    let rest: Vec<&TimeSlice> = (0..slices.len())
        .filter(|ix| !kept.contains(ix))
        .map(|ix| &slices[ix])
        .collect();
    let mut parts: Vec<TimeSlice> = (0..slices.len())
        .filter(|ix| kept.contains(ix))
        .map(|ix| slices[ix].clone())
        .collect();
    parts.push(TimeSlice::new(
        "other",
        format!("Other ({})", rest.len()),
        rest.iter().map(|slice| slice.ms).sum(),
    ));
    parts
}

/// Splits `total` whole units over `weights` by largest remainder, so the
/// counts always add up to `total`. Every weight above zero gets at least
/// `floor` units when the total allows it.
pub fn apportion(weights: &[f64], total: usize, floor: usize) -> Vec<usize> {
    let sum: f64 = weights.iter().map(|weight| clean(*weight)).sum();
    if sum <= 0. || total == 0 {
        return vec![0; weights.len()];
    }
    let live = weights.iter().filter(|weight| clean(**weight) > 0.).count();
    let floor = if floor * live <= total { floor } else { 0 };
    let spare = total - floor * live;
    let exact: Vec<f64> = weights
        .iter()
        .map(|weight| clean(*weight) / sum * spare as f64)
        .collect();
    let mut counts: Vec<usize> = exact
        .iter()
        .zip(weights)
        .map(|(share, weight)| share.floor() as usize + if clean(*weight) > 0. { floor } else { 0 })
        .collect();
    let mut left = total - counts.iter().sum::<usize>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|a, b| {
        (exact[*b] - exact[*b].floor())
            .total_cmp(&(exact[*a] - exact[*a].floor()))
            .then(a.cmp(b))
    });
    for ix in order.into_iter().cycle() {
        if left == 0 {
            break;
        }
        if clean(weights[ix]) > 0. {
            counts[ix] += 1;
            left -= 1;
        }
    }
    counts
}

/// Whole percentages that add up to 100; a tiny share reads "<1%".
pub fn shares(weights: &[f64]) -> Vec<String> {
    apportion(weights, 100, 0)
        .into_iter()
        .zip(weights)
        .map(|(share, weight)| {
            if share == 0 && clean(*weight) > 0. {
                "<1%".to_string()
            } else {
                format!("{share}%")
            }
        })
        .collect()
}

/// Where an agent's time went, as a card.
#[derive(IntoElement)]
pub struct AgentTimeSplit {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    slices: Vec<TimeSlice>,
    live: bool,
    ticks: usize,
    action_label: SharedString,
    on_action: Option<ActionHandler>,
    format: DurationFormat,
}

impl AgentTimeSplit {
    pub fn new(id: impl Into<ElementId>, slices: impl IntoIterator<Item = TimeSlice>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Agent time split".into(),
            slices: slices.into_iter().collect(),
            live: false,
            ticks: 60,
            action_label: "Open".into(),
            on_action: None,
            format: Rc::new(format_duration),
        }
    }

    /// Heading on the card.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The agent is at work now: the last tick of the first part shimmers.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    /// How many ticks the strip has, 12 to 160.
    pub fn ticks(mut self, ticks: usize) -> Self {
        self.ticks = ticks.clamp(12, 160);
        self
    }

    /// The button at the top end of the card.
    pub fn on_action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action_label = label.into();
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// How every time reads.
    pub fn format_duration(mut self, format: impl Fn(u64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

impl Styled for AgentTimeSplit {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn palette(ix: usize, cx: &App) -> Hsla {
    let theme = cx.theme();
    isonomic_ui::component::look::data_palette(cx)
        .get(ix)
        .copied()
        .unwrap_or(theme.muted_foreground)
}

impl RenderOnce for AgentTimeSplit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let parts = fold_parts(&self.slices);
        let weights: Vec<f64> = parts.iter().map(|slice| slice.ms).collect();
        let total: f64 = weights.iter().sum();
        let counts = apportion(&weights, self.ticks, 1);
        let share_text = shares(&weights);
        let colors: Vec<Hsla> = parts
            .iter()
            .enumerate()
            .map(|(ix, slice)| {
                let other = slice.id.as_ref() == "other" && ix == parts.len() - 1 && ix >= 3;
                slice.color.unwrap_or_else(|| {
                    if other {
                        cx.theme().muted_foreground
                    } else {
                        palette(ix, cx)
                    }
                })
            })
            .collect();

        // Which part is pointed at or focused; the rest step back.
        let active = window.use_keyed_state(part("active".into()), cx, |_, _| None::<usize>);
        let focus: Vec<_> = (0..parts.len())
            .map(|ix| {
                window
                    .use_keyed_state(part(format!("focus-{ix}")), cx, |_, cx| {
                        cx.focus_handle().tab_stop(true)
                    })
                    .read(cx)
                    .clone()
            })
            .collect();
        let focused = focus.iter().position(|handle| handle.is_focused(window));
        let picked = focused.or(*active.read(cx));
        let strengths: Vec<f32> = (0..parts.len())
            .map(|ix| {
                transition(
                    part(format!("dim-{ix}")),
                    if picked.is_some_and(|at| at != ix) {
                        STEPPED_BACK
                    } else {
                        1.
                    },
                    Transition::new(Duration::from_millis(140)),
                    window,
                    cx,
                )
            })
            .collect();

        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let ink = theme.foreground;
        let track = theme.foreground.opacity(0.08);
        let wash = isonomic_ui::component::look::ink::wash_strong(cx);

        // The tick strip: each tick says which part it belongs to.
        let owners: Rc<Vec<usize>> = Rc::new(
            counts
                .iter()
                .enumerate()
                .flat_map(|(ix, count)| std::iter::repeat_n(ix, *count))
                .collect(),
        );
        let last_working = counts
            .first()
            .filter(|count| **count > 0)
            .map(|count| count - 1);
        let tick_count = owners.len().max(1);
        let strip_colors = Rc::new(colors.clone());
        let strip_strengths = Rc::new(strengths.clone());
        let live = self.live;
        let strip = div()
            .id(part("strip".into()))
            .h(px(36.))
            .w_full()
            .with_animation(
                part("grow".into()),
                Animation::new(Duration::from_millis(720)).with_easing(|t| 1. - (1. - t).powi(3)),
                move |this, wave| {
                    let reach = wave * (tick_count as f32 + 8.);
                    this.child(h_flex().size_full().items_end().gap(px(2.)).children(
                        (0..tick_count).map(|tick| {
                            let grown = ((reach - tick as f32) / 8.).clamp(0., 1.);
                            let fill = owners
                                .get(tick)
                                .map(|owner| {
                                    strip_colors[*owner].opacity(strip_strengths[*owner].max(0.))
                                })
                                .unwrap_or(track);
                            let shimmer =
                                live && owners.get(tick) == Some(&0) && Some(tick) == last_working;
                            let bar = div()
                                .flex_1()
                                .min_w(px(1.))
                                .h(px(36. * grown))
                                .rounded(px(1.))
                                .bg(fill);
                            if shimmer {
                                bar.with_animation(
                                    "shimmer",
                                    Animation::new(Duration::from_millis(1400)).repeat(),
                                    |this, t| {
                                        let pulse = (t * std::f32::consts::TAU).cos();
                                        this.opacity(0.7 + 0.3 * pulse)
                                    },
                                )
                                .into_any_element()
                            } else {
                                bar.into_any_element()
                            }
                        }),
                    ))
                },
            );

        let format = self.format.clone();
        let legend = v_flex()
            .gap_1()
            .children(parts.iter().enumerate().map(|(ix, slice)| {
                let strength = strengths[ix];
                let time = format(slice.ms.round() as u64);
                let share = share_text[ix].clone();
                let label: SharedString = format!("{}, {time}, {share}", slice.label).into();
                let active = active.clone();
                h_flex()
                    .id(part(format!("part-{ix}")))
                    .role(Role::ListItem)
                    .aria_label(label)
                    .track_focus(&focus[ix])
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(8.))
                    .opacity(strength)
                    .hover(|this| this.bg(wash))
                    .focus_visible(|this| this.bg(track))
                    .on_hover(move |hovered, _, cx| {
                        active.update(cx, |active, cx| {
                            if *hovered {
                                *active = Some(ix);
                            } else if *active == Some(ix) {
                                *active = None;
                            }
                            cx.notify();
                        });
                    })
                    .child(div().flex_none().size(px(8.)).rounded_full().bg(colors[ix]))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .text_color(ink)
                            .child(slice.label.clone()),
                    )
                    .child(div().text_body().text_color(ink).child(time))
                    .child(
                        div()
                            .w(px(40.))
                            .text_right()
                            .text_caption()
                            .text_color(quiet)
                            .child(share),
                    )
            }));

        let action = self.on_action.clone().map(|handler| {
            Button::new(part("action".into()))
                .ghost()
                .small()
                .label(self.action_label.clone())
                .on_click(move |_, window, cx| handler(window, cx))
                .into_any_element()
        });

        shell(cx)
            .id(self.id.clone())
            .max_w(px(420.))
            .child(shell_header(
                Some(Icon::new(CatalogIcon::Timer)),
                self.title.clone(),
                Some(
                    div()
                        .child(format!("{} in all", (self.format)(total.round() as u64)))
                        .into_any_element(),
                ),
                action,
                cx,
            ))
            .child(panel(cx).p_4().v_flex().gap_4().child(strip).child(legend))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_in_the_largest_two_units() {
        assert_eq!(format_duration(139_680_000), "38h 48m");
        assert_eq!(format_duration(725_000), "12m 5s");
        assert_eq!(format_duration(9_000), "9s");
        assert_eq!(format_duration(400), "400ms");
        assert_eq!(format_duration(388_800_000), "4d 12h");
    }

    #[test]
    fn ticks_always_fill_the_strip_and_every_part_gets_one() {
        let counts = apportion(&[1000., 1., 0., 500.], 60, 1);
        assert_eq!(counts.iter().sum::<usize>(), 60);
        assert_eq!(counts[1], 1);
        assert_eq!(counts[2], 0);
        assert!(counts[0] > counts[3]);
    }

    #[test]
    fn shares_add_up_and_tiny_ones_read_below_one() {
        let weights = [333., 333., 333., 1.];
        let parts = shares(&weights);
        assert_eq!(parts[3], "<1%");
        let sum: usize = apportion(&weights, 100, 0).iter().sum();
        assert_eq!(sum, 100);
    }

    #[test]
    fn more_than_four_parts_keep_the_three_largest() {
        let slices = [
            TimeSlice::new("a", "A", 10.),
            TimeSlice::new("b", "B", 50.),
            TimeSlice::new("c", "C", -4.),
            TimeSlice::new("d", "D", 30.),
            TimeSlice::new("e", "E", 20.),
        ];
        let parts = fold_parts(&slices);
        let ids: Vec<&str> = parts.iter().map(|part| part.id.as_ref()).collect();
        assert_eq!(ids, ["b", "d", "e", "other"]);
        assert_eq!(parts[3].label.as_ref(), "Other (2)");
        assert_eq!(parts[3].ms, 10.);
    }
}
