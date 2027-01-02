// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent finder: a multi-agent run browsed like files in a window.
//!
//! Every agent is a folder holding its subagents, and every tool call is a
//! document inside the agent that made it. Folders show as icons or as a
//! list. Opening a folder steps into it, with back, forward and a path bar
//! to step out again, and a document opens in a quick look that shows what
//! the tool was sent and what came back.
//!
//! Keys: the arrows move between items, Enter opens, Space shows or hides
//! the quick look, Backspace goes up, and Escape closes the quick look. In
//! the list, Right and Left open and close a folder in place.

use std::{cell::Cell, collections::HashSet, rc::Rc, time::Duration};

use isonomic_ui::a11y::A11yDisabledExt as _;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{Presence, PressableExt as _, transition};
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex,
    input::{Input, InputEvent, InputState},
    look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, Pixels, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Toggled, Window, canvas, div,
    linear_color_stop, linear_gradient, percentage, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{
    FieldWellExt as _, KeyStopExt as _, TrackPressExt as _, ease, ease_out, focus_ring_shadow,
    over, pixel_mark, press_state,
};

const CELL: f32 = 104.;
const DETAILS_WIDTH: f32 = 220.;

/// A cell stays centered on its track. Only add the inspector when it
/// leaves room for a full six-column grid. Use the same tracks for keys.
struct FinderGrid {
    details: bool,
    cell: f32,
    columns: usize,
    inset: f32,
    top: f32,
}

impl FinderGrid {
    fn new(width: Pixels) -> Self {
        let width = f32::from(width);
        let track = CELL + 4.;
        let details = width >= DETAILS_WIDTH + 32. + 6. * track;
        let available = if details {
            width - DETAILS_WIDTH
        } else {
            width
        };
        let compact = available < 32. + 4. * track;
        let (cell, min_track, inset, top) = if compact {
            (92., CELL, 8., 14.)
        } else {
            (CELL, track, 16., 18.)
        };
        let columns = ((available - 2. * inset) / min_track).floor().max(1.) as usize;
        Self {
            details,
            cell,
            columns,
            inset,
            top,
        }
    }
}

/// Where an agent stands. Each status but idle is a coloured tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FinderStatus {
    /// At work.
    Running,
    /// Waiting on someone or something.
    Waiting,
    /// Stopped with an error.
    Failed,
    /// Finished.
    Done,
    /// Not started, or nothing to say.
    #[default]
    Idle,
}

/// One tool call, shown as a document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FinderFile {
    /// Unique in the whole run.
    pub id: SharedString,
    /// The file name, such as "staging-login.log".
    pub name: SharedString,
    /// What kind of document it is. Defaults to one read off the extension.
    pub kind: Option<SharedString>,
    /// The tool that was called.
    pub tool: Option<SharedString>,
    /// How big the result is, such as "212 KB".
    pub size: Option<SharedString>,
    /// How long the call took, such as "2.1 s".
    pub duration: Option<SharedString>,
    /// The call failed.
    pub failed: bool,
    /// What the tool was sent.
    pub request: Option<SharedString>,
    /// What came back.
    pub response: Option<SharedString>,
}

/// The kind of document a file name stands for, read off its extension.
pub fn kind_for(name: &str) -> SharedString {
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some("pdf") => "PDF document".into(),
        Some("json") => "JSON file".into(),
        Some("log") => "Log file".into(),
        Some("md") => "Markdown document".into(),
        Some("txt") => "Plain text".into(),
        Some("csv") => "CSV file".into(),
        Some("html") => "Web page".into(),
        Some("png" | "jpg" | "jpeg") => "Image".into(),
        Some(ext) => format!("{} file", ext.to_uppercase()).into(),
        None => "Document".into(),
    }
}

