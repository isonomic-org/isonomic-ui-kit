// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool reach map: an assistant in the middle of a graph, wired to the tools it used on one side and the tools it has not used or may not touch on the other.
//!
//! Tabs along the top switch between assistants. The assistant's card sits
//! in the middle with its model, state and task. On the left, the tools it
//! called, each with how many times and how long the last call took, or a
//! Failed tag; on the right, the tools it has not used yet and, faded on
//! dashed wires, the ones it has no access to. Pressing a tool lists its
//! calls under the graph, newest first, each with a Replay button.

use std::rc::Rc;

use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::common::{
    KeyStopExt as _, Tone, dashed_line, resting_shadow, round_corners, wire_port, wire_stroke,
};

/// One call to a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    /// Identifies it.
    pub id: SharedString,
    /// When, as written.
    pub when: SharedString,
    /// Whether it worked.
    pub ok: bool,
    /// What went in and came out, in a line.
    pub summary: SharedString,
}

impl ToolCall {
    /// Create a call that worked.
    pub fn ok(
        id: impl Into<SharedString>,
        when: impl Into<SharedString>,
        summary: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            when: when.into(),
            ok: true,
            summary: summary.into(),
        }
    }

    /// Create a call that failed.
    pub fn failed(
        id: impl Into<SharedString>,
        when: impl Into<SharedString>,
        summary: impl Into<SharedString>,
    ) -> Self {
        Self {
            ok: false,
            ..Self::ok(id, when, summary)
        }
    }
}

/// One tool the assistant could reach.
#[derive(Debug, Clone, PartialEq)]
pub struct ReachTool {
    /// Identifies it.
    pub id: SharedString,
    /// The service it belongs to.
    pub service: SharedString,
    /// Its name.
    pub name: SharedString,
    /// Whether the assistant may use it.
    pub allowed: bool,
    /// Its calls, oldest first.
    pub calls: Vec<ToolCall>,
}

impl ReachTool {
    /// Create an allowed tool with no calls.
    pub fn new(
        id: impl Into<SharedString>,
        service: impl Into<SharedString>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            service: service.into(),
            name: name.into(),
            allowed: true,
            calls: Vec::new(),
        }
    }

    /// Mark it as off-limits.
    pub fn blocked(mut self) -> Self {
        self.allowed = false;
        self
    }

    /// Add its calls.
    pub fn calls(mut self, calls: Vec<ToolCall>) -> Self {
        self.calls = calls;
        self
    }

    /// Where it stands.
    pub fn standing(&self) -> ReachStanding {
        if !self.allowed {
            ReachStanding::Blocked
        } else if self.calls.iter().any(|c| !c.ok) {
            ReachStanding::Failed
        } else if self.calls.is_empty() {
            ReachStanding::Unused
        } else {
            ReachStanding::Used
        }
    }
}

/// Where a tool stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachStanding {
    /// Never called.
    Unused,
    /// Called, every call worked.
    Used,
    /// A call failed.
    Failed,
    /// Off-limits.
    Blocked,
}

/// Services in the order they first appear.
pub fn services(tools: &[ReachTool]) -> Vec<SharedString> {
    let mut out: Vec<SharedString> = Vec::new();
    for tool in tools {
        if !out.contains(&tool.service) {
            out.push(tool.service.clone());
        }
    }
    out
}

type ToolHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App)>;
type FilterHandler = Rc<dyn Fn(Option<ReachStanding>, &mut Window, &mut App)>;
type ReplayHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
type AgentHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Every tool an assistant can reach.
#[derive(IntoElement)]
pub struct ToolReachMap {
    id: ElementId,
    style: StyleRefinement,
    worker: SharedString,
    model: Option<SharedString>,
    task: Option<SharedString>,
    running: bool,
    agents: Vec<(SharedString, SharedString)>,
    agent: Option<SharedString>,
    tools: Vec<ReachTool>,
    filter: Option<ReachStanding>,
    selected: Option<SharedString>,
    on_select: Option<ToolHandler>,
    on_filter: Option<FilterHandler>,
    on_replay: Option<ReplayHandler>,
    on_agent: Option<AgentHandler>,
}

