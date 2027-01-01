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

/// Keep the board name and star reachable when the search and tools leave
/// too little room for the parent breadcrumbs.
fn visible_path(path: &[SharedString], width: f32) -> &[SharedString] {
    if width > 0. && width < 420. {
        &path[path.len().saturating_sub(1)..]
    } else {
        path
    }
}

/// A column of the board.
#[derive(Debug, Clone)]
pub struct BoardStatus {
    id: SharedString,
    name: SharedString,
    icon: AssetIcon,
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

/// A label a task can carry.
#[derive(Debug, Clone)]
pub struct BoardLabel {
    id: SharedString,
    name: SharedString,
    color: Hsla,
}

/// Someone a task can be given to.
#[derive(Debug, Clone)]
pub struct BoardPerson {
    id: SharedString,
    name: SharedString,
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
    details_focus: FocusHandle,
    width: Rc<Cell<f32>>,
    _search: Subscription,
    _title: Option<Subscription>,
}

mod render_bar;
mod render_card;
mod render_panel;
mod state;

#[cfg(test)]
mod tests;
