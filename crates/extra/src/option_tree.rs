// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Option tree: the branches open at a decision point, what each leads to, and the risks flagged on the way.
//!
//! The decision sits at the left; each option branches to the right, and
//! an option's own consequences branch on from it. Every card says what
//! happens and how likely or costly it is, and a risk flag marks the ones
//! that need a second look. The assistant's recommended path is traced in
//! the accent colour. Picking an option goes to the owner.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, PressTintExt as _, Sizable as _,
    StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::common::{
    KeyStopExt as _, Tone, pixel_mark, resting_shadow, round_corners, wire_stroke,
};

/// How worrying a branch is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BranchRisk {
    /// Nothing flagged.
    None,
    /// Worth knowing.
    Some,
    /// Needs a second look.
    High,
}

/// One branch: an option or a consequence of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    /// Identifies it.
    pub id: SharedString,
    /// What it is.
    pub label: SharedString,
    /// What it leads to, in a sentence.
    pub detail: SharedString,
    /// How worrying it is.
    pub risk: BranchRisk,
    /// The risk itself, in a few words.
    pub risk_note: Option<SharedString>,
    /// Whether it's on the recommended path.
    pub recommended: bool,
    /// What follows from it.
    pub children: Vec<Branch>,
    /// The question its consequences answer, shown before them.
    pub question: Option<SharedString>,
}

impl Branch {
    /// Create a branch with no risk.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: detail.into(),
            risk: BranchRisk::None,
            risk_note: None,
            recommended: false,
            children: Vec::new(),
            question: None,
        }
    }

    /// The question its consequences answer, shown as a chip before them.
    pub fn question(mut self, question: impl Into<SharedString>) -> Self {
        self.question = Some(question.into());
        self
    }

    /// Flag a risk.
    pub fn risk(mut self, risk: BranchRisk, note: impl Into<SharedString>) -> Self {
        self.risk = risk;
        self.risk_note = Some(note.into());
        self
    }

    /// Put it on the recommended path.
    pub fn recommended(mut self) -> Self {
        self.recommended = true;
        self
    }

    /// Add what follows from it.
    pub fn child(mut self, branch: Branch) -> Self {
        self.children.push(branch);
        self
    }

    /// The highest risk anywhere in this branch.
    pub fn worst_risk(&self) -> BranchRisk {
        self.children
            .iter()
            .map(Branch::worst_risk)
            .chain(std::iter::once(self.risk))
            .max()
            .unwrap_or(BranchRisk::None)
    }
}

type StepHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type OtherHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type PickHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A decision and the branches open from it.
#[derive(IntoElement)]
pub struct OptionTree {
    id: ElementId,
    style: StyleRefinement,
    question: SharedString,
    options: Vec<Branch>,
    chosen: Option<SharedString>,
    asked_by: Option<(SharedString, Option<SharedString>)>,
    detail: Option<SharedString>,
    place: Option<(usize, usize)>,
    on_pick: Option<PickHandler>,
    on_step: Option<StepHandler>,
    on_other: Option<OtherHandler>,
}

