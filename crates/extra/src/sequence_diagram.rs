// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sequence diagram: messages between participants along their lifelines, newest one lit as it arrives.
//!
//! Participants head evenly spaced columns, each with a dashed lifeline
//! down the page. Every message is an arrow from one lifeline to another
//! on its own row, labelled above; replies are dashed, and a message to
//! oneself loops back. The newest message is drawn in the accent colour
//! and fades in, so a diagram fed live reads like a conversation.
//! Clicking a message selects it. Clicking a participant picks out its
//! messages and fades the rest, until it is clicked again or Escape is
//! pressed. Every participant and message is a Tab stop; Down and Up walk
//! the messages, Left and Right the participants.

use std::rc::Rc;
use std::time::Duration;

use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{ActiveTheme as _, StyledExt as _, h_flex, look, v_flex};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div,
    point, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, pixel_mark};

/// One message on the diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct SequenceMessage {
    /// Who sent it.
    pub from: SharedString,
    /// Who got it.
    pub to: SharedString,
    /// What it said, in a few words.
    pub label: SharedString,
    /// Whether it answers an earlier message.
    pub reply: bool,
    /// When it was sent, counted from the start.
    pub at: Option<Duration>,
}

impl SequenceMessage {
    /// Create a message.
    pub fn new(
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            label: label.into(),
            reply: false,
            at: None,
        }
    }

    /// Say when it was sent, counted from the start.
    pub fn at(mut self, at: Duration) -> Self {
        self.at = Some(at);
        self
    }

    /// Mark it as a reply.
    pub fn reply(mut self) -> Self {
        self.reply = true;
        self
    }
}

/// Where a participant's lifeline sits, from 0 to 1 across.
pub fn lifeline_at(index: usize, count: usize) -> f32 {
    if count <= 1 {
        0.5
    } else {
        (index as f32 + 0.5) / count as f32
    }
}

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Messages between participants along lifelines.
#[derive(IntoElement)]
pub struct SequenceDiagram {
    id: ElementId,
    style: StyleRefinement,
    participants: Vec<(SharedString, SharedString)>,
    messages: Vec<SequenceMessage>,
    title: Option<SharedString>,
    running: bool,
    selected: Option<usize>,
    on_select: Option<SelectHandler>,
}

impl SequenceDiagram {
    /// Create a diagram for participants given as id and name.
    pub fn new(
        id: impl Into<ElementId>,
        participants: Vec<(SharedString, SharedString)>,
        messages: Vec<SequenceMessage>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            participants,
            messages,
            title: None,
            running: false,
            selected: None,
            on_select: None,
        }
    }

    /// Name what the participants are working on.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Whether more messages are still coming. Whoever holds the work then
    /// shows as busy.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// The selected message, by its place in the list.
    pub fn selected(mut self, ix: Option<usize>) -> Self {
        self.selected = ix;
        self
    }

    /// Run when a message is clicked.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for SequenceDiagram {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

const HEAD: f32 = 44.;
const ROW: f32 = 46.;
/// Where a row's arrow sits below the row's top.
const ARROW: f32 = 34.;
/// The gutter the times stand in.
const TIMES: f32 = 44.;

/// A stretch of work on a lifeline: who holds it, the row it started on and
/// the row it ended on, if it has.
#[derive(Debug, Clone, PartialEq)]
struct Work {
    who: usize,
    from: usize,
    to: Option<usize>,
}

/// Work starts when a request lands and ends with the reply to it.
fn work(people: &[(SharedString, SharedString)], messages: &[SequenceMessage]) -> Vec<Work> {
    let find = |id: &SharedString| people.iter().position(|(own, _)| own == id);
    let mut all: Vec<Work> = Vec::new();
    for (row, message) in messages.iter().enumerate() {
        let (Some(from), Some(to)) = (find(&message.from), find(&message.to)) else {
            continue;
        };
        if message.reply {
            if let Some(open) = all.iter_mut().rfind(|w| w.who == from && w.to.is_none()) {
                open.to = Some(row);
            }
        } else if from != to && !all.iter().any(|w| w.who == to && w.to.is_none()) {
            all.push(Work {
                who: to,
                from: row,
                to: None,
            });
        }
    }
    all
}

