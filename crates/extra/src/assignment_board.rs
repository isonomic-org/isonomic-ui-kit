// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assignment board: unassigned work beside the agents and people who can take it.
//!
//! On the left, the work nobody has picked up, as cards with a drag
//! handle, their tag, rough time and points. On the right, one row per
//! assignee with what it runs on, whether it is free or busy and the work
//! it already holds as chips, the first one running. Dragging a card onto a
//! row previews the hand-over in that row (the points it adds, or that it
//! would go over the limit); dropping hands it over. Without a pointer,
//! press a card to pick it and then a row to hand it over, or Alt with Left
//! or Right to move the picked card along the rows. An Auto switch in the
//! header lets the owner hand work out on its own. The board never moves a
//! card itself: it reports the hand-over and the owner decides.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _, h_flex,
    switch::Switch, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, ElementId, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, Tone, resting_shadow};

/// Who a column belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssigneeKind {
    /// Work nobody has picked up.
    Unassigned,
    /// An assistant.
    Agent,
    /// A person.
    Person,
}

/// Whether an assignee can take work right now.
#[derive(Debug, Clone, PartialEq)]
pub enum Availability {
    /// Ready for more.
    Free,
    /// Working, with a note on what.
    Busy(SharedString),
    /// Not taking work, with a note on why.
    Away(SharedString),
}

/// One column.
#[derive(Debug, Clone, PartialEq)]
pub struct AssigneeLane {
    /// Identifies it.
    pub id: SharedString,
    /// Who it belongs to.
    pub name: SharedString,
    /// What kind of assignee.
    pub kind: AssigneeKind,
    /// How many points of work they can hold, if limited.
    pub capacity: Option<u32>,
    /// Whether they can take work.
    pub availability: Availability,
    /// A quiet line under the name, such as the model and its rate.
    pub detail: Option<SharedString>,
    /// What a minute of their work costs, in dollars, if it costs anything.
    pub rate: Option<f64>,
}

impl AssigneeLane {
    /// Create a column with no limit.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        kind: AssigneeKind,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            capacity: None,
            availability: Availability::Free,
            detail: None,
            rate: None,
        }
    }

    /// Set the quiet line under the name.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Say what a minute of their work costs, in dollars. The board adds
    /// up what the work queued with them will cost.
    pub fn rate(mut self, dollars_per_minute: f64) -> Self {
        self.rate = Some(dollars_per_minute);
        self
    }

    /// Limit the work they can hold.
    pub fn capacity(mut self, points: u32) -> Self {
        self.capacity = Some(points);
        self
    }

    /// Say whether they can take work.
    pub fn availability(mut self, availability: Availability) -> Self {
        self.availability = availability;
        self
    }
}

/// How soon an item matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkPriority {
    /// Whenever.
    Low,
    /// Soon.
    Normal,
    /// Now.
    Urgent,
}

/// One piece of work.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkItem {
    /// Identifies it.
    pub id: SharedString,
    /// What it is.
    pub title: SharedString,
    /// The column it's in.
    pub lane: SharedString,
    /// How much work, in points.
    pub points: u32,
    /// How soon it matters.
    pub priority: WorkPriority,
    /// A short tag, such as the area it belongs to.
    pub tag: Option<SharedString>,
    /// What it's waiting on, if anything.
    pub blocked_by: Option<SharedString>,
    /// A rough time it takes, as written, such as "~12 min".
    pub estimate: Option<SharedString>,
    /// About how many minutes it takes, for costing it.
    pub minutes: Option<u32>,
    /// The marks of the apps it touches, shown small on its card.
    pub apps: Vec<isonomic_ui::assets::IconName>,
}