impl OptionTree {
    /// Create a tree for a decision.
    pub fn new(
        id: impl Into<ElementId>,
        question: impl Into<SharedString>,
        options: Vec<Branch>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            question: question.into(),
            options,
            chosen: None,
            asked_by: None,
            detail: None,
            place: None,
            on_pick: None,
            on_step: None,
            on_other: None,
        }
    }

    /// Offer a last "Other…" way, for an answer none of the options give.
    /// Its number key picks it too.
    pub fn on_other(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_other = Some(Rc::new(handler));
        self
    }

    /// The option picked, if any.
    pub fn chosen(mut self, id: Option<SharedString>) -> Self {
        self.chosen = id;
        self
    }

    /// Name the assistant asking, and the model it runs on.
    pub fn asked_by(
        mut self,
        name: impl Into<SharedString>,
        model: Option<impl Into<SharedString>>,
    ) -> Self {
        self.asked_by = Some((name.into(), model.map(Into::into)));
        self
    }

    /// Say more about what has to be decided, under the question.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Say which of several waiting decisions this is, counted from one.
    pub fn place(mut self, at: usize, of: usize) -> Self {
        self.place = Some((at, of));
        self
    }

    /// Run when the person asks for the next decision (`true`) or the one
    /// before.
    pub fn on_step(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_step = Some(Rc::new(handler));
        self
    }

    /// Run when an option is picked.
    pub fn on_pick(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

impl Styled for OptionTree {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How far down a card its line comes in.
const ANCHOR: f32 = 20.;
/// How wide the lines between columns are.
const WIRE: f32 = 36.;
/// The space under each branch.
const GAP: f32 = 10.;

struct Paint {
    ink: Hsla,
    quiet: Hsla,
    fill: Hsla,
    line: Hsla,
    accent: Hsla,
    warning: Hsla,
    danger: Hsla,
}

/// The lines into one branch: off the trunk with a round turn, and the trunk
/// on down to the branches after it.
fn wire(ix: usize, count: usize, own: Hsla, trunk: Hsla, from_top: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let (left, right) = (
                bounds.left().to_f64() as f32,
                bounds.right().to_f64() as f32,
            );
            let (top, bottom) = (
                bounds.top().to_f64() as f32,
                bounds.bottom().to_f64() as f32,
            );
            let (turn, y) = (left + (right - left) / 2., top + ANCHOR);
            if ix + 1 < count {
                let from = if ix == 0 && !from_top { y + 6. } else { top };
                wire_stroke(&[(turn, from), (turn, bottom)], 1.25, trunk, window);
            }
            let points = if ix == 0 && !from_top {
                vec![(left, y), (right, y)]
            } else {
                vec![(turn, top), (turn, y), (right, y)]
            };
            wire_stroke(&round_corners(&points, 8.), 1.25, own, window);
            if ix == 0 && count > 1 && !from_top {
                let bend = [(turn - 6., y), (turn, y), (turn, y + 6.)];
                wire_stroke(&round_corners(&bend, 6.), 1.25, trunk, window);
            }
        },
    )
    .flex_none()
    .self_stretch()
    .w(px(WIRE))
}

/// The branches out of a card, one under the other, each with its line.
fn fan(cards: Vec<(AnyElement, bool, bool)>, paint: &Paint, from_top: bool) -> impl IntoElement {
    let count = cards.len();
    let trunk = paint.line;
    let accent = paint.accent;
    v_flex().children(
        cards
            .into_iter()
            .enumerate()
            .map(move |(ix, (card, lit, faint))| {
                let own = if lit { accent } else { trunk };
                h_flex()
                    .items_start()
                    .when(faint, |this| this.opacity(0.5))
                    .child(wire(ix, count, own, trunk, from_top))
                    .child(div().pb(px(GAP)).child(card))
            }),
    )
}

fn describe(branch: &Branch) -> String {
    format!(
        "{}. {}{}{}",
        branch.label,
        branch.detail,
        branch
            .risk_note
            .as_ref()
            .map(|n| format!(". Risk: {n}"))
            .unwrap_or_default(),
        if branch.recommended {
            ". Recommended"
        } else {
            ""
        }
    )
}

