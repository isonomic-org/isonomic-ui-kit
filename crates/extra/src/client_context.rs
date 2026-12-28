// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Client context: one client's workspace, with live numbers and the shared
//! context a team keeps for them.
//!
//! The head names the client with its mark and legal line, says when the
//! numbers last synced (pressing it syncs again) and offers a client switch.
//! Four figure cards follow, each with a small trend line; pressing one
//! picks it and dims the rest. Under them a card holds four tabs:
//!
//! - Context: a search, a kind filter, a composer for goals, requests and
//!   decisions (`@` names a report, written as `@[Report name]`), and the
//!   timeline of notes, generated reports, added files and connections.
//! - Reports: each report opens in place to its summary.
//! - Financials: each figure against last month, with its change toned by
//!   whether that change is good.
//! - Settings: the connected source and switches.
//!
//! The component owns no data: it shows what it is given, keeps the timeline
//! it is handed, and tells its owner what was added, removed or switched.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use isonomic_ui::component::key_hint::KeyHint;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, ThemeStyled as _, avatar::Avatar,
    h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::common::{KeyStopExt as _, wire_port, wire_stroke};

/// Below this width the figure cards stack two by two.
const FOUR_ACROSS: f32 = 760.;
const SPARK_W: f32 = 56.;
const SPARK_H: f32 = 22.;

/// A client the workspace can show.
#[derive(Debug, Clone)]
pub struct ClientInfo {
    id: SharedString,
    name: SharedString,
    detail: SharedString,
    color: Hsla,
}

/// One headline figure.
#[derive(Debug, Clone)]
pub struct ClientFigure {
    id: SharedString,
    label: SharedString,
    value: SharedString,
    previous: SharedString,
    change: f32,
    up_is_good: bool,
    points: Vec<f32>,
}

/// What a timeline entry records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A goal, request or decision someone wrote.
    Note,
    /// A report was generated.
    Report,
    /// Files were added.
    Files,
    /// A source was connected.
    Source,
}

/// One entry of the shared timeline.
#[derive(Debug, Clone)]
pub struct ContextEntry {
    id: SharedString,
    kind: EntryKind,
    who: SharedString,
    when: SharedString,
    target: Option<SharedString>,
    files: Vec<SharedString>,
    body: Option<SharedString>,
}

/// A report kept for the client.
#[derive(Debug, Clone)]
pub struct ClientReport {
    id: SharedString,
    name: SharedString,
    meta: SharedString,
    summary: SharedString,
}

/// A switch on the settings tab.
#[derive(Debug, Clone)]
pub struct ClientSetting {
    id: SharedString,
    label: SharedString,
    hint: SharedString,
    on: bool,
}

/// The four tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClientTab {
    /// The timeline.
    #[default]
    Context,
    /// The reports.
    Reports,
    /// The figures against last month.
    Financials,
    /// The source and switches.
    Settings,
}

/// What the workspace tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientContextEvent {
    /// Show another client.
    Switch(SharedString),
    /// Sync the numbers now.
    Sync,
    /// A note was added to the top of the timeline, with this text.
    Added(SharedString),
    /// An entry was removed.
    Removed(SharedString),
    /// A setting was switched.
    Setting(SharedString, bool),
    /// The connected source should be disconnected.
    Disconnect,
}

/// A note's text cut into plain runs and report names, from `@[Name]`.
pub fn pieces(text: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("@[") {
        let Some(end) = rest[at..].find(']') else {
            break;
        };
        if at > 0 {
            out.push((false, rest[..at].to_string()));
        }
        out.push((true, rest[at + 2..at + end].to_string()));
        rest = &rest[at + end + 1..];
    }
    if !rest.is_empty() {
        out.push((false, rest.to_string()));
    }
    out
}

/// "+7.4%" or "−13.3%", with a real minus sign.
pub fn signed(percent: f32) -> String {
    if percent < 0. {
        format!("\u{2212}{:.1}%", -percent)
    } else {
        format!("+{percent:.1}%")
    }
}

/// Whether an entry passes the search and the kind filter.
pub fn keeps(entry: &ContextEntry, query: &str, kind: Option<EntryKind>) -> bool {
    if kind.is_some_and(|k| k != entry.kind) {
        return false;
    }
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let mut hay = vec![entry.who.to_string()];
    hay.extend(entry.target.iter().map(|t| t.to_string()));
    hay.extend(entry.files.iter().map(|f| f.to_string()));
    hay.extend(entry.body.iter().map(|b| b.to_string()));
    hay.iter().any(|h| h.to_lowercase().contains(&query))
}

/// The points of a trend line inside a `w` by `h` box, with a pixel of room.
/// Command-Enter on a Mac, Control-Enter elsewhere: adds the note.
fn submit_keys() -> Keystroke {
    let keys = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    Keystroke::parse(keys).unwrap_or_default()
}

fn spark_points(values: &[f32], w: f32, h: f32) -> Vec<(f32, f32)> {
    if values.len() < 2 {
        return Vec::new();
    }
    let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (hi - lo).max(f32::EPSILON);
    let step = (w - 4.) / (values.len() - 1) as f32;
    values
        .iter()
        .enumerate()
        .map(|(i, v)| (2. + i as f32 * step, 2. + (h - 4.) * (1. - (v - lo) / span)))
        .collect()
}

/// One client's workspace.
pub struct ClientContext {
    id: SharedString,
    client: ClientInfo,
    clients: Vec<ClientInfo>,
    synced: SharedString,
    figures: Vec<ClientFigure>,
    picked: Option<SharedString>,
    entries: Vec<ContextEntry>,
    reports: Vec<ClientReport>,
    open_report: Option<SharedString>,
    source: Option<(SharedString, SharedString)>,
    settings: Vec<ClientSetting>,
    me: SharedString,
    tab: ClientTab,
    kind: Option<EntryKind>,
    search: Entity<InputState>,
    composer: Entity<TextareaState>,
    added: usize,
    focus: FocusHandle,
    stops: HashMap<SharedString, FocusHandle>,
    /// The figure strip's one Tab stop.
    fig_focus: FocusHandle,
    /// The sync button's focus, so the arrows can move between the header's
    /// two buttons.
    sync_focus: FocusHandle,
    /// The figure the keyboard is on in the strip; the arrows move it.
    fig_cursor: usize,
    width: Rc<Cell<f32>>,
    _subs: Vec<Subscription>,
}

mod render;
mod render_entry;
mod render_head;
mod render_reports;
mod state;

#[cfg(test)]
mod tests;
