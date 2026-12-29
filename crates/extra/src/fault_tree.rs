// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fault tree: the possible causes of a failure, drawn top-down and joined by and/or gates.
//!
//! The failure sits at the top as a card with the files it touched and how
//! badly it failed. Under it, causes branch down through gates drawn on the
//! connectors: an OR gate fails if one cause holds, an AND gate only if they
//! all do. Each cause is a card with its files and what's known about it.
//! Pressing a card opens it in the panel under the tree, with its evidence
//! and the buttons that set its verdict; ruled-out branches fade, so the
//! search narrows as evidence comes in. Verdicts go to the owner.

use std::rc::Rc;

use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::{self, corner};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    AnyElement, App, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, Tone, resting_shadow};

/// What's known about a cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Not checked yet.
    Open,
    /// It holds.
    Confirmed,
    /// It doesn't.
    RuledOut,
}

/// How a node's causes combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// One cause is enough.
    Any,
    /// Every cause is needed.
    All,
}

/// A cause, and the causes under it.
#[derive(Debug, Clone, PartialEq)]
pub struct FaultNode {
    /// Identifies it.
    pub id: SharedString,
    /// What it supposes.
    pub label: SharedString,
    /// What's known about it, for a leaf.
    pub verdict: Verdict,
    /// What the verdict rests on.
    pub evidence: Option<SharedString>,
    /// How its causes combine.
    pub gate: Gate,
    /// The causes under it.
    pub causes: Vec<FaultNode>,
    /// The files it points at; the first shows on its card.
    pub files: Vec<SharedString>,
    /// The icon in front of its label, such as the service it blames.
    pub icon: Option<IconName>,
    /// A short note beside the failure tag on the top card, such as "4 of 12".
    pub note: Option<SharedString>,
}

impl FaultNode {
    /// Create an open cause.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            verdict: Verdict::Open,
            evidence: None,
            gate: Gate::Any,
            causes: Vec::new(),
            files: Vec::new(),
            icon: None,
            note: None,
        }
    }

    /// Set what's known, with its evidence.
    pub fn verdict(mut self, verdict: Verdict, evidence: impl Into<SharedString>) -> Self {
        self.verdict = verdict;
        self.evidence = Some(evidence.into());
        self
    }

    /// Set its gate and causes.
    pub fn gate(mut self, gate: Gate, causes: Vec<FaultNode>) -> Self {
        self.gate = gate;
        self.causes = causes;
        self
    }

    /// Set the files it points at.
    pub fn files(mut self, files: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.files = files.into_iter().map(Into::into).collect();
        self
    }

    /// Set the icon in front of its label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Set the note beside the failure tag, for the top card.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// What follows for this node from what's known below it: a leaf's own
    /// verdict, or its gate applied to its causes.
    pub fn standing(&self) -> Verdict {
        if self.causes.is_empty() {
            return self.verdict;
        }
        if self.verdict != Verdict::Open {
            return self.verdict;
        }
        let below: Vec<Verdict> = self.causes.iter().map(FaultNode::standing).collect();
        match self.gate {
            Gate::Any if below.contains(&Verdict::Confirmed) => Verdict::Confirmed,
            Gate::Any if below.iter().all(|v| *v == Verdict::RuledOut) => Verdict::RuledOut,
            Gate::All if below.iter().all(|v| *v == Verdict::Confirmed) => Verdict::Confirmed,
            Gate::All if below.contains(&Verdict::RuledOut) => Verdict::RuledOut,
            _ => Verdict::Open,
        }
    }

    /// How many leaves are still open.
    pub fn open_leaves(&self) -> usize {
        if self.causes.is_empty() {
            usize::from(self.verdict == Verdict::Open)
        } else {
            self.causes.iter().map(FaultNode::open_leaves).sum()
        }
    }

    /// Every cause under it, at any depth.
    fn descendants(&self) -> Vec<&FaultNode> {
        let mut out = Vec::new();
        for cause in &self.causes {
            out.push(cause);
            out.extend(cause.descendants());
        }
        out
    }

    fn find(&self, id: &str) -> Option<&FaultNode> {
        if self.id.as_ref() == id {
            return Some(self);
        }
        self.causes.iter().find_map(|cause| cause.find(id))
    }
}

