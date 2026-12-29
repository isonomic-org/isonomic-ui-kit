// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent hierarchy cards: a lead assistant and the helpers it handed work to, as a tree of cards.
//!
//! Each card says who the assistant is, a status pill, what it's doing now,
//! how much of its context it has used (a thin bar in the assistant's hue
//! with "36k / 200k") and the tools it holds. The lead's helpers stand in a
//! row under it, joined by orthogonal lines; deeper helpers hang in a column
//! under theirs, joined by an elbow from the left. Any branch can be folded
//! away. The owner keeps which branches are folded and which card is
//! selected. A header can name the task, with how many are working.

use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::spinner::Spinner;
use std::rc::Rc;

use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _, h_flex,
    v_flex,
};
use isonomic_ui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::{KeyStopExt as _, Tone, focus_ring_shadow, pixel_mark, resting_shadow};

/// What an assistant is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentState {
    /// Started, nothing to do yet.
    Idle,
    /// Working on something.
    Working(SharedString),
    /// Waiting on someone or something.
    Waiting(SharedString),
    /// Finished.
    Done,
    /// Stopped with a problem.
    Failed(SharedString),
}

impl AgentState {
    fn tone(&self) -> Tone {
        match self {
            Self::Idle => Tone::Neutral,
            Self::Working(_) => Tone::Info,
            Self::Waiting(_) => Tone::Warning,
            Self::Done => Tone::Success,
            Self::Failed(_) => Tone::Danger,
        }
    }

    fn words(&self) -> SharedString {
        match self {
            Self::Idle => "Idle".into(),
            Self::Working(what) => what.clone(),
            Self::Waiting(on) => format!("Waiting on {on}").into(),
            Self::Done => "Done".into(),
            Self::Failed(why) => why.clone(),
        }
    }
}

/// One assistant and the helpers it started.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentNode {
    /// Identifies it.
    pub id: SharedString,
    /// Its name.
    pub name: SharedString,
    /// What it's for, in a few words.
    pub role: SharedString,
    /// What it's doing.
    pub state: AgentState,
    /// Steps taken so far.
    pub steps: u32,
    /// What it has spent, as written, such as "$0.42".
    pub spent: Option<SharedString>,
    /// The helpers it started, in the order it started them.
    pub helpers: Vec<AgentNode>,
    /// Context used and the budget, in tokens.
    pub context: Option<(u32, u32)>,
    /// The tools it holds, as icons.
    pub tools: Vec<IconName>,
}

impl AgentNode {
    /// Create an idle assistant with no helpers.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        role: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            role: role.into(),
            state: AgentState::Idle,
            steps: 0,
            spent: None,
            helpers: Vec::new(),
            context: None,
            tools: Vec::new(),
        }
    }

    /// Set what it's doing.
    pub fn state(mut self, state: AgentState) -> Self {
        self.state = state;
        self
    }

    /// Set its steps and spend.
    pub fn progress(mut self, steps: u32, spent: impl Into<SharedString>) -> Self {
        self.steps = steps;
        self.spent = Some(spent.into());
        self
    }

    /// Set how much of its context it has used, out of its budget.
    pub fn context(mut self, used: u32, budget: u32) -> Self {
        self.context = Some((used, budget.max(1)));
        self
    }

    /// Set the tools it holds, shown as small icons.
    pub fn tools(mut self, tools: impl IntoIterator<Item = IconName>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    /// Add a helper.
    pub fn helper(mut self, helper: AgentNode) -> Self {
        self.helpers.push(helper);
        self
    }

    /// How many assistants this branch holds, itself included.
    pub fn count(&self) -> usize {
        1 + self.helpers.iter().map(AgentNode::count).sum::<usize>()
    }

    /// How many in this branch are in each tone: working, waiting, failed, done.
    pub fn tally(&self) -> [usize; 4] {
        let mut tally = [0; 4];
        self.walk(&mut |node| match node.state {
            AgentState::Working(_) => tally[0] += 1,
            AgentState::Waiting(_) => tally[1] += 1,
            AgentState::Failed(_) => tally[2] += 1,
            AgentState::Done => tally[3] += 1,
            AgentState::Idle => {}
        });
        tally
    }

    /// Find an assistant in this branch.
    pub fn find(&self, id: &str) -> Option<&AgentNode> {
        if self.id.as_ref() == id {
            return Some(self);
        }
        self.helpers.iter().find_map(|helper| helper.find(id))
    }

    fn walk(&self, visit: &mut impl FnMut(&AgentNode)) {
        visit(self);
        for helper in &self.helpers {
            helper.walk(visit);
        }
    }
}

