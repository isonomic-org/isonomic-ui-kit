// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run schedule board: a week of hour slots where limited assistant sessions are placed by dragging, or by an auto mode.
//!
//! Days run across, hours down. A scheduled session is a tile in its slot;
//! a session still to place waits in the "To schedule" column on the left.
//! Dragging a session onto a slot schedules it there; dragging it back to
//! the column unschedules it. From the keyboard, Tab reaches each session:
//! Enter places a waiting one, the arrows move a placed one a day or an
//! hour, and Escape sends it back. Each day has a cap on hours of sessions,
//! shown as a bar in its header, and a day past its cap turns red. The
//! Auto and Manual switch asks the owner to place everything.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, ThemeStyled as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{
    KeyStopExt as _, Tone, focus_ring_shadow, lifted_shadow, pixel_mark, resting_shadow,
};

/// One session to run.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledSession {
    /// Identifies it.
    pub id: SharedString,
    /// What it is.
    pub label: SharedString,
    /// How many hours it takes.
    pub hours: u32,
    /// Where it sits: day (0 is the first) and start hour, if placed.
    pub slot: Option<(usize, u32)>,
    /// Its icon.
    pub icon: Option<CatalogIcon>,
    /// Who runs it.
    pub agent: Option<SharedString>,
    /// More about it, in a few words.
    pub detail: Option<SharedString>,
    /// What it covers, each a count with an icon.
    pub counts: Vec<(CatalogIcon, SharedString)>,
    /// How much of the allowance it takes, in percent.
    pub share: Option<u32>,
}

impl ScheduledSession {
    /// Create a session still to place.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, hours: u32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hours: hours.max(1),
            slot: None,
            icon: None,
            agent: None,
            detail: None,
            counts: Vec::new(),
            share: None,
        }
    }

    /// Give it an icon.
    pub fn icon(mut self, icon: CatalogIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Say who runs it.
    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// Say more about it, in a few words.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Add something it covers, such as 38 receipts.
    pub fn count(mut self, icon: CatalogIcon, count: impl Into<SharedString>) -> Self {
        self.counts.push((icon, count.into()));
        self
    }

    /// Say how much of the allowance it takes, in percent.
    pub fn share(mut self, percent: u32) -> Self {
        self.share = Some(percent);
        self
    }

    /// The line under its name: who runs it, then what it does.
    fn words(&self) -> Option<String> {
        match (&self.agent, &self.detail) {
            (Some(agent), Some(detail)) => Some(format!("{agent} \u{b7} {detail}")),
            (Some(one), None) | (None, Some(one)) => Some(one.to_string()),
            (None, None) => None,
        }
    }

    /// Place it.
    pub fn at(mut self, day: usize, hour: u32) -> Self {
        self.slot = Some((day, hour));
        self
    }
}

/// Hours booked on a day.
pub fn day_load(sessions: &[ScheduledSession], day: usize) -> u32 {
    sessions
        .iter()
        .filter(|s| s.slot.is_some_and(|(d, _)| d == day))
        .map(|s| s.hours)
        .sum()
}

/// Whether a session placed at `slot` would overlap another one.
pub fn clashes(sessions: &[ScheduledSession], id: &str, hours: u32, slot: (usize, u32)) -> bool {
    sessions.iter().any(|s| {
        s.id.as_ref() != id
            && s.slot
                .is_some_and(|(d, h)| d == slot.0 && h < slot.1 + hours && slot.1 < h + s.hours)
    })
}

/// Where a key moves a session, if it moves: `Some(None)` sends it back to
/// the tray, `Some(Some(slot))` places it. A waiting session goes to the
/// first slot that fits with Enter, Space or the right arrow; a placed one
/// steps a day with the side arrows and an hour with up and down, and goes
/// back with Escape, Delete or Backspace. A step that would clash, run past
/// the hours shown or go over the day's cap does nothing.
pub fn key_move(
    sessions: &[ScheduledSession],
    id: &str,
    key: &str,
    days: usize,
    hours: (u32, u32),
    cap: u32,
) -> Option<Option<(usize, u32)>> {
    let s = sessions.iter().find(|s| s.id.as_ref() == id)?;
    let fits = |day: usize, hour: u32| {
        let already = s.slot.is_some_and(|(d, _)| d == day);
        let load = day_load(sessions, day) + if already { 0 } else { s.hours };
        day < days
            && hour >= hours.0
            && hour + s.hours <= hours.1
            && load <= cap
            && !clashes(sessions, id, s.hours, (day, hour))
    };
    match (s.slot, key) {
        (None, "enter" | "space" | "right") => (0..days)
            .flat_map(|day| (hours.0..hours.1).map(move |hour| (day, hour)))
            .find(|(day, hour)| fits(*day, *hour))
            .map(Some),
        (None, _) => None,
        (Some(_), "escape" | "delete" | "backspace") => Some(None),
        (Some((day, hour)), key) => {
            let to = match key {
                "left" => (day.checked_sub(1)?, hour),
                "right" => (day + 1, hour),
                "up" => (day, hour.checked_sub(1)?),
                "down" => (day, hour + 1),
                _ => return None,
            };
            fits(to.0, to.1).then_some(Some(to))
        }
    }
}