type VerdictHandler = Rc<dyn Fn(&SharedString, Verdict, &mut Window, &mut App)>;

/// A failure and its possible causes.
#[derive(IntoElement)]
pub struct FaultTree {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    root: FaultNode,
    on_verdict: Option<VerdictHandler>,
}

impl FaultTree {
    /// Create a tree for a failure.
    pub fn new(id: impl Into<ElementId>, root: FaultNode) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Root cause".into(),
            root,
            on_verdict: None,
        }
    }

    /// Set the heading over the tree.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Run when a cause's verdict is set from the panel under the tree.
    pub fn on_verdict(
        mut self,
        handler: impl Fn(&SharedString, Verdict, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_verdict = Some(Rc::new(handler));
        self
    }
}

impl Styled for FaultTree {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Copy)]
struct Paint {
    ink: Hsla,
    quiet: Hsla,
    fill: Hsla,
    line: Hsla,
    /// The connectors between cards: firmer than a card's edge, so the
    /// tree reads at a glance.
    wire: Hsla,
    chip: Hsla,
    danger: Hsla,
    radius: isonomic_ui::Pixels,
}

fn verdict_look(verdict: Verdict, cx: &App) -> (Hsla, &'static str) {
    match verdict {
        Verdict::Open => (cx.theme().muted_foreground, "Not checked"),
        Verdict::Confirmed => (Tone::Danger.color(cx), "Confirmed"),
        Verdict::RuledOut => (Tone::Success.color(cx), "Ruled out"),
    }
}

/// The mark in front of a verdict word: a hollow ring while open.
fn verdict_mark(verdict: Verdict, color: Hsla) -> AnyElement {
    match verdict {
        Verdict::Open => div()
            .size(px(8.))
            .mx(px(2.))
            .rounded_full()
            .border_1()
            .border_color(color)
            .into_any_element(),
        Verdict::Confirmed => Icon::new(IconName::CircleCheck)
            .xsmall()
            .text_color(color)
            .into_any_element(),
        Verdict::RuledOut => Icon::new(IconName::CircleX)
            .xsmall()
            .text_color(color)
            .into_any_element(),
    }
}

fn file_chip(name: SharedString, paint: Paint) -> impl IntoElement {
    h_flex()
        .min_w_0()
        .gap_1()
        .px_1p5()
        .rounded(px(4.))
        .bg(paint.chip)
        .text_caption()
        .child(
            Icon::new(IconName::File)
                .xsmall()
                .flex_none()
                .text_color(paint.quiet),
        )
        .child(div().truncate().child(name))
}

/// The line from a card down to the row of its causes, with the gate's word
/// sitting on it.
fn gate_stem(gate: Gate, paint: Paint, cx: &App) -> impl IntoElement {
    v_flex()
        .items_center()
        .child(div().w(px(1.)).h(px(6.)).bg(paint.wire))
        .child(
            div()
                .px_1()
                .rounded(corner::sm(cx))
                .border_1()
                .border_color(paint.wire)
                .bg(paint.fill)
                .text_label_small()
                .text_color(paint.quiet)
                .child(match gate {
                    Gate::Any => "OR",
                    Gate::All => "AND",
                }),
        )
        .child(div().w(px(1.)).h(px(4.)).bg(paint.wire))
}