/// A token count short, as the context bar writes it: "960", "12k", "1.2M".
pub fn tokens_short(tokens: u32) -> String {
    match tokens {
        0..=999 => tokens.to_string(),
        1_000..=999_999 => format!("{}k", (tokens as f32 / 1000.).round()),
        _ => format!("{:.1}M", tokens as f32 / 1_000_000.),
    }
}

type NodeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type TitleHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A lead assistant and its helpers as a tree of cards.
#[derive(IntoElement)]
pub struct AgentHierarchyCards {
    id: ElementId,
    style: StyleRefinement,
    root: AgentNode,
    folded: Vec<SharedString>,
    selected: Option<SharedString>,
    on_select: Option<NodeHandler>,
    on_toggle: Option<NodeHandler>,
    title: Option<SharedString>,
    on_title_click: Option<TitleHandler>,
}

impl AgentHierarchyCards {
    /// Create the tree from its lead assistant.
    pub fn new(id: impl Into<ElementId>, root: AgentNode) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            root,
            folded: Vec::new(),
            selected: None,
            on_select: None,
            on_toggle: None,
            title: None,
            on_title_click: None,
        }
    }

    /// Name the task in a header above the tree.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Make the title a menu button, with a chevron after it, that runs this
    /// when clicked or pressed with Enter or Space: for a menu of other tasks.
    pub fn on_title_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_title_click = Some(Rc::new(handler));
        self
    }

    /// The assistants whose helpers are folded away.
    pub fn folded(mut self, ids: Vec<SharedString>) -> Self {
        self.folded = ids;
        self
    }

    /// The selected card.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Run when a card is clicked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Run when a card's helpers are folded or unfolded.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl Styled for AgentHierarchyCards {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct Paint {
    ink: Hsla,
    quiet: Hsla,
    fill: Hsla,
    line: Hsla,
    wire: Hsla,
    accent: Hsla,
    track: Hsla,
    radius: isonomic_ui::Pixels,
    hues: [Hsla; 5],
}

/// How far a column of deeper helpers sits in from its parent's left edge,
/// and how far down a card its elbow joins.
/// How wide a card is.
const CARD_W: f32 = 208.;
const COLUMN_IN: f32 = 22.;
/// How wide the round corner is where the bus turns down to an outer helper.
const CORNER: f32 = 10.;
const ELBOW_DOWN: f32 = 22.;

struct Ctx<'a> {
    tree: &'a AgentHierarchyCards,
    paint: Paint,
}