impl WorkItem {
    /// Create a one-point item of normal priority.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        lane: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            lane: lane.into(),
            points: 1,
            priority: WorkPriority::Normal,
            tag: None,
            blocked_by: None,
            estimate: None,
            minutes: None,
            apps: Vec::new(),
        }
    }

    /// Add the mark of an app it touches, shown small on its card.
    pub fn app(mut self, icon: isonomic_ui::assets::IconName) -> Self {
        self.apps.push(icon);
        self
    }

    /// Say roughly how long it takes, such as "~12 min".
    pub fn estimate(mut self, estimate: impl Into<SharedString>) -> Self {
        self.estimate = Some(estimate.into());
        self
    }

    /// Say about how many minutes it takes, so a column with a rate can
    /// cost it. Writes "~N min" on the card unless an estimate says otherwise.
    pub fn minutes(mut self, minutes: u32) -> Self {
        self.minutes = Some(minutes);
        if self.estimate.is_none() {
            self.estimate = Some(format!("~{minutes} min").into());
        }
        self
    }

    /// Set how much work it is.
    pub fn points(mut self, points: u32) -> Self {
        self.points = points;
        self
    }

    /// Set how soon it matters.
    pub fn priority(mut self, priority: WorkPriority) -> Self {
        self.priority = priority;
        self
    }

    /// Tag it.
    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Say what it's waiting on.
    pub fn blocked_by(mut self, reason: impl Into<SharedString>) -> Self {
        self.blocked_by = Some(reason.into());
        self
    }
}

/// The points of work a column holds.
pub fn lane_load(items: &[WorkItem], lane: &str) -> u32 {
    items
        .iter()
        .filter(|item| item.lane.as_ref() == lane)
        .map(|item| item.points)
        .sum()
}

/// What the work queued with the columns that have a rate will cost, in
/// dollars; `None` when no column has a rate.
pub fn queued_cost(lanes: &[AssigneeLane], items: &[WorkItem]) -> Option<f64> {
    let mut any = false;
    let mut total = 0.;
    for lane in lanes {
        let Some(rate) = lane.rate else { continue };
        any = true;
        total += items
            .iter()
            .filter(|item| item.lane == lane.id)
            .filter_map(|item| item.minutes)
            .map(|m| f64::from(m) * rate)
            .sum::<f64>();
    }
    any.then_some(total)
}

/// Whether handing `item` to `lane` would take it over its limit.
pub fn would_overload(lanes: &[AssigneeLane], items: &[WorkItem], item: &str, lane: &str) -> bool {
    let Some(target) = lanes.iter().find(|l| l.id.as_ref() == lane) else {
        return false;
    };
    let Some(item) = items.iter().find(|i| i.id.as_ref() == item) else {
        return false;
    };
    if item.lane == target.id {
        return false;
    }
    target
        .capacity
        .is_some_and(|capacity| lane_load(items, lane) + item.points > capacity)
}

/// A column's cards in order: most urgent first, then as given.
pub fn lane_cards<'a>(items: &'a [WorkItem], lane: &str) -> Vec<&'a WorkItem> {
    let mut cards: Vec<_> = items.iter().filter(|i| i.lane.as_ref() == lane).collect();
    cards.sort_by_key(|card| std::cmp::Reverse(card.priority));
    cards
}

/// Initials for a name: up to two letters.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

/// What's carried while a card is dragged.
#[derive(Clone)]
struct DraggedWork {
    id: SharedString,
    title: SharedString,
    /// The item's points, when the board counts them.
    points: Option<u32>,
    fill: Hsla,
    ink: Hsla,
    line: Hsla,
}

impl Render for DraggedWork {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .w(px(200.))
            .px_3()
            .py_2()
            .rounded(corner::lg(cx))
            .border_1()
            .border_color(self.line)
            .bg(self.fill)
            .text_color(self.ink)
            .text_body()
            .shadow_lg()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.title.clone()),
            )
            .children(self.points.map(|points| {
                div()
                    .text_caption()
                    .opacity(0.7)
                    .child(format!("{points} pt"))
            }))
    }
}

type AssignHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
type ItemHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type AutoHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Unassigned work beside the assignees who can take it.
#[derive(IntoElement)]
pub struct AssignmentBoard {
    id: ElementId,
    style: StyleRefinement,
    lanes: Vec<AssigneeLane>,
    items: Vec<WorkItem>,
    selected: Option<SharedString>,
    auto: Option<bool>,
    on_assign: Option<AssignHandler>,
    on_select: Option<ItemHandler>,
    on_open: Option<ItemHandler>,
    on_auto: Option<AutoHandler>,
}