/// A session as it is drawn: its icon and name, then who runs it, then what
/// it covers, as far as there is room.
fn face(s: &ScheduledSession, lines: usize, show_hours: bool, cx: &App) -> isonomic_ui::Div {
    let strong = look::ink::strong(cx);
    let subtle = cx.theme().foreground.opacity(0.5);
    let small = |this: isonomic_ui::Div| this.text_size(px(11.)).line_height(px(14.));
    let hours = format!("{}h", s.hours);
    let last = s.share.map(|n| format!("{n}%"));
    v_flex()
        .min_w_0()
        .gap(px(1.))
        .child(
            h_flex()
                .gap_1p5()
                .text_size(px(12.))
                .line_height(px(15.))
                .children(
                    s.icon
                        .map(|icon| Icon::new(icon).xsmall().text_color(subtle)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_medium()
                        .text_color(strong)
                        .child(s.label.clone()),
                )
                .when(show_hours, |this| {
                    this.child(div().flex_none().text_color(subtle).child(hours))
                }),
        )
        .children(s.words().filter(|_| lines > 1).map(|words| {
            small(div())
                .when(s.icon.is_some(), |this| this.pl(px(18.)))
                .truncate()
                .text_color(subtle)
                .child(words)
        }))
        .when(
            lines > 2 && (!s.counts.is_empty() || last.is_some()),
            |this| {
                this.child(
                    small(h_flex())
                        .pt(px(3.))
                        .gap_2()
                        .when(s.icon.is_some(), |this| this.pl(px(18.)))
                        .text_color(subtle)
                        .children(s.counts.iter().map(|(icon, count)| {
                            h_flex()
                                .gap_1()
                                .child(Icon::new(*icon).size(px(11.)))
                                .child(count.clone())
                        }))
                        .child(div().flex_1())
                        .children(last.map(|last| {
                            div()
                                .px_1()
                                .rounded(corner::sm(cx))
                                .bg(look::ink::wash_strong(cx))
                                .font_medium()
                                .child(last)
                        })),
                )
            },
        )
}

#[derive(Clone)]
struct DraggedSession {
    id: SharedString,
    session: ScheduledSession,
    show_hours: bool,
}

impl Render for DraggedSession {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(WAITING_W - 12.))
            .p_2()
            .rounded(cx.theme().radius + px(1.))
            .bg(cx.theme().background)
            .shadow(lifted_shadow(cx))
            .child(face(&self.session, 3, self.show_hours, cx))
    }
}

type PlaceHandler = Rc<dyn Fn(&SharedString, Option<(usize, u32)>, &mut Window, &mut App)>;
type AutoHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A week of slots for limited sessions.
#[derive(IntoElement)]
pub struct RunScheduleBoard {
    id: ElementId,
    style: StyleRefinement,
    days: Vec<SharedString>,
    hours: (u32, u32),
    cap: u32,
    sessions: Vec<ScheduledSession>,
    on_place: Option<PlaceHandler>,
    on_auto: Option<AutoHandler>,
    title: SharedString,
    auto: bool,
    now: Option<(usize, f32)>,
    session_hours: Option<u32>,
}