/// A time on the clock: "0:07", "12:30".
fn clock(at: Duration) -> String {
    let seconds = at.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

struct Arrow {
    from: f32,
    to: f32,
    row: usize,
    reply: bool,
    color: Hsla,
}

fn arrowhead(tip: Point<Pixels>, left: bool) -> PathBuilder {
    let dir = if left { 1. } else { -1. };
    let mut head = PathBuilder::fill();
    head.move_to(tip);
    head.line_to(point(tip.x + px(7. * dir), tip.y - px(4.)));
    head.line_to(point(tip.x + px(7. * dir), tip.y + px(4.)));
    head.close();
    head
}

impl RenderOnce for SequenceDiagram {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        // The participant picked out, whose messages stay lit while the rest
        // fade; Escape lets go of it.
        let picked_state =
            window.use_keyed_state(child_id("picked".into()), cx, |_, _| None::<usize>);
        // Focus handles kept by place, so a message keeps its focus when the
        // next one arrives and it stops being the newest.
        let keyed_focus = |name: String, window: &mut Window, cx: &mut App| {
            window
                .use_keyed_state(child_id(name), cx, |_, cx| cx.focus_handle().tab_stop(true))
                .read(cx)
                .clone()
        };
        let head_focus: Vec<FocusHandle> = (0..self.participants.len())
            .map(|ix| keyed_focus(format!("head-focus-{ix}"), window, cx))
            .collect();
        let message_focus: Vec<FocusHandle> = (0..self.messages.len())
            .map(|row| keyed_focus(format!("msg-focus-{row}"), window, cx))
            .collect();
        let still = cx.reduce_motion();
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let accent = theme.primary;
        let palette = look::data_palette(cx);
        let tint = move |ix: usize| palette[ix % palette.len()];
        let radius = theme.radius;

        let count = self.participants.len();
        let at = |id: &SharedString| {
            self.participants
                .iter()
                .position(|(pid, _)| pid == id)
                .map(|ix| lifeline_at(ix, count))
        };
        let newest = self.messages.len().checked_sub(1);
        let who = picked_state.read(cx).filter(|ix| *ix < count);
        // Whether a message stays lit: with nobody picked out, every one does.
        let involved = |m: &SequenceMessage| {
            who.is_none_or(|ix| {
                let id = &self.participants[ix].0;
                m.from == *id || m.to == *id
            })
        };
        let height = HEAD + ROW * self.messages.len() as f32 + 16.;
        // Only messages between known participants get a row, so the keys
        // walk those alone.
        let drawn_focus: Vec<FocusHandle> = self
            .messages
            .iter()
            .zip(&message_focus)
            .filter(|(m, _)| at(&m.from).is_some() && at(&m.to).is_some())
            .map(|(_, focus)| focus.clone())
            .collect();

        let arrows: Vec<Arrow> = self
            .messages
            .iter()
            .enumerate()
            .filter_map(|(row, m)| {
                let highlighted = Some(row) == newest || Some(row) == self.selected;
                Some(Arrow {
                    from: at(&m.from)?,
                    to: at(&m.to)?,
                    row,
                    reply: m.reply,
                    color: if !involved(m) {
                        quiet.opacity(0.3)
                    } else if highlighted {
                        accent
                    } else {
                        quiet
                    },
                })
            })
            .collect();
        let works = work(&self.participants, &self.messages);
        let busy = |ix: usize| self.running && works.iter().any(|w| w.who == ix && w.to.is_none());
        let working = (0..count).filter(|ix| busy(*ix)).count();
        let timed = self.messages.iter().any(|m| m.at.is_some());
        let bars: Vec<_> = works
            .iter()
            .map(|w| {
                let top = HEAD + ROW * w.from as f32 + ARROW - 4.;
                let bottom = match w.to {
                    Some(row) => HEAD + ROW * row as f32 + ARROW + 4.,
                    None => HEAD + ROW * self.messages.len() as f32 + 6.,
                };
                let color = tint(w.who);
                div()
                    .absolute()
                    .top(px(top))
                    .h(px(bottom - top))
                    .left(relative(lifeline_at(w.who, count)))
                    .ml(px(-4.))
                    .w(px(8.))
                    .rounded(corner::xs(cx))
                    .bg(fill)
                    .child(
                        div()
                            .size_full()
                            .rounded(corner::xs(cx))
                            .border_1()
                            .border_color(color.opacity(0.55))
                            .bg(color.opacity(0.28)),
                    )
            })
            .collect();
        let times: Vec<_> = self
            .messages
            .iter()
            .enumerate()
            .filter_map(|(row, m)| {
                let at = clock(m.at?);
                Some(
                    div()
                        .absolute()
                        .top(px(HEAD + ROW * row as f32 + ARROW - 8.))
                        .left_0()
                        .text_caption()
                        .line_height(px(16.))
                        .text_color(quiet)
                        .child(at),
                )
            })
            .collect();
        let lifelines: Vec<f32> = (0..count).map(|ix| lifeline_at(ix, count)).collect();

        // Labels sit on the lifelines, so their fill is solid.
        let chip = fill.blend(look::ink::wash_strong(cx));
        let chip_picked = fill.blend(ink.opacity(0.14));
        let heads: Vec<_> = self
            .participants
            .iter()
            .enumerate()
            .map(|(ix, (_, name))| {
                let on = who == Some(ix);
                let head_fill = if on { chip_picked } else { fill };
                let picked_state = picked_state.clone();
                div()
                    .absolute()
                    .top_0()
                    .left(relative(lifeline_at(ix, count)))
                    .ml(px(-65.))
                    .w(px(130.))
                    .flex()
                    .justify_center()
                    .child(
                        h_flex()
                            .id(child_id(format!("head-{ix}")))
                            .track_focus(&head_focus[ix])
                            .role(Role::Button)
                            .aria_label(format!("Pick out {name}'s messages"))
                            .aria_selected(on)
                            .max_w_full()
                            .h(px(28.))
                            .gap_2()
                            .px_2p5()
                            .rounded(radius)
                            .shadow(look::surface::resting(cx))
                            .bg(head_fill)
                            .pressable(true)
                            .press_tint_on(head_fill, cx)
                            .key_stop(cx)
                            .on_click(move |_, _, cx| {
                                picked_state.update(cx, |picked, cx| {
                                    *picked = if *picked == Some(ix) { None } else { Some(ix) };
                                    cx.notify();
                                });
                            })
                            .text_body()
                            .child(pixel_mark(
                                ElementId::NamedChild(
                                    self.id.clone().into(),
                                    format!("mark-{ix}").into(),
                                ),
                                name,
                                tint(ix),
                                busy(ix),
                                still,
                                3.,
                            ))
                            .child(div().truncate().child(name.clone())),
                    )
            })
            .collect();

        let labels: Vec<_> = self
            .messages
            .iter()
            .enumerate()
            .filter_map(|(row, m)| {
                let (a, b) = (at(&m.from)?, at(&m.to)?);
                let mid = if (a - b).abs() < f32::EPSILON {
                    a + 0.04
                } else {
                    (a + b) / 2.
                };
                let is_new = Some(row) == newest;
                let is_selected = Some(row) == self.selected;
                let select = self.on_select.clone();
                let label = div()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("msg-{row}").into(),
                    ))
                    .absolute()
                    .top(px(HEAD + ROW * row as f32 + 8.))
                    .left(relative(mid))
                    .ml(px(-90.))
                    .w(px(180.))
                    .flex()
                    .justify_center()
                    .pressable(true)
                    .group("message")
                    .press_tint(cx)
                    .rounded(corner::md(cx))
                    .key_stop(cx)
                    .track_focus(&message_focus[row])
                    .when(!involved(m), |this| this.opacity(0.4))
                    .role(Role::Button)
                    .aria_label(format!("{} to {}: {}", m.from, m.to, m.label))
                    .aria_selected(is_selected)
                    .on_click(move |_, window, cx| {
                        if let Some(select) = &select {
                            select(row, window, cx);
                        }
                    })
                    .child(
                        div()
                            .px_1p5()
                            .py_px()
                            .rounded(corner::sm(cx))
                            .border_1()
                            .border_color(if is_selected { accent } else { line })
                            .bg(if is_selected { chip_picked } else { chip })
                            .group_hover("message", |this| this.bg(chip_picked).text_color(ink))
                            .truncate()
                            .text_caption()
                            .text_color(if is_new || is_selected { ink } else { quiet })
                            .when(is_new, |this| this.font_medium())
                            .child(m.label.clone()),
                    );
                Some(if is_new {
                    label
                        .with_animation(
                            ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("arrive-{row}").into(),
                            ),
                            Animation::new(Duration::from_millis(400)),
                            |el, delta| el.opacity(delta),
                        )
                        .into_any_element()
                } else {
                    label.into_any_element()
                })
            })
            .collect();

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(760.))
            .text_color(ink)
            .text_body()
            .role(Role::Group)
            .aria_label(format!(
                "Sequence of {} messages between {count}",
                self.messages.len()
            ))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let on_head = head_focus.iter().position(|f| f.is_focused(window));
                let on_message = drawn_focus.iter().position(|f| f.is_focused(window));
                let target = match (event.keystroke.key.as_str(), on_head, on_message) {
                    // Down from a participant goes to the first message, then
                    // on through the messages; Up goes back.
                    ("down", Some(_), _) => drawn_focus.first(),
                    ("down", _, Some(row)) => drawn_focus.get(row + 1),
                    ("up", _, Some(row)) => row.checked_sub(1).and_then(|r| drawn_focus.get(r)),
                    ("right", Some(ix), _) => head_focus.get(ix + 1),
                    ("left", Some(ix), _) => ix.checked_sub(1).and_then(|i| head_focus.get(i)),
                    ("escape", _, _) => {
                        let let_go = picked_state.update(cx, |picked, cx| {
                            let had = picked.take().is_some();
                            if had {
                                cx.notify();
                            }
                            had
                        });
                        if let_go {
                            cx.stop_propagation();
                        } else if on_head.is_some() || on_message.is_some() {
                            // Nothing picked out: Escape leaves the diagram
                            // and passes on.
                            window.blur(cx);
                        }
                        return;
                    }
                    _ => return,
                };
                if let Some(target) = target {
                    target.focus(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(
                h_flex()
                    .gap_3()
                    .px_2()
                    .h(px(44.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body_large()
                            .font_medium()
                            .children(self.title.clone()),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_3()
                            .text_body()
                            .text_color(quiet)
                            .when(working > 0, |this| {
                                this.child(
                                    div()
                                        .text_color(crate::common::readable(theme.blue, fill, cx))
                                        .child(format!("{working} working")),
                                )
                            })
                            .child(match self.messages.len() {
                                1 => "1 message".to_string(),
                                many => format!("{many} messages"),
                            })
                            .children(self.messages.iter().rev().find_map(|m| m.at).map(clock)),
                    ),
            )
            .child(
                div()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        "scroll".into(),
                    ))
                    .overflow_x_scroll()
                    .child(
                        div()
                            .relative()
                            .min_w(px(140. * count as f32 + if timed { TIMES } else { 0. }))
                            .mx_4()
                            .my_3()
                            .h(px(height))
                            .children(times)
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .when(timed, |this| this.left(px(TIMES)))
                                    .child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, window, _| {
                                                let x = |share: f32| {
                                                    bounds.origin.x + bounds.size.width * share
                                                };
                                                let top = bounds.origin.y + px(28.);
                                                let bottom = bounds.origin.y + bounds.size.height;
                                                for share in &lifelines {
                                                    let mut path = PathBuilder::stroke(px(1.))
                                                        .dash_array(&[px(4.), px(4.)]);
                                                    path.move_to(point(x(*share), top));
                                                    path.line_to(point(x(*share), bottom));
                                                    if let Ok(path) = path.build() {
                                                        window.paint_path(path, line);
                                                    }
                                                }
                                                for arrow in &arrows {
                                                    let y = bounds.origin.y
                                                        + px(HEAD + ROW * arrow.row as f32 + ARROW);
                                                    let mut path = PathBuilder::stroke(px(1.25));
                                                    if arrow.reply {
                                                        path = path.dash_array(&[px(5.), px(3.)]);
                                                    }
                                                    let (a, b) = (x(arrow.from), x(arrow.to));
                                                    if (arrow.from - arrow.to).abs() < f32::EPSILON
                                                    {
                                                        let out = a + px(28.);
                                                        path.move_to(point(a, y - px(6.)));
                                                        path.line_to(point(out, y - px(6.)));
                                                        path.line_to(point(out, y + px(6.)));
                                                        path.line_to(point(a + px(2.), y + px(6.)));
                                                        if let Ok(path) = path.build() {
                                                            window.paint_path(path, arrow.color);
                                                        }
                                                        if let Ok(head) = arrowhead(
                                                            point(a + px(1.), y + px(6.)),
                                                            true,
                                                        )
                                                        .build()
                                                        {
                                                            window.paint_path(head, arrow.color);
                                                        }
                                                        continue;
                                                    }
                                                    let reach = px(5.);
                                                    let (a, tip) = if b > a {
                                                        (a + reach, b - reach)
                                                    } else {
                                                        (a - reach, b + reach)
                                                    };
                                                    path.move_to(point(a, y));
                                                    path.line_to(point(tip, y));
                                                    if let Ok(path) = path.build() {
                                                        window.paint_path(path, arrow.color);
                                                    }
                                                    if let Ok(head) =
                                                        arrowhead(point(tip, y), b < a).build()
                                                    {
                                                        window.paint_path(head, arrow.color);
                                                    }
                                                }
                                            },
                                        )
                                        .absolute()
                                        .inset_0()
                                        .size_full(),
                                    )
                                    .children(bars)
                                    .children(heads)
                                    .children(labels),
                            ),
                    ),
            )
            .when(self.messages.is_empty(), |this| {
                this.child(
                    div()
                        .px_4()
                        .pb_3()
                        .text_color(quiet)
                        .child("No messages yet."),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifelines_spread_evenly() {
        assert_eq!(lifeline_at(0, 1), 0.5);
        assert_eq!(lifeline_at(0, 4), 0.125);
        assert_eq!(lifeline_at(3, 4), 0.875);
    }

    #[test]
    fn work_runs_from_a_request_to_its_reply() {
        let people: Vec<(SharedString, SharedString)> =
            ["a", "b", "c"].map(|id| (id.into(), id.into())).to_vec();
        let messages = [
            SequenceMessage::new("a", "b", "do it"),
            SequenceMessage::new("b", "c", "check"),
            SequenceMessage::new("c", "b", "fine").reply(),
        ];
        assert_eq!(
            work(&people, &messages),
            [
                Work {
                    who: 1,
                    from: 0,
                    to: None
                },
                Work {
                    who: 2,
                    from: 1,
                    to: Some(2)
                },
            ]
        );
    }
}
