// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent network graph: assistants, people and tools as nodes, joined by how much they talk.
//!
//! Nodes sit where the owner places them, or in a ring around the first
//! node when no place is given. Lines between them grow thicker with the
//! number of messages, and lines in use right now are drawn in the accent
//! colour. Selecting a node brings its lines forward, fades the rest and
//! lists who it talks to underneath.
//!
//! Keyboard: the graph is a Tab stop. Left and Right step through the
//! nodes, and Escape clears the selection.

use std::rc::Rc;
use std::time::Duration;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeStyled as _, h_flex, look,
    v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, BoxShadow, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div,
    point, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, Tone, pixel_mark, round_corners, wire_light, wire_stroke};

/// What a node stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkNodeKind {
    /// An assistant.
    Agent,
    /// A person.
    Person,
    /// A tool or outside service.
    Tool,
}

impl NetworkNodeKind {
    fn icon(self) -> IconName {
        match self {
            Self::Agent => IconName::Bot,
            Self::Person => IconName::User,
            Self::Tool => IconName::SquareTerminal,
        }
    }
}

/// One node.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkNode {
    /// Identifies it.
    pub id: SharedString,
    /// Its name.
    pub label: SharedString,
    /// What it stands for.
    pub kind: NetworkNodeKind,
    /// The state it's in, as a tone.
    pub tone: Tone,
    /// Where it sits, from 0 to 1 across and down, if placed.
    pub at: Option<(f32, f32)>,
    /// A quiet line under its name, such as the model it runs on.
    pub detail: Option<SharedString>,
}

impl NetworkNode {
    /// Create a node with no particular state.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kind: NetworkNodeKind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            tone: Tone::Neutral,
            at: None,
            detail: None,
        }
    }

    /// Write a quiet line under its name, such as the model it runs on.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Set its state.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Place it, from 0 to 1 across and down.
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.at = Some((x.clamp(0., 1.), y.clamp(0., 1.)));
        self
    }
}

/// A line between two nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkLink {
    /// One end.
    pub from: SharedString,
    /// The other end.
    pub to: SharedString,
    /// Messages sent along it.
    pub messages: u32,
    /// Whether it's in use right now.
    pub live: bool,
}

impl NetworkLink {
    /// Create a quiet line.
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, messages: u32) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            messages,
            live: false,
        }
    }

    /// Mark it as in use right now.
    pub fn live(mut self) -> Self {
        self.live = true;
        self
    }
}

/// Where each node sits, from 0 to 1. Unplaced nodes go in a ring around
/// the first node, which goes in the middle when it isn't placed either.
pub fn place_nodes(nodes: &[NetworkNode]) -> Vec<(f32, f32)> {
    let ring: Vec<usize> = (1..nodes.len())
        .filter(|ix| nodes[*ix].at.is_none())
        .collect();
    let mut spots = vec![(0.5, 0.5); nodes.len()];
    for (ix, node) in nodes.iter().enumerate() {
        if let Some(at) = node.at {
            spots[ix] = at;
        }
    }
    let count = ring.len().max(1) as f32;
    for (n, ix) in ring.into_iter().enumerate() {
        let angle = -std::f32::consts::FRAC_PI_2 + n as f32 / count * std::f32::consts::TAU;
        spots[ix] = (0.5 + 0.38 * angle.cos(), 0.5 + 0.36 * angle.sin());
    }
    spots
}

/// Who a node talks to and how much, busiest first.
pub fn neighbours<'a>(links: &'a [NetworkLink], id: &str) -> Vec<(&'a SharedString, u32, bool)> {
    let mut found: Vec<_> = links
        .iter()
        .filter_map(|link| {
            if link.from.as_ref() == id {
                Some((&link.to, link.messages, link.live))
            } else if link.to.as_ref() == id {
                Some((&link.from, link.messages, link.live))
            } else {
                None
            }
        })
        .collect();
    found.sort_by_key(|(_, messages, _)| std::cmp::Reverse(*messages));
    found
}