fn node(
    tree: &OptionTree,
    paint: &Paint,
    branch: &Branch,
    root: &SharedString,
    number: Option<usize>,
    cx: &App,
) -> AnyElement {
    let chosen = tree.chosen.as_ref() == Some(&branch.id);
    let root_chosen = tree.chosen.as_ref() == Some(root);
    let top = number.is_some();
    let flag = match branch.risk {
        BranchRisk::None => None,
        BranchRisk::Some => Some(paint.warning),
        BranchRisk::High => Some(paint.danger),
    };
    let words = v_flex()
        .flex_1()
        .min_w_0()
        .gap_0p5()
        .child(
            div()
                .text_label()
                .line_height(px(20.))
                .child(branch.label.clone()),
        )
        .when(top && branch.recommended, |this| {
            this.child(
                div()
                    .text_caption()
                    .text_color(paint.accent)
                    .child("Agent\u{2019}s pick"),
            )
        })
        .child(
            div()
                .text_caption()
                .text_color(paint.quiet)
                .line_height(px(17.))
                .child(branch.detail.clone()),
        )
        .children(branch.risk_note.clone().zip(flag).map(|(note, color)| {
            div().flex().pt_0p5().child(
                div()
                    .min_w_0()
                    .px_1p5()
                    .rounded(corner::sm(cx))
                    .bg(color.opacity(0.13))
                    .text_caption()
                    .line_height(px(18.))
                    .text_color(color)
                    .child(note),
            )
        }));
    let card = h_flex()
        .id(ElementId::NamedChild(
            tree.id.clone().into(),
            format!("{}-{}", if top { "pick" } else { "branch" }, branch.id).into(),
        ))
        .w(px(if top { 236. } else { 220. }))
        .flex_none()
        .items_start()
        .gap_2p5()
        .px_3()
        .py(px(10.))
        .rounded(corner::container(cx))
        .aria_label(describe(branch))
        .children(number.map(|n| {
            div()
                .flex_none()
                .mt_px()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(corner::sm(cx))
                .map(|this| {
                    if chosen {
                        this.bg(paint.accent)
                            .child(Icon::new(IconName::Check).xsmall().text_color(paint.fill))
                    } else {
                        this.bg(look::ink::wash_strong(cx))
                            .text_label_small()
                            .text_color(paint.quiet)
                            .child((n + 1).to_string())
                    }
                })
        }))
        .child(words)
        .map(|this| {
            let pick = tree.on_pick.clone();
            // A step further down picks the way it belongs to.
            let id = root.clone();
            if !top {
                let wash = look::ink::wash(cx);
                return this
                    .role(Role::Button)
                    .aria_selected(root_chosen)
                    .bg(wash)
                    .cursor_pointer()
                    .press_tint_on(wash, cx)
                    .key_stop(cx)
                    .on_click(move |_, window, cx| {
                        if let Some(pick) = &pick {
                            pick(&id, window, cx);
                        }
                    })
                    .into_any_element();
            }
            this.role(Role::Button)
                .aria_selected(chosen)
                .bg(paint.fill)
                .shadow(resting_shadow(cx))
                .when(chosen, |this| {
                    this.border_1()
                        .border_color(paint.accent)
                        .px(px(11.))
                        .py(px(9.))
                })
                .cursor_pointer()
                .press_tint_on(paint.fill, cx)
                .key_stop(cx)
                .on_click(move |_, window, cx| {
                    if let Some(pick) = &pick {
                        pick(&id, window, cx);
                    }
                })
                .into_any_element()
        });
    if branch.children.is_empty() {
        return card;
    }
    let children: Vec<_> = branch
        .children
        .iter()
        .map(|child| {
            (
                node(tree, paint, child, root, None, cx),
                child.recommended || chosen,
                false,
            )
        })
        .collect();
    let lit = chosen || branch.children.iter().any(|c| c.recommended);
    let after: AnyElement = match branch.question.clone() {
        // The question sits level with the card, its answers hang below it.
        Some(question) => fan(
            vec![(
                v_flex()
                    .child(
                        div().flex().pt(px(ANCHOR - 14.)).pb_1().child(
                            div()
                                .h(px(28.))
                                .px_2p5()
                                .flex()
                                .items_center()
                                .rounded(corner::lg(cx))
                                .border_1()
                                .border_color(look::ink::hairline(cx))
                                .bg(paint.fill)
                                .text_caption()
                                .text_color(paint.quiet)
                                .child(question),
                        ),
                    )
                    .child(fan(children, paint, true))
                    .into_any_element(),
                lit,
                false,
            )],
            paint,
            false,
        )
        .into_any_element(),
        None => fan(children, paint, false).into_any_element(),
    };
    h_flex()
        .items_start()
        .child(card)
        .child(after)
        .into_any_element()
}