impl RunScheduleBoard {
    /// Create a board with day names, the first and last hour shown, and a daily cap in hours.
    pub fn new(
        id: impl Into<ElementId>,
        days: Vec<SharedString>,
        hours: (u32, u32),
        cap: u32,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            days,
            hours: (hours.0, hours.1.max(hours.0 + 1)),
            cap,
            sessions: Vec::new(),
            on_place: None,
            on_auto: None,
            title: "This week".into(),
            auto: false,
            now: None,
            session_hours: None,
        }
    }

    /// Lay the days out in sessions of this many hours instead of single
    /// hours: each session is a slot that holds any number of tasks, with a
    /// bar of how much of its allowance they take (their shares added up).
    /// A task placed in a session sits at the session's first hour.
    pub fn session_hours(mut self, hours: u32) -> Self {
        self.session_hours = Some(hours.max(1));
        self
    }

    /// Set the heading. Defaults to "This week".
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Show the Auto side of the mode switch as chosen.
    pub fn auto(mut self, auto: bool) -> Self {
        self.auto = auto;
        self
    }

    /// Draw a line at the current time: a day and an hour with its
    /// fraction, such as 13.5 for half past one.
    pub fn now(mut self, day: usize, hour: f32) -> Self {
        self.now = Some((day, hour));
        self
    }

    /// Set the sessions.
    pub fn sessions(mut self, sessions: Vec<ScheduledSession>) -> Self {
        self.sessions = sessions;
        self
    }

    /// Run when a session is dropped on a slot, or back in the tray with `None`.
    pub fn on_place(
        mut self,
        handler: impl Fn(&SharedString, Option<(usize, u32)>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_place = Some(Rc::new(handler));
        self
    }

    /// Run when the Auto and Manual switch is pressed.
    pub fn on_auto(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_auto = Some(Rc::new(handler));
        self
    }
}

impl Styled for RunScheduleBoard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

const ROW: f32 = 26.;
/// Width of the column of sessions still to place.
const WAITING_W: f32 = 220.;
/// Height of a day's header pill.
const DAY_HEAD: f32 = 44.;
/// Space between the day header and its hours.
const DAY_GAP: f32 = 6.;

/// A time of day as "9am" or "12pm".
fn hour_words(hour: u32) -> String {
    format!(
        "{}{}",
        if hour % 12 == 0 { 12 } else { hour % 12 },
        if hour % 24 < 12 { "am" } else { "pm" }
    )
}

/// How full a day is, from 0 to 1, for its usage bar.
pub fn usage(load: u32, cap: u32) -> f32 {
    if cap == 0 {
        return if load > 0 { 1. } else { 0. };
    }
    (load as f32 / cap as f32).clamp(0., 1.)
}