impl ToolReachMap {
    /// Create a map of an assistant's tools.
    pub fn new(
        id: impl Into<ElementId>,
        worker: impl Into<SharedString>,
        tools: Vec<ReachTool>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            worker: worker.into(),
            model: None,
            task: None,
            running: false,
            agents: Vec::new(),
            agent: None,
            tools,
            filter: None,
            selected: None,
            on_select: None,
            on_filter: None,
            on_replay: None,
            on_agent: None,
        }
    }

    /// The model under the assistant's name.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// What the assistant is working on, on its card.
    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    /// Whether the assistant is running now.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// The assistants to switch between, as id and name, and the one shown.
    pub fn agents(
        mut self,
        agents: Vec<(SharedString, SharedString)>,
        shown: impl Into<SharedString>,
    ) -> Self {
        self.agents = agents;
        self.agent = Some(shown.into());
        self
    }

    /// Show only tools in this standing.
    pub fn filter(mut self, filter: Option<ReachStanding>) -> Self {
        self.filter = filter;
        self
    }

    /// The selected tool.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Run when a tool is pressed; `None` when the selected one is pressed
    /// again or Escape lets it go.
    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Run when the filter is cleared with Escape.
    pub fn on_filter(
        mut self,
        handler: impl Fn(Option<ReachStanding>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_filter = Some(Rc::new(handler));
        self
    }

    /// Run with a tool and one of its calls to replay.
    pub fn on_replay(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_replay = Some(Rc::new(handler));
        self
    }

    /// Run when another assistant's tab is pressed.
    pub fn on_agent(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_agent = Some(Rc::new(handler));
        self
    }
}

impl Styled for ToolReachMap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

const SIDE_W: f32 = 150.;
const CARD_H: f32 = 48.;
const GAP: f32 = 10.;
const CENTER_W: f32 = 210.;
const WIRE: f32 = 96.;

/// The top of each of `n` cards in a column centred on a height `total`.
fn column_tops(n: usize, total: f32) -> Vec<f32> {
    let height = n as f32 * CARD_H + n.saturating_sub(1) as f32 * GAP;
    let start = (total - height) / 2.;
    (0..n).map(|i| start + i as f32 * (CARD_H + GAP)).collect()
}