impl AssignmentBoard {
    /// Create a board.
    pub fn new(id: impl Into<ElementId>, lanes: Vec<AssigneeLane>, items: Vec<WorkItem>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            lanes,
            items,
            selected: None,
            auto: None,
            on_assign: None,
            on_select: None,
            on_open: None,
            on_auto: None,
        }
    }

    /// The selected card.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Show the Auto switch, set to this. Pair it with `on_auto`.
    pub fn auto(mut self, auto: bool) -> Self {
        self.auto = Some(auto);
        self
    }

    /// Run with an item and the assignee it was handed to.
    pub fn on_assign(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_assign = Some(Rc::new(handler));
        self
    }

    /// Run when a card is picked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Run when a card is opened with a double click.
    pub fn on_open(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Run when the Auto switch is flipped, with its new setting.
    pub fn on_auto(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_auto = Some(Rc::new(handler));
        self
    }
}

impl Styled for AssignmentBoard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AssignmentBoard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let warning = theme.warning;
        let danger = Tone::Danger.color(cx);
        let success = Tone::Success.color(cx);
        let info = Tone::Info.color(cx);
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let lanes = Rc::new(self.lanes);
        let items = Rc::new(self.items);
        let cost = queued_cost(&lanes, &items);
        let open_lanes: Vec<&AssigneeLane> = lanes
            .iter()
            .filter(|l| l.kind == AssigneeKind::Unassigned)
            .collect();
        let crew: Vec<&AssigneeLane> = lanes
            .iter()
            .filter(|l| l.kind != AssigneeKind::Unassigned)
            .collect();
        let waiting: Vec<&WorkItem> = open_lanes
            .iter()
            .flat_map(|l| lane_cards(&items, &l.id))
            .collect();
        let queued: u32 = crew.iter().map(|l| lane_load(&items, &l.id)).sum();
        // Points only show once some column has a limit to count them against.
        let counts_points = lanes.iter().any(|l| l.capacity.is_some());

        let key_down = {
            let lanes = lanes.clone();
            let items = items.clone();
            let selected = self.selected.clone();
            let on_assign = self.on_assign.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = event.keystroke.key.as_str();
                if !(event.keystroke.modifiers.alt && matches!(key, "left" | "right")) {
                    return;
                }
                let Some(id) = &selected else { return };
                let Some(item) = items.iter().find(|i| &i.id == id) else {
                    return;
                };
                let at = lanes.iter().position(|l| l.id == item.lane);
                let to = match (at, key) {
                    (Some(at), "left") => at.checked_sub(1),
                    (Some(at), _) => Some(at + 1).filter(|to| *to < lanes.len()),
                    (None, _) => None,
                };
                if let (Some(to), Some(assign)) = (to, &on_assign) {
                    assign(id, &lanes[to].id, window, cx);
                    cx.stop_propagation();
                }
            }
        };

        // A card that can be picked, opened and dragged.
        let card =
            |item: &WorkItem, compact: bool, running: bool, cx: &App| {
                let is_selected = self.selected.as_ref() == Some(&item.id);
                let select = self.on_select.clone();
                let open = self.on_open.clone();
                let id = item.id.clone();
                let dragged = DraggedWork {
                    id: item.id.clone(),
                    title: item.title.clone(),
                    points: counts_points.then_some(item.points),
                    fill,
                    ink,
                    line,
                };
                let flag = match item.priority {
                    WorkPriority::Urgent => Some(("Urgent", danger)),
                    WorkPriority::Low => Some(("Low", quiet)),
                    WorkPriority::Normal => None,
                };
                let base = div()
                    .id(child_id(format!("card-{}", item.id)))
                    .cursor_grab()
                    .key_stop(cx)
                    .role(Role::ListItem)
                    .aria_label(format!(
                        "{}, {} pt{}{}",
                        item.title,
                        item.points,
                        flag.map(|(f, _)| format!(", {f}")).unwrap_or_default(),
                        item.blocked_by
                            .as_ref()
                            .map(|b| format!(", waiting on {b}"))
                            .unwrap_or_default()
                    ))
                    .aria_selected(is_selected)
                    .on_click(move |event, window, cx| {
                        // The lane around the card takes a press as a hand
                        // over, so keep this one on the card.
                        cx.stop_propagation();
                        if event.click_count() > 1 {
                            if let Some(open) = &open {
                                open(&id, window, cx);
                            }
                        } else if let Some(select) = &select {
                            select(&id, window, cx);
                        }
                    })
                    .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()));
                if compact {
                    return base
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .max_w(px(200.))
                        .h(px(26.))
                        .px_2()
                        .rounded(corner::md(cx))
                        .border_1()
                        .border_color(if is_selected { ink } else { line })
                        .map(|this| {
                            if running {
                                this.bg(info.opacity(0.1))
                                    .text_color(info)
                                    .press_tint_on(info.opacity(0.1), cx)
                            } else {
                                this.bg(fill).press_tint_on(fill, cx)
                            }
                        })
                        .child(if running {
                            Icon::new(IconName::LoaderCircle)
                                .xsmall()
                                .into_any_element()
                        } else {
                            Icon::new(IconName::Asterisk)
                                .xsmall()
                                .text_color(quiet)
                                .into_any_element()
                        })
                        .child(div().min_w_0().truncate().child(item.title.clone()))
                        .into_any_element();
                }
                base.flex()
                    .flex_col()
                    .gap_1()
                    .py_2()
                    .pl_1p5()
                    .pr_2p5()
                    .rounded(radius)
                    .border_1()
                    .border_color(if is_selected { ink } else { fill })
                    .bg(if is_selected { chip } else { fill })
                    .shadow(resting_shadow(cx))
                    .press_tint_on(if is_selected { chip } else { fill }, cx)
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Icon::new(isonomic_ui::assets::IconName::Draggable)
                                    .xsmall()
                                    .flex_none()
                                    .text_color(quiet),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_body_large()
                                    .line_height(relative(1.35))
                                    .when(item.blocked_by.is_some(), |this| this.text_color(quiet))
                                    .child(item.title.clone()),
                            ),
                    )
                    .child(
                        h_flex()
                            .pl(px(16.))
                            .gap_1p5()
                            .text_caption()
                            .text_color(quiet)
                            .children(flag.map(|(flag, color)| {
                                div().text_color(color).font_medium().child(flag)
                            }))
                            .children(item.tag.clone().map(|tag| {
                                div().px_1().rounded(corner::sm(cx)).bg(chip).child(tag)
                            }))
                            .children(
                                item.apps.iter().map(|icon| {
                                    Icon::new(*icon).xsmall().flex_none().text_color(ink)
                                }),
                            )
                            .children(item.estimate.clone())
                            .child(div().flex_1())
                            .when(counts_points, |this| {
                                this.child(format!("{} pt", item.points))
                            }),
                    )
                    .children(item.blocked_by.clone().map(|reason| {
                        h_flex()
                            .pl(px(16.))
                            .gap_1()
                            .text_caption()
                            .text_color(warning)
                            .child(Icon::new(IconName::Ban).xsmall())
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .child(format!("Waiting on {reason}")),
                            )
                    }))
                    .into_any_element()
            };

        // The unassigned column, which also takes work back.
        let open_id = open_lanes.first().map(|l| l.id.clone());
        let unassigned = {
            let assign = self.on_assign.clone();
            let drop_lane = open_id;
            v_flex()
                .id(child_id("unassigned".into()))
                .w(px(240.))
                .flex_none()
                .gap_1p5()
                .p_1p5()
                .rounded(radius_lg)
                .bg(chip)
                .border_1()
                .border_color(chip)
                .role(Role::Group)
                .aria_label(format!("Unassigned, {} cards", waiting.len()))
                .drag_over::<DraggedWork>(move |style, _, _, _| style.border_color(quiet))
                .on_drop(move |dragged: &DraggedWork, window, cx| {
                    if let (Some(assign), Some(lane)) = (&assign, &drop_lane) {
                        assign(&dragged.id, lane, window, cx);
                    }
                })
                .child(
                    h_flex()
                        .gap_2()
                        .px_1p5()
                        .pt_1()
                        .pb_0p5()
                        .text_color(quiet)
                        .child("Unassigned")
                        .child(
                            div()
                                .px_1p5()
                                .rounded(corner::sm(cx))
                                .bg(fill)
                                .text_caption()
                                .text_color(ink)
                                .child(waiting.len().to_string()),
                        ),
                )
                .children(waiting.iter().map(|item| card(item, false, false, cx)))
                .when(waiting.is_empty(), |this| {
                    this.child(
                        div()
                            .py_4()
                            .text_caption()
                            .text_color(quiet)
                            .text_center()
                            .child("Everything is handed out"),
                    )
                })
        };

        // One row per assignee.
        let rows = crew.iter().map(|lane| {
            let held = lane_cards(&items, &lane.id);
            let load = lane_load(&items, &lane.id);
            let away = matches!(lane.availability, Availability::Away(_));
            let busy = matches!(lane.availability, Availability::Busy(_));
            let (status, status_color): (String, Hsla) = match &lane.availability {
                Availability::Free => ("Free".into(), success),
                Availability::Busy(what) => (format!("Busy \u{b7} {what}"), quiet),
                Availability::Away(why) => (format!("Away \u{b7} {why}"), quiet),
            };
            let hover_lanes = lanes.clone();
            let hover_items = items.clone();
            let hover_lane = lane.id.clone();
            let assign = self.on_assign.clone();
            let drop_lane = lane.id.clone();
            let press_assign = self.on_assign.clone();
            let press_lane = lane.id.clone();
            let picked = self
                .selected
                .clone()
                .filter(|id| items.iter().any(|i| &i.id == id && i.lane != lane.id));
            let picked_item = picked
                .as_ref()
                .and_then(|id| items.iter().find(|i| &i.id == id));
            let preview = picked_item.map(|item| {
                let over = would_overload(&lanes, &items, &item.id, &lane.id);
                (over, item.points)
            });
            let mark: SharedString = match lane.kind {
                AssigneeKind::Person => initials(&lane.name).into(),
                _ => SharedString::default(),
            };
            v_flex()
                .id(child_id(format!("lane-{}", lane.id)))
                .gap_1p5()
                .p_2p5()
                .rounded(radius_lg)
                .border_1()
                .border_color(fill)
                .cursor_pointer()
                .press_tint(cx)
                .key_stop_inside(cx)
                .role(Role::Button)
                .aria_label(format!(
                    "{}, {status}, {} cards{}",
                    lane.name,
                    held.len(),
                    match picked_item {
                        Some(item) => format!(". Press to hand over {}", item.title),
                        None => String::new(),
                    }
                ))
                .on_click(move |_, window, cx| {
                    if let (Some(assign), Some(id)) = (&press_assign, &picked) {
                        assign(id, &press_lane, window, cx);
                    }
                })
                .drag_over::<DraggedWork>(move |style, dragged, _, _| {
                    if would_overload(&hover_lanes, &hover_items, &dragged.id, &hover_lane) {
                        style.border_color(danger).bg(danger.opacity(0.06))
                    } else {
                        style.border_color(info.opacity(0.4)).bg(info.opacity(0.06))
                    }
                })
                .on_drop(move |dragged: &DraggedWork, window, cx| {
                    if let Some(assign) = &assign {
                        assign(&dragged.id, &drop_lane, window, cx);
                    }
                })
                .child(
                    h_flex()
                        .items_start()
                        .gap_2p5()
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(28.))
                                .rounded(corner::md(cx))
                                .border_1()
                                .border_color(line)
                                .text_caption()
                                .font_medium()
                                .map(|this| {
                                    if mark.is_empty() {
                                        this.child(Icon::new(IconName::Bot).small().text_color(ink))
                                    } else {
                                        this.child(mark.clone())
                                    }
                                }),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .when(away, |this| this.text_color(quiet))
                                        .child(lane.name.clone()),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .text_caption()
                                        .text_color(quiet)
                                        .children(
                                            lane.detail
                                                .clone()
                                                .map(|d| div().min_w_0().truncate().child(d)),
                                        )
                                        .children(lane.capacity.map(|cap| {
                                            div().flex_none().child(format!("{load} of {cap} pt"))
                                        })),
                                ),
                        )
                        .map(|this| match preview {
                            Some((over, points)) => this.child(
                                h_flex()
                                    .flex_none()
                                    .gap_1()
                                    .px_1p5()
                                    .rounded(corner::sm(cx))
                                    .border_1()
                                    .border_color(if over { danger } else { line })
                                    .text_caption()
                                    .text_color(if over { danger } else { info })
                                    .child(if over {
                                        "Over the limit".to_string()
                                    } else if counts_points {
                                        format!("+{points} pt")
                                    } else {
                                        "Hand over".to_string()
                                    }),
                            ),
                            None => this.child(
                                div()
                                    .flex_none()
                                    .max_w(px(180.))
                                    .truncate()
                                    .px_1p5()
                                    .rounded(corner::sm(cx))
                                    .bg(if busy || away {
                                        chip
                                    } else {
                                        success.opacity(0.12)
                                    })
                                    .text_caption()
                                    .text_color(status_color)
                                    .child(status.clone()),
                            ),
                        }),
                )
                .when(!held.is_empty(), |this| {
                    this.child(
                        h_flex().pl(px(38.)).flex_wrap().gap_1p5().children(
                            held.iter()
                                .enumerate()
                                .map(|(ix, item)| card(item, true, ix == 0 && busy, cx)),
                        ),
                    )
                })
        });

        let auto = self.auto.map(|on| {
            let on_auto = self.on_auto.clone();
            h_flex().gap_2().text_color(quiet).child("Auto").child(
                Switch::new(child_id("auto".into()))
                    .checked(on)
                    .accessibility_label("Hand work out automatically")
                    .on_click(move |checked, window, cx| {
                        if let Some(handler) = &on_auto {
                            handler(*checked, window, cx);
                        }
                    }),
            )
        });

        v_flex()
            .id(self.id.clone())
            .on_key_down(key_down)
            .role(Role::Group)
            .aria_label(format!("Assignment board, {} assignees", crew.len()))
            .w_full()
            .max_w(px(780.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .child(
                h_flex()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(line)
                    .child(
                        Icon::new(isonomic_ui::assets::IconName::Sparkles)
                            .small()
                            .text_color(ink),
                    )
                    .child(div().font_medium().child("Delegate"))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_color(quiet)
                            .child("Drag a task onto an assignee"),
                    )
                    .children(auto),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap_3()
                    .p_3()
                    .child(unassigned)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                h_flex()
                                    .px_2p5()
                                    .pt_1()
                                    .text_color(quiet)
                                    .child(div().flex_1().child("Assignees"))
                                    .when(counts_points, |this| {
                                        this.child(format!("{queued} pt held"))
                                    })
                                    .children(
                                        cost.map(|cost| {
                                            div().child(format!("${cost:.2} in queues"))
                                        }),
                                    ),
                            )
                            .children(rows),
                    ),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> (Vec<AssigneeLane>, Vec<WorkItem>) {
        (
            vec![
                AssigneeLane::new("open", "Not picked up", AssigneeKind::Unassigned),
                AssigneeLane::new("bot", "Reconciler", AssigneeKind::Agent).capacity(5),
                AssigneeLane::new("ana", "Ana Ruiz", AssigneeKind::Person).capacity(3),
            ],
            vec![
                WorkItem::new("a", "Match card payouts", "bot").points(3),
                WorkItem::new("b", "Chase a refund", "open").points(2),
                WorkItem::new("c", "Approve a write-off", "ana")
                    .points(2)
                    .priority(WorkPriority::Urgent),
                WorkItem::new("d", "File receipts", "ana"),
            ],
        )
    }

    #[test]
    fn queued_cost_adds_up_the_columns_with_a_rate() {
        let lanes = vec![
            AssigneeLane::new("a", "A", AssigneeKind::Agent).rate(0.5),
            AssigneeLane::new("p", "P", AssigneeKind::Person),
        ];
        let items = vec![
            WorkItem::new("1", "One", "a").minutes(4),
            WorkItem::new("2", "Two", "a"),
            WorkItem::new("3", "Three", "p").minutes(10),
        ];
        assert_eq!(queued_cost(&lanes, &items), Some(2.));
        assert_eq!(queued_cost(&lanes[1..], &items), None);
        assert_eq!(items[0].estimate.as_deref(), Some("~4 min"));
    }

    #[test]
    fn load_counts_points_in_a_column() {
        let (_, items) = board();
        assert_eq!(lane_load(&items, "ana"), 3);
        assert_eq!(lane_load(&items, "open"), 2);
    }

    #[test]
    fn handing_over_warns_only_past_the_limit() {
        let (lanes, items) = board();
        assert!(!would_overload(&lanes, &items, "b", "bot"));
        assert!(would_overload(&lanes, &items, "b", "ana"));
        assert!(!would_overload(&lanes, &items, "c", "ana"));
        assert!(!would_overload(&lanes, &items, "a", "open"));
    }

    #[test]
    fn urgent_cards_lead() {
        let (_, items) = board();
        let ids: Vec<_> = lane_cards(&items, "ana")
            .iter()
            .map(|i| i.id.to_string())
            .collect();
        assert_eq!(ids, ["c", "d"]);
    }

    #[test]
    fn initials_take_two_letters() {
        assert_eq!(initials("Ana Ruiz"), "AR");
        assert_eq!(initials("Priya"), "P");
    }
}