impl RenderOnce for RunScheduleBoard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state(
                ElementId::NamedChild(self.id.clone().into(), "mode-focus".into()),
                cx,
                |_, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone();
        let tile_focus: std::collections::HashMap<SharedString, FocusHandle> = self
            .sessions
            .iter()
            .map(|s| {
                let handle = window
                    .use_keyed_state(
                        ElementId::NamedChild(
                            self.id.clone().into(),
                            format!("tile-focus-{}", s.id).into(),
                        ),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone();
                (s.id.clone(), handle)
            })
            .collect();
        let (tile_hover, tile_held) =
            isonomic_ui::component::press_fills(cx.theme().background, cx);
        let theme = cx.theme();
        let ink = theme.foreground;
        let card = theme.background;
        let accent = theme.primary;
        let info = theme.info;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let danger = Tone::Danger.color(cx);
        let strong = look::ink::strong(cx);
        let body = ink.opacity(0.61);
        let subtle = ink.opacity(0.45);
        let faint = look::ink::faint(cx);
        let hairline = look::ink::hairline(cx);
        let tray = look::ink::tray(cx);
        let wash = look::ink::wash_strong(cx);
        let resting = resting_shadow(cx);
        // Tiles round one step past the theme's small radius, day pills two.
        let tile_radius = radius + px(1.);
        let (first, last) = self.hours;
        let sessions = Rc::new(self.sessions.clone());
        // The first hour of each session, in session mode.
        let starts: Option<Rc<Vec<u32>>> = self
            .session_hours
            .map(|n| Rc::new((first..last).step_by(n as usize).collect()));
        let starts_shown = starts.is_none();

        let session_tile = |s: &ScheduledSession, tall: bool| {
            let dragged = DraggedSession {
                id: s.id.clone(),
                session: s.clone(),
                show_hours: starts.is_none(),
            };
            let starts = starts.clone();
            let id = s.id.clone();
            let place = self.on_place.clone();
            let all = sessions.clone();
            let moved = s.id.clone();
            let (days, hours, cap) = (self.days.len(), self.hours, self.cap);
            let tile_focus = tile_focus.get(&s.id).cloned();
            div()
                .id(ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("session-{}", s.id).into(),
                ))
                .when_some(tile_focus.clone(), |this, focus| this.track_focus(&focus))
                .key_stop(cx)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if !tile_focus.as_ref().is_some_and(|f| f.is_focused(window)) {
                        return;
                    }
                    let key = event.keystroke.key.as_str();
                    let to = match &starts {
                        Some(starts) => session_key_move(&all, &moved, key, days, starts),
                        None => key_move(&all, &moved, key, days, hours, cap),
                    };
                    if let Some(to) = to
                        && let Some(place) = &place
                    {
                        place(&moved, to, window, cx);
                        cx.stop_propagation();
                    }
                })
                .debug_selector(move || format!("schedule-tile-{id}"))
                .pt(px(5.))
                .pr(px(8.))
                .pb(px(5.))
                .pl(px(6.))
                .rounded(tile_radius)
                .bg(card)
                .shadow(resting.clone())
                .cursor_grab()
                .hover({
                    let lifted = look::surface::resting_hover(cx);
                    move |this| this.shadow(lifted).bg(tile_hover)
                })
                .active(move |this| this.cursor_grabbing().bg(tile_held))
                .overflow_hidden()
                .when(tall, |this| this.h(px(ROW * s.hours as f32 - 4.)))
                .role(Role::Group)
                .aria_label(match s.words() {
                    Some(words) => format!("{}, {} hours, {words}", s.label, s.hours),
                    None => format!("{}, {} hours", s.label, s.hours),
                })
                .on_drag(dragged, |d, _, _, cx| cx.new(|_| d.clone()))
                .child(face(
                    s,
                    if tall { s.hours as usize } else { 3 },
                    starts_shown,
                    cx,
                ))
        };

        let waiting: Vec<_> = self.sessions.iter().filter(|s| s.slot.is_none()).collect();
        let waiting_count = waiting.len();
        let to_schedule = {
            let place = self.on_place.clone();
            v_flex()
                .id(ElementId::NamedChild(self.id.clone().into(), "tray".into()))
                .debug_selector(|| "schedule-waiting".into())
                .flex_none()
                .w(px(WAITING_W))
                .self_stretch()
                .gap_1p5()
                .p_1p5()
                .rounded(radius_lg + px(4.))
                .bg(look::mix(card, wash.opacity(1.), wash.a))
                .drag_over::<DraggedSession>(move |style, _, _, _| style.bg(accent.opacity(0.06)))
                .on_drop(move |d: &DraggedSession, window, cx| {
                    if let Some(place) = &place {
                        place(&d.id, None, window, cx);
                    }
                })
                .child(
                    h_flex()
                        .pt(px(5.))
                        .pr(px(6.))
                        .pb(px(5.))
                        .pl(px(8.))
                        .gap_1p5()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(11.5))
                                .line_height(px(14.))
                                .font_medium()
                                .text_color(subtle)
                                .child("To schedule"),
                        )
                        .child(
                            div()
                                .px_1p5()
                                .rounded(radius)
                                .bg(info.opacity(0.06))
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .font_medium()
                                .text_color(info)
                                .child(waiting_count.to_string()),
                        ),
                )
                .when(waiting.is_empty(), |this| {
                    this.child(
                        div()
                            .px_2()
                            .py_1()
                            .text_size(px(12.))
                            .line_height(px(15.))
                            .text_color(faint)
                            .child("Everything's scheduled"),
                    )
                })
                .children(waiting.iter().map(|s| session_tile(s, false)))
        };

        let now = self.now;
        let columns: Vec<_> = self
            .days
            .iter()
            .enumerate()
            .map(|(day, name)| {
                let load = day_load(&self.sessions, day);
                let over = load > self.cap;
                let cells: Vec<_> = (first..last)
                    .map(|hour| {
                        let place = self.on_place.clone();
                        let check = sessions.clone();
                        let check_drop = sessions.clone();
                        let cap = self.cap;
                        div()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("slot-{day}-{hour}").into(),
                            ))
                            .h(px(ROW))
                            .when(hour > first, |this| {
                                this.border_t(px(0.5)).border_color(hairline)
                            })
                            .drag_over::<DraggedSession>(move |style, d, _, _| {
                                let hours = check
                                    .iter()
                                    .find(|s| s.id == d.id)
                                    .map(|s| s.hours)
                                    .unwrap_or(1);
                                let already = check
                                    .iter()
                                    .find(|s| s.id == d.id)
                                    .and_then(|s| s.slot)
                                    .is_some_and(|(sd, _)| sd == day);
                                let load = day_load(&check, day) + if already { 0 } else { hours };
                                if clashes(&check, &d.id, hours, (day, hour)) || load > cap {
                                    style.bg(danger.opacity(0.12))
                                } else {
                                    style.bg(accent.opacity(0.08))
                                }
                            })
                            .on_drop(move |d: &DraggedSession, window, cx| {
                                let hours = check_drop
                                    .iter()
                                    .find(|s| s.id == d.id)
                                    .map(|s| s.hours)
                                    .unwrap_or(1);
                                if clashes(&check_drop, &d.id, hours, (day, hour)) {
                                    return;
                                }
                                if let Some(place) = &place {
                                    place(&d.id, Some((day, hour)), window, cx);
                                }
                            })
                    })
                    .collect();
                let blocks: Vec<_> = self
                    .sessions
                    .iter()
                    .filter_map(|s| s.slot.filter(|(d, _)| *d == day).map(|(_, h)| (s, h)))
                    .filter(|(_, h)| *h >= first && *h < last)
                    .map(|(s, h)| {
                        div()
                            .absolute()
                            .top(px(ROW * (h - first) as f32 + 2.))
                            .left(px(3.))
                            .right(px(3.))
                            .child(session_tile(s, true))
                    })
                    .collect();
                // A line across the day at the current time.
                let now_line = now
                    .filter(|(d, at)| *d == day && *at >= first as f32 && *at < last as f32)
                    .map(|(_, at)| {
                        let top = px(ROW * (at - first as f32));
                        div()
                            .debug_selector(|| "schedule-now".into())
                            .absolute()
                            .top(top - px(0.75))
                            .left_0()
                            .right_0()
                            .h(px(1.5))
                            .bg(danger)
                            .child(
                                div()
                                    .absolute()
                                    .left(px(-4.))
                                    .top(px(-3.25))
                                    .size(px(8.))
                                    .rounded_full_style(cx)
                                    .bg(danger),
                            )
                    });
                let short: SharedString = name.to_uppercase().into();
                v_flex()
                    .flex_1()
                    .min_w(px(96.))
                    .gap(px(DAY_GAP))
                    .child(
                        v_flex()
                            .debug_selector(move || format!("schedule-day-{day}"))
                            .h(px(DAY_HEAD))
                            .justify_center()
                            .gap(px(2.))
                            .px_2()
                            .rounded(radius + px(2.))
                            .bg(tray)
                            .border(px(0.5))
                            .border_color(hairline)
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .line_height(px(12.))
                                            .font_medium()
                                            .text_color(subtle)
                                            .child(short),
                                    )
                                    .child(div().flex_1())
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .line_height(px(15.))
                                            .font_medium()
                                            .text_color(if over { danger } else { body })
                                            .child(format!("{load} of {}h", self.cap)),
                                    ),
                            )
                            .child(
                                div()
                                    .debug_selector(move || format!("schedule-usage-{day}"))
                                    .h(px(4.))
                                    .rounded(corner::xs(cx))
                                    .bg(wash)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(usage(load, self.cap)))
                                            .rounded(corner::xs(cx))
                                            .bg(if over { danger } else { info }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("schedule-column-{day}"))
                            .relative()
                            .rounded(radius_lg)
                            .bg(tray)
                            .border(px(0.5))
                            .border_color(hairline)
                            .children(cells)
                            .children(blocks)
                            .children(now_line),
                    )
            })
            .collect();

        let hour_labels: Vec<_> = (first..last)
            .map(|hour| {
                div()
                    .h(px(ROW))
                    .pr_2()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_right()
                    .text_color(faint)
                    .child(hour_words(hour))
            })
            .collect();

        // Session mode: a row per session, a slot per day in each.
        let session_grid = starts.clone().map(|starts| {
            let length = self.session_hours.unwrap_or(1);
            let head_row = h_flex()
                .gap_2()
                .child(div().w(px(40.)).flex_none())
                .children(self.days.iter().enumerate().map(|(day, name)| {
                    let mut words = name.splitn(2, ' ');
                    let short = words.next().unwrap_or_default().to_uppercase();
                    let rest = words.next().map(str::to_string);
                    h_flex()
                        .debug_selector(move || format!("schedule-day-{day}"))
                        .flex_1()
                        .min_w(px(120.))
                        .h(px(28.))
                        .gap_1p5()
                        .px_2()
                        .rounded(radius + px(2.))
                        .bg(tray)
                        .border(px(0.5))
                        .border_color(hairline)
                        .child(
                            div()
                                .text_size(px(10.))
                                .line_height(px(12.))
                                .font_medium()
                                .text_color(subtle)
                                .child(short),
                        )
                        .children(rest.map(|rest| {
                            div()
                                .text_size(px(13.))
                                .line_height(px(16.))
                                .font_medium()
                                .text_color(strong)
                                .child(rest)
                        }))
                }));
            let mut rows = Vec::new();
            for &start in starts.iter() {
                let label = div()
                    .w(px(40.))
                    .flex_none()
                    .pt_1()
                    .pr_1()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_right()
                    .text_color(faint)
                    .child(format!("{start:02}:00"));
                let mut slots = Vec::new();
                for day in 0..self.days.len() {
                    let held: Vec<&ScheduledSession> = self
                        .sessions
                        .iter()
                        .filter(|s| {
                            s.slot
                                .is_some_and(|(d, h)| d == day && h >= start && h < start + length)
                        })
                        .collect();
                    let used: u32 = held.iter().filter_map(|s| s.share).sum();
                    let over = used > 100;
                    let place = self.on_place.clone();
                    let now_line = now
                        .filter(|(d, at)| {
                            *d == day && *at >= start as f32 && *at < (start + length) as f32
                        })
                        .map(|(_, at)| {
                            div()
                                .debug_selector(|| "schedule-now".into())
                                .absolute()
                                .top(relative((at - start as f32) / length as f32))
                                .left_0()
                                .right_0()
                                .h(px(1.5))
                                .bg(danger)
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(-4.))
                                        .top(px(-3.25))
                                        .size(px(8.))
                                        .rounded_full_style(cx)
                                        .bg(danger),
                                )
                        });
                    let tiles: Vec<_> = held.into_iter().map(|s| session_tile(s, false)).collect();
                    slots.push(
                        v_flex()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("slot-{day}-{start}").into(),
                            ))
                            .debug_selector(move || format!("schedule-slot-{day}-{start}"))
                            .relative()
                            .flex_1()
                            .min_w(px(120.))
                            .min_h(px(150.))
                            .gap_1p5()
                            .p_1p5()
                            .rounded(radius_lg)
                            .bg(tray)
                            .border(px(0.5))
                            .border_color(hairline)
                            .drag_over::<DraggedSession>(move |style, _, _, _| {
                                style.bg(accent.opacity(0.08))
                            })
                            .on_drop(move |d: &DraggedSession, window, cx| {
                                if let Some(place) = &place {
                                    place(&d.id, Some((day, start)), window, cx);
                                }
                            })
                            .children(tiles)
                            .child(div().flex_1())
                            .child(
                                div()
                                    .mx_1()
                                    .mb_0p5()
                                    .h(px(4.))
                                    .rounded(corner::xs(cx))
                                    .bg(wash)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((used as f32 / 100.).min(1.)))
                                            .rounded(corner::xs(cx))
                                            .bg(if over { danger } else { ink.opacity(0.3) }),
                                    ),
                            )
                            .children(now_line),
                    );
                }
                rows.push(
                    h_flex()
                        .items_stretch()
                        .gap_2()
                        .child(label)
                        .children(slots),
                );
            }
            v_flex()
                .gap_2()
                .min_w(px(400.))
                .child(head_row)
                .children(rows)
        });

        let placed: u32 = self
            .sessions
            .iter()
            .filter(|s| s.slot.is_some())
            .map(|s| s.hours)
            .sum();
        let total: u32 = self.sessions.iter().map(|s| s.hours).sum();
        let auto = self.on_auto.clone();
        let auto_key = self.on_auto.clone();
        let auto_on = self.auto;
        let ring = focus_ring_shadow(false, cx);
        let segment = |label: &'static str, selected: bool| {
            div()
                .flex()
                .items_center()
                .h(px(24.))
                .px_2()
                .rounded(radius)
                .text_size(px(12.))
                .line_height(px(15.))
                .font_medium()
                .when(selected, |this| {
                    this.bg(card).text_color(strong).shadow(resting.clone())
                })
                .when(!selected, |this| this.text_color(subtle))
                .child(label)
        };
        let switch = h_flex()
            .id(ElementId::NamedChild(self.id.clone().into(), "auto".into()))
            .debug_selector(|| "schedule-mode".into())
            .role(Role::Button)
            .aria_label(if auto_on {
                "Placing automatically"
            } else {
                "Place for me"
            })
            .flex_none()
            .p(px(2.))
            .gap(px(2.))
            .rounded(radius + px(2.))
            .bg(ink.opacity(0.05))
            .cursor_pointer()
            .hover(|this| this.bg(ink.opacity(0.1)))
            .active(|this| this.bg(ink.opacity(0.15)))
            .track_focus(&focus)
            .focus_visible(move |this| this.shadow(vec![ring]))
            .on_click(move |_, window, cx| {
                if let Some(auto) = &auto {
                    auto(window, cx);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    if let Some(auto) = &auto_key {
                        auto(window, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .child(segment("Auto", auto_on))
            .child(segment("Manual", !auto_on));

        // A mark for each assistant with work this week.
        let mut names: Vec<SharedString> = Vec::new();
        for agent in self.sessions.iter().filter_map(|s| s.agent.clone()) {
            if !names.contains(&agent) {
                names.push(agent);
            }
        }
        let palette = look::data_palette(cx);
        let agents: Vec<_> = names
            .iter()
            .take(4)
            .enumerate()
            .map(|(ix, name)| {
                pixel_mark(
                    ElementId::NamedChild(self.id.clone().into(), format!("agent-{ix}").into()),
                    name,
                    palette[ix % palette.len()],
                    false,
                    true,
                    3.,
                )
            })
            .collect();

        let head = h_flex()
            .debug_selector(|| "schedule-head".into())
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .map(|this| match self.session_hours {
                        Some(_) => this.flex().items_baseline().gap_2(),
                        None => this.flex().flex_col(),
                    })
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(15.))
                            .line_height(px(19.))
                            .font_medium()
                            .text_color(strong)
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .line_height(px(15.))
                            .text_color(subtle)
                            .child(match self.session_hours {
                                Some(length) => format!("{length}-hour sessions"),
                                None => format!(
                                    "{placed} of {total} hours placed, at most {}h a day",
                                    self.cap
                                ),
                            }),
                    ),
            )
            .when(!agents.is_empty(), |this| {
                this.child(
                    h_flex()
                        .flex_none()
                        .gap_1p5()
                        .px_1p5()
                        .py_1()
                        .rounded(radius)
                        .bg(wash)
                        .children(agents),
                )
            })
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .line_height(px(15.))
                    .text_color(subtle)
                    .child(match self.sessions.len() {
                        1 => "1 task".to_string(),
                        n => format!("{n} tasks"),
                    }),
            )
            .child(switch);

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(960.))
            .gap_4()
            .p_4()
            .rounded(radius_lg + px(4.))
            .bg(card)
            .text_color(ink)
            .text_body()
            .shadow(resting.clone())
            .child(head)
            .child(
                h_flex().items_start().gap_3().child(to_schedule).child(
                    div()
                        .id(ElementId::NamedChild(
                            self.id.clone().into(),
                            "scroll".into(),
                        ))
                        .flex_1()
                        .min_w_0()
                        .overflow_x_scroll()
                        .map(|this| match session_grid {
                            Some(grid) => this.child(grid),
                            None => this.child(
                                h_flex()
                                    .items_start()
                                    .gap_2()
                                    .min_w(px(400.))
                                    .child(
                                        v_flex()
                                            .w(px(40.))
                                            .flex_none()
                                            .pt(px(DAY_HEAD + DAY_GAP))
                                            .children(hour_labels),
                                    )
                                    .children(columns),
                            ),
                        }),
                ),
            )
            .refine_style(&self.style)
    }
}

