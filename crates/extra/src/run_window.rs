// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run window: when an agent may run, as a block on a time ruler with the
//! agent's mark and a thin line for now. The window and its two grips can
//! be dragged or moved with the arrow keys.

use std::{cell::Cell, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{TestSupportExt as _, Transition, transition};
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, TextRole as _, avatar::Avatar, h_flex,
    v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, Bounds, ElementId, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas,
    container_query, div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, px,
};

use crate::common::{panel, raised_icon_tile, shell, shell_header_with_tile};

type ChangeHandler = Rc<dyn Fn(u32, u32, &mut Window, &mut App)>;
type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

const CLOCK_WIDTH: f32 = 40.;
const CLOCK_GAP: f32 = 4.;
const PAIR_WIDTH: f32 = CLOCK_WIDTH * 2. + CLOCK_GAP;

/// Reserve the selected times before fitting the quieter ruler ends.
/// Close times share one label and never compete for the same pixels.
fn clock_placement(width: f32, left: f32, right: f32) -> (f32, Option<f32>, bool, bool) {
    let position =
        |fraction: f32, span: f32| (width * fraction - span / 2.).clamp(0., (width - span).max(0.));
    let from = position(left, CLOCK_WIDTH);
    let to = position(right, CLOCK_WIDTH);
    let (first, second, last) = if to - from >= CLOCK_WIDTH + CLOCK_GAP {
        (from, Some(to), to + CLOCK_WIDTH)
    } else {
        let at = position((left + right) / 2., PAIR_WIDTH);
        (at, None, at + PAIR_WIDTH)
    };
    let needed = CLOCK_WIDTH + CLOCK_GAP;
    (first, second, first >= needed, width - last >= needed)
}

/// Height of the ruler's track.
const TRACK: f32 = 38.;
/// How far the track's grey fades in from each end.
const TRACK_FADE: f32 = 48.;
/// Width of a grip's hit area.
const GRIP: f32 = 12.;

/// Which part of the window is being moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Window,
    Start,
    End,
}

/// The agent that runs in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowAgent {
    pub id: SharedString,
    pub name: SharedString,
}

