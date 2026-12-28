// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Task board: a sprint's tasks in one column per status, moved by dragging.
//!
//! The bar names where the board lives, counts what is shown and holds a
//! search field, a filter menu (labels, priority, assignee) and a compact
//! switch that folds each card to its title. Each column has the status, a
//! count and, on hover, a button that adds an untitled task at its foot.
//! A card shows its priority, title, key and dates, labels, status, how soon
//! it is due, subtasks done, a linked change and who has it. Clicking a card
//! slides in a panel from the right where the title, status, priority,
//! labels and assignee are edited in place, or the task is deleted.
//!
//! Keyboard: every card is a Tab stop; Enter opens it, Alt+Left and
//! Alt+Right move it to the column before or after, and Escape closes the
//! panel. Every state is said in the card's name, not only drawn.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{Presence, TestSupportExt as _};
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::input::{Input, InputEvent, InputState};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::component::progress::ProgressCircle;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, ThemeStyled as _, avatar::Avatar, h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, AppContext as _, BoxShadow, Context, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, canvas, div, hsla, prelude::FluentBuilder as _, px,
};

use crate::common::{ease, ease_out, over};

/// The panel's width when there is room for it.
const PANEL_W: f32 = 360.;
/// Below this width the bar folds its tools to icons.
const NARROW: f32 = 600.;

/// A column of the board.
#[derive(Debug, Clone)]
pub struct BoardStatus {
    id: SharedString,
    name: SharedString,
    icon: AssetIcon,
}

impl BoardStatus {
    /// A status with its name and the icon drawn beside it.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        icon: AssetIcon,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon,
        }
    }

    /// The status id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// How much a task matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub enum TaskPriority {
    /// Not set.
    #[default]
    None,
    /// Low.
    Low,
    /// Medium.
    Medium,
    /// High.
    High,
    /// Drop everything.
    Urgent,
}

impl TaskPriority {
    /// Every priority, most pressing first, as the panel lists them.
    pub const ALL: [TaskPriority; 5] = [
        TaskPriority::Urgent,
        TaskPriority::High,
        TaskPriority::Medium,
        TaskPriority::Low,
        TaskPriority::None,
    ];

    /// The priority in words.
    pub fn word(self) -> &'static str {
        match self {
            TaskPriority::None => "No priority",
            TaskPriority::Low => "Low",
            TaskPriority::Medium => "Medium",
            TaskPriority::High => "High",
            TaskPriority::Urgent => "Urgent",
        }
    }

    /// How many of the three bars are lit.
    fn bars(self) -> usize {
        match self {
            TaskPriority::None => 0,
            TaskPriority::Low => 1,
            TaskPriority::Medium => 2,
            TaskPriority::High | TaskPriority::Urgent => 3,
        }
    }
}

/// A label a task can carry.
#[derive(Debug, Clone)]
pub struct BoardLabel {
    id: SharedString,
    name: SharedString,
    color: Hsla,
}

impl BoardLabel {
    /// A label with its swatch color.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>, color: Hsla) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color,
        }
    }
}

/// Someone a task can be given to.
#[derive(Debug, Clone)]
pub struct BoardPerson {
    id: SharedString,
    name: SharedString,
}

impl BoardPerson {
    /// A person, drawn as an avatar with their initials.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// How pressing a due date is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueTone {
    /// Not soon: drawn quietly.
    Later,
    /// Due within a few days.
    Soon,
    /// Past due.
    Late,
}

/// One task on the board.
#[derive(Debug, Clone)]
pub struct BoardTask {
    id: SharedString,
    key: SharedString,
    title: SharedString,
    status: SharedString,
    priority: TaskPriority,
    labels: Vec<SharedString>,
    assignee: Option<SharedString>,
    estimate: Option<SharedString>,
    created: Option<SharedString>,
    due: Option<(SharedString, DueTone)>,
    subtasks: Option<(u32, u32)>,
    change: Option<SharedString>,
}

impl BoardTask {
    /// A task with its id, its short key ("NW-214"), title and status.
    pub fn new(
        id: impl Into<SharedString>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        status: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            title: title.into(),
            status: status.into(),
            priority: TaskPriority::None,
            labels: Vec::new(),
            assignee: None,
            estimate: None,
            created: None,
            due: None,
            subtasks: None,
            change: None,
        }
    }

    /// How much it matters.
    pub fn priority(mut self, priority: TaskPriority) -> Self {
        self.priority = priority;
        self
    }

    /// The labels it carries, by label id.
    pub fn labels(mut self, labels: &[&str]) -> Self {
        self.labels = labels
            .iter()
            .map(|l| SharedString::from(l.to_string()))
            .collect();
        self
    }

    /// Who has it, by person id.
    pub fn assignee(mut self, person: impl Into<SharedString>) -> Self {
        self.assignee = Some(person.into());
        self
    }

    /// Its size, such as "M".
    pub fn estimate(mut self, estimate: impl Into<SharedString>) -> Self {
        self.estimate = Some(estimate.into());
        self
    }

    /// When it was made, such as "Oct 2".
    pub fn created(mut self, created: impl Into<SharedString>) -> Self {
        self.created = Some(created.into());
        self
    }

    /// When it is due, such as "2d", and how pressing that is.
    pub fn due(mut self, due: impl Into<SharedString>, tone: DueTone) -> Self {
        self.due = Some((due.into(), tone));
        self
    }

    /// Subtasks done out of all of them.
    pub fn subtasks(mut self, done: u32, total: u32) -> Self {
        self.subtasks = Some((done.min(total), total));
        self
    }

    /// A linked change, such as "#412".
    pub fn change(mut self, change: impl Into<SharedString>) -> Self {
        self.change = Some(change.into());
        self
    }

    /// The task id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// The short key.
    pub fn key(&self) -> &SharedString {
        &self.key
    }

    /// The title; empty when it has none yet.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// The status id it sits in.
    pub fn status(&self) -> &SharedString {
        &self.status
    }

    /// Its priority.
    pub fn current_priority(&self) -> TaskPriority {
        self.priority
    }

    /// Its label ids.
    pub fn label_ids(&self) -> &[SharedString] {
        &self.labels
    }

    /// Who has it, if anyone.
    pub fn assigned(&self) -> Option<&SharedString> {
        self.assignee.as_ref()
    }
}

