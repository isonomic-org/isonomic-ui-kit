// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent time split: where an agent's time went (working, tool calls,
//! waiting on a person, idle) as a strip of thin ticks under the total, with
//! every part's time and share below.

use std::{rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{PressableExt as _, Transition, transition};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, PressTintExt as _, Sizable as _, StyledExt as _, TextRole as _,
    button::Button, h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Toggled, Window, div, prelude::FluentBuilder as _, px,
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

/// The parts' colours in order: blue, purple, pink and amber, as the
/// original paints them, then the data palette's others.
fn palette(ix: usize, cx: &App) -> Hsla {
    let theme = cx.theme();
    let blue = theme.blue;
    match ix {
        0 => blue,
        1 => purple(cx),
        2 => isonomic_ui::component::pink_500(),
        3 => theme.yellow,
        _ => isonomic_ui::component::look::data_palette(cx)
            .get(ix)
            .copied()
            .unwrap_or(theme.muted_foreground),
    }
}

/// The purple of the second part, which the header's mark shares.
fn purple(cx: &App) -> Hsla {
    cx.theme().magenta
}

fn duration_row() -> isonomic_ui::Div {
    h_flex().flex_wrap()
}

fn duration_cell() -> isonomic_ui::Div {
    // Include the colour rule and padding when fitting a two-unit duration.
    h_flex().flex_1().flex_basis(px(108.)).min_w_0()
}

impl RenderOnce for AgentTimeSplit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_hair = corner::hair(cx);
        let corner_xs = corner::xs(cx);
        let corner_md = corner::md(cx);
        let corner_full = corner::full(cx);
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
        let focused = focus
            .iter()
            .position(|handle| handle.is_focused(window))
            .filter(|_| window.last_input_was_keyboard());
        // A part pressed stays picked until pressed again.
        let pinned = window.use_keyed_state(part("pinned".into()), cx, |_, _| None::<usize>);
        let pin = *pinned.read(cx);
        let picked = focused.or(*active.read(cx)).or(pin);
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
        let ring = crate::common::focus_ring_shadow(false, cx);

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
            .h(px(22.))
            .w_full()
            .with_animation(
                part("grow".into()),
                Animation::new(Duration::from_millis(720)).with_easing(|t| 1. - (1. - t).powi(3)),
                move |this, wave| {
                    let reach = wave * (tick_count as f32 + 8.);
                    // A long strip draws its ticks closer, so it never runs
                    // past a narrow card.
                    let gap = if tick_count > 80 { 1. } else { 3. };
                    this.child(h_flex().size_full().items_end().gap(px(gap)).children(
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
                                .min_w_0()
                                .h(px(22. * grown))
                                .rounded(corner_hair)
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
        // The key above the strip: a small square of each part's colour.
        let key = h_flex()
            .flex_wrap()
            .justify_end()
            .gap_x_3()
            .gap_y_1()
            .children(parts.iter().enumerate().map(|(ix, slice)| {
                h_flex()
                    .gap_1p5()
                    .opacity(strengths[ix])
                    .child(
                        div()
                            .flex_none()
                            .size(px(8.))
                            .rounded(corner_xs)
                            .bg(colors[ix]),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(quiet)
                            .child(slice.label.clone()),
                    )
            }));
        // Under the strip, one column per part: a rule of its colour, its
        // time and its share. Pointing at one, or pressing it, picks it.
        let columns = duration_row()
            .gap_1()
            .children(parts.iter().enumerate().map(|(ix, slice)| {
                let strength = strengths[ix];
                let time = format(slice.ms.round() as u64);
                let share = share_text[ix].clone();
                let label: SharedString = format!("{}, {time}, {share}", slice.label).into();
                let active = active.clone();
                let pinned = pinned.clone();
                duration_cell()
                    .id(part(format!("part-{ix}")))
                    .role(Role::Button)
                    .aria_label(label)
                    .aria_toggled(if pin == Some(ix) {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .track_focus(&focus[ix])
                    .gap_2()
                    .px_1()
                    .py_1()
                    .rounded(corner_md)
                    .opacity(strength)
                    .press_tint(cx)
                    .when(pin == Some(ix), |this| this.bg(track))
                    .focus_visible({
                        let ring = ring.clone();
                        move |this| this.shadow(vec![ring])
                    })
                    .pressable(true)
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
                    .on_click(move |_, _, cx| {
                        pinned.update(cx, |pinned, cx| {
                            *pinned = if *pinned == Some(ix) { None } else { Some(ix) };
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(2.))
                            .h(px(30.))
                            .rounded(corner_full)
                            .bg(colors[ix]),
                    )
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(div().text_body().font_medium().text_color(ink).child(time))
                            .child(div().text_caption().text_color(quiet).child(share)),
                    )
            }));

        let action = self.on_action.clone().map(|handler| {
            Button::new(part("action".into()))
                .outline()
                .small()
                .label(self.action_label.clone())
                .child(Icon::new(CatalogIcon::ArrowRight).xsmall())
                .on_click(move |_, window, cx| handler(window, cx))
                .into_any_element()
        });

        shell(cx)
            .id(self.id.clone())
            .max_w(px(500.))
            .child(shell_header(
                Some(Icon::new(CatalogIcon::Timer).text_color(purple(cx))),
                self.title.clone(),
                None,
                action,
                cx,
            ))
            .child(
                panel(cx)
                    .p_4()
                    .v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(20.))
                                    .line_height(px(26.))
                                    .font_medium()
                                    .text_color(ink)
                                    .child((self.format)(total.round() as u64)),
                            )
                            .child(div().flex_1().min_w_0().child(key)),
                    )
                    .child(strip)
                    .child(columns),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_unit_durations_reflow_before_they_are_squeezed() {
        assert_eq!(
            duration_row().style().flex_wrap,
            Some(isonomic_ui::FlexWrap::Wrap)
        );
        let mut cell = duration_cell();
        assert_eq!(cell.style().flex_basis, Some(px(108.).into()));
        assert_eq!(cell.style().flex_grow, Some(1.));
    }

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