/// The lines at a node, in words, so the drawing is not the only place they show.
pub fn link_words(nodes: &[NetworkNode], links: &[NetworkLink], id: &str) -> String {
    let talks = neighbours(links, id);
    if talks.is_empty() {
        return "No links yet".into();
    }
    let each: Vec<String> = talks
        .iter()
        .map(|(other, messages, live)| {
            let name = nodes
                .iter()
                .find(|n| &n.id == *other)
                .map(|n| n.label.to_string())
                .unwrap_or_else(|| other.to_string());
            let unit = if *messages == 1 {
                "message"
            } else {
                "messages"
            };
            format!(
                "{name}, {messages} {unit}{}",
                if *live { ", in use now" } else { "" }
            )
        })
        .collect();
    format!("Linked to {}", each.join("; "))
}

type NodeHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App)>;

/// Nodes joined by lines that grow with how much they talk.
#[derive(IntoElement)]
pub struct AgentNetworkGraph {
    id: ElementId,
    style: StyleRefinement,
    nodes: Vec<NetworkNode>,
    links: Vec<NetworkLink>,
    selected: Option<SharedString>,
    title: Option<SharedString>,
    height: f32,
    on_select: Option<NodeHandler>,
}

impl AgentNetworkGraph {
    /// Create a graph.
    pub fn new(id: impl Into<ElementId>, nodes: Vec<NetworkNode>, links: Vec<NetworkLink>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            nodes,
            links,
            selected: None,
            title: None,
            height: 340.,
            on_select: None,
        }
    }

    /// The selected node.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Name the graph in its header, beside its counts.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set the drawing's height in pixels. 340 by default.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(160.);
        self
    }

    /// Run with the node picked, or `None` when the selection is cleared.
    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for AgentNetworkGraph {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

const NODE: f32 = 40.;
/// The first node, the hub the others work for, is drawn larger.
const HUB: f32 = 56.;
/// How close to a node's middle a passing line may not come, in shares.
const CLEAR: (f32, f32) = (0.05, 0.09);

type Spot = (f32, f32);

/// How long two level or upright stretches run on top of each other.
fn overlap(a: (Spot, Spot), b: (Spot, Spot)) -> f32 {
    let shared = |a0: f32, a1: f32, b0: f32, b1: f32| {
        (a0.max(a1).min(b0.max(b1)) - a0.min(a1).max(b0.min(b1))).max(0.)
    };
    let level = |s: (Spot, Spot)| (s.0.1 - s.1.1).abs() < 0.001;
    let upright = |s: (Spot, Spot)| (s.0.0 - s.1.0).abs() < 0.001;
    if level(a) && level(b) && (a.0.1 - b.0.1).abs() < 0.02 {
        shared(a.0.0, a.1.0, b.0.0, b.1.0)
    } else if upright(a) && upright(b) && (a.0.0 - b.0.0).abs() < 0.015 {
        shared(a.0.1, a.1.1, b.0.1, b.1.1)
    } else {
        0.
    }
}

/// Lead each link along level and upright lines, keeping off the other
/// nodes and, where it can, off the links already led.
fn route_links(spots: &[Spot], ends: &[(usize, usize)]) -> Vec<Vec<Spot>> {
    let mut taken: Vec<(Spot, Spot)> = Vec::new();
    ends.iter()
        .map(|&(from, to)| {
            let (a, b) = (spots[from], spots[to]);
            let mut ways: Vec<Vec<Spot>> = Vec::new();
            if (a.0 - b.0).abs() < 0.015 || (a.1 - b.1).abs() < 0.02 {
                ways.push(vec![a, b]);
            }
            ways.push(vec![a, (b.0, a.1), b]);
            ways.push(vec![a, (a.0, b.1), b]);
            for share in [0.5, 0.35, 0.65] {
                let (x, y) = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                ways.push(vec![a, (x, a.1), (x, b.1), b]);
                ways.push(vec![a, (a.0, y), (b.0, y), b]);
            }
            let cost = |way: &Vec<Spot>| {
                let bends = way.len() as f32 * 0.02;
                way.windows(2).fold(bends, |cost, pair| {
                    let leg = (pair[0], pair[1]);
                    let shared: f32 = taken.iter().map(|other| overlap(leg, *other)).sum();
                    let hits = spots
                        .iter()
                        .enumerate()
                        .filter(|(ix, _)| *ix != from && *ix != to)
                        .filter(|(_, spot)| {
                            spot.0 > leg.0.0.min(leg.1.0) - CLEAR.0
                                && spot.0 < leg.0.0.max(leg.1.0) + CLEAR.0
                                && spot.1 > leg.0.1.min(leg.1.1) - CLEAR.1
                                && spot.1 < leg.0.1.max(leg.1.1) + CLEAR.1
                        })
                        .count();
                    cost + shared + hits as f32
                })
            };
            let way = ways
                .iter()
                .min_by(|a, b| cost(a).total_cmp(&cost(b)))
                .cloned()
                .unwrap_or_else(|| vec![a, b]);
            taken.extend(way.windows(2).map(|pair| (pair[0], pair[1])));
            way
        })
        .collect()
}

impl RenderOnce for AgentNetworkGraph {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let chip = fill.blend(look::ink::wash_strong(cx));
        let held = chip.blend(look::ink::wash_strong(cx));
        let palette = look::data_palette(cx);
        let still = cx.reduce_motion();
        let accent = theme.primary;
        let radius_lg = theme.radius_lg;

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        // Each node's stored Tab stop, so the arrows carry focus along with
        // the selection when a node holds the keyboard.
        let node_stops: Vec<FocusHandle> = self
            .nodes
            .iter()
            .map(|node| {
                window
                    .use_keyed_state(
                        ElementId::NamedChild(
                            self.id.clone().into(),
                            format!("node-focus-{}", node.id).into(),
                        ),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();

        let spots = place_nodes(&self.nodes);
        let index = |id: &SharedString| self.nodes.iter().position(|n| &n.id == id);
        let busiest = self
            .links
            .iter()
            .map(|l| l.messages)
            .max()
            .unwrap_or(1)
            .max(1);
        let selected = self.selected.clone().filter(|id| index(id).is_some());

        let ends: Vec<(usize, usize, &NetworkLink)> = self
            .links
            .iter()
            .filter_map(|link| Some((index(&link.from)?, index(&link.to)?, link)))
            .collect();
        let routes = route_links(
            &spots,
            &ends.iter().map(|(a, b, _)| (*a, *b)).collect::<Vec<_>>(),
        );
        // A line in use takes the colour of what is happening at its ends.
        let link_color = |a: usize, b: usize| {
            let tones = [self.nodes[a].tone, self.nodes[b].tone];
            [Tone::Danger, Tone::Warning]
                .into_iter()
                .find(|tone| tones.contains(tone))
                .unwrap_or(Tone::Info)
                .color(cx)
        };
        // Lines to draw: route, width, colour, and whether light runs on it.
        let strokes: Vec<(Vec<Spot>, f32, Hsla, bool)> = ends
            .iter()
            .zip(&routes)
            .map(|((a, b, link), route)| {
                let touches = selected
                    .as_ref()
                    .is_none_or(|id| &link.from == id || &link.to == id);
                let color = if link.live {
                    link_color(*a, *b)
                } else {
                    ink.opacity(0.22)
                };
                let color = if touches { color } else { color.opacity(0.2) };
                let width = 1. + 1.5 * link.messages as f32 / busiest as f32;
                (route.clone(), width, color, link.live && touches)
            })
            .collect();

        let node_views: Vec<_> = self
            .nodes
            .iter()
            .zip(&spots)
            .enumerate()
            .map(|(ix, (node, spot))| {
                let is_selected = selected.as_ref() == Some(&node.id);
                let near = selected.as_ref().is_none_or(|id| {
                    id == &node.id
                        || self.links.iter().any(|l| {
                            (&l.from == id && l.to == node.id) || (&l.to == id && l.from == node.id)
                        })
                });
                let select = self.on_select.clone();
                let id = node.id.clone();
                let side = if ix == 0 { HUB } else { NODE };
                v_flex()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("node-{}", node.id).into(),
                    ))
                    .track_focus(&node_stops[ix])
                    .absolute()
                    .left(relative(spot.0))
                    .top(relative(spot.1))
                    .ml(px(-55.))
                    .mt(px(-side / 2.))
                    .w(px(110.))
                    .items_center()
                    .gap_1()
                    .cursor_pointer()
                    .group("node")
                    .key_stop(cx)
                    .when(!near, |this| this.opacity(0.35))
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {} links",
                        node.label,
                        neighbours(&self.links, &node.id).len()
                    ))
                    .aria_description(link_words(&self.nodes, &self.links, &node.id))
                    .aria_selected(is_selected)
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if let Some(select) = &select {
                            select(Some(&id), window, cx);
                        }
                    })
                    .child(
                        div()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("tile-{}", node.id).into(),
                            ))
                            .size(px(side))
                            .flex()
                            .items_center()
                            .justify_center()
                            .relative()
                            .rounded(if node.kind == NetworkNodeKind::Person {
                                px(side / 2.)
                            } else {
                                px(side * 0.275)
                            })
                            .bg(fill)
                            .shadow(look::surface::resting(cx))
                            .when(is_selected, |this| this.border_2().border_color(accent))
                            .group_hover("node", |this| this.bg(chip))
                            .group_active("node", |this| this.bg(held))
                            .map(|this| match node.kind {
                                NetworkNodeKind::Agent => this.child(pixel_mark(
                                    ElementId::NamedChild(
                                        self.id.clone().into(),
                                        format!("mark-{}", node.id).into(),
                                    ),
                                    &node.label,
                                    palette[ix % palette.len()],
                                    node.tone == Tone::Info,
                                    still,
                                    if ix == 0 { 5. } else { 4. },
                                )),
                                kind => this.child(
                                    Icon::new(kind.icon()).small().text_color(ink.opacity(0.8)),
                                ),
                            })
                            // Working shows in the lit lines; a dot marks only
                            // a node that needs someone or failed.
                            .when(matches!(node.tone, Tone::Warning | Tone::Danger), |this| {
                                this.child(
                                    div()
                                        .absolute()
                                        .top(px(-3.))
                                        .right(px(-3.))
                                        .size(px(10.))
                                        .rounded_full_style(cx)
                                        .border_2()
                                        .border_color(fill)
                                        .bg(node.tone.color(cx)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .max_w_full()
                            .px_1()
                            .rounded(corner::sm(cx))
                            .bg(fill.opacity(0.85))
                            .truncate()
                            .text_label_small()
                            .text_center()
                            .when(node.kind == NetworkNodeKind::Tool, |this| {
                                this.text_color(crate::common::control_label(quiet, cx))
                            })
                            .child(node.label.clone()),
                    )
                    .children(node.detail.clone().map(|detail| {
                        div()
                            .mt(px(-4.))
                            .max_w_full()
                            .px_1()
                            .truncate()
                            .text_caption()
                            .text_center()
                            .text_color(quiet)
                            .child(detail)
                    }))
            })
            .collect();

        let key_down = {
            let ids: Vec<SharedString> = self.nodes.iter().map(|n| n.id.clone()).collect();
            let selected = selected.clone();
            let select = self.on_select.clone();
            let node_stops = node_stops;
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() || ids.is_empty() {
                    return;
                }
                // A focused node moves from where it is, and focus goes with it.
                let focused_node = node_stops.iter().position(|stop| stop.is_focused(window));
                let at = focused_node.or_else(|| {
                    selected
                        .as_ref()
                        .and_then(|id| ids.iter().position(|i| i == id))
                });
                let next = match (event.keystroke.key.as_str(), at) {
                    ("right" | "down", None) => Some(0),
                    ("left" | "up", None) => Some(ids.len() - 1),
                    ("right" | "down", Some(at)) => Some((at + 1) % ids.len()),
                    ("left" | "up", Some(at)) => Some((at + ids.len() - 1) % ids.len()),
                    ("escape", Some(_)) if selected.is_some() => None,
                    _ => return,
                };
                if focused_node.is_some()
                    && let Some(stop) = next.and_then(|ix| node_stops.get(ix))
                {
                    stop.focus(window, cx);
                }
                if let Some(select) = &select {
                    select(next.map(|ix| &ids[ix]), window, cx);
                }
                cx.stop_propagation();
            }
        };

        let detail = selected.as_ref().and_then(|id| {
            let node = self.nodes.iter().find(|n| &n.id == id)?;
            let talks = neighbours(&self.links, id);
            let names: Vec<String> = talks
                .iter()
                .map(|(other, messages, live)| {
                    let name = self
                        .nodes
                        .iter()
                        .find(|n| &n.id == *other)
                        .map(|n| n.label.to_string())
                        .unwrap_or_else(|| other.to_string());
                    format!("{name} ({messages}{})", if *live { ", now" } else { "" })
                })
                .collect();
            Some(format!(
                "{} talks to {}: {}",
                node.label,
                talks.len(),
                if names.is_empty() {
                    "nobody yet".into()
                } else {
                    names.join(", ")
                }
            ))
        });
        let total: u32 = self.links.iter().map(|l| l.messages).sum();
        let live = self.links.iter().filter(|l| l.live).count();
        let count = |kinds: &[NetworkNodeKind]| {
            self.nodes
                .iter()
                .filter(|n| kinds.contains(&n.kind))
                .count()
        };
        let agents = count(&[NetworkNodeKind::Agent]);
        let tools = count(&[NetworkNodeKind::Tool]);
        let stat = |n: usize, words: &'static str| {
            h_flex()
                .flex_none()
                .gap_1()
                .child(div().text_color(ink).font_medium().child(n.to_string()))
                .child(words)
        };
        let summary = format!(
            "{} nodes, {} links, {total} messages{}",
            self.nodes.len(),
            self.links.len(),
            if live > 0 {
                format!(", {live} in use now")
            } else {
                String::new()
            }
        );

        // Flat on the page: a title row with the counts, then the drawing
        // in a light frame with its key along the foot.
        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(760.))
            .gap_3()
            .text_color(ink)
            .text_body()
            .child(
                h_flex()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        "summary".into(),
                    ))
                    .role(Role::Status)
                    .aria_label(summary)
                    .gap_2()
                    .px_1()
                    .child(
                        Icon::new(IconName::Network)
                            .small()
                            .text_color(Tone::Info.color(cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_label()
                            .child(self.title.clone().unwrap_or_else(|| "Agent graph".into())),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_3()
                            .text_color(quiet)
                            .child(stat(agents, if agents == 1 { "agent" } else { "agents" }))
                            .child(stat(tools, if tools == 1 { "tool" } else { "tools" }))
                            .when(live > 0, |this| this.child(stat(live, "in use"))),
                    ),
            )
            .child(
                v_flex()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(line)
                    .bg(fill)
                    .child(
                        div()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                "canvas".into(),
                            ))
                            .track_focus(&focus)
                            .on_key_down(key_down)
                            .role(Role::Group)
                            .aria_label("Network")
                            .aria_description(
                                detail.unwrap_or_else(|| {
                                    "Select a node to see who it talks to.".into()
                                }),
                            )
                            .relative()
                            .m_1()
                            .h(px(self.height))
                            .rounded(radius_lg)
                            .when(is_focused && window.last_input_was_keyboard(), |this| {
                                this.focus_ring_style(window, cx)
                            })
                            // A click on empty space clears the selection. It sits on
                            // its own layer, which has no role, so the group is not
                            // announced as something to press.
                            .child(
                                div()
                                    .id(ElementId::NamedChild(
                                        self.id.clone().into(),
                                        "backdrop".into(),
                                    ))
                                    .absolute()
                                    .inset_0()
                                    .size_full()
                                    .on_click({
                                        let select = self.on_select.clone();
                                        move |_, window, cx| {
                                            if let Some(select) = &select {
                                                select(None, window, cx);
                                            }
                                        }
                                    }),
                            )
                            .when(live > 0 && !spots.is_empty(), |this| {
                                // A soft light behind whoever leads, while work runs.
                                let (x, y) = spots[0];
                                this.child(
                                    div()
                                        .absolute()
                                        .left(relative(x))
                                        .top(relative(y))
                                        .size(px(8.))
                                        .m(px(-4.))
                                        .rounded_full_style(cx)
                                        .shadow(vec![BoxShadow {
                                            color: Tone::Info.color(cx).opacity(0.22),
                                            offset: point(px(0.), px(0.)),
                                            blur_radius: px(70.),
                                            spread_radius: px(52.),
                                            inset: false,
                                        }]),
                                )
                            })
                            .child(if still || live == 0 {
                                wires(strokes, None).into_any_element()
                            } else {
                                div()
                                    .absolute()
                                    .inset_0()
                                    .with_animation(
                                        ElementId::NamedChild(
                                            self.id.clone().into(),
                                            "light".into(),
                                        ),
                                        Animation::new(Duration::from_millis(2400)).repeat(),
                                        move |this, t| this.child(wires(strokes.clone(), Some(t))),
                                    )
                                    .into_any_element()
                            })
                            .children(node_views),
                    )
                    .child(
                        h_flex()
                            .justify_center()
                            .gap_4()
                            .pb_3()
                            .text_caption()
                            .text_color(quiet)
                            .children(
                                [
                                    ("In use", Tone::Info),
                                    ("Needs you", Tone::Warning),
                                    ("Failed", Tone::Danger),
                                ]
                                .map(|(words, tone)| {
                                    h_flex()
                                        .flex_none()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .w(px(12.))
                                                .h(px(2.))
                                                .rounded_full_style(cx)
                                                .bg(tone.color(cx)),
                                        )
                                        .child(words)
                                }),
                            ),
                    ),
            )
            .refine_style(&self.style)
    }
}