/// The elbow over one cause in a row: the shared rail, rounded at the ends,
/// and the drop into the cause's card.
fn rail(ix: usize, count: usize, paint: Paint) -> impl IntoElement {
    let first = ix == 0;
    let last = ix + 1 == count;
    let corner = px(6.);
    div()
        .relative()
        .w_full()
        .h(px(12.))
        .when(count == 1, |this| {
            this.child(
                div()
                    .absolute()
                    .left_1_2()
                    .top_0()
                    .w(px(1.))
                    .h_full()
                    .bg(paint.wire),
            )
        })
        .when(count > 1, |this| {
            this.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_1_2()
                    .h_full()
                    .when(!first, |this| this.border_t_1().border_color(paint.wire))
                    .when(last, |this| {
                        this.border_r_1()
                            .border_color(paint.wire)
                            .rounded_tr(corner)
                    }),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w_1_2()
                    .h_full()
                    .when(!last, |this| this.border_t_1().border_color(paint.wire))
                    .when(first, |this| {
                        this.border_l_1()
                            .border_color(paint.wire)
                            .rounded_tl(corner)
                    })
                    .when(!first && !last, |this| this.border_l_1()),
            )
        })
}

struct Ctx<'a> {
    tree: &'a FaultTree,
    paint: Paint,
    selected: &'a SharedString,
    pick: Rc<dyn Fn(SharedString, &mut Window, &mut App)>,
    /// Every card's focus, root first and then depth first.
    focus: &'a [(SharedString, FocusHandle)],
}