/// One agent, shown as a folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FinderAgent {
    /// Unique in the whole run.
    pub id: SharedString,
    /// The agent's name.
    pub name: SharedString,
    /// Where it stands.
    pub status: FinderStatus,
    /// The model it runs on.
    pub model: Option<SharedString>,
    /// What it was asked to do.
    pub task: Option<SharedString>,
    /// Tokens it used.
    pub tokens: Option<u64>,
    /// How far along a running agent is, 0 to 1. Without it the bar sweeps.
    pub progress: Option<f32>,
    /// Its subagents.
    pub children: Vec<FinderAgent>,
    /// Its tool calls.
    pub files: Vec<FinderFile>,
}

/// How the items of a folder are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FinderView {
    /// A grid of big icons.
    #[default]
    Icons,
    /// Rows with columns, folders opening in place.
    List,
}

/// An item in a folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FinderItem {
    /// An agent's folder, by id.
    Agent(SharedString),
    /// A document, by id.
    File(SharedString),
}

/// What the finder reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinderEvent {
    /// The selection changed.
    Select(Option<FinderItem>),
    /// An agent's folder was opened.
    Open(SharedString),
    /// A document was opened: its id and the agent it belongs to.
    OpenFile(SharedString, SharedString),
}

fn find<'a>(agents: &'a [FinderAgent], id: &str) -> Option<&'a FinderAgent> {
    agents.iter().find_map(|agent| {
        if agent.id == id {
            Some(agent)
        } else {
            find(&agent.children, id)
        }
    })
}

fn find_file<'a>(agents: &'a [FinderAgent], id: &str) -> Option<(&'a FinderFile, &'a FinderAgent)> {
    agents.iter().find_map(|agent| {
        agent
            .files
            .iter()
            .find(|file| file.id == id)
            .map(|file| (file, agent))
            .or_else(|| find_file(&agent.children, id))
    })
}

/// "2 subagents, 1 document": what an agent's folder holds.
pub fn holds(agent: &FinderAgent) -> String {
    let plural = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    let mut parts = Vec::new();
    if !agent.children.is_empty() {
        parts.push(plural(agent.children.len(), "subagent", "subagents"));
    }
    if !agent.files.is_empty() {
        parts.push(plural(agent.files.len(), "document", "documents"));
    }
    if parts.is_empty() {
        "Empty".into()
    } else {
        parts.join(", ")
    }
}

/// "6 items, 2 running": the path bar's count for a folder's items.
pub fn count_line(agents: &[FinderAgent], files: usize) -> String {
    let items = agents.len() + files;
    let running = agents
        .iter()
        .filter(|agent| agent.status == FinderStatus::Running)
        .count();
    let items = match items {
        1 => "1 item".to_string(),
        n => format!("{n} items"),
    };
    match running {
        0 => items,
        n => format!("{items}, {n} running"),
    }
}

/// What a screen reader hears for an agent: "Writer, Waiting, 2 subagents".
pub fn agent_name(agent: &FinderAgent) -> String {
    let holds = holds(agent);
    let mut parts = vec![agent.name.to_string()];
    if agent.status != FinderStatus::Idle {
        parts.push(agent.status.word().into());
    }
    if holds != "Empty" {
        parts.push(holds);
    }
    parts.join(", ")
}

/// What a screen reader hears for a document: "staging-login.log, Log file, failed".
pub fn file_name(file: &FinderFile) -> String {
    let mut parts = vec![file.name.to_string(), file.kind_word().to_string()];
    if file.failed {
        parts.push("failed".into());
    }
    parts.join(", ")
}

/// Token counts with thousands separators, shortened from ten million up.
pub fn format_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000_000 {
        format!("{:.1}B", tokens as f64 / 1e9)
    } else if tokens >= 10_000_000 {
        format!("{:.1}M", tokens as f64 / 1e6)
    } else {
        let digits = tokens.to_string();
        let mut out = String::new();
        for (ix, ch) in digits.chars().enumerate() {
            if ix > 0 && (digits.len() - ix) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        out
    }
}