fn card(ctx: &Ctx, node: &AgentNode, depth: usize, hue: Hsla, cx: &mut App) -> AnyElement {
    let paint = &ctx.paint;
    let tree = ctx.tree;
    let tone = node.state.tone();
    let tone_color = tone.color(cx);
    let tint = tone.tint(cx);
    let is_selected = tree.selected.as_ref() == Some(&node.id);
    let is_folded = tree.folded.contains(&node.id);
    let helpers = node.count() - 1;
    let select = tree.on_select.clone();
    let toggle = tree.on_toggle.clone();
    let id = node.id.clone();
    let toggle_id = node.id.clone();
    let leaf = depth >= 2 && node.helpers.is_empty();
    let (pill_mark, pill_word) = match &node.state {
        AgentState::Working(_) => (
            Spinner::new().xsmall().color(tone_color).into_any_element(),
            "Working",
        ),
        AgentState::Waiting(_) => (
            Icon::new(IconName::Time)
                .xsmall()
                .text_color(tone_color)
                .into_any_element(),
            "Waiting",
        ),
        AgentState::Done => (
            Icon::new(IconName::CircleCheck)
                .xsmall()
                .text_color(tone_color)
                .into_any_element(),
            "Done",
        ),
        AgentState::Failed(_) => (
            Icon::new(IconName::CircleX)
                .xsmall()
                .text_color(tone_color)
                .into_any_element(),
            "Failed",
        ),
        AgentState::Idle => (
            div()
                .size(px(4.))
                .rounded_full_style(cx)
                .bg(paint.quiet)
                .into_any_element(),
            "Idle",
        ),
    };
    let idle = matches!(node.state, AgentState::Idle);
    let pill = h_flex()
        .flex_none()
        .gap_1()
        .h(px(18.))
        .px_1p5()
        .rounded(corner::sm(cx))
        .bg(tint)
        .text_caption()
        .text_color(if idle { paint.quiet } else { tone_color })
        .child(pill_mark)
        .when(!(leaf && idle), |this| this.child(pill_word));
    let danger = Tone::Danger.color(cx);
    let mut waiting = 0;
    let mut failed = 0;
    for helper in &node.helpers {
        let [_, w, f, _] = helper.tally();
        waiting += w;
        failed += f;
    }
    let doing = match &node.state {
        AgentState::Idle if depth < 2 => SharedString::from("Waiting for work"),
        state => state.words(),
    };
    let doing_color = match node.state {
        AgentState::Waiting(_) | AgentState::Failed(_) => tone_color,
        AgentState::Idle => paint.quiet,
        _ => paint.ink,
    };
    let context = node.context.map(|(used, budget)| {
        let share = (used as f32 / budget as f32).clamp(0., 1.);
        h_flex()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .h(px(3.))
                    .rounded_full_style(cx)
                    .bg(paint.track)
                    .child(
                        div()
                            .h_full()
                            .rounded_full_style(cx)
                            .bg(hue)
                            .w(isonomic_ui::relative(share.max(0.02))),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_caption()
                    .text_color(paint.quiet)
                    .child(format!("{} / {}", tokens_short(used), tokens_short(budget))),
            )
    });
    let fold = (helpers > 0).then(|| {
        let ring = focus_ring_shadow(false, cx);
        h_flex()
            .id(ElementId::NamedChild(
                tree.id.clone().into(),
                format!("fold-{}", node.id).into(),
            ))
            .gap_0p5()
            .px_1()
            .h(px(18.))
            .rounded(corner::sm(cx))
            .text_caption()
            .text_color(paint.quiet)
            // Out of sight until the card is pointed at, picked or folded,
            // or the keyboard lands on it.
            .when(!(is_folded || is_selected), |this| {
                this.opacity(0.)
                    .group_hover("hierarchy-card", |style| style.opacity(1.))
            })
            .cursor_pointer()
            .press_tint(cx)
            .tab_index(0)
            .focus_visible(move |style| style.opacity(1.).shadow(vec![ring]))
            .role(Role::Button)
            .aria_label(format!(
                "{} {helpers} helpers of {}",
                if is_folded { "Show" } else { "Hide" },
                node.name
            ))
            .aria_expanded(!is_folded)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if let Some(toggle) = &toggle {
                    toggle(&toggle_id, window, cx);
                }
            })
            .child(
                Icon::new(if is_folded {
                    IconName::ChevronRight
                } else {
                    IconName::ChevronDown
                })
                .xsmall(),
            )
            .child(match (is_folded, failed, waiting) {
                (true, f, _) if f > 0 => format!("{helpers}, {f} failed"),
                (true, _, w) if w > 0 => format!("{helpers}, {w} waiting"),
                _ => helpers.to_string(),
            })
            .when(is_folded && failed > 0, |this| this.text_color(danger))
    });
    let has_foot =
        !node.tools.is_empty() || fold.is_some() || (context.is_none() && node.steps > 0);

    v_flex()
        .id(ElementId::NamedChild(
            tree.id.clone().into(),
            format!("card-{}", node.id).into(),
        ))
        .group("hierarchy-card")
        .w(px(CARD_W))
        .flex_none()
        .gap_2()
        .px_2p5()
        .pt_2p5()
        .pb_2()
        .rounded(paint.radius)
        .border_1()
        // Picked out by a slightly firmer edge, not a dark frame.
        .border_color(if is_selected {
            paint.accent.opacity(0.3)
        } else {
            paint.line
        })
        .bg(paint.fill)
        .cursor_pointer()
        .shadow(resting_shadow(cx))
        .press_tint_on(paint.fill, cx)
        .key_stop(cx)
        .role(Role::TreeItem)
        .aria_label(format!(
            "{}, {}, {}{}{}",
            node.name,
            node.role,
            node.state.words(),
            node.context
                .map(|(used, budget)| format!(
                    ", {} of {} context",
                    tokens_short(used),
                    tokens_short(budget)
                ))
                .unwrap_or_default(),
            if helpers > 0 {
                format!(
                    ", {helpers} helpers{}",
                    if is_folded { ", folded" } else { "" }
                )
            } else {
                String::new()
            }
        ))
        .aria_selected(is_selected)
        .when(helpers > 0, |this| this.aria_expanded(!is_folded))
        .on_click(move |_, window, cx| {
            if let Some(select) = &select {
                select(&id, window, cx);
            }
        })
        .child(
            h_flex()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .mt_0p5()
                        .size(px(20.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(corner::sm(cx))
                        .border_1()
                        .border_color(paint.line)
                        .child(pixel_mark(
                            ElementId::NamedChild(
                                tree.id.clone().into(),
                                format!("mark-{}", node.id).into(),
                            ),
                            &node.name,
                            hue,
                            matches!(node.state, AgentState::Working(_)),
                            cx.reduce_motion(),
                            3.,
                        )),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            h_flex()
                                .items_start()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_body_large()
                                        .font_medium()
                                        .child(node.name.clone()),
                                )
                                .child(pill),
                        )
                        // The model runs on under the pill, so it is not cut short.
                        .when(!leaf, |this| {
                            this.child(
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(paint.quiet)
                                    .child(node.role.clone()),
                            )
                        }),
                ),
        )
        .child(
            div()
                .truncate()
                .text_body()
                .text_color(doing_color)
                .child(doing),
        )
        .children(context)
        .when(has_foot, |this| {
            this.child(
                h_flex()
                    .gap_1()
                    .h(px(18.))
                    .text_caption()
                    .text_color(paint.quiet)
                    .children(node.tools.iter().map(|tool| {
                        Icon::new(tool.clone())
                            .with_size(px(12.))
                            .text_color(paint.ink)
                    }))
                    .when(node.context.is_none() && node.steps > 0, |this| {
                        this.child(format!("{} steps", node.steps))
                            .children(node.spent.clone())
                    })
                    .child(div().flex_1())
                    .children(fold),
            )
        })
        .into_any_element()
}