/// "09:00"; minutes past midnight wrap round the clock.
pub fn clock(minutes: u32) -> String {
    let minutes = minutes % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// "1h 30m", "45m", "2h".
pub fn span(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// Snaps to the step and keeps the window inside the ruler and at least two
/// steps long.
pub fn settle(start: i64, end: i64, range: (u32, u32), step: u32) -> (u32, u32) {
    let (low, high) = (range.0 as i64, range.1 as i64);
    let step = step.max(1) as i64;
    let snap = |at: i64| ((at - low) as f64 / step as f64).round() as i64 * step + low;
    let least = (2 * step).min(high - low);
    let (mut start, mut end) = (snap(start), snap(end));
    if end - start < least {
        end = start + least;
    }
    if end > high {
        start -= end - high;
        end = high;
    }
    if start < low {
        end = (end + low - start).min(high);
        start = low;
    }
    (start as u32, end as u32)
}

/// Moves one part by `delta` minutes: the whole window keeps its length, a
/// grip moves its own end.
pub fn nudge(
    handle: Handle,
    (start, end): (u32, u32),
    delta: i64,
    range: (u32, u32),
    step: u32,
) -> (u32, u32) {
    let (start, end) = (start as i64, end as i64);
    match handle {
        Handle::Window => {
            let length = end - start;
            let moved = (start + delta).clamp(range.0 as i64, range.1 as i64 - length);
            settle(moved, moved + length, range, step)
        }
        Handle::Start => {
            let least = 2 * step.max(1) as i64;
            settle((start + delta).min(end - least), end, range, step)
        }
        Handle::End => {
            let least = 2 * step.max(1) as i64;
            settle(start, (end + delta).max(start + least), range, step)
        }
    }
}

/// How the ruler's ticks fall: every 15 minutes, every hour or every three.
pub fn tick_every(range: (u32, u32)) -> u32 {
    match range.1.saturating_sub(range.0) {
        0..=240 => 15,
        241..=720 => 60,
        _ => 180,
    }
}

/// The line under the ruler: the window's length and when it runs.
pub fn status(label: &str, start: u32, end: u32, now: Option<u32>) -> String {
    let length = span(end - start);
    match now {
        Some(now) if now < start => format!("{label} · {length} · starts in {}", span(start - now)),
        Some(now) if now < end => format!("{label} · {length} · running, {} left", span(end - now)),
        Some(_) => format!("{label} · {length} · ended"),
        None => format!("{label} · {length} · {} to {}", clock(start), clock(end)),
    }
}

/// When the window runs, for the right of the line under the ruler:
/// "Starts in 25m", "Running, 40m left", "Ended" or "09:00 to 10:00".
fn when_line(start: u32, end: u32, now: Option<u32>) -> String {
    match now {
        Some(now) if now < start => format!("Starts in {}", span(start - now)),
        Some(now) if now < end => format!("Running, {} left", span(end - now)),
        Some(_) => "Ended".to_string(),
        None => format!("{} to {}", clock(start), clock(end)),
    }
}

/// When an agent may run, as a card.
#[derive(IntoElement)]
pub struct RunWindow {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    range: (u32, u32),
    start: u32,
    end: u32,
    now: Option<u32>,
    step: u32,
    agent: Option<WindowAgent>,
    label: SharedString,
    on_change: Option<ChangeHandler>,
    action_label: SharedString,
    on_action: Option<ActionHandler>,
}

impl RunWindow {
    /// A window from `start` to `end` on a ruler over `range`, all in minutes
    /// from midnight.
    pub fn new(id: impl Into<ElementId>, range: (u32, u32), start: u32, end: u32) -> Self {
        let range = (range.0, range.1.max(range.0 + 10));
        let (start, end) = settle(start as i64, end as i64, range, 5);
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Run window".into(),
            range,
            start,
            end,
            now: None,
            step: 5,
            agent: None,
            label: "Run".into(),
            on_change: None,
            action_label: "Open".into(),
            on_action: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Now, in minutes from midnight.
    pub fn now(mut self, now: u32) -> Self {
        self.now = Some(now);
        self
    }

    /// What the window snaps to, in minutes.
    pub fn step(mut self, step: u32) -> Self {
        self.step = step.max(1);
        (self.start, self.end) = settle(self.start as i64, self.end as i64, self.range, self.step);
        self
    }

    /// The agent that runs in the window: its mark and name sit inside it.
    pub fn agent(mut self, id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        self.agent = Some(WindowAgent {
            id: id.into(),
            name: name.into(),
        });
        self
    }

    /// What runs, under the ruler.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Makes the window movable.
    pub fn on_change(
        mut self,
        handler: impl Fn(u32, u32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action_label = label.into();
        self.on_action = Some(Rc::new(handler));
        self
    }
}

impl Styled for RunWindow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Where a drag started: which part, the pointer's x and the window then.
#[derive(Clone, Copy)]
struct Drag {
    handle: Handle,
    from_x: Pixels,
    start: u32,
    end: u32,
}

impl RenderOnce for RunWindow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: &str| ElementId::NamedChild(self.id.clone().into(), name.into());
        let (low, high) = self.range;
        let width_min = (high - low) as f32;
        let fraction = |minutes: u32| (minutes.clamp(low, high) - low) as f32 / width_min;

        let bounds = window
            .use_keyed_state(part("bounds"), cx, |_, _| {
                Rc::new(Cell::new(Bounds::default()))
            })
            .read(cx)
            .clone();
        let drag = window.use_keyed_state(part("drag"), cx, |_, _| None::<Drag>);
        let focus: Vec<_> = ["focus-window", "focus-start", "focus-end"]
            .iter()
            .map(|name| {
                window
                    .use_keyed_state(part(name), cx, |_, cx| cx.focus_handle().tab_stop(true))
                    .read(cx)
                    .clone()
            })
            .collect();

        let glide = Transition::new(Duration::from_millis(180));
        let left = transition(
            part("left"),
            fraction(self.start),
            glide.clone(),
            window,
            cx,
        );
        let right = transition(part("right"), fraction(self.end), glide, window, cx);
        let now_at = self
            .now
            .filter(|now| (low..=high).contains(now))
            .map(fraction);
        let running = self
            .now
            .is_some_and(|now| now >= self.start && now < self.end);

        let theme = cx.theme();
        // Pink into red, as the window's colours: the pink is the theme's
        // red turned round to a rose hue, so it is not purple.
        let pink = Hsla {
            h: 0.915,
            ..theme.red
        };
        let (from, to) = (pink, theme.red);
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let track = theme.foreground.opacity(0.05);
        let tick_ink = theme.foreground.opacity(0.14);
        let on_window = theme.background;

        let movable = self.on_change.is_some();
        let (range, step) = (self.range, self.step);
        let (start, end) = (self.start, self.end);
        let change = self.on_change.clone();
        let apply = Rc::new(move |next: (u32, u32), window: &mut Window, cx: &mut App| {
            if next != (start, end)
                && let Some(change) = &change
            {
                change(next.0, next.1, window, cx);
            }
        });

        // Ticks across the ruler.
        let every = tick_every(range);
        let first = low.div_ceil(every) * every;
        let ticks: Vec<f32> = (first..=high)
            .step_by(every as usize)
            .map(fraction)
            .collect();

        let measure = {
            let bounds = bounds.clone();
            canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                .absolute()
                .inset_0()
        };

        // The window block: red into amber, strong behind now while it runs.
        let behind = now_at
            .filter(|_| running)
            .map(|now| ((now - left) / (right - left).max(0.001)).clamp(0., 1.));
        // While it runs, the part still ahead is a little fainter.
        let ahead = if behind.is_some() { 0.75 } else { 1. };
        let block = {
            let name = self.agent.as_ref().map(|agent| agent.name.clone());
            let mark = self.agent.as_ref().map(|agent| {
                let avatar = Avatar::new().name(agent.name.clone()).with_size(px(20.));
                if running {
                    div()
                        .child(avatar)
                        .with_animation(
                            part("twinkle"),
                            Animation::new(Duration::from_millis(1600)).repeat(),
                            |this, t| this.opacity(0.75 + 0.25 * (t * std::f32::consts::TAU).cos()),
                        )
                        .into_any_element()
                } else {
                    avatar.into_any_element()
                }
            });
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(isonomic_ui::relative(left))
                .w(isonomic_ui::relative((right - left).max(0.)))
                .rounded(corner::container(cx))
                .overflow_hidden()
                // A full-strength pink-to-red bar with a soft glow under it.
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(from.opacity(ahead), 0.),
                    linear_color_stop(to.opacity(ahead), 1.),
                ))
                .shadow(vec![isonomic_ui::BoxShadow {
                    color: to.opacity(0.3),
                    offset: isonomic_ui::point(px(0.), px(4.)),
                    blur_radius: px(14.),
                    spread_radius: px(-2.),
                    inset: false,
                }])
                .when_some(behind, |this, behind| {
                    this.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(isonomic_ui::relative(behind))
                            .overflow_hidden()
                            // The full window's gradient, cut at now, so the
                            // strong part matches the faint part's colours.
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .w(isonomic_ui::relative(1. / behind.max(0.001)))
                                    .bg(linear_gradient(
                                        90.,
                                        linear_color_stop(from, 0.),
                                        linear_color_stop(to, 1.),
                                    )),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .w(px(24.))
                                    .bg(on_window.opacity(0.25))
                                    .with_animation(
                                        part("sweep"),
                                        Animation::new(Duration::from_millis(1800)).repeat(),
                                        |this, t| this.left(isonomic_ui::relative(t * 1.2 - 0.2)),
                                    ),
                            ),
                    )
                })
                .child(
                    h_flex()
                        .absolute()
                        .inset_0()
                        .pl_2()
                        .pr(px(GRIP + 6.))
                        .gap_2()
                        .items_center()
                        .children(mark)
                        .when_some(name, |this, name| {
                            this.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_body_large()
                                    .font_medium()
                                    .text_color(on_window)
                                    .child(name),
                            )
                        }),
                )
        };

        // A grip or the window as a keyboard slider.
        let slider = |handle: Handle, focus_ix: usize, words: String| {
            let apply = apply.clone();
            let drag = drag.clone();
            let id = match handle {
                Handle::Window => "window",
                Handle::Start => "start",
                Handle::End => "end",
            };
            div()
                .id(part(id))
                .test_support()
                .track_focus(&focus[focus_ix])
                .role(Role::Slider)
                .aria_label(words)
                .when(movable, |this| {
                    let apply_keys = apply.clone();
                    this.cursor(if handle == Handle::Window {
                        isonomic_ui::CursorStyle::OpenHand
                    } else {
                        isonomic_ui::CursorStyle::ResizeLeftRight
                    })
                    // A light wash while hovered and a stronger one while
                    // held, over the window's own colours.
                    .hover(move |style| style.bg(on_window.opacity(0.16)))
                    .active(move |style| style.bg(on_window.opacity(0.32)))
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        let size = if event.keystroke.modifiers.shift {
                            30
                        } else {
                            step as i64
                        };
                        let delta = match event.keystroke.key.as_str() {
                            "left" => -size,
                            "right" => size,
                            _ => return,
                        };
                        apply_keys(nudge(handle, (start, end), delta, range, step), window, cx);
                        cx.stop_propagation();
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        move |event, window, cx| {
                            drag.update(cx, |drag, _| {
                                *drag = Some(Drag {
                                    handle,
                                    from_x: event.position.x,
                                    start,
                                    end,
                                })
                            });
                            window.prevent_default();
                            cx.stop_propagation();
                        },
                    )
                })
        };

        let window_words = format!("Run window, {} to {}", clock(start), clock(end));
        let grips = v_flex()
            .absolute()
            .inset_0()
            .child(
                slider(Handle::Window, 0, window_words)
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(isonomic_ui::relative(left))
                    .w(isonomic_ui::relative((right - left).max(0.)))
                    .rounded(corner::container(cx))
                    .focus_visible(|this| this.border_2().border_color(ink)),
            )
            .children(
                [
                    (Handle::Start, 1, left, format!("Start, {}", clock(start))),
                    (Handle::End, 2, right, format!("End, {}", clock(end))),
                ]
                .into_iter()
                .map(|(handle, ix, at, words)| {
                    // The end grip sits just inside the window's right end as
                    // a short light bar; the start grip shows its bar while
                    // hovered or focused, so the agent's mark has the left end.
                    let is_end = handle == Handle::End;
                    let keyed =
                        movable && focus[ix].is_focused(window) && window.last_input_was_keyboard();
                    let bar = div()
                        .w(px(3.))
                        .h(px(18.))
                        .rounded_full_style(cx)
                        .bg(on_window)
                        .when((!movable || !is_end) && !keyed, |this| this.opacity(0.));
                    let group: SharedString = format!("run-window-grip-{ix}").into();
                    slider(handle, ix, words)
                        .group(group.clone())
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(isonomic_ui::relative(at))
                        .ml(px(if is_end { -GRIP - 2. } else { 2. }))
                        .w(px(GRIP))
                        .rounded(corner::sm(cx))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(bar.when(movable, |this| {
                            this.group_hover(group, |style| style.opacity(1.))
                        }))
                }),
            );

        let ruler =
            {
                let drag = drag.clone();
                let drag_up = drag.clone();
                let apply = apply.clone();
                div()
                    .id(part("ruler"))
                    .relative()
                    .h(px(TRACK))
                    .rounded(corner::container(cx))
                    // The grey fades in from both ends rather than stopping at a
                    // hard edge.
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .child(div().h_full().w(px(TRACK_FADE)).flex_none().bg(
                                linear_gradient(
                                    90.,
                                    linear_color_stop(track.opacity(0.), 0.),
                                    linear_color_stop(track, 1.),
                                ),
                            ))
                            .child(div().h_full().flex_1().bg(track))
                            .child(div().h_full().w(px(TRACK_FADE)).flex_none().bg(
                                linear_gradient(
                                    90.,
                                    linear_color_stop(track, 0.),
                                    linear_color_stop(track.opacity(0.), 1.),
                                ),
                            )),
                    )
                    .child(measure)
                    .children(ticks.iter().map(|at| {
                        div()
                            .absolute()
                            .bottom(px(4.))
                            .h(px(6.))
                            .w(px(1.))
                            .left(isonomic_ui::relative(*at))
                            .bg(tick_ink)
                    }))
                    .child(block)
                    .when_some(now_at, |this, now| {
                        this.child(
                            div()
                                .absolute()
                                .top(px(-4.))
                                .bottom(px(-4.))
                                .left(isonomic_ui::relative(now))
                                .w(px(1.5))
                                .bg(ink),
                        )
                    })
                    .child(grips)
                    .on_mouse_move(move |event, window, cx| {
                        let Some(at) = *drag.read(cx) else {
                            return;
                        };
                        if !event.dragging() {
                            return;
                        }
                        let width = bounds.get().size.width.to_f64().max(1.) as f32;
                        let delta_px = (event.position.x - at.from_x).to_f64() as f32;
                        let delta = (delta_px / width * width_min).round() as i64;
                        apply(
                            nudge(at.handle, (at.start, at.end), delta, range, step),
                            window,
                            cx,
                        );
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        drag_up.update(cx, |drag, _| *drag = None)
                    })
            };

        // Times over the ruler: the window's own, and the ruler's ends when
        // they are not too close to the window's.
        let times = container_query(move |size, _, _| {
            let (first, second, show_low, show_high) =
                clock_placement(size.width.as_f32(), left, right);
            let mark = |fraction: f32, strong: bool| {
                div()
                    .absolute()
                    .bottom_0()
                    .left(isonomic_ui::relative(fraction))
                    .ml(px(if fraction >= 1. { -1. } else { 0. }))
                    .w(px(1.))
                    .h(px(4.))
                    .bg(if strong { ink } else { tick_ink })
            };
            let time = |offset: f32, span: f32, text: String| {
                div()
                    .absolute()
                    .left(px(offset))
                    .w(px(span))
                    .text_center()
                    .text_color(ink)
                    .child(text)
            };
            div()
                .size_full()
                .relative()
                .text_body()
                .text_color(quiet)
                .when(show_low, |this| {
                    this.child(div().absolute().left_0().child(clock(low)))
                        .child(mark(0., false))
                })
                .when(show_high, |this| {
                    this.child(div().absolute().right_0().child(clock(high)))
                        .child(mark(1., false))
                })
                .map(|this| {
                    if let Some(second) = second {
                        this.child(time(first, CLOCK_WIDTH, clock(start)))
                            .child(time(second, CLOCK_WIDTH, clock(end)))
                            .child(mark(left, true))
                            .child(mark(right, true))
                    } else {
                        this.child(time(
                            first,
                            PAIR_WIDTH,
                            format!("{}–{}", clock(start), clock(end)),
                        ))
                        .child(mark((left + right) / 2., true))
                    }
                })
        })
        .w_full()
        .h(px(24.))
        .flex_none();

        let footer = h_flex()
            .justify_between()
            .gap_3()
            .text_body()
            .text_color(quiet)
            .child(
                h_flex()
                    .min_w_0()
                    .child(div().truncate().text_color(ink).child(self.label.clone()))
                    .child(div().flex_none().child(format!(" · {}", span(end - start)))),
            )
            .child(div().flex_none().child(when_line(start, end, self.now)));
        let action = self.on_action.clone().map(|handler| {
            crate::common::shell_action(
                part("action"),
                self.action_label.clone(),
                move |window, cx| handler(window, cx),
            )
            .into_any_element()
        });

        shell(cx)
            .id(self.id.clone())
            .max_w(px(520.))
            .child(shell_header_with_tile(
                Some(raised_icon_tile(
                    Icon::new(CatalogIcon::Calendar).text_color(to),
                    cx,
                )),
                crate::common::shell_action_title(self.title.clone()),
                None,
                action,
                cx,
            ))
            .child(
                panel(cx)
                    .p_4()
                    .v_flex()
                    .gap_2()
                    .child(times)
                    .child(ruler)
                    .child(footer),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_selected_times_before_adding_the_ruler_ends() {
        let narrow = clock_placement(290., 1. / 6., 7. / 12.);
        assert!(narrow.1.is_some() && !narrow.2 && narrow.3);
        let wide = clock_placement(460., 1. / 6., 7. / 12.);
        assert!(wide.1.is_some() && wide.2 && wide.3);
        assert_eq!(clock_placement(290., 0.97, 1.), (206., None, true, false));
        assert_eq!(clock_placement(290., 0., 0.05), (0., None, false, true));
    }

    #[test]
    fn times_wrap_round_the_clock() {
        assert_eq!(clock(510), "08:30");
        assert_eq!(clock(1500), "01:00");
        assert_eq!(span(90), "1h 30m");
        assert_eq!(span(45), "45m");
        assert_eq!(span(120), "2h");
    }

    #[test]
    fn the_window_stays_inside_and_two_steps_long() {
        assert_eq!(settle(500, 503, (510, 690), 5), (510, 520));
        assert_eq!(settle(680, 700, (510, 690), 5), (670, 690));
        assert_eq!(settle(602, 648, (510, 690), 5), (600, 650));
    }

    #[test]
    fn moving_the_window_keeps_its_length_and_grips_move_one_end() {
        let range = (510, 690);
        assert_eq!(nudge(Handle::Window, (540, 600), 30, range, 5), (570, 630));
        assert_eq!(nudge(Handle::Window, (640, 680), 30, range, 5), (650, 690));
        assert_eq!(nudge(Handle::Start, (540, 600), 55, range, 5), (590, 600));
        assert_eq!(nudge(Handle::End, (540, 600), -5, range, 5), (540, 595));
    }

    #[test]
    fn ticks_follow_the_ruler_and_the_line_says_when() {
        assert_eq!(tick_every((510, 690)), 15);
        assert_eq!(tick_every((480, 1080)), 60);
        assert_eq!(tick_every((0, 1440)), 180);
        assert_eq!(
            status("Run", 540, 600, Some(515)),
            "Run · 1h · starts in 25m"
        );
        assert_eq!(
            status("Run", 540, 600, Some(560)),
            "Run · 1h · running, 40m left"
        );
        assert_eq!(status("Run", 540, 600, Some(610)), "Run · 1h · ended");
        assert_eq!(when_line(540, 600, Some(515)), "Starts in 25m");
        assert_eq!(when_line(540, 600, Some(560)), "Running, 40m left");
        assert_eq!(when_line(540, 600, None), "09:00 to 10:00");
    }
}