/// A key as it is drawn in a hint.
fn key_cap(words: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .px_1()
        .rounded(corner::sm(cx))
        .bg(look::ink::wash_strong(cx))
        .text_label_small()
        .child(words.into())
}

impl RenderOnce for OptionTree {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let paint = Paint {
            ink: theme.foreground,
            quiet: theme.muted_foreground,
            fill: theme.background,
            line: theme.foreground.opacity(0.2),
            accent: theme.info,
            warning: Tone::Warning.color(cx),
            danger: Tone::Danger.color(cx),
        };
        let radius_lg = theme.radius_lg;
        let flagged = self
            .options
            .iter()
            .filter(|o| o.worst_risk() == BranchRisk::High)
            .count();
        let count = self.options.len();
        let mut options: Vec<_> = self
            .options
            .iter()
            .enumerate()
            .map(|(ix, option)| {
                let chosen = self.chosen.as_ref() == Some(&option.id);
                (
                    node(&self, &paint, option, &option.id, Some(ix), cx),
                    chosen || (self.chosen.is_none() && option.recommended),
                    self.chosen.is_some() && !chosen,
                )
            })
            .collect();
        if let Some(other) = self.on_other.clone() {
            let card = h_flex()
                .id(ElementId::NamedChild(
                    self.id.clone().into(),
                    "other".into(),
                ))
                .w(px(236.))
                .flex_none()
                .gap_2p5()
                .px_3()
                .py(px(10.))
                .rounded(corner::container(cx))
                .border_1()
                .border_color(look::ink::hairline(cx))
                .bg(paint.fill)
                .role(Role::Button)
                .aria_label("Other, none of these")
                .cursor_pointer()
                .press_tint_on(paint.fill, cx)
                .key_stop(cx)
                .on_click(move |_, window, cx| other(window, cx))
                .child(
                    div()
                        .flex_none()
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(corner::sm(cx))
                        .bg(look::ink::wash_strong(cx))
                        .text_label_small()
                        .text_color(paint.quiet)
                        .child((count + 1).to_string()),
                )
                .child(
                    div()
                        .text_label()
                        .line_height(px(20.))
                        .text_color(paint.quiet)
                        .child("Other\u{2026}"),
                );
            options.push((card.into_any_element(), false, self.chosen.is_some()));
        }
        let ways = count + usize::from(self.on_other.is_some());