/// Where a key moves a task in session mode, if it moves: `Some(None)`
/// sends it back to the tray, `Some(Some(slot))` places it at a session's
/// first hour. A waiting task goes to the first session with Enter, Space
/// or the right arrow; a placed one steps a day with the side arrows and a
/// session with up and down, and goes back with Escape, Delete or
/// Backspace.
pub fn session_key_move(
    sessions: &[ScheduledSession],
    id: &str,
    key: &str,
    days: usize,
    starts: &[u32],
) -> Option<Option<(usize, u32)>> {
    let s = sessions.iter().find(|s| s.id.as_ref() == id)?;
    let first = *starts.first()?;
    match (s.slot, key) {
        (None, "enter" | "space" | "right") => (days > 0).then_some(Some((0, first))),
        (None, _) => None,
        (Some(_), "escape" | "delete" | "backspace") => Some(None),
        (Some((day, hour)), key) => {
            let at = starts.iter().rposition(|&start| start <= hour).unwrap_or(0);
            let to = match key {
                "left" => (day.checked_sub(1)?, starts[at]),
                "right" => (day + 1, starts[at]),
                "up" => (day, starts[at.checked_sub(1)?]),
                "down" => (day, *starts.get(at + 1)?),
                _ => return None,
            };
            (to.0 < days).then_some(Some(to))
        }
    }
}