/// The tile's letters for a service name.
fn service_mark(service: &str) -> String {
    service
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

impl RenderOnce for ToolReachMap {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let wire_color = ink.opacity(0.28);
        // Wires to tools it may use are drawn in blue, the rest stay grey.
        // Solid, not see-through, so wires sharing a trunk don't darken it.
        let used_wire = fill.blend(theme.info.opacity(0.55));
        let danger = Tone::Danger.color(cx);
        let (_, held) = isonomic_ui::component::press_fills(fill, cx);
        let card_detail = crate::common::readable(quiet, held, cx);
        let failure_text = crate::common::readable(danger, held.blend(danger.opacity(0.12)), cx);
        let info = Tone::Info.color(cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let shown: Vec<&ReachTool> = self
            .tools
            .iter()
            .filter(|t| self.filter.is_none_or(|f| t.standing() == f))
            .collect();
        let (left, right): (Vec<&ReachTool>, Vec<&ReachTool>) = shown
            .iter()
            .partition(|t| matches!(t.standing(), ReachStanding::Used | ReachStanding::Failed));
        let mut right = right;
        right.sort_by_key(|t| t.standing() == ReachStanding::Blocked);
        let used = self.tools.iter().filter(|t| !t.calls.is_empty()).count();
        let calls: usize = self.tools.iter().map(|t| t.calls.len()).sum();

        // Agent tabs.
        let tabs = (!self.agents.is_empty()).then(|| {
            h_flex()
                .id(child_id("agents".into()))
                .role(Role::TabList)
                .aria_label("Assistants")
                .gap_1p5()
                .children(self.agents.iter().map(|(aid, name)| {
                    let on = self.agent.as_ref() == Some(aid);
                    let on_agent = self.on_agent.clone();
                    let aid = aid.clone();
                    h_flex()
                        .id(child_id(format!("agent-{aid}")))
                        .gap_1p5()
                        .h(px(28.))
                        .px_2p5()
                        .rounded(radius)
                        .cursor_pointer()
                        .key_stop_inside(cx)
                        .role(Role::Tab)
                        .aria_label(name.clone())
                        .aria_selected(on)
                        .map(|this| {
                            if on {
                                this.bg(fill)
                                    .border_1()
                                    .border_color(line)
                                    .shadow(resting_shadow(cx))
                                    .press_tint_on(fill, cx)
                            } else {
                                this.bg(chip)
                                    .text_color(crate::common::control_label(quiet, cx))
                                    .press_tint_on(chip, cx)
                            }
                        })
                        .on_click(move |_, window, cx| {
                            if let Some(handler) = &on_agent {
                                handler(&aid, window, cx);
                            }
                        })
                        .child(Icon::new(IconName::Bot).xsmall())
                        .child(name.clone())
                }))
        });

        // The graph, laid out by hand so the wires meet the cards.
        let rows = left.len().max(right.len()).max(2);
        let height = rows as f32 * CARD_H + (rows - 1) as f32 * GAP;
        let left_tops = column_tops(left.len(), height);
        let right_tops = column_tops(right.len(), height);
        let center_h = 104.;
        let center_top = (height - center_h) / 2.;
        let center_x = SIDE_W + WIRE;
        let right_x = center_x + CENTER_W + WIRE;
        let width = right_x + SIDE_W;
        let mid_y = height / 2.;
        let right_kinds: Vec<bool> = right
            .iter()
            .map(|t| t.standing() == ReachStanding::Blocked)
            .collect();
        let wires = {
            let left_tops = left_tops.clone();
            let right_tops = right_tops.clone();
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let o = bounds.origin;
                    let shift = |pts: Vec<(f32, f32)>| -> Vec<(f32, f32)> {
                        let (ox, oy) = (f32::from(o.x), f32::from(o.y));
                        pts.into_iter().map(|(x, y)| (x + ox, y + oy)).collect()
                    };
                    let bend_l = SIDE_W + WIRE / 2.;
                    for top in &left_tops {
                        let y = top + CARD_H / 2.;
                        let pts = round_corners(
                            &[(SIDE_W, y), (bend_l, y), (bend_l, mid_y), (center_x, mid_y)],
                            8.,
                        );
                        wire_stroke(&shift(pts), 1.25, used_wire, window);
                    }
                    let bend_r = center_x + CENTER_W + WIRE / 2.;
                    for (top, blocked) in right_tops.iter().zip(&right_kinds) {
                        let y = top + CARD_H / 2.;
                        let pts = [
                            (center_x + CENTER_W, mid_y),
                            (bend_r, mid_y),
                            (bend_r, y),
                            (right_x, y),
                        ];
                        if *blocked {
                            for pair in pts.windows(2) {
                                dashed_line(o, pair[0], pair[1], wire_color.opacity(0.6), window);
                            }
                        } else {
                            wire_stroke(&shift(round_corners(&pts, 8.)), 1.25, used_wire, window);
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
        };
        let tool_card = |tool: &ReachTool, x: f32, y: f32, cx: &App| {
            let standing = tool.standing();
            let blocked = standing == ReachStanding::Blocked;
            let is_selected = self.selected.as_ref() == Some(&tool.id);
            let last = tool.calls.last();
            let (note, note_color): (SharedString, Hsla) = match standing {
                ReachStanding::Failed => ("Failed".into(), failure_text),
                ReachStanding::Used => (
                    last.map(|c| format!("Last call {}", c.when).into())
                        .unwrap_or_default(),
                    card_detail,
                ),
                ReachStanding::Unused => ("Not used yet".into(), card_detail),
                ReachStanding::Blocked => ("No access".into(), card_detail),
            };
            let on_select = self.on_select.clone();
            let tid = tool.id.clone();
            v_flex()
                .id(child_id(format!("tool-{}", tool.id)))
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(SIDE_W))
                .h(px(CARD_H))
                .justify_center()
                .px_2p5()
                .rounded(radius)
                .border_1()
                .border_color(if is_selected { ink } else { line })
                .bg(fill)
                .when(!blocked, |this| this.shadow(resting_shadow(cx)))
                .when(blocked, |this| {
                    this.border_color(if is_selected { ink } else { line }.opacity(0.55))
                        .text_color(isonomic_ui::component::look::ink::muted(cx))
                })
                .cursor_pointer()
                .press_tint_on(fill, cx)
                .key_stop(cx)
                .role(Role::Button)
                .aria_label(format!(
                    "{} in {}: {note}{}",
                    tool.name,
                    tool.service,
                    if tool.calls.is_empty() {
                        String::new()
                    } else {
                        format!(", {} calls", tool.calls.len())
                    }
                ))
                .aria_selected(is_selected)
                .on_click(move |_, window, cx| {
                    if let Some(handler) = &on_select {
                        handler((!is_selected).then_some(&tid), window, cx);
                    }
                })
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(14.))
                                .rounded(corner::xs(cx))
                                .bg(if blocked { chip.opacity(0.55) } else { chip })
                                .text_size(px(9.))
                                .font_medium()
                                .child(service_mark(&tool.service)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_medium()
                                .child(tool.name.clone()),
                        )
                        .when(!tool.calls.is_empty(), |this| {
                            this.child(
                                div()
                                    .flex_none()
                                    .text_caption()
                                    .text_color(card_detail)
                                    .child(format!("{}\u{d7}", tool.calls.len())),
                            )
                        }),
                )
                .child(
                    h_flex()
                        .pl(px(20.))
                        .min_w_0()
                        .text_caption()
                        .text_color(note_color)
                        .when(standing == ReachStanding::Failed, |this| {
                            this.child(
                                div()
                                    .px_1()
                                    .rounded(corner::xs(cx))
                                    .bg(danger.opacity(0.12))
                                    .child(note.clone()),
                            )
                        })
                        .when(standing != ReachStanding::Failed, |this| {
                            this.child(note.clone())
                        }),
                )
        };
        let center = v_flex()
            .absolute()
            .left(px(center_x))
            .top(px(center_top))
            .w(px(CENTER_W))
            .h(px(center_h))
            .gap_1()
            .p_3()
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill)
            .shadow(resting_shadow(cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(Icon::new(IconName::Bot).small().text_color(ink))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().font_medium().child(self.worker.clone()))
                            .children(self.model.clone().map(|m| {
                                div().truncate().text_caption().text_color(quiet).child(m)
                            })),
                    )
                    .when(self.running, |this| {
                        this.child(
                            h_flex()
                                .flex_none()
                                .gap_1()
                                .px_1p5()
                                .rounded(corner::sm(cx))
                                .bg(info.opacity(0.12))
                                .text_caption()
                                .text_color(info)
                                .child(Icon::new(IconName::LoaderCircle).xsmall())
                                .child("Running"),
                        )
                    }),
            )
            .children(self.task.clone().map(|t| {
                div()
                    .text_caption()
                    .text_color(quiet)
                    .line_clamp(2)
                    .child(t)
            }));
        // A hollow port on each side of the assistant, where the wires meet it.
        let ports = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                for x in [center_x, center_x + CENTER_W] {
                    wire_port((ox + x, oy + mid_y), fill, used_wire, window);
                }
            },
        )
        .absolute()
        .inset_0();
        let graph = div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .child(wires)
            .child(center)
            .children(
                left.iter()
                    .zip(&left_tops)
                    .map(|(t, y)| tool_card(t, 0., *y, cx)),
            )
            .children(
                right
                    .iter()
                    .zip(&right_tops)
                    .map(|(t, y)| tool_card(t, right_x, *y, cx)),
            )
            .child(ports);

        // The selected tool's calls.
        let picked = self
            .selected
            .as_ref()
            .and_then(|id| self.tools.iter().find(|t| &t.id == id));
        let detail = picked.map(|tool| {
            v_flex()
                .gap_1()
                .pt_3()
                .border_t_1()
                .border_color(line)
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().font_medium().child(tool.name.clone()))
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(tool.service.clone()),
                        ),
                )
                .when(tool.calls.is_empty(), |this| {
                    this.child(
                        div()
                            .text_caption()
                            .text_color(quiet)
                            .child(if tool.allowed {
                                "Never called"
                            } else {
                                "No access: it cannot be called"
                            }),
                    )
                })
                .children(tool.calls.iter().rev().map(|call| {
                    let on_replay = self.on_replay.clone();
                    let (tid, cid) = (tool.id.clone(), call.id.clone());
                    h_flex()
                        .gap_3()
                        .py_1()
                        .child(
                            Icon::new(if call.ok {
                                IconName::Check
                            } else {
                                IconName::Close
                            })
                            .xsmall()
                            .text_color(if call.ok {
                                quiet
                            } else {
                                danger
                            }),
                        )
                        .child(
                            div()
                                .w(px(60.))
                                .text_caption()
                                .text_color(quiet)
                                .child(call.when.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(call.summary.clone()),
                        )
                        .child(
                            Button::new(child_id(format!("replay-{}-{}", tool.id, call.id)))
                                .xsmall()
                                .ghost()
                                .icon(IconName::RefreshCw)
                                .label("Replay")
                                .accessibility_label(format!("Replay the {} call", call.when))
                                .on_click(move |_, window, cx| {
                                    if let Some(handler) = &on_replay {
                                        handler(&tid, &cid, window, cx);
                                    }
                                }),
                        )
                }))
        });

        let has_pick = self.selected.is_some();
        let has_filter = self.filter.is_some();
        let on_select = self.on_select.clone();
        let on_filter = self.on_filter.clone();
        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(760.))
            .gap_4()
            .text_color(ink)
            .text_body()
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                match (&on_select, &on_filter) {
                    (Some(handler), _) if has_pick => handler(None, window, cx),
                    (_, Some(handler)) if has_filter => handler(None, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(Icon::new(IconName::Network).small().text_color(ink))
                    .child(div().flex_1().font_medium().child("Tool access"))
                    .child(div().text_color(quiet).child(format!(
                        "{used}/{} tools \u{b7} {calls} call{}",
                        self.tools.len(),
                        if calls == 1 { "" } else { "s" }
                    ))),
            )
            .children(tabs)
            .child(
                div()
                    .id(child_id("graph".into()))
                    .w_full()
                    .overflow_x_scroll()
                    .pb_1()
                    .child(h_flex().child(div().flex_none().mx_auto().child(graph))),
            )
            .children(detail)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_follows_permission_and_calls() {
        let used = ReachTool::new("a", "Ledger", "read").calls(vec![ToolCall::ok("1", "now", "x")]);
        let failed = ReachTool::new("b", "Ledger", "post").calls(vec![
            ToolCall::ok("1", "now", "x"),
            ToolCall::failed("2", "now", "y"),
        ]);
        assert_eq!(used.standing(), ReachStanding::Used);
        assert_eq!(failed.standing(), ReachStanding::Failed);
        assert_eq!(
            ReachTool::new("c", "Mail", "send").blocked().standing(),
            ReachStanding::Blocked
        );
        assert_eq!(
            ReachTool::new("d", "Mail", "read").standing(),
            ReachStanding::Unused
        );
        assert_eq!(services(&[used, failed]), ["Ledger"]);
    }

    #[test]
    fn columns_centre_on_the_graph() {
        let tops = column_tops(2, 200.);
        assert_eq!(tops.len(), 2);
        let bottom = tops[1] + CARD_H;
        assert!((tops[0] - (200. - bottom)).abs() < 0.01);
        assert_eq!(service_mark("ledger"), "L");
    }
}