/// A small ring where a line leaves a card.
fn junction(paint: &Paint) -> isonomic_ui::Div {
    div()
        .size(px(7.))
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(paint.wire)
        .bg(paint.fill)
}

/// Deeper helpers in a column under their parent, each joined by an elbow
/// from one line down the left.
fn column(ctx: &Ctx, helpers: &[AgentNode], depth: usize, hue: Hsla, cx: &mut App) -> AnyElement {
    let wire = ctx.paint.wire;
    let count = helpers.len();
    v_flex()
        .pl(px(COLUMN_IN))
        .child(div().ml(px(-3.)).child(junction(&ctx.paint)))
        .children(helpers.iter().enumerate().map(|(ix, helper)| {
            let last = ix + 1 == count;
            h_flex()
                .relative()
                .items_start()
                .pt_2()
                // The line runs on past this row to the next one.
                .when(!last, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(1.))
                            .bg(wire),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(10.))
                        .h(px(ELBOW_DOWN + 8.))
                        .mt(px(-8.))
                        .border_l_1()
                        .border_b_1()
                        .border_color(wire)
                        .rounded_bl(corner::lg(cx)),
                )
                .child(branch(ctx, helper, depth + 1, hue, cx))
        }))
        .into_any_element()
}

fn branch(ctx: &Ctx, node: &AgentNode, depth: usize, hue: Hsla, cx: &mut App) -> AnyElement {
    let wire = ctx.paint.wire;
    let show_helpers = !node.helpers.is_empty() && !ctx.tree.folded.contains(&node.id);
    let count = node.helpers.len();
    let top = card(ctx, node, depth, hue, cx);
    if depth > 0 {
        return v_flex()
            .items_start()
            .child(top)
            .when(show_helpers, |this| {
                this.child(column(ctx, &node.helpers, depth, hue, cx))
            })
            .into_any_element();
    }
    let hues = ctx.paint.hues;
    let helpers: Vec<_> = if show_helpers {
        node.helpers
            .iter()
            .enumerate()
            .map(|(ix, helper)| {
                let first = ix == 0;
                let last = ix + 1 == count;
                let hue = hues[(ix + 1) % hues.len()];
                // The bus runs across the top; each helper drops from it,
                // the outer two round their corner.
                let side = |edge: bool| {
                    div()
                        .flex_1()
                        .h_full()
                        .when(edge, |this| this.border_t_1().border_color(wire))
                };
                let corner = div().flex_none().w(px(CORNER)).h_full().border_color(wire);
                // The outer drops sit on the card's middle, the round corner
                // taken out of the half beside it.
                let over_card = h_flex()
                    .flex_none()
                    .w(px(CARD_W + 12.))
                    .h_full()
                    .map(|this| {
                        if first {
                            this.child(side(false)).child(
                                h_flex()
                                    .flex_1()
                                    .h_full()
                                    .child(
                                        corner.border_t_1().border_l_1().rounded_tl(corner::lg(cx)),
                                    )
                                    .child(side(true)),
                            )
                        } else if last {
                            this.child(
                                h_flex().flex_1().h_full().child(side(true)).child(
                                    corner.border_t_1().border_r_1().rounded_tr(corner::lg(cx)),
                                ),
                            )
                            .child(side(false))
                        } else {
                            this.child(side(true))
                                .child(corner.w(px(1.)).bg(wire))
                                .child(side(true))
                        }
                    });
                // The drop sits over the card itself; past it, the bus runs on
                // to the next helper over any column hanging below.
                let drop = h_flex().w_full().h(px(18.)).child(over_card).child(
                    div()
                        .flex_1()
                        .h_full()
                        .when(!last, |this| this.border_t_1().border_color(wire)),
                );
                let drop = if count == 1 {
                    h_flex()
                        .w_full()
                        .h(px(18.))
                        .justify_center()
                        .child(div().w(px(1.)).h_full().bg(wire))
                } else {
                    drop
                };
                v_flex().child(drop).child(div().px_1p5().child(branch(
                    ctx,
                    helper,
                    depth + 1,
                    hue,
                    cx,
                )))
            })
            .collect()
    } else {
        Vec::new()
    };
    v_flex()
        .items_center()
        .child(top)
        .when(show_helpers, |this| {
            this.child(junction(&ctx.paint).mt(px(-3.)))
                .child(div().w(px(1.)).h(px(10.)).bg(wire))
                .child(h_flex().items_start().children(helpers))
        })
        .into_any_element()
}