/// Where an arrow key moves in a grid of `count` items laid out `columns` to a
/// row, from `at`.
pub fn grid_step(at: Option<usize>, count: usize, columns: usize, key: &str) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let columns = columns.max(1);
    let Some(at) = at else {
        return Some(0);
    };
    let next = match key {
        "left" => at.checked_sub(1)?,
        "right" => at + 1,
        "up" => at.checked_sub(columns)?,
        "down" => at + columns,
        "home" => 0,
        "end" => count - 1,
        _ => return None,
    };
    (next < count).then_some(next)
}

/// One row of the list: an item and how deep it sits.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ListRow {
    item: FinderItem,
    depth: usize,
    /// The agent the item sits in, if any.
    parent: Option<SharedString>,
}

fn search_run<'a>(
    agents: &'a [FinderAgent],
    query: &str,
) -> (Vec<&'a FinderAgent>, Vec<&'a FinderFile>) {
    let mut found = (Vec::new(), Vec::new());
    for agent in agents {
        if agent.name.to_lowercase().contains(query) {
            found.0.push(agent);
        }
        found.1.extend(
            agent
                .files
                .iter()
                .filter(|file| file.name.to_lowercase().contains(query)),
        );
        let (inner, files) = search_run(&agent.children, query);
        found.0.extend(inner);
        found.1.extend(files);
    }
    found
}

/// What a run adds up to: agents, tool calls, failed calls and tokens.
fn run_totals(agents: &[FinderAgent]) -> (usize, usize, usize, u64) {
    agents.iter().fold((0, 0, 0, 0), |sum, agent| {
        let inner = run_totals(&agent.children);
        (
            sum.0 + 1 + inner.0,
            sum.1 + agent.files.len() + inner.1,
            sum.2 + agent.files.iter().filter(|file| file.failed).count() + inner.2,
            sum.3 + agent.tokens.unwrap_or(0) + inner.3,
        )
    })
}

fn list_rows(
    agents: &[FinderAgent],
    files: &[FinderFile],
    open: &HashSet<SharedString>,
    depth: usize,
    parent: Option<&SharedString>,
    out: &mut Vec<ListRow>,
) {
    for agent in agents {
        out.push(ListRow {
            item: FinderItem::Agent(agent.id.clone()),
            depth,
            parent: parent.cloned(),
        });
        if open.contains(&agent.id) {
            list_rows(
                &agent.children,
                &agent.files,
                open,
                depth + 1,
                Some(&agent.id),
                out,
            );
        }
    }
    for file in files {
        out.push(ListRow {
            item: FinderItem::File(file.id.clone()),
            depth,
            parent: parent.cloned(),
        });
    }
}

/// A multi-agent run, browsed like files.
pub struct AgentFinder {
    title: SharedString,
    subtitle: Option<SharedString>,
    agents: Vec<FinderAgent>,
    view: FinderView,
    /// The folders from the top down to the one showing.
    path: Vec<SharedString>,
    back: Vec<Vec<SharedString>>,
    forward: Vec<Vec<SharedString>>,
    selected: Option<FinderItem>,
    /// Folders open in place in the list.
    open_rows: HashSet<SharedString>,
    quick_look: Option<SharedString>,
    focus: FocusHandle,
    /// The search field, made on the first paint.
    search: Option<(Entity<InputState>, Subscription)>,
    /// Text to put in the search field on the next paint.
    refill: Option<SharedString>,
    query: SharedString,
    /// The container's width at the last layout, shared by all views.
    width: Rc<Cell<Pixels>>,
}

/// `color` lightened `t` of the way to white, keeping its hue and
/// saturation, so a pale folder stays blue rather than drifting through
/// green or teal on its way to white.
fn pale(color: Hsla, t: f32) -> Hsla {
    Hsla {
        l: color.l + (1. - color.l) * t,
        ..color
    }
}