/// The links, drawn, with a light running along the ones in use at `t`.
fn wires(strokes: Vec<(Vec<Spot>, f32, Hsla, bool)>, t: Option<f32>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (left, top) = (
                bounds.origin.x.to_f64() as f32,
                bounds.origin.y.to_f64() as f32,
            );
            let (wide, high) = (
                bounds.size.width.to_f64() as f32,
                bounds.size.height.to_f64() as f32,
            );
            for (route, width, color, lit) in &strokes {
                let points: Vec<_> = route
                    .iter()
                    .map(|(x, y)| (left + wide * x, top + high * y))
                    .collect();
                let line = round_corners(&points, 10.);
                let rest = if *lit && t.is_some() { 0.45 } else { 1. };
                wire_stroke(&line, *width, color.opacity(rest), window);
                if let Some(t) = t.filter(|_| *lit) {
                    wire_light(&line, t, *color, window);
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unplaced_nodes_ring_the_first_one() {
        let nodes = vec![
            NetworkNode::new("hub", "Hub", NetworkNodeKind::Agent),
            NetworkNode::new("a", "A", NetworkNodeKind::Tool),
            NetworkNode::new("b", "B", NetworkNodeKind::Tool).at(0.1, 0.9),
            NetworkNode::new("c", "C", NetworkNodeKind::Person),
        ];
        let spots = place_nodes(&nodes);
        assert_eq!(spots[0], (0.5, 0.5));
        assert_eq!(spots[2], (0.1, 0.9));
        assert!(
            (spots[1].1 - 0.14).abs() < 0.01,
            "the first ring node sits at the top"
        );
        assert!(spots[3].1 > 0.5, "the second sits opposite");
    }

    #[test]
    fn neighbours_are_busiest_first_in_both_directions() {
        let links = vec![
            NetworkLink::new("a", "hub", 3),
            NetworkLink::new("hub", "b", 9).live(),
            NetworkLink::new("a", "b", 1),
        ];
        let found: Vec<_> = neighbours(&links, "hub")
            .into_iter()
            .map(|(id, n, live)| (id.to_string(), n, live))
            .collect();
        assert_eq!(
            found,
            [("b".to_string(), 9, true), ("a".to_string(), 3, false)]
        );
    }

    #[test]
    fn link_words_name_each_line_busiest_first() {
        let nodes = vec![
            NetworkNode::new("hub", "Planner", NetworkNodeKind::Agent),
            NetworkNode::new("a", "Writer", NetworkNodeKind::Agent),
        ];
        let links = vec![
            NetworkLink::new("a", "hub", 1),
            NetworkLink::new("hub", "b", 9).live(),
        ];
        assert_eq!(
            link_words(&nodes, &links, "hub"),
            "Linked to b, 9 messages, in use now; Writer, 1 message"
        );
        assert_eq!(link_words(&nodes, &[], "hub"), "No links yet");
    }

    #[test]
    fn links_run_level_and_upright_and_miss_other_nodes() {
        let spots = [(0.2, 0.5), (0.5, 0.5), (0.8, 0.5), (0.8, 0.9)];
        let routes = route_links(&spots, &[(0, 1), (0, 2), (1, 3)]);
        assert_eq!(routes[0], [spots[0], spots[1]]);
        for way in &routes {
            for pair in way.windows(2) {
                assert!(pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1);
            }
        }
        assert_eq!(
            (routes[2][0], *routes[2].last().unwrap()),
            (spots[1], spots[3])
        );
        assert!(routes[2].iter().all(|spot| *spot != spots[2]));
    }
}