        let source = v_flex()
            .w(px(224.))
            .flex_none()
            .gap_2()
            .p_3()
            .rounded(radius_lg)
            .bg(paint.fill)
            .shadow(resting_shadow(cx))
            .children(self.asked_by.clone().map(|(name, model)| {
                h_flex()
                    .gap_2p5()
                    .child(pixel_mark(
                        ElementId::NamedChild(self.id.clone().into(), "asker".into()),
                        &name,
                        paint.accent,
                        false,
                        true,
                        4.,
                    ))
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(div().truncate().text_label_small().child(name))
                            .children(model.map(|model| {
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(paint.quiet)
                                    .child(model)
                            })),
                    )
            }))
            .child(
                div()
                    .text_title()
                    .line_height(px(21.))
                    .child(self.question.clone()),
            )
            .children(self.detail.clone().map(|detail| {
                div()
                    .text_caption()
                    .line_height(px(17.))
                    .text_color(paint.quiet)
                    .child(detail)
            }))
            .when(flagged > 0, |this| {
                this.child(
                    div().flex().child(
                        div()
                            .px_1p5()
                            .rounded(corner::sm(cx))
                            .bg(paint.danger.opacity(0.12))
                            .text_caption()
                            .line_height(px(18.))
                            .text_color(paint.danger)
                            .child(match flagged {
                                1 => "High risk on 1 way".to_string(),
                                n => format!("High risk on {n} ways"),
                            }),
                    ),
                )
            });

        let pager = self.place.map(|(at, of)| {
            let step = |id: &'static str, icon: IconName, label: &'static str, next: bool| {
                let handler = self.on_step.clone();
                Button::new((self.id.clone(), id))
                    .ghost()
                    .xsmall()
                    .icon(icon)
                    .accessibility_label(label)
                    .disabled(handler.is_none() || if next { at >= of } else { at <= 1 })
                    .on_click(move |_, window, cx| {
                        if let Some(handler) = &handler {
                            handler(next, window, cx);
                        }
                    })
            };
            h_flex()
                .flex_none()
                .gap_1()
                .text_caption()
                .text_color(paint.quiet)
                .children((1..=of.min(8)).map(|n| {
                    div()
                        .size(px(5.))
                        .rounded_full_style(cx)
                        .bg(if n == at.min(8) {
                            paint.ink
                        } else {
                            paint.ink.opacity(0.2)
                        })
                }))
                .child(div().px_1().child(format!("{at} of {of}")))
                .child(step(
                    "before",
                    IconName::ChevronLeft,
                    "Previous decision",
                    false,
                ))
                .child(step("after", IconName::ChevronRight, "Next decision", true))
        });

        let keys = {
            let ids: Vec<SharedString> = self.options.iter().map(|o| o.id.clone()).collect();
            let pick = self.on_pick.clone();
            let other = self.on_other.clone();
            let step = self.on_step.clone();
            let place = self.place;
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if let (Some(step), Some((at, of))) = (&step, place) {
                    match key {
                        "right" if at < of => {
                            step(true, window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        "left" if at > 1 => {
                            step(false, window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        _ => {}
                    }
                }
                let number = key.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                if let Some(other) = other.as_ref().filter(|_| number == Some(ids.len())) {
                    other(window, cx);
                    cx.stop_propagation();
                    return;
                }
                let picked = number.and_then(|ix| ids.get(ix));
                if let (Some(id), Some(pick)) = (picked, &pick) {
                    pick(id, window, cx);
                    cx.stop_propagation();
                }
            }
        };

        v_flex()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(self.question.clone())
            .on_key_down(keys)
            .w_full()
            .text_color(paint.ink)
            .text_body()
            .child(
                h_flex()
                    .gap_2()
                    .pl_4()
                    .pr_2()
                    .h(px(44.))
                    .child(
                        Icon::new(CatalogIcon::Branch)
                            .small()
                            .text_color(paint.accent),
                    )
                    .child(div().text_label().child(if self.place.is_some() {
                        "Decisions"
                    } else {
                        "Decision"
                    }))
                    .child(div().flex_1().text_caption().text_color(paint.quiet).child(
                        match self.place {
                            Some((_, of)) => format!("{of} waiting for you"),
                            None => format!("{count} options"),
                        },
                    ))
                    .children(pager),
            )
            .child(
                div()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        "scroll".into(),
                    ))
                    .overflow_x_scroll()
                    .child(
                        h_flex()
                            .items_start()
                            .px_4()
                            .pt_5()
                            .pb_2()
                            .child(source)
                            .child(fan(options, &paint, false)),
                    ),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .px_4()
                    .pb_3()
                    .text_caption()
                    .text_color(paint.quiet)
                    .child("Pick a branch")
                    .child(key_cap("1", cx))
                    .when(ways > 1, |this| {
                        this.child("\u{2013}")
                            .child(key_cap(ways.min(9).to_string(), cx))
                    })
                    .when(
                        self.on_step.is_some() && self.place.is_some_and(|(at, of)| at < of),
                        |this| this.child("\u{b7} next").child(key_cap("\u{2192}", cx)),
                    ),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_risk_rises_from_below() {
        let branch = Branch::new("a", "A", "x")
            .child(
                Branch::new("a1", "A1", "y")
                    .child(Branch::new("a2", "A2", "z").risk(BranchRisk::High, "locked")),
            )
            .risk(BranchRisk::Some, "slow");
        assert_eq!(branch.worst_risk(), BranchRisk::High);
        assert_eq!(Branch::new("b", "B", "x").worst_risk(), BranchRisk::None);
    }
}