/// A folder: a tab behind, a body and a flap, with its agent's mark on it.
fn folder_art(size: f32, name: Option<&str>, cx: &App) -> impl IntoElement {
    // Folders are blue, whatever the theme's info colour is.
    let blue = pale(cx.theme().blue, 0.42);
    let deep = pale(cx.theme().blue, 0.18);
    let unit = size / 64.;
    div()
        .relative()
        .flex_none()
        .w(px(64. * unit))
        .h(px(50. * unit))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(px(28. * unit))
                .h(px(16. * unit))
                .rounded(px(4. * unit))
                .bg(deep),
        )
        .child(
            div()
                .absolute()
                .top(px(5. * unit))
                .left_0()
                .right_0()
                .bottom(px(6. * unit))
                .rounded(px(5. * unit))
                .bg(deep),
        )
        .child(
            div()
                .absolute()
                .top(px(10. * unit))
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5. * unit))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(pale(blue, 0.18), 0.),
                    linear_color_stop(blue, 1.),
                ))
                .when_some(name.filter(|_| size >= 32.), |this, name| {
                    this.child(pixel_mark(
                        ElementId::Name(format!("finder-mark-{size}-{name}").into()),
                        name,
                        shade(cx.theme().blue, 0.3),
                        false,
                        true,
                        4. * unit,
                    ))
                }),
        )
}

/// A page with its type written at the foot.
fn document_art(file: &FinderFile, size: f32, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let unit = size / 64.;
    let page = if theme.is_dark() {
        look::mix(theme.background, theme.foreground, 0.82)
    } else {
        theme.background
    };
    let ink = if file.failed {
        theme.danger
    } else {
        shade(page, 0.55)
    };
    div()
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .w(px(46. * unit))
        .h(px(60. * unit))
        .pt(px(14. * unit))
        .pb(px(6. * unit))
        .rounded(px(3. * unit))
        .bg(page)
        .shadow(crate::common::resting_shadow(cx))
        .text_color(ink)
        .when(size >= 32., |this| {
            this.child(Icon::new(AssetIcon::DocumentBlank).size(px(18. * unit)))
                .child(
                    div()
                        .text_size(px(7. * unit))
                        .line_height(px(8. * unit))
                        .child(file.extension()),
                )
        })
}

/// `color` darkened by `amount` of its lightness, keeping its hue.
fn shade(color: Hsla, amount: f32) -> Hsla {
    Hsla {
        l: color.l * (1. - amount),
        ..color
    }
}

/// The thin bar under a running agent: its share done, or a sweep.
fn progress_bar(id: ElementId, progress: Option<f32>, width: f32, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let track = theme.foreground.opacity(0.14);
    let fill = theme.info;
    match progress {
        Some(done) => div()
            .w(px(width))
            .h(px(4.))
            .rounded(corner::xs(cx))
            .bg(track)
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .w(relative(done))
                    .rounded(corner::xs(cx))
                    .bg(fill),
            )
            .into_any_element(),
        None => {
            use isonomic_ui::{Animation, AnimationExt as _};
            div()
                .relative()
                .w(px(width))
                .h(px(4.))
                .rounded(corner::xs(cx))
                .bg(track)
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .h_full()
                        .w(px(width * 0.4))
                        .rounded(corner::xs(cx))
                        .bg(fill)
                        .with_animation(
                            id,
                            Animation::new(Duration::from_millis(1400))
                                .repeat()
                                .with_easing(|t| {
                                    // ease-in-out
                                    if t < 0.5 {
                                        2. * t * t
                                    } else {
                                        1. - (-2. * t + 2.).powi(2) / 2.
                                    }
                                }),
                            move |this, t| this.left(px(width * 0.4 * (-1. + 3.5 * t))),
                        ),
                )
                .into_any_element()
        }
    }
}

fn tag(status: FinderStatus, ring: Option<Hsla>, cx: &App) -> Option<impl IntoElement> {
    let color = status.color(cx)?;
    Some(
        div()
            .flex_none()
            .size(px(6.))
            .rounded_full_style(cx)
            .bg(color)
            .when_some(ring, |this, ring| this.border_1().border_color(ring)),
    )
}

mod events;
mod render;
mod render_icons;
mod render_list;
mod render_quick;
mod state;

#[cfg(test)]
mod tests;