/// Place every waiting task in the first session, day by day, whose shares
/// stay within its allowance once it is added. A plain auto mode for
/// owners in session mode that don't have their own.
pub fn auto_place_sessions(sessions: &mut [ScheduledSession], days: usize, starts: &[u32]) {
    for ix in 0..sessions.len() {
        if sessions[ix].slot.is_some() {
            continue;
        }
        let need = sessions[ix].share.unwrap_or(0);
        let free = (0..days)
            .flat_map(|day| starts.iter().map(move |&start| (day, start)))
            .find(|&(day, start)| {
                let used: u32 = sessions
                    .iter()
                    .filter(|s| s.slot == Some((day, start)))
                    .filter_map(|s| s.share)
                    .sum();
                used + need <= 100
            });
        sessions[ix].slot = free;
    }
}

/// Place every unplaced session in the first slot that fits, day by day,
/// keeping under the cap and clear of clashes. A plain auto mode for owners
/// that don't have their own.
pub fn auto_place(sessions: &mut [ScheduledSession], days: usize, hours: (u32, u32), cap: u32) {
    for ix in 0..sessions.len() {
        if sessions[ix].slot.is_some() {
            continue;
        }
        let need = sessions[ix].hours;
        let id = sessions[ix].id.clone();
        'search: for day in 0..days {
            if day_load(sessions, day) + need > cap {
                continue;
            }
            for hour in hours.0..=hours.1.saturating_sub(need) {
                if !clashes(sessions, &id, need, (day, hour)) {
                    sessions[ix].slot = Some((day, hour));
                    break 'search;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clashes_and_loads() {
        let sessions = vec![
            ScheduledSession::new("a", "A", 2).at(0, 9),
            ScheduledSession::new("b", "B", 1).at(0, 13),
            ScheduledSession::new("c", "C", 3),
        ];
        assert_eq!(day_load(&sessions, 0), 3);
        assert!(clashes(&sessions, "c", 3, (0, 8)));
        assert!(!clashes(&sessions, "c", 2, (0, 11)));
        assert!(!clashes(&sessions, "a", 2, (0, 10)));
    }

    #[test]
    fn auto_place_keeps_under_the_cap() {
        let mut sessions = vec![
            ScheduledSession::new("a", "A", 3).at(0, 9),
            ScheduledSession::new("b", "B", 2),
            ScheduledSession::new("c", "C", 2),
        ];
        auto_place(&mut sessions, 2, (9, 17), 4);
        assert_eq!(sessions[1].slot, Some((1, 9)));
        assert_eq!(sessions[2].slot, Some((1, 11)));
    }

    #[test]
    fn keys_move_a_session_where_it_fits() {
        let sessions = vec![
            ScheduledSession::new("a", "A", 2).at(0, 9),
            ScheduledSession::new("b", "B", 1).at(1, 9),
            ScheduledSession::new("c", "C", 1),
        ];
        let go = |id, key| key_move(&sessions, id, key, 2, (9, 12), 3);
        assert_eq!(go("a", "down"), Some(Some((0, 10))));
        assert_eq!(go("a", "up"), None, "before the first hour");
        assert_eq!(go("a", "right"), None, "clashes with b");
        assert_eq!(go("b", "left"), None, "clashes with a");
        assert_eq!(go("a", "escape"), Some(None));
        assert_eq!(go("c", "enter"), Some(Some((0, 11))));
        assert_eq!(go("c", "escape"), None, "nothing to undo");
    }

    #[test]
    fn sessions_take_tasks_until_their_allowance_is_used() {
        let mut tasks = vec![
            ScheduledSession::new("a", "A", 1).share(70).at(0, 7),
            ScheduledSession::new("b", "B", 1).share(40),
            ScheduledSession::new("c", "C", 1).share(20),
        ];
        auto_place_sessions(&mut tasks, 2, &[7, 12]);
        assert_eq!(tasks[1].slot, Some((0, 12)));
        assert_eq!(tasks[2].slot, Some((0, 7)));
        let go = |key| session_key_move(&tasks, "a", key, 2, &[7, 12]);
        assert_eq!(go("down"), Some(Some((0, 12))));
        assert_eq!(go("up"), None);
        assert_eq!(go("right"), Some(Some((1, 7))));
        assert_eq!(go("left"), None);
        assert_eq!(go("escape"), Some(None));
    }

    #[test]
    fn usage_fills_to_the_cap_and_no_further() {
        assert_eq!(usage(0, 6), 0.);
        assert_eq!(usage(3, 6), 0.5);
        assert_eq!(usage(9, 6), 1.);
        assert_eq!(usage(1, 0), 1.);
    }

    #[test]
    fn hours_read_on_a_twelve_hour_clock() {
        assert_eq!(hour_words(9), "9am");
        assert_eq!(hour_words(12), "12pm");
        assert_eq!(hour_words(0), "12am");
        assert_eq!(hour_words(17), "5pm");
    }
}