impl RenderOnce for AgentHierarchyCards {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let paint = Paint {
            ink: theme.foreground,
            quiet: theme.muted_foreground,
            fill: theme.background,
            line: theme.border,
            wire: theme.blue.opacity(0.35),
            accent: theme.primary,
            track: theme.muted,
            radius: theme.radius_lg,
            hues: [
                theme.blue,
                theme.magenta,
                theme.cyan,
                theme.green,
                theme.yellow,
            ],
        };
        let quiet = paint.quiet;
        let tally = self.root.tally();
        let total = self.root.count();
        let summary = [
            (tally[0], "working"),
            (tally[1], "waiting"),
            (tally[2], "failed"),
            (tally[3], "done"),
        ]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, word)| format!("{n} {word}"))
        .collect::<Vec<_>>()
        .join(", ");
        let id = self.id.clone();
        let style = self.style.clone();
        let ctx = Ctx { tree: &self, paint };
        let lead_hue = ctx.paint.hues[0];
        let tree = branch(&ctx, &self.root, 0, lead_hue, cx);

        v_flex()
            .id(id.clone())
            .w_full()
            .gap_3()
            .text_body()
            .text_color(ctx.paint.ink)
            .role(Role::Tree)
            .aria_label(format!("{total} assistants, {summary}"))
            .child(
                h_flex()
                    .gap_3()
                    .px_2()
                    .when_some(self.title.clone(), |this, title| {
                        let heading = h_flex()
                            .gap_2()
                            .child(Icon::new(IconName::Folder).small().text_color(quiet))
                            .child(div().text_body_large().font_medium().child(title.clone()));
                        // With a handler the title is a menu button and the
                        // chevron says so; without one it is plain text.
                        match self.on_title_click.clone() {
                            Some(handler) => this.child(
                                heading
                                    .id(ElementId::NamedChild(id.clone().into(), "title".into()))
                                    .px_1()
                                    .mx_neg_1()
                                    .rounded(corner::sm(cx))
                                    .pressable(true)
                                    .press_tint(cx)
                                    .key_stop(cx)
                                    .role(Role::Button)
                                    .aria_label(title)
                                    .aria_description("Opens the task menu")
                                    .on_click(move |_, window, cx| handler(window, cx))
                                    .child(
                                        Icon::new(IconName::ChevronDown).xsmall().text_color(quiet),
                                    ),
                            ),
                            None => this.child(heading),
                        }
                    })
                    .child(div().flex_1())
                    .child(
                        h_flex()
                            .gap_3()
                            .text_body()
                            .when(tally[0] > 0, |this| {
                                this.child(
                                    div()
                                        .font_medium()
                                        .text_color(ctx.paint.ink)
                                        .child(format!("{} working", tally[0])),
                                )
                            })
                            .when(tally[1] + tally[2] > 0, |this| {
                                this.child(
                                    div().text_color(quiet).child(
                                        [(tally[1], "waiting"), (tally[2], "failed")]
                                            .into_iter()
                                            .filter(|(n, _)| *n > 0)
                                            .map(|(n, word)| format!("{n} {word}"))
                                            .collect::<Vec<_>>()
                                            .join(", "),
                                    ),
                                )
                            })
                            .child(div().text_color(quiet).child(format!("{total} assistants"))),
                    ),
            )
            .child(
                div()
                    .id(ElementId::NamedChild(id.into(), "scroll".into()))
                    .w_full()
                    .overflow_x_scroll()
                    .child(h_flex().justify_center().min_w_full().py_1().child(tree)),
            )
            .refine_style(&style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> AgentNode {
        AgentNode::new("lead", "Lead", "Runs the close")
            .state(AgentState::Working("Planning".into()))
            .helper(
                AgentNode::new("a", "A", "Matches")
                    .state(AgentState::Done)
                    .helper(
                        AgentNode::new("a1", "A1", "Cards")
                            .state(AgentState::Failed("Locked".into())),
                    ),
            )
            .helper(AgentNode::new("b", "B", "Pays").state(AgentState::Waiting("approval".into())))
    }

    #[test]
    fn counts_and_tallies_cover_the_whole_branch() {
        let root = tree();
        assert_eq!(root.count(), 4);
        assert_eq!(root.tally(), [1, 1, 1, 1]);
        assert_eq!(root.helpers[0].count(), 2);
    }

    #[test]
    fn tokens_read_short() {
        assert_eq!(tokens_short(960), "960");
        assert_eq!(tokens_short(36_000), "36k");
        assert_eq!(tokens_short(1_200_000), "1.2M");
    }

    #[test]
    fn find_reaches_nested_helpers() {
        let root = tree();
        assert_eq!(root.find("a1").map(|n| n.name.as_ref()), Some("A1"));
        assert!(root.find("zz").is_none());
    }
}