/// What the board shows of its tasks, besides the search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardFilter {
    /// Show tasks with any of these labels.
    pub labels: BTreeSet<SharedString>,
    /// Show tasks with any of these priorities.
    pub priorities: BTreeSet<TaskPriority>,
    /// Show tasks given to any of these people.
    pub people: BTreeSet<SharedString>,
}

impl BoardFilter {
    /// How many choices are on.
    pub fn count(&self) -> usize {
        self.labels.len() + self.priorities.len() + self.people.len()
    }
}

/// What the board tells its owner. The board has already made the change.
#[derive(Debug, Clone, PartialEq)]
pub enum TaskBoardEvent {
    /// A task moved to a status.
    Moved {
        /// The task.
        task: SharedString,
        /// Where it went.
        status: SharedString,
    },
    /// A task's title, priority, labels or assignee changed.
    Edited(SharedString),
    /// An untitled task was added.
    Added(SharedString),
    /// A task was deleted.
    Deleted(SharedString),
}

/// "NW-214 · Estimate M · Created Oct 2".
pub fn meta_line(task: &BoardTask) -> String {
    let mut parts = vec![task.key.to_string()];
    if let Some(estimate) = &task.estimate {
        parts.push(format!("Estimate {estimate}"));
    }
    if let Some(created) = &task.created {
        parts.push(format!("Created {created}"));
    }
    parts.join(" · ")
}

/// Whether a task passes the search and the filter.
pub fn shows(task: &BoardTask, query: &str, filter: &BoardFilter) -> bool {
    let query = query.trim().to_lowercase();
    if !query.is_empty()
        && !task.title.to_lowercase().contains(&query)
        && !task.key.to_lowercase().contains(&query)
    {
        return false;
    }
    if !filter.labels.is_empty() && !task.labels.iter().any(|l| filter.labels.contains(l)) {
        return false;
    }
    if !filter.priorities.is_empty() && !filter.priorities.contains(&task.priority) {
        return false;
    }
    if !filter.people.is_empty()
        && !task
            .assignee
            .as_ref()
            .is_some_and(|p| filter.people.contains(p))
    {
        return false;
    }
    true
}

/// The key after the highest one on the board: "NW-230" after "NW-229".
pub fn next_key(tasks: &[BoardTask], prefix: &str) -> String {
    let top = tasks
        .iter()
        .filter_map(|t| {
            t.key
                .strip_prefix(prefix)?
                .strip_prefix('-')?
                .parse::<u32>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    format!("{prefix}-{}", top + 1)
}

/// Move a task to `status`, at the end of that column.
pub fn move_to(tasks: &mut Vec<BoardTask>, id: &str, status: &SharedString) -> bool {
    let Some(from) = tasks.iter().position(|t| t.id.as_ref() == id) else {
        return false;
    };
    if &tasks[from].status == status {
        return false;
    }
    let mut task = tasks.remove(from);
    task.status = status.clone();
    let at = tasks
        .iter()
        .rposition(|t| &t.status == status)
        .map_or(tasks.len(), |i| i + 1);
    tasks.insert(at, task);
    true
}

/// What a screen reader hears for a card.
pub fn spoken_card(
    task: &BoardTask,
    status: &str,
    labels: &[BoardLabel],
    people: &[BoardPerson],
) -> String {
    let title = if task.title.is_empty() {
        "Untitled".to_string()
    } else {
        task.title.to_string()
    };
    let mut out = vec![format!("{} {title}", task.key), status.to_string()];
    if task.priority != TaskPriority::None {
        out.push(format!("{} priority", task.priority.word()));
    }
    let names: Vec<&str> = task
        .labels
        .iter()
        .filter_map(|id| labels.iter().find(|l| &l.id == id).map(|l| l.name.as_ref()))
        .collect();
    if !names.is_empty() {
        out.push(names.join(", "));
    }
    if let Some((due, tone)) = &task.due {
        out.push(match tone {
            DueTone::Late => format!("overdue by {due}"),
            _ => format!("due in {due}"),
        });
    }
    if let Some((done, total)) = task.subtasks {
        out.push(format!("{done} of {total} subtasks done"));
    }
    if let Some(change) = &task.change {
        out.push(format!("change {change}"));
    }
    if let Some(person) = task
        .assignee
        .as_ref()
        .and_then(|id| people.iter().find(|p| &p.id == id))
    {
        out.push(format!("assigned to {}", person.name));
    }
    out.join(", ")
}

/// Where focus goes from the card at `col`, `row` of `layout` for an arrow,
/// Home or End key: up and down within the column, left and right to the
/// nearest column with cards, at the same height or the last card.
pub fn step_card(
    layout: &[Vec<SharedString>],
    col: usize,
    row: usize,
    key: &str,
) -> Option<(usize, usize)> {
    let here = layout.get(col)?;
    let last = here.len().checked_sub(1)?;
    match key {
        "up" => Some((col, row.saturating_sub(1))),
        "down" => Some((col, (row + 1).min(last))),
        "home" => Some((col, 0)),
        "end" => Some((col, last)),
        "left" | "right" => {
            let mut at = col;
            loop {
                at = if key == "left" {
                    at.checked_sub(1)?
                } else {
                    at + 1
                };
                let cards = layout.get(at)?;
                if let Some(end) = cards.len().checked_sub(1) {
                    return Some((at, row.min(end)));
                }
            }
        }
        _ => None,
    }
}

/// Carried while a card is dragged.
#[derive(Clone)]
struct DraggedTask {
    id: SharedString,
    title: SharedString,
    key: SharedString,
    fill: Hsla,
    ink: Hsla,
    shadow: Vec<BoxShadow>,
}

impl Render for DraggedTask {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w(px(256.))
            .px(px(14.))
            .py(px(10.))
            .gap(px(2.))
            .rounded(corner::container(cx))
            .bg(self.fill)
            .shadow(self.shadow.clone())
            .text_body()
            .text_color(self.ink)
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .opacity(0.6)
                    .child(self.key.clone()),
            )
    }
}