fn card(c: &Ctx, node: &FaultNode, depth: usize, cx: &mut App) -> AnyElement {
    let paint = c.paint;
    let standing = node.standing();
    let (color, word) = verdict_look(standing, cx);
    let faded = depth > 0 && standing == Verdict::RuledOut;
    let is_selected = *c.selected == node.id;
    let more = node.files.len().saturating_sub(1);
    let status: AnyElement = if depth == 0 {
        h_flex()
            .gap_1p5()
            .child(
                Icon::new(IconName::TriangleAlert)
                    .xsmall()
                    .text_color(paint.danger),
            )
            .child(
                div()
                    .px_1()
                    .rounded(corner::xs(cx))
                    .bg(paint.danger.opacity(0.12))
                    .text_caption()
                    .text_color(paint.danger)
                    .child(match standing {
                        Verdict::RuledOut => "Unexplained",
                        _ => "Failed",
                    }),
            )
            .children(
                node.note
                    .clone()
                    .map(|note| div().text_caption().text_color(paint.quiet).child(note)),
            )
            .into_any_element()
    } else {
        h_flex()
            .gap_1p5()
            .text_caption()
            .text_color(color)
            .child(verdict_mark(standing, color))
            .child(word)
            .into_any_element()
    };
    let pick = c.pick.clone();
    let id = node.id.clone();
    v_flex()
        .id(ElementId::NamedChild(
            c.tree.id.clone().into(),
            format!("node-{}", node.id).into(),
        ))
        .w(px(if depth == 0 { 220. } else { 150. }))
        .gap_1()
        .p_2p5()
        .rounded(paint.radius)
        .border_1()
        .border_color(if is_selected {
            paint.wire
        } else {
            look::ink::hairline(cx)
        })
        .bg(paint.fill)
        .shadow(resting_shadow(cx))
        .pressable(true)
        .press_tint_on(paint.fill, cx)
        .when_some(
            c.focus.iter().find(|(nid, _)| nid == &node.id),
            |this, (_, handle)| this.track_focus(handle),
        )
        .key_stop(cx)
        .when(faded, |this| this.opacity(0.5))
        .role(Role::TreeItem)
        .aria_label(format!("{}, {word}", node.label))
        .aria_selected(is_selected)
        .on_click(move |_, window, cx| pick(id.clone(), window, cx))
        .child(
            h_flex()
                .gap_2()
                .children(
                    node.icon
                        .clone()
                        .map(|icon| Icon::new(icon).xsmall().flex_none().text_color(paint.ink)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .when(depth == 0, |this| this.font_medium())
                        .when(faded, |this| this.line_through())
                        .child(node.label.clone()),
                ),
        )
        .when_some(node.files.first().cloned(), |this, file| {
            this.child(
                h_flex()
                    .gap_1p5()
                    .child(file_chip(file, paint))
                    .when(more > 0, |this| {
                        this.child(
                            div()
                                .flex_none()
                                .text_caption()
                                .text_color(paint.quiet)
                                .child(format!("+{more}")),
                        )
                    }),
            )
        })
        .child(status)
        .into_any_element()
}

fn subtree(c: &Ctx, node: &FaultNode, depth: usize, cx: &mut App) -> AnyElement {
    let top = card(c, node, depth, cx);
    if node.causes.is_empty() {
        return top;
    }
    let count = node.causes.len();
    let row = h_flex()
        .items_start()
        .children(node.causes.iter().enumerate().map(|(ix, cause)| {
            v_flex()
                .items_center()
                .child(rail(ix, count, c.paint))
                .child(div().px_1().child(subtree(c, cause, depth + 1, cx)))
        }));
    v_flex()
        .items_center()
        .child(top)
        .child(gate_stem(node.gate, c.paint, cx))
        .child(row)
        .into_any_element()
}

impl RenderOnce for FaultTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let paint = Paint {
            ink: theme.foreground,
            quiet: theme.muted_foreground,
            fill: theme.background,
            line: theme.border,
            wire: theme.border,
            chip: theme.muted,
            danger: theme.danger,
            radius: theme.radius_lg,
        };
        let radius_lg = theme.radius_lg;
        let root_id = self.root.id.clone();
        let picked = window.use_keyed_state((self.id.clone(), "picked"), cx, |_, _| {
            Option::<SharedString>::None
        });
        let selected = picked
            .read(cx)
            .clone()
            .filter(|id| self.root.find(id).is_some())
            .unwrap_or_else(|| root_id.clone());

        let causes = self.root.descendants();
        let hypotheses = causes.len();
        let ruled_out = causes
            .iter()
            .filter(|n| n.standing() == Verdict::RuledOut)
            .count();

        let pick: Rc<dyn Fn(SharedString, &mut Window, &mut App)> = {
            let picked = picked.clone();
            Rc::new(move |id, _, cx| {
                picked.update(cx, |picked, cx| {
                    *picked = Some(id);
                    cx.notify();
                })
            })
        };
        let focus: Vec<(SharedString, FocusHandle)> = std::iter::once(&self.root)
            .chain(causes.iter().copied())
            .map(|node| {
                let handle = window
                    .use_keyed_state(
                        (self.id.clone(), format!("focus-{}", node.id)),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone();
                (node.id.clone(), handle)
            })
            .collect();
        // Down and Up walk the cards, root first and then depth first, and
        // Home and End go to the first and the last; the card reached is
        // picked.
        let walk = {
            let focus = focus.clone();
            let pick = pick.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(at) = focus.iter().position(|(_, h)| h.is_focused(window)) else {
                    return;
                };
                let last = focus.len().saturating_sub(1);
                let next = match event.keystroke.key.as_str() {
                    "down" | "right" => (at + 1).min(last),
                    "up" | "left" => at.saturating_sub(1),
                    "home" => 0,
                    "end" => last,
                    _ => return,
                };
                let (id, handle) = &focus[next];
                handle.focus(window, cx);
                pick(id.clone(), window, cx);
                cx.stop_propagation();
            }
        };
        let ctx = Ctx {
            tree: &self,
            paint,
            selected: &selected,
            pick,
            focus: &focus,
        };
        let drawn = subtree(&ctx, &self.root, 0, cx);

        // The panel under the tree: the picked card, its evidence and files,
        // and for a cause, the buttons that settle it.
        let node = self.root.find(&selected).unwrap_or(&self.root);
        let is_root = node.id == self.root.id;
        let standing = node.standing();
        let summary: SharedString = if is_root {
            match standing {
                Verdict::Confirmed => "A cause is confirmed.".into(),
                Verdict::RuledOut => "Every cause is ruled out: look wider.".into(),
                Verdict::Open => {
                    let open = self.root.open_leaves();
                    format!(
                        "{open} hypothes{} to check.",
                        if open == 1 { "is" } else { "es" }
                    )
                    .into()
                }
            }
        } else {
            node.evidence
                .clone()
                .unwrap_or_else(|| verdict_look(standing, cx).1.into())
        };
        let buttons = (!is_root && node.causes.is_empty()).then(|| {
            let make = |label: &'static str, verdict: Verdict| {
                let on_verdict = self.on_verdict.clone();
                let id = node.id.clone();
                Button::new(ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("{label}-{}", node.id).into(),
                ))
                .small()
                .map(|b| {
                    if node.verdict == verdict {
                        b.primary()
                    } else {
                        b.outline()
                    }
                })
                .label(label)
                .accessibility_label(format!("{label}: {}", node.label))
                .on_click(move |_, window, cx| {
                    if let Some(on_verdict) = &on_verdict {
                        on_verdict(&id, verdict, window, cx);
                    }
                })
            };
            h_flex()
                .gap_1p5()
                .child(make("Confirm", Verdict::Confirmed))
                .child(make("Rule out", Verdict::RuledOut))
                .when(node.verdict != Verdict::Open, |this| {
                    this.child(make("Reopen", Verdict::Open))
                })
        });
        let panel = v_flex()
            .w_full()
            .gap_2()
            .p_4()
            .rounded(radius_lg)
            .border_1()
            .border_color(paint.line)
            .bg(paint.fill)
            .child(
                h_flex()
                    .gap_2()
                    .children(
                        node.icon
                            .clone()
                            .map(|icon| Icon::new(icon).small().text_color(paint.ink)),
                    )
                    .child(div().font_medium().child(node.label.clone())),
            )
            .child(
                div()
                    .text_color(paint.quiet)
                    .line_height(relative(1.45))
                    .child(summary),
            )
            .when(!node.files.is_empty(), |this| {
                this.child(
                    h_flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(node.files.iter().map(|file| file_chip(file.clone(), paint))),
                )
            })
            .children(buttons);

        let reset = picked.clone();
        let has_pick = picked.read(cx).is_some();
        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(720.))
            .gap_4()
            .text_color(paint.ink)
            .text_body()
            .role(Role::Tree)
            .aria_label(self.title.clone())
            .on_key_down(walk)
            .on_key_down(move |event, _, cx| {
                if event.keystroke.key == "escape" && has_pick {
                    reset.update(cx, |picked, cx| {
                        *picked = None;
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(Icon::new(IconName::Network).small().text_color(paint.ink))
                    .child(div().flex_1().font_medium().child(self.title.clone()))
                    .child(div().text_caption().text_color(paint.quiet).child(format!(
                        "{hypotheses} hypothes{} · {ruled_out} ruled out",
                        if hypotheses == 1 { "is" } else { "es" }
                    ))),
            )
            .child(
                div()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        "scroll".into(),
                    ))
                    .w_full()
                    .overflow_x_scroll()
                    .child(h_flex().child(div().flex_none().mx_auto().child(drawn))),
            )
            .child(panel)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gates_combine_what_is_known() {
        let any = FaultNode::new("r", "R").gate(
            Gate::Any,
            vec![
                FaultNode::new("a", "A").verdict(Verdict::RuledOut, "no"),
                FaultNode::new("b", "B"),
            ],
        );
        assert_eq!(any.standing(), Verdict::Open);
        assert_eq!(any.open_leaves(), 1);
        let all = FaultNode::new("r", "R").gate(
            Gate::All,
            vec![
                FaultNode::new("a", "A").verdict(Verdict::Confirmed, "yes"),
                FaultNode::new("b", "B").verdict(Verdict::RuledOut, "no"),
            ],
        );
        assert_eq!(all.standing(), Verdict::RuledOut);
        let found = FaultNode::new("r", "R").gate(
            Gate::Any,
            vec![FaultNode::new("a", "A").verdict(Verdict::Confirmed, "yes")],
        );
        assert_eq!(found.standing(), Verdict::Confirmed);
    }
}