/// A kanban board of tasks by status.
pub struct TaskBoard {
    id: SharedString,
    path: Vec<SharedString>,
    starred: bool,
    prefix: SharedString,
    statuses: Vec<BoardStatus>,
    labels: Vec<BoardLabel>,
    people: Vec<BoardPerson>,
    tasks: Vec<BoardTask>,
    compact: bool,
    filter: BoardFilter,
    search: Entity<InputState>,
    open: Option<SharedString>,
    title_field: Option<Entity<InputState>>,
    dragging: Option<SharedString>,
    cards: HashMap<SharedString, FocusHandle>,
    /// The cards on screen, column by column, for the arrow keys.
    layout: Vec<Vec<SharedString>>,
    focus: FocusHandle,
    width: Rc<Cell<f32>>,
    _search: Subscription,
    _title: Option<Subscription>,
}

impl EventEmitter<TaskBoardEvent> for TaskBoard {}

impl Focusable for TaskBoard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TaskBoard {
    /// An empty board; `id` keeps its parts apart from another board's.
    pub fn new(id: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let sub = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            id: id.into(),
            path: Vec::new(),
            starred: false,
            prefix: "T".into(),
            statuses: Vec::new(),
            labels: Vec::new(),
            people: Vec::new(),
            tasks: Vec::new(),
            compact: false,
            filter: BoardFilter::default(),
            search,
            open: None,
            title_field: None,
            dragging: None,
            cards: HashMap::new(),
            layout: Vec::new(),
            focus: cx.focus_handle(),
            width: Rc::new(Cell::new(0.)),
            _search: sub,
            _title: None,
        }
    }

    /// Where the board lives, outermost first; the last part is its name.
    pub fn path(mut self, path: &[&str]) -> Self {
        self.path = path
            .iter()
            .map(|p| SharedString::from(p.to_string()))
            .collect();
        self
    }

    /// Whether the board is starred.
    pub fn starred(mut self, starred: bool) -> Self {
        self.starred = starred;
        self
    }

    /// The key prefix for new tasks, such as "NW".
    pub fn prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// The columns, in order.
    pub fn statuses(mut self, statuses: Vec<BoardStatus>) -> Self {
        self.statuses = statuses;
        self
    }

    /// The labels tasks can carry.
    pub fn labels(mut self, labels: Vec<BoardLabel>) -> Self {
        self.labels = labels;
        self
    }

    /// The people tasks can be given to.
    pub fn people(mut self, people: Vec<BoardPerson>) -> Self {
        self.people = people;
        self
    }

    /// The tasks, in column order.
    pub fn tasks(mut self, tasks: Vec<BoardTask>) -> Self {
        self.tasks = tasks;
        self
    }

    /// Fold every card to its title.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Replace the tasks.
    pub fn set_tasks(&mut self, tasks: Vec<BoardTask>, cx: &mut Context<Self>) {
        self.tasks = tasks;
        if let Some(open) = &self.open
            && !self.tasks.iter().any(|t| &t.id == open)
        {
            self.open = None;
        }
        cx.notify();
    }

    /// Show only tasks that pass this filter.
    pub fn set_filter(&mut self, filter: BoardFilter, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }

    /// Fold or unfold the cards.
    pub fn set_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        self.compact = compact;
        cx.notify();
    }

    /// The tasks as they stand.
    pub fn all_tasks(&self) -> &[BoardTask] {
        &self.tasks
    }

    /// The task open in the panel, if any.
    pub fn opened(&self) -> Option<&SharedString> {
        self.open.as_ref()
    }

    /// Whether the cards are folded.
    pub fn is_compact(&self) -> bool {
        self.compact
    }

    /// The filter in force.
    pub fn filter(&self) -> &BoardFilter {
        &self.filter
    }

    /// The tasks that pass the search and the filter.
    pub fn shown_count(&self, cx: &App) -> usize {
        let query = self.search.read(cx).value();
        self.tasks
            .iter()
            .filter(|t| shows(t, &query, &self.filter))
            .count()
    }

    /// Open a task in the panel, or close it with `None`.
    pub fn open_task(
        &mut self,
        id: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open = id.clone();
        self.title_field = None;
        self._title = None;
        if let Some(task) = id.and_then(|id| self.tasks.iter().find(|t| t.id == id)) {
            let title = task.title.clone();
            let field = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder("Untitled");
                state.set_value(title, window, cx);
                state
            });
            self._title = Some(cx.subscribe(&field, |this, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value: SharedString = field.read(cx).value();
                    if let Some(id) = this.open.clone() {
                        this.edit(&id, cx, |t| t.title = value.clone());
                    }
                }
            }));
            self.title_field = Some(field);
        }
        cx.notify();
    }

    fn edit(
        &mut self,
        id: &SharedString,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut BoardTask),
    ) {
        if let Some(task) = self.tasks.iter_mut().find(|t| &t.id == id) {
            change(task);
            cx.emit(TaskBoardEvent::Edited(id.clone()));
            cx.notify();
        }
    }

    fn move_task(&mut self, id: &SharedString, status: &SharedString, cx: &mut Context<Self>) {
        if move_to(&mut self.tasks, id, status) {
            cx.emit(TaskBoardEvent::Moved {
                task: id.clone(),
                status: status.clone(),
            });
        }
        self.dragging = None;
        cx.notify();
    }

    /// Move a task one column over, `step` columns along.
    fn shift(&mut self, id: &SharedString, step: isize, cx: &mut Context<Self>) {
        let Some(task) = self.tasks.iter().find(|t| &t.id == id) else {
            return;
        };
        let Some(at) = self.statuses.iter().position(|s| s.id == task.status) else {
            return;
        };
        let to = at as isize + step;
        if to < 0 || to as usize >= self.statuses.len() {
            return;
        }
        let status = self.statuses[to as usize].id.clone();
        self.move_task(id, &status, cx);
    }

    fn add_task(&mut self, status: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let key = next_key(&self.tasks, &self.prefix);
        let id: SharedString = format!("new-{key}").into();
        let at = self
            .tasks
            .iter()
            .rposition(|t| t.status == status)
            .map_or(self.tasks.len(), |i| i + 1);
        self.tasks.insert(
            at,
            BoardTask::new(id.clone(), key, "", status).created("Today"),
        );
        cx.emit(TaskBoardEvent::Added(id.clone()));
        self.open_task(Some(id), window, cx);
        if let Some(field) = &self.title_field {
            field.update(cx, |f, cx| f.focus(window, cx));
        }
    }

    fn delete(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.tasks.retain(|t| &t.id != id);
        self.cards.remove(id);
        if self.open.as_ref() == Some(id) {
            self.open = None;
            self.title_field = None;
            self._title = None;
        }
        cx.emit(TaskBoardEvent::Deleted(id.clone()));
        cx.notify();
    }

    fn card_focus(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.cards
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("tb-{}-{part}", self.id).into())
    }

    fn status_name(&self, id: &SharedString) -> SharedString {
        self.statuses
            .iter()
            .find(|s| &s.id == id)
            .map_or_else(|| id.clone(), |s| s.name.clone())
    }

    /// The card's fill: opaque, so the shadow under it does not show through.
    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(hsla(0., 0., 1., 0.045))
        } else {
            theme.background
        }
    }

    fn card_shadow(hover: f32, cx: &App) -> Vec<BoxShadow> {
        look::mix_shadows(
            &look::surface::resting(cx),
            &look::surface::resting_hover(cx),
            hover,
        )
    }

    fn render_bar(&self, shown: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let last = self.path.len().saturating_sub(1);
        let entity = cx.entity().downgrade();
        let labels = self.labels.clone();
        let people = self.people.clone();
        let count = self.filter.count();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let mut crumbs = h_flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .gap(px(6.))
            .text_size(px(10.5))
            .line_height(px(16.));
        for (ix, part) in self.path.iter().enumerate() {
            if ix > 0 {
                crumbs = crumbs.child(
                    div()
                        .flex_none()
                        .text_color(look::ink::faint(cx))
                        .child("/"),
                );
            }
            crumbs = crumbs.child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(ix == last, |d| {
                        d.min_w(px(48.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                    })
                    .when(ix != last, |d| {
                        d.min_w(px(36.)).text_color(look::ink::muted(cx))
                    })
                    .child(part.clone()),
            );
        }
        h_flex()
            .h(px(40.))
            .flex_none()
            .px(px(12.))
            .gap(px(8.))
            .child(
                crumbs.child(
                    Button::new(self.key("star"))
                        .ghost()
                        .small()
                        .icon(Icon::new(if self.starred {
                            AssetIcon::StarFilled
                        } else {
                            AssetIcon::Star
                        }))
                        .when(self.starred, |b| b.text_color(theme.warning))
                        .toggled(self.starred)
                        .accessibility_label(if self.starred {
                            "Starred"
                        } else {
                            "Star board"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.starred = !this.starred;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div()
                    .id(self.key("count"))
                    .when(narrow, |d| d.hidden())
                    .role(Role::Status)
                    .aria_label(format!("{shown} tasks shown"))
                    .flex_none()
                    .text_size(px(9.5))
                    .line_height(px(20.))
                    .text_color(look::ink::faint(cx))
                    .child(format!("{shown} task{}", if shown == 1 { "" } else { "s" })),
            )
            .child(
                div()
                    .w(px(if narrow { 110. } else { 128. }))
                    .flex_shrink_1()
                    .min_w(px(96.))
                    .child(
                        Input::new(&self.search)
                            .xsmall()
                            .prefix(
                                Icon::new(AssetIcon::Search)
                                    .size(px(12.))
                                    .text_color(look::ink::icon(cx)),
                            )
                            .cleanable(true),
                    ),
            )
            .child(
                Button::new(self.key("filter"))
                    .ghost()
                    .small()
                    .icon(Icon::new(AssetIcon::Filter))
                    .when(!narrow, |b| {
                        b.label(if count > 0 {
                            format!("Filter · {count}")
                        } else {
                            "Filter".into()
                        })
                    })
                    .accessibility_label(if count > 0 {
                        format!("Filter, {count} on")
                    } else {
                        "Filter".into()
                    })
                    .dropdown_menu(move |mut menu, _, cx| {
                        let Some(board) = entity.upgrade() else {
                            return menu;
                        };
                        let filter = board.read(cx).filter.clone();
                        menu = menu.label("Labels");
                        for label in &labels {
                            let id = label.id.clone();
                            let board = board.downgrade();
                            menu = menu.item(
                                PopupMenuItem::new(label.name.clone())
                                    .checked(filter.labels.contains(&label.id))
                                    .on_click(move |_, _, cx| {
                                        _ = board.update(cx, |this, cx| {
                                            if !this.filter.labels.remove(&id) {
                                                this.filter.labels.insert(id.clone());
                                            }
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu = menu.separator().label("Priority");
                        for priority in TaskPriority::ALL {
                            let board = board.downgrade();
                            menu = menu.item(
                                PopupMenuItem::new(priority.word())
                                    .checked(filter.priorities.contains(&priority))
                                    .on_click(move |_, _, cx| {
                                        _ = board.update(cx, |this, cx| {
                                            if !this.filter.priorities.remove(&priority) {
                                                this.filter.priorities.insert(priority);
                                            }
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu = menu.separator().label("Assignee");
                        for person in &people {
                            let id = person.id.clone();
                            let board = board.downgrade();
                            menu = menu.item(
                                PopupMenuItem::new(person.name.clone())
                                    .checked(filter.people.contains(&person.id))
                                    .on_click(move |_, _, cx| {
                                        _ = board.update(cx, |this, cx| {
                                            if !this.filter.people.remove(&id) {
                                                this.filter.people.insert(id.clone());
                                            }
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        if filter.count() > 0 {
                            let board = board.downgrade();
                            menu = menu.separator().item(
                                PopupMenuItem::new("Clear filters").on_click(move |_, _, cx| {
                                    _ = board.update(cx, |this, cx| {
                                        this.filter = BoardFilter::default();
                                        cx.notify();
                                    });
                                }),
                            );
                        }
                        menu
                    }),
            )
            .child(
                Button::new(self.key("compact"))
                    .ghost()
                    .small()
                    .icon(Icon::new(AssetIcon::RowCollapse))
                    .when(!narrow, |b| b.label("Compact"))
                    .accessibility_label("Compact")
                    .toggled(self.compact)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.compact = !this.compact;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn render_priority(&self, priority: TaskPriority, cx: &App) -> AnyElement {
        let theme = cx.theme();
        if priority == TaskPriority::Urgent {
            return Icon::new(AssetIcon::WarningSquareFilled)
                .size(px(11.))
                .text_color(theme.danger)
                .into_any_element();
        }
        let on = match priority {
            TaskPriority::High => theme.danger,
            TaskPriority::Medium => theme.warning,
            _ => theme.info,
        };
        let lit = priority.bars();
        h_flex()
            .size(px(11.))
            .items_end()
            .justify_center()
            .gap(px(1.))
            .pb(px(1.))
            .children((0..3).map(|i| {
                div()
                    .w(px(2.))
                    .h(px(3. + 2.5 * i as f32))
                    .rounded(corner::hair(cx))
                    .bg(if i < lit { on } else { look::ink::hairline(cx) })
            }))
            .into_any_element()
    }

    fn render_card(
        &mut self,
        task: &BoardTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let handle = self.card_focus(&task.id, cx);
        let focused = handle.is_focused(window);
        let id = task.id.clone();
        let card_key = self.key(format!("card-{id}"));
        let (hover, on_hover) = look::tracked_hover(card_key.clone(), true, window, cx);
        let status = self.status_name(&task.status);
        let status_icon = self
            .statuses
            .iter()
            .find(|s| s.id == task.status)
            .map(|s| s.icon);
        let dragged = DraggedTask {
            id: id.clone(),
            title: if task.title.is_empty() {
                "Untitled".into()
            } else {
                task.title.clone()
            },
            key: task.key.clone(),
            fill: Self::card_fill(cx),
            ink: look::ink::strong(cx),
            shadow: look::surface::floating(cx),
        };
        let entity = cx.entity().downgrade();
        let drop_entity = entity.clone();
        let drop_status = task.status.clone();
        let tags: Vec<&BoardLabel> = task
            .labels
            .iter()
            .filter_map(|l| self.labels.iter().find(|x| &x.id == l))
            .collect();
        let person = task
            .assignee
            .as_ref()
            .and_then(|p| self.people.iter().find(|x| &x.id == p));
        let faint = look::ink::faint(cx);
        let muted = look::ink::muted(cx);

        let title_row = h_flex()
            .items_start()
            .gap(px(6.))
            .child(
                div()
                    .pt(px(2.))
                    .flex_none()
                    .child(self.render_priority(task.priority, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(10.5))
                    .line_height(px(14.))
                    .line_clamp(2)
                    .map(|d| {
                        if task.title.is_empty() {
                            d.text_color(faint).child("Untitled")
                        } else {
                            d.font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(task.title.clone())
                        }
                    }),
            );
        let text = (!self.compact).then(|| {
            v_flex()
                .pl(px(17.))
                .text_size(px(9.))
                .line_height(px(13.))
                .text_color(muted)
                .child(div().truncate().child(meta_line(task)))
                .child(if tags.is_empty() {
                    h_flex().text_color(faint).child("No labels")
                } else {
                    h_flex()
                        .gap(px(8.))
                        .min_w_0()
                        .overflow_hidden()
                        .children(tags.iter().map(|t| {
                            h_flex()
                                .flex_none()
                                .gap(px(4.))
                                .child(div().size(px(6.)).rounded_full_style(cx).bg(t.color))
                                .child(t.name.clone())
                        }))
                })
        });
        let due = task.due.as_ref().map(|(text, tone)| {
            let (ink, fill) = match tone {
                DueTone::Soon => (theme.warning, Some(theme.warning.opacity(0.14))),
                DueTone::Late => (theme.danger, Some(theme.danger.opacity(0.14))),
                DueTone::Later => (faint, None),
            };
            h_flex()
                .h(px(15.))
                .gap(px(3.))
                .text_size(px(9.5))
                .text_color(ink)
                .when_some(fill, |d, fill| {
                    d.px(px(4.))
                        .rounded(corner::sm(cx))
                        .bg(fill)
                        .font_weight(FontWeight::MEDIUM)
                })
                .child(Icon::new(AssetIcon::Time).size(px(10.)).text_color(ink))
                .child(text.clone())
        });
        let foot = h_flex()
            .h(px(16.))
            .mt(px(2.))
            .pl(px(2.))
            .gap(px(6.))
            .text_size(px(9.5))
            .line_height(px(16.))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(5.))
                    .text_color(look::ink::subtle(cx))
                    .children(
                        status_icon.map(|icon| Icon::new(icon).size(px(10.)).text_color(muted)),
                    )
                    .child(div().min_w_0().truncate().child(status.clone())),
            )
            .children(due)
            .children(task.subtasks.map(|(done, total)| {
                h_flex()
                    .gap(px(3.))
                    .text_size(px(9.5))
                    .text_color(faint)
                    .child(
                        ProgressCircle::new(self.key(format!("sub-{id}")))
                            .with_size(px(10.))
                            .color(muted)
                            .value(if total == 0 {
                                0.
                            } else {
                                done as f32 / total as f32 * 100.
                            }),
                    )
                    .child(format!("{done}/{total}"))
            }))
            .children(task.change.clone().map(|change| {
                h_flex()
                    .gap(px(3.))
                    .text_size(px(9.5))
                    .text_color(faint)
                    .child(
                        Icon::new(AssetIcon::PullRequest)
                            .size(px(10.))
                            .text_color(faint),
                    )
                    .child(change)
            }))
            .children(person.map(|p| Avatar::new().name(p.name.clone()).with_size(px(16.))));

        let spoken = spoken_card(task, &status, &self.labels, &self.people);
        let dragging = self.dragging.as_ref() == Some(&task.id);
        let open_id = id.clone();
        let key_id = id;
        v_flex()
            .id(card_key)
            .test_support()
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(spoken)
            .flex_none()
            .gap(px(4.))
            .pt(px(8.))
            .px(px(10.))
            .pb(px(7.))
            .rounded(corner::lg(cx))
            .bg(Self::card_fill(cx))
            .press_tint_on(Self::card_fill(cx), cx)
            .shadow(Self::card_shadow(hover, cx))
            .cursor_grab()
            .when(dragging, |d| d.opacity(0.4))
            .when(focused, |d| d.focus_ring_style(window, cx))
            .on_hover(on_hover)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_task(Some(open_id.clone()), window, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                if keys.modifiers.alt {
                    match keys.key.as_str() {
                        "left" => {
                            this.shift(&key_id, -1, cx);
                            cx.stop_propagation();
                        }
                        "right" => {
                            this.shift(&key_id, 1, cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                    return;
                }
                if keys.modifiers.modified() {
                    return;
                }
                // The arrows walk the cards: up and down a column, across to
                // the next column.
                let Some((col, row)) = this.layout.iter().enumerate().find_map(|(c, cards)| {
                    cards.iter().position(|id| id == &key_id).map(|r| (c, r))
                }) else {
                    return;
                };
                if let Some((c, r)) = step_card(&this.layout, col, row, keys.key.as_str()) {
                    if let Some(handle) = this.cards.get(&this.layout[c][r]) {
                        handle.clone().focus(window, cx);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
            }))
            .on_drag(dragged, move |dragged, _, _, cx| {
                let id = dragged.id.clone();
                _ = entity.update(cx, |this, cx| {
                    this.dragging = Some(id);
                    cx.notify();
                });
                cx.new(|_| dragged.clone())
            })
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                let id = dragged.id.clone();
                let status = drop_status.clone();
                _ = drop_entity.update(cx, |this, cx| this.move_task(&id, &status, cx));
            })
            .child(title_row)
            .children(text)
            .child(foot)
            .into_any_element()
    }

    fn render_column(
        &mut self,
        status: &BoardStatus,
        tasks: &[BoardTask],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let col_key = self.key(format!("col-{}", status.id));
        let (hover, on_hover) = look::tracked_hover(col_key.clone(), true, window, cx);
        let cards: Vec<AnyElement> = tasks
            .iter()
            .map(|t| self.render_card(t, window, cx))
            .collect();
        let focus_inside = tasks.iter().any(|t| {
            self.cards
                .get(&t.id)
                .is_some_and(|h| h.contains_focused(window, cx))
        });
        let entity = cx.entity().downgrade();
        let drop_status = status.id.clone();
        let add_status = status.id.clone();
        let over = look::ink::wash_strong(cx);
        let mut column = v_flex()
            .id(col_key)
            .role(Role::Group)
            .aria_label(format!("{}, {} tasks", status.name, tasks.len()))
            .min_h(px(300.))
            .overflow_y_scroll()
            .max_w(px(200.))
            .p(px(4.))
            .gap(px(4.))
            .rounded(corner::container(cx))
            .bg(look::ink::wash(cx).opacity(0.5))
            .on_hover(on_hover)
            .drag_over::<DraggedTask>(move |style, _, _, _| style.bg(over))
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                let id = dragged.id.clone();
                let status = drop_status.clone();
                _ = entity.update(cx, |this, cx| this.move_task(&id, &status, cx));
            })
            .child(
                h_flex()
                    .h(px(26.))
                    .flex_none()
                    .px(px(6.))
                    .gap(px(6.))
                    .child(
                        Icon::new(status.icon)
                            .size(px(11.))
                            .text_color(look::ink::icon(cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_center()
                            .text_size(px(8.5))
                            .line_height(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::muted(cx))
                            .child(status.name.to_uppercase()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(4.))
                            .h(px(14.))
                            .rounded(corner::sm(cx))
                            .bg(look::ink::wash(cx))
                            .text_size(px(8.5))
                            .line_height(px(14.))
                            .text_color(look::ink::muted(cx))
                            .child(tasks.len().to_string()),
                    ),
            )
            .children(cards)
            .child(
                Button::new(self.key(format!("add-{}", status.id)))
                    .ghost()
                    .small()
                    .w_full()
                    .icon(Icon::new(AssetIcon::Add))
                    .accessibility_label(format!("Add a task to {}", status.name))
                    .opacity(if focus_inside { 1. } else { hover.max(0.) })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_task(add_status.clone(), window, cx);
                    })),
            );
        {
            let style = column.style();
            // Four columns share a 960 px page, as in a sprint view; a
            // narrow board scrolls sideways instead of squeezing them.
            style.flex_grow = Some(1.);
            style.flex_shrink = Some(1.);
            style.flex_basis = Some(px(200.).into());
            style.min_size.width = Some(px(184.).into());
        }
        column.into_any_element()
    }

    fn render_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = Presence::new(self.key("panel"), self.open.is_some())
            .transition(over(380, ease_out()))
            .sample(window, cx);
        let scrim = Presence::new(self.key("scrim"), self.open.is_some())
            .transition(over(240, ease()))
            .sample(window, cx);
        if !shown.should_render() && !scrim.should_render() {
            return None;
        }
        let task = self
            .open
            .as_ref()
            .and_then(|id| self.tasks.iter().find(|t| &t.id == id))
            .cloned();
        let theme = cx.theme().clone();
        let slide = (1. - shown.progress) * (PANEL_W + 24.);
        let scrim_el = div()
            .id(self.key("scrim-el"))
            .absolute()
            .inset_0()
            .rounded(cx.theme().radius_2xl())
            .bg(hsla(0., 0., 0., 0.35 * scrim.progress))
            // The scrim closes the panel but is not a control: it keeps the arrow.
            .cursor_default()
            .on_click(cx.listener(|this, _, window, cx| this.open_task(None, window, cx)));
        let Some(task) = task else {
            return Some(scrim_el.into_any_element());
        };
        let id = task.id.clone();
        let row = |label: &'static str, body: AnyElement| {
            h_flex()
                .items_start()
                .gap(px(4.))
                .child(
                    div()
                        .w(px(72.))
                        .flex_none()
                        .text_size(px(13.))
                        .line_height(px(30.))
                        .text_color(look::ink::muted(cx))
                        .child(label),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .gap(px(2.))
                        .child(body),
                )
        };
        let chip = |key: String, label: SharedString, on: bool, lead: Option<AnyElement>| {
            Button::new(self.key(key))
                .ghost()
                .label(label)
                .toggled(on)
                .when_some(lead, |b, lead| b.child(lead))
        };

        let mut statuses = Vec::new();
        for status in &self.statuses {
            let sid = status.id.clone();
            let tid = id.clone();
            statuses.push(
                chip(
                    format!("st-{}", status.id),
                    status.name.clone(),
                    task.status == status.id,
                    None,
                )
                .icon(Icon::new(status.icon))
                .on_click(cx.listener(move |this, _, _, cx| this.move_task(&tid, &sid, cx)))
                .into_any_element(),
            );
        }
        let mut priorities = Vec::new();
        for priority in TaskPriority::ALL {
            let tid = id.clone();
            priorities.push(
                h_flex()
                    .child(
                        chip(
                            format!("pr-{priority:?}"),
                            priority.word().into(),
                            task.priority == priority,
                            None,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit(&tid, cx, |t| t.priority = priority);
                        })),
                    )
                    .into_any_element(),
            );
        }
        let mut labels = Vec::new();
        for label in &self.labels {
            let lid = label.id.clone();
            let tid = id.clone();
            labels.push(
                chip(
                    format!("lb-{}", label.id),
                    label.name.clone(),
                    task.labels.contains(&label.id),
                    None,
                )
                .icon(
                    Icon::new(AssetIcon::CircleFilled)
                        .size(px(8.))
                        .text_color(label.color),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let lid = lid.clone();
                    this.edit(&tid, cx, move |t| {
                        if let Some(at) = t.labels.iter().position(|l| l == &lid) {
                            t.labels.remove(at);
                        } else {
                            t.labels.push(lid);
                        }
                    });
                }))
                .into_any_element(),
            );
        }
        let mut people = Vec::new();
        for person in &self.people {
            let pid = person.id.clone();
            let tid = id.clone();
            let on = task.assignee.as_ref() == Some(&person.id);
            people.push(
                chip(format!("pp-{}", person.id), person.name.clone(), on, None)
                    .child(Avatar::new().name(person.name.clone()).with_size(px(18.)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let pid = pid.clone();
                        this.edit(&tid, cx, move |t| {
                            t.assignee = if t.assignee.as_ref() == Some(&pid) {
                                None
                            } else {
                                Some(pid)
                            };
                        });
                    }))
                    .into_any_element(),
            );
        }
        let wrap = |items: Vec<AnyElement>| {
            h_flex()
                .flex_wrap()
                .gap(px(2.))
                .children(items)
                .into_any_element()
        };
        let delete_id = id;
        let panel = v_flex()
            .id(self.key("panel-el"))
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("{} details", task.key))
            .absolute()
            .top(px(8.))
            .bottom(px(8.))
            .right(px(8. - slide))
            .w(px(PANEL_W))
            .max_w_full()
            .pt(px(14.))
            .px(px(8.))
            .pb(px(12.))
            .rounded(cx.theme().radius_2xl())
            .bg(Self::card_fill(cx))
            .shadow(look::surface::floating(cx))
            .overflow_y_scroll()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .px(px(8.))
                    .h(px(28.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(look::ink::faint(cx))
                            .child(task.key.clone()),
                    )
                    .child(
                        Button::new(self.key("close"))
                            .ghost()
                            .small()
                            .icon(Icon::new(AssetIcon::Close))
                            .accessibility_label("Close details")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_task(None, window, cx)),
                            ),
                    ),
            )
            .children(self.title_field.as_ref().map(|field| {
                div()
                    .px(px(0.))
                    .py(px(4.))
                    .text_size(px(22.))
                    .line_height(px(30.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look::ink::strong(cx))
                    .child(Input::new(field).appearance(false).large())
            }))
            .child(
                div()
                    .mx(px(8.))
                    .mt(px(8.))
                    .pt(px(14.))
                    .pb(px(8.))
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .text_caption()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look::ink::muted(cx))
                    .child("Details"),
            )
            .child(
                v_flex()
                    .px(px(8.))
                    .gap(px(6.))
                    .child(row("Status", wrap(statuses)))
                    .child(row("Priority", wrap(priorities)))
                    .child(row("Labels", wrap(labels)))
                    .child(row("Assignee", wrap(people))),
            )
            .child(div().flex_1().min_h(px(16.)))
            .child(
                h_flex()
                    .mx(px(8.))
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(look::ink::faint(cx))
                            .children(task.created.map(|c| format!("Created {c}"))),
                    )
                    .child(
                        Button::new(self.key("delete"))
                            .ghost()
                            .small()
                            .label("Delete task")
                            .text_color(theme.danger)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.delete(&delete_id, cx)),
                            ),
                    ),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .child(scrim_el)
                .child(panel)
                .into_any_element(),
        )
    }
}

impl Render for TaskBoard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value();
        let shown: Vec<BoardTask> = self
            .tasks
            .iter()
            .filter(|t| shows(t, &query, &self.filter))
            .cloned()
            .collect();
        let statuses = self.statuses.clone();
        self.layout = statuses
            .iter()
            .map(|status| {
                shown
                    .iter()
                    .filter(|t| t.status == status.id)
                    .map(|t| t.id.clone())
                    .collect()
            })
            .collect();
        let columns: Vec<AnyElement> = statuses
            .iter()
            .map(|status| {
                let tasks: Vec<BoardTask> = shown
                    .iter()
                    .filter(|t| t.status == status.id)
                    .cloned()
                    .collect();
                self.render_column(status, &tasks, window, cx)
            })
            .collect();
        let panel = self.render_panel(window, cx);
        let bar = self.render_bar(shown.len(), cx);
        let measured = self.width.clone();
        let ruler_entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before - now).abs() > 0.5 {
                    _ = ruler_entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let name = self
            .path
            .last()
            .cloned()
            .unwrap_or_else(|| "Task board".into());
        v_flex()
            .id(self.key("root"))
            .track_focus(&self.focus)
            .role(Role::Group)
            .aria_label(format!("{name} board"))
            .relative()
            .w_full()
            .h(px(400.))
            .rounded(corner::xxl(cx))
            .bg(cx.theme().background)
            .shadow(look::surface::resting(cx))
            .overflow_hidden()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && this.open.is_some() {
                    let back = this.open.clone();
                    this.open_task(None, window, cx);
                    if let Some(handle) = back.and_then(|id| this.cards.get(&id)) {
                        handle.clone().focus(window, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(ruler)
            .child(bar)
            .child(
                h_flex()
                    .id(self.key("columns"))
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .gap(px(8.))
                    .px(px(8.))
                    .pb(px(8.))
                    .overflow_x_scroll()
                    .children(columns),
            )
            .children(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tasks() -> Vec<BoardTask> {
        vec![
            BoardTask::new("a", "NW-7", "Fix the banner", "todo")
                .labels(&["web"])
                .priority(TaskPriority::High)
                .assignee("mara"),
            BoardTask::new("b", "NW-12", "Billing rounding", "todo").labels(&["billing"]),
            BoardTask::new("c", "NW-9", "Ship it", "done"),
        ]
    }

    #[test]
    fn meta_lines_join_what_is_known() {
        let t = BoardTask::new("a", "NW-1", "x", "todo")
            .estimate("M")
            .created("Oct 2");
        assert_eq!(meta_line(&t), "NW-1 · Estimate M · Created Oct 2");
        assert_eq!(meta_line(&BoardTask::new("a", "NW-1", "x", "todo")), "NW-1");
    }

    #[test]
    fn search_and_filter_narrow_the_board() {
        let all = tasks();
        let none = BoardFilter::default();
        assert!(shows(&all[0], "banner", &none));
        assert!(shows(&all[1], "nw-12", &none));
        assert!(!shows(&all[2], "banner", &none));
        let mut labels = BoardFilter::default();
        labels.labels.insert("billing".into());
        assert_eq!(all.iter().filter(|t| shows(t, "", &labels)).count(), 1);
        let mut people = BoardFilter::default();
        people.people.insert("mara".into());
        people.priorities.insert(TaskPriority::High);
        assert_eq!(people.count(), 2);
        assert!(shows(&all[0], "", &people));
        assert!(!shows(&all[1], "", &people));
    }

    #[test]
    fn new_keys_follow_the_highest() {
        assert_eq!(next_key(&tasks(), "NW"), "NW-13");
        assert_eq!(next_key(&[], "NW"), "NW-1");
    }

    #[test]
    fn moving_puts_a_task_at_the_end_of_its_new_column() {
        let mut all = tasks();
        assert!(move_to(&mut all, "c", &"todo".into()));
        let ids: Vec<&str> = all.iter().map(|t| t.id.as_ref()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(all[2].status.as_ref(), "todo");
        assert!(!move_to(&mut all, "c", &"todo".into()));
        assert!(move_to(&mut all, "a", &"done".into()));
        assert_eq!(all.last().map(|t| t.id.as_ref()), Some("a"));
    }

    #[test]
    fn arrows_walk_columns_and_skip_empty_ones() {
        let ids = |v: &[&str]| {
            v.iter()
                .map(|s| SharedString::from(s.to_string()))
                .collect()
        };
        let layout: Vec<Vec<SharedString>> = vec![ids(&["a", "b", "c"]), ids(&[]), ids(&["d"])];
        assert_eq!(step_card(&layout, 0, 0, "down"), Some((0, 1)));
        assert_eq!(step_card(&layout, 0, 2, "down"), Some((0, 2)));
        assert_eq!(step_card(&layout, 0, 2, "right"), Some((2, 0)));
        assert_eq!(step_card(&layout, 2, 0, "left"), Some((0, 0)));
        assert_eq!(step_card(&layout, 0, 1, "left"), None);
        assert_eq!(step_card(&layout, 0, 0, "end"), Some((0, 2)));
        assert_eq!(step_card(&layout, 0, 0, "tab"), None);
    }

    #[test]
    fn a_card_says_its_state_in_words() {
        let labels = vec![BoardLabel::new("web", "Website", hsla(0., 0., 0., 1.))];
        let people = vec![BoardPerson::new("mara", "Mara")];
        let t = tasks()[0]
            .clone()
            .due("2d", DueTone::Soon)
            .subtasks(2, 4)
            .change("#412");
        assert_eq!(
            spoken_card(&t, "Todo", &labels, &people),
            "NW-7 Fix the banner, Todo, High priority, Website, due in 2d, 2 of 4 subtasks done, change #412, assigned to Mara"
        );
    }
}
