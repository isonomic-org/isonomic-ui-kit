// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commit trail: one line per commit on a trail, for a branch where people
//! and agents both commit.
//!
//! Each row has a marker on the trail, the message (names in backticks show
//! as small chips: a file with the file icon, anything else with the branch
//! icon), a release tag, a colored tag for the kind of change and how long
//! ago. Opening a row shows who wrote it (and with whom), when, the short
//! hash with a copy button, the files and lines it changed, and the rest of
//! the message. A merge folds the commits it brought in; unfolded, they
//! bend off the trail as small dots. A commit still being written turns its
//! marker and says "Committing" until it lands.
//!
//! The list is one tab stop, the row at the cursor: Up and Down move focus
//! between commits (into an unfolded merge too), Home and End jump, Enter or
//! Space opens a commit or folds a merge, and Escape closes or folds. Every
//! row answers the pointer; a merge's chevron folds it too. With older
//! commits to come, "Show older commits" asks the owner for them.

use std::collections::{HashMap, HashSet};

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{self, TestSupportExt as _};
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::copy_button::CopyButton;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::component::shimmer::ShimmerText;
use isonomic_ui::component::spinner::Spinner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, ThemeStyled as _, avatar::Avatar, h_flex, look, v_flex,
};
use isonomic_ui::component::{PressTintExt as _, TextRole as _};
use isonomic_ui::{
    AnyElement, App, Context, ElementId, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    prelude::FluentBuilder as _, px,
};

use crate::common::wire_stroke;

/// Where the trail runs, from the row's left edge.
const TRAIL_X: f32 = 15.;
/// Where an unfolded branch runs.
const BRANCH_X: f32 = 28.;

/// Who wrote a commit.
#[derive(Debug, Clone)]
pub struct CommitPerson {
    name: SharedString,
    agent: bool,
    color: Option<Hsla>,
}

impl CommitPerson {
    /// A person.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            agent: false,
            color: None,
        }
    }

    /// An agent, shown with a small mark before its name.
    pub fn agent(name: impl Into<SharedString>) -> Self {
        Self {
            agent: true,
            ..Self::new(name)
        }
    }

    /// The agent's mark color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// One commit; a merge carries the commits it brought in.
#[derive(Debug, Clone)]
pub struct TrailCommit {
    id: SharedString,
    message: SharedString,
    author: CommitPerson,
    co_author: Option<CommitPerson>,
    ago: SharedString,
    at: SharedString,
    kind: Option<SharedString>,
    tag: Option<SharedString>,
    sha: SharedString,
    files: usize,
    added: usize,
    removed: usize,
    body: Option<SharedString>,
    commits: Vec<TrailCommit>,
    pending: bool,
}

impl TrailCommit {
    /// A commit: its one-line message and who wrote it.
    pub fn new(
        id: impl Into<SharedString>,
        message: impl Into<SharedString>,
        author: CommitPerson,
    ) -> Self {
        Self {
            id: id.into(),
            message: message.into(),
            author,
            co_author: None,
            ago: SharedString::default(),
            at: SharedString::default(),
            kind: None,
            tag: None,
            sha: SharedString::default(),
            files: 0,
            added: 0,
            removed: 0,
            body: None,
            commits: Vec::new(),
            pending: false,
        }
    }

    /// Who wrote it with the author.
    pub fn with(mut self, co_author: CommitPerson) -> Self {
        self.co_author = Some(co_author);
        self
    }

    /// How long ago, short ("26m"), and in full for the open commit.
    pub fn when(mut self, ago: impl Into<SharedString>, at: impl Into<SharedString>) -> Self {
        self.ago = ago.into();
        self.at = at.into();
        self
    }

    /// The kind of change: feat, fix, refactor, perf, docs, test, chore,
    /// release, merge, or a word of your own.
    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// A release or tag, shown as a quiet chip after the message.
    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// The short hash and what it changed.
    pub fn change(
        mut self,
        sha: impl Into<SharedString>,
        files: usize,
        added: usize,
        removed: usize,
    ) -> Self {
        self.sha = sha.into();
        self.files = files;
        self.added = added;
        self.removed = removed;
        self
    }

    /// The rest of the message.
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// On a merge: the commits of the branch it brought in, newest first.
    pub fn commits(mut self, commits: Vec<TrailCommit>) -> Self {
        self.commits = commits;
        self
    }

    /// Still being written.
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// The commit's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// What the trail tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum CommitTrailEvent {
    /// A commit was opened, or the open one closed.
    Open(Option<SharedString>),
    /// A merge was unfolded (true) or folded.
    Fold(SharedString, bool),
    /// Another branch was picked.
    Branch(SharedString),
    /// Older commits were asked for.
    More,
}

/// A piece of a message: plain text, or a name that was in backticks.
#[derive(Debug, Clone, PartialEq)]
pub enum MessagePart {
    /// Plain text.
    Text(String),
    /// A file name (it has an extension).
    File(String),
    /// Any other name, such as a branch.
    Name(String),
}

/// Cut a message at its backticks.
pub fn message_parts(message: &str) -> Vec<MessagePart> {
    let mut out = Vec::new();
    for (ix, piece) in message.split('`').enumerate() {
        if piece.is_empty() {
            continue;
        }
        if ix % 2 == 0 {
            out.push(MessagePart::Text(piece.to_string()));
        } else if is_file(piece) {
            out.push(MessagePart::File(piece.to_string()));
        } else {
            out.push(MessagePart::Name(piece.to_string()));
        }
    }
    // An unclosed backtick leaves its text as it was.
    if message.matches('`').count() % 2 == 1 {
        return vec![MessagePart::Text(message.to_string())];
    }
    out
}

/// Whether a name looks like a file: the part after its last dot is a
/// short extension.
pub fn is_file(name: &str) -> bool {
    let last = name.rsplit('/').next().unwrap_or(name);
    match last.rsplit_once('.') {
        Some((stem, ext)) => {
            !stem.is_empty()
                && !ext.is_empty()
                && ext.len() <= 5
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && ext.chars().any(|c| c.is_ascii_alphabetic())
        }
        None => false,
    }
}

/// The word shown for a kind of change.
pub fn kind_label(kind: &str) -> String {
    match kind {
        "feat" => "Feature".into(),
        "fix" => "Fix".into(),
        "refactor" => "Refactor".into(),
        "perf" => "Speed".into(),
        "docs" => "Docs".into(),
        "test" => "Tests".into(),
        "chore" => "Chore".into(),
        "release" => "Release".into(),
        "merge" => "Merge".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        }
    }
}

fn kind_color(kind: &str, cx: &App) -> Hsla {
    let theme = cx.theme();
    match kind {
        "feat" => theme.success,
        "fix" => theme.warning,
        "refactor" => theme.chart_5,
        "perf" => theme.chart_3,
        "docs" => theme.info,
        "test" => theme.chart_4,
        "release" => theme.chart_2,
        "merge" => theme.chart_1,
        _ => look::ink::muted(cx),
    }
}

/// What a screen reader hears for a row.
pub fn spoken_commit(commit: &TrailCommit, open: bool, unfolded: Option<bool>) -> String {
    let mut out = commit.message.replace('`', "");
    out.push_str(", by ");
    out.push_str(&commit.author.name);
    if let Some(co) = &commit.co_author {
        out.push_str(" with ");
        out.push_str(&co.name);
    }
    if let Some(kind) = &commit.kind {
        out.push_str(", ");
        out.push_str(&kind_label(kind).to_lowercase());
    }
    if commit.pending {
        out.push_str(", committing");
    } else if !commit.ago.is_empty() {
        out.push_str(", ");
        out.push_str(&commit.ago);
        out.push_str(" ago");
    }
    match unfolded {
        Some(true) => out.push_str(&format!(", {} commits shown", commit.commits.len())),
        Some(false) => out.push_str(&format!(", {} commits folded", commit.commits.len())),
        None if open => out.push_str(", open"),
        None => {}
    }
    out
}

/// A row in the order the keyboard walks: a commit, or a commit inside an
/// unfolded merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spot {
    top: usize,
    sub: Option<usize>,
}

/// A branch's commits on a trail.
pub struct CommitTrail {
    id: SharedString,
    branch: SharedString,
    branches: Vec<SharedString>,
    commits: Vec<TrailCommit>,
    open: Option<SharedString>,
    unfolded: HashSet<SharedString>,
    cursor: usize,
    has_more: bool,
    focus: FocusHandle,
    /// Each row's own focus; only the row at the cursor is a Tab stop.
    row_focus: HashMap<SharedString, FocusHandle>,
    /// The branch switcher's focus, so Down on it can step into the rows.
    branch_focus: FocusHandle,
}

impl EventEmitter<CommitTrailEvent> for CommitTrail {}

impl Focusable for CommitTrail {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

// The release tag and elapsed time sit directly on the interactive row.
// A file or branch name has another layer of tint behind its text.
#[derive(Clone, Copy)]
struct RowInk(Hsla);

impl RowInk {
    fn new(resting: Hsla, cx: &App) -> Self {
        Self(crate::common::held_surface(
            CommitTrail::card_fill(cx),
            resting,
            cx,
        ))
    }

    fn plain(self, ink: Hsla, cx: &App) -> Hsla {
        crate::common::readable(ink, self.0, cx)
    }

    fn tinted(self, ink: Hsla, tint: Hsla, cx: &App) -> Hsla {
        crate::common::readable(ink, self.0.blend(tint), cx)
    }
}

impl CommitTrail {
    /// A trail for this branch.
    pub fn new(
        id: impl Into<SharedString>,
        branch: impl Into<SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            branch: branch.into(),
            branches: Vec::new(),
            commits: Vec::new(),
            open: None,
            unfolded: HashSet::new(),
            cursor: 0,
            has_more: false,
            focus: cx.focus_handle(),
            row_focus: HashMap::new(),
            branch_focus: cx.focus_handle(),
        }
    }

    /// The branches the title can switch between.
    pub fn branches(mut self, branches: &[&str]) -> Self {
        self.branches = branches
            .iter()
            .map(|b| SharedString::from(b.to_string()))
            .collect();
        self
    }

    /// The commits, newest first.
    pub fn commits(mut self, commits: Vec<TrailCommit>) -> Self {
        self.commits = commits;
        self
    }

    /// Older commits exist: the trail runs on past the last one and fades.
    pub fn has_more(mut self, more: bool) -> Self {
        self.has_more = more;
        self
    }

    /// Whether older commits exist; see [`CommitTrail::has_more`].
    pub fn set_has_more(&mut self, more: bool, cx: &mut Context<Self>) {
        if self.has_more != more {
            self.has_more = more;
            cx.notify();
        }
    }

    /// Show another branch's commits.
    pub fn set_branch(
        &mut self,
        branch: impl Into<SharedString>,
        commits: Vec<TrailCommit>,
        cx: &mut Context<Self>,
    ) {
        self.branch = branch.into();
        self.commits = commits;
        self.open = None;
        self.unfolded.clear();
        self.cursor = 0;
        cx.notify();
    }

    /// Replace the commits, keeping what is open where it still exists.
    pub fn set_commits(&mut self, commits: Vec<TrailCommit>, cx: &mut Context<Self>) {
        self.commits = commits;
        self.cursor = self.cursor.min(self.spots().len().saturating_sub(1));
        cx.notify();
    }

    /// Add older commits after the last one, and say whether still older
    /// ones exist.
    pub fn append_commits(
        &mut self,
        commits: Vec<TrailCommit>,
        has_more: bool,
        cx: &mut Context<Self>,
    ) {
        self.commits.extend(commits);
        self.has_more = has_more;
        cx.notify();
    }

    /// The open commit.
    pub fn opened(&self) -> Option<&SharedString> {
        self.open.as_ref()
    }

    /// Whether a merge shows its branch's commits.
    pub fn is_unfolded(&self, merge: &str) -> bool {
        self.unfolded.contains(merge)
    }

    /// Open a commit, or close the open one.
    pub fn open_commit(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if self.open != id {
            self.open = id.clone();
            cx.emit(CommitTrailEvent::Open(id));
            cx.notify();
        }
    }

    /// Fold or unfold a merge.
    pub fn set_unfolded(&mut self, merge: &SharedString, unfolded: bool, cx: &mut Context<Self>) {
        let changed = if unfolded {
            self.unfolded.insert(merge.clone())
        } else {
            self.unfolded.remove(merge)
        };
        if changed {
            if !unfolded {
                // An open commit inside the folded branch closes with it.
                let inside = self
                    .commits
                    .iter()
                    .find(|c| &c.id == merge)
                    .is_some_and(|c| c.commits.iter().any(|s| Some(&s.id) == self.open.as_ref()));
                if inside {
                    self.open_commit(None, cx);
                }
                let top = self.commits.iter().position(|c| &c.id == merge);
                if let Some(top) = top {
                    let spots = self.spots();
                    if let Some(ix) = spots.iter().position(|s| s.top == top && s.sub.is_none()) {
                        self.cursor = self.cursor.min(spots.len().saturating_sub(1));
                        if spots.get(self.cursor).is_some_and(|s| s.top == top) {
                            self.cursor = ix;
                        }
                    }
                }
            }
            cx.emit(CommitTrailEvent::Fold(merge.clone(), unfolded));
            cx.notify();
        }
    }

    fn spots(&self) -> Vec<Spot> {
        let mut out = Vec::new();
        for (top, commit) in self.commits.iter().enumerate() {
            out.push(Spot { top, sub: None });
            if self.unfolded.contains(&commit.id) {
                for sub in 0..commit.commits.len() {
                    out.push(Spot {
                        top,
                        sub: Some(sub),
                    });
                }
            }
        }
        out
    }

    fn commit_at(&self, spot: Spot) -> Option<&TrailCommit> {
        let top = self.commits.get(spot.top)?;
        match spot.sub {
            Some(sub) => top.commits.get(sub),
            None => Some(top),
        }
    }

    /// Press a row: a merge folds, any other commit opens or closes.
    fn press(&mut self, spot: Spot, cx: &mut Context<Self>) {
        let Some(commit) = self.commit_at(spot).cloned() else {
            return;
        };
        if spot.sub.is_none() && !commit.commits.is_empty() {
            let unfolded = !self.unfolded.contains(&commit.id);
            self.set_unfolded(&commit.id, unfolded, cx);
        } else if self.open.as_ref() == Some(&commit.id) {
            self.open_commit(None, cx);
        } else {
            self.open_commit(Some(commit.id.clone()), cx);
        }
    }

    fn row_handle(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.row_focus
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    /// Whether the list or one of its rows holds focus, and not a control
    /// inside an open commit.
    fn list_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
            || self
                .row_focus
                .values()
                .any(|handle| handle.is_focused(window))
    }

    /// Move focus to the row at the cursor.
    fn focus_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let spots = self.spots();
        let Some(spot) = spots.get(self.cursor).copied() else {
            return;
        };
        let Some(id) = self.commit_at(spot).map(|c| c.id.clone()) else {
            return;
        };
        let handle = self.row_handle(&id, cx);
        window.focus(&handle, cx);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() || !self.list_focused(window) {
            return;
        }
        let spots = self.spots();
        if spots.is_empty() {
            return;
        }
        let last = spots.len() - 1;
        match event.keystroke.key.as_str() {
            "down" => self.cursor = (self.cursor + 1).min(last),
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "enter" | "space" => {
                // A focused row takes the key as a click of its own when it
                // comes up; only the list itself presses here.
                if self.focus.is_focused(window) {
                    let spot = spots[self.cursor.min(last)];
                    self.press(spot, cx);
                }
                cx.stop_propagation();
                return;
            }
            "escape" => {
                if self.open.is_some() {
                    self.open_commit(None, cx);
                } else if let Some(spot) = spots.get(self.cursor) {
                    let merge = self.commits[spot.top].id.clone();
                    if self.unfolded.contains(&merge) {
                        self.set_unfolded(&merge, false, cx);
                    } else {
                        return;
                    }
                } else {
                    return;
                }
            }
            _ => return,
        }
        // Focus follows the cursor, also when a folded branch took the
        // focused row away.
        self.focus_cursor(window, cx);
        cx.stop_propagation();
        cx.notify();
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("ct-{}-{part}", self.id).into())
    }

    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    fn render_message(
        &self,
        commit: &TrailCommit,
        small: bool,
        ink: RowInk,
        cx: &App,
    ) -> AnyElement {
        let size = if small { 10.5 } else { 11. };
        h_flex()
            .min_w_0()
            .flex_1()
            .gap(px(4.))
            .overflow_hidden()
            .children(message_parts(&commit.message).into_iter().map(|part| {
                match part {
                    MessagePart::Text(text) => div()
                        .flex_none()
                        .whitespace_nowrap()
                        .child(text.trim().to_string())
                        .into_any_element(),
                    MessagePart::File(name) | MessagePart::Name(name) => {
                        let file = is_file(&name);
                        h_flex()
                            .flex_none()
                            .gap(px(3.))
                            .pl(px(4.))
                            .pr(px(5.))
                            .rounded(corner::md(cx))
                            .bg(look::ink::wash(cx))
                            .border_1()
                            .border_color(look::ink::hairline(cx))
                            .child(
                                Icon::new(if file {
                                    AssetIcon::Document
                                } else {
                                    AssetIcon::Branch
                                })
                                .size(px(11.))
                                .text_color(look::ink::icon(cx)),
                            )
                            .child(
                                div()
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_size(px(size))
                                    .line_height(px(16.))
                                    .text_color(ink.tinted(
                                        look::ink::muted(cx),
                                        look::ink::wash(cx),
                                        cx,
                                    ))
                                    .child(name),
                            )
                            .into_any_element()
                    }
                }
            }))
            .when_some(commit.tag.clone(), |d, tag| {
                d.child(
                    div()
                        .flex_none()
                        .px(px(5.))
                        .rounded(corner::md(cx))
                        .border_1()
                        .border_color(look::ink::hairline(cx))
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(ink.plain(look::ink::subtle(cx), cx))
                        .child(tag),
                )
            })
            .into_any_element()
    }

    fn person(&self, p: &CommitPerson, cx: &App) -> AnyElement {
        let theme = cx.theme();
        h_flex()
            .gap(px(5.))
            .child(if p.agent {
                div()
                    .size(px(8.))
                    .rounded(corner::xs(cx))
                    .bg(p.color.unwrap_or(theme.info))
                    .into_any_element()
            } else {
                Avatar::new()
                    .name(p.name.clone())
                    .with_size(px(14.))
                    .into_any_element()
            })
            .child(div().text_color(look::ink::muted(cx)).child(p.name.clone()))
            .into_any_element()
    }

    fn render_open(&self, commit: &TrailCommit, indent: f32, cx: &App) -> AnyElement {
        let theme = cx.theme().clone();
        let dot = || div().text_color(look::ink::faint(cx)).child("·");
        v_flex()
            .pl(px(indent))
            .pr(px(8.))
            .pb(px(10.))
            .gap(px(4.))
            .text_caption()
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .child(self.person(&commit.author, cx))
                    .when_some(commit.co_author.as_ref(), |d, co| {
                        d.child(div().text_color(look::ink::faint(cx)).child("with"))
                            .child(self.person(co, cx))
                    })
                    .when(!commit.at.is_empty(), |d| {
                        d.child(dot()).child(
                            div()
                                .text_color(look::ink::subtle(cx))
                                .child(commit.at.clone()),
                        )
                    }),
            )
            .when(!commit.sha.is_empty(), |d| {
                d.child(
                    h_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_family(theme.mono_font_family.clone())
                                .text_color(look::ink::muted(cx))
                                .child(commit.sha.clone()),
                        )
                        .child(
                            CopyButton::new(self.key(format!("{}-copy", commit.id)))
                                .value(commit.sha.clone())
                                .tooltip("Copy hash")
                                .accessibility_label(format!("Copy hash {}", commit.sha)),
                        )
                        .when(commit.files > 0, |d| {
                            d.child(dot())
                                .child(div().text_color(look::ink::subtle(cx)).child(
                                    if commit.files == 1 {
                                        "1 file".to_string()
                                    } else {
                                        format!("{} files", commit.files)
                                    },
                                ))
                                .child(
                                    div()
                                        .text_color(theme.success)
                                        .child(format!("+{}", commit.added)),
                                )
                                .child(
                                    div()
                                        .text_color(theme.danger)
                                        .child(format!("\u{2212}{}", commit.removed)),
                                )
                        }),
                )
            })
            .when_some(commit.body.clone(), |d, body| {
                d.child(
                    div()
                        .pt(px(2.))
                        .line_height(px(18.))
                        .text_color(look::ink::muted(cx))
                        .child(body),
                )
            })
            .into_any_element()
    }

    fn render_marker(&self, commit: &TrailCommit, cx: &App) -> AnyElement {
        let theme = cx.theme();
        if commit.pending {
            return div()
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full_style(cx)
                .bg(Self::card_fill(cx))
                .child(Spinner::new().arc().xsmall().color(theme.info))
                .into_any_element();
        }
        div()
            .size(px(16.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full_style(cx)
            // A soft disc over the rail, so the trail does not show through.
            .bg(Self::card_fill(cx).blend(theme.info.opacity(0.16)))
            .child(
                Icon::new(AssetIcon::Checkmark)
                    .size(px(11.))
                    .text_color(theme.info),
            )
            .into_any_element()
    }

    fn render_row(
        &self,
        spot: Spot,
        ix: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let commit = self.commit_at(spot)?.clone();
        let sub = spot.sub.is_some();
        let open = self.open.as_ref() == Some(&commit.id);
        let merge = !sub && !commit.commits.is_empty();
        let unfolded = merge.then(|| self.unfolded.contains(&commit.id));
        let focus = self.row_focus.get(&commit.id)?.clone();
        let row_focused = focus.is_focused(window);
        let at_cursor = self.cursor == ix;
        let dim = self.open.is_some() && !open;
        let spoken = spoken_commit(&commit, open, unfolded);
        let open_fill = look::ink::wash(cx);
        let resting = if open {
            open_fill
        } else {
            cx.theme().transparent
        };
        let ink = RowInk::new(resting, cx);
        // A merge shows whether its branch is folded; the chevron folds it as
        // the row does, leaving focus on the row.
        let fold = unfolded.map(|unfolded| {
            base::Button::new(self.key(format!("{}-fold", commit.id)))
                .accessibility_label(if unfolded {
                    format!("Fold {} commits", commit.commits.len())
                } else {
                    format!("Show {} commits", commit.commits.len())
                })
                .tab_stop(false)
                .focusable(false)
                .flex_none()
                .size(px(20.))
                .rounded(corner::sm(cx))
                .cursor_pointer()
                .press_tint(cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.cursor = ix;
                    this.press(spot, cx);
                }))
                .child(
                    Icon::new(if unfolded {
                        AssetIcon::ChevronUp
                    } else {
                        AssetIcon::ChevronDown
                    })
                    .size(px(12.))
                    .text_color(look::ink::icon(cx)),
                )
        });
        let row = h_flex()
            .id(self.key(format!("row-{}", commit.id)))
            .test_support()
            .role(Role::TreeItem)
            .aria_label(spoken)
            .when_some(unfolded, |d, u| d.aria_expanded(u))
            .aria_selected(at_cursor && self.list_focused(window))
            .track_focus(&focus.tab_stop(at_cursor))
            .h(px(if sub { 24. } else { 32. }))
            .pr(px(8.))
            .pl(px(if sub { 45. } else { 8. }))
            .gap(px(if sub { 12. } else { 15. }))
            .rounded(corner::md(cx))
            .cursor_pointer()
            .map(|d| {
                if open {
                    d.bg(open_fill).press_tint_on(open_fill, cx)
                } else {
                    d.press_tint(cx)
                }
            })
            .when(row_focused, |d| d.focus_ring_style(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = ix;
                this.press(spot, cx);
            }))
            .when(!sub, |d| d.child(self.render_marker(&commit, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .text_size(px(if sub { 13. } else { 14. }))
                    .line_height(px(if sub { 18. } else { 20. }))
                    .text_color(ink.plain(
                        if open {
                            look::ink::strong(cx)
                        } else if !dim && !sub {
                            look::ink::muted(cx)
                        } else {
                            look::ink::subtle(cx)
                        },
                        cx,
                    ))
                    .child(self.render_message(&commit, sub, ink, cx)),
            )
            .when_some(commit.kind.clone().filter(|_| !sub), |d, kind| {
                let color = kind_color(&kind, cx);
                d.child(
                    div()
                        .flex_none()
                        .px(px(7.))
                        .rounded(corner::md(cx))
                        .bg(color.opacity(0.12))
                        .text_color(ink.tinted(color, color.opacity(0.12), cx))
                        .text_size(px(12.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(kind_label(&kind)),
                )
            })
            .child(if commit.pending {
                div()
                    .flex_none()
                    .text_caption()
                    .child(
                        ShimmerText::new("Committing").id(self.key(format!("{}-busy", commit.id))),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex_none()
                    .min_w(px(26.))
                    .text_right()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(ink.plain(look::ink::faint(cx), cx))
                    .child(commit.ago.clone())
                    .into_any_element()
            })
            .children(fold);
        let indent = if sub { 46. } else { 34. };
        Some(
            v_flex()
                .child(row)
                .when(open, |d| d.child(self.render_open(&commit, indent, cx)))
                .into_any_element(),
        )
    }

    fn render_group(
        &self,
        top: usize,
        spots: &[(usize, Spot)],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let first = top == 0;
        let last = top + 1 == self.commits.len();
        let main = spots
            .iter()
            .find(|(_, s)| s.sub.is_none())
            .and_then(|(ix, s)| self.render_row(*s, *ix, window, cx));
        let subs: Vec<AnyElement> = spots
            .iter()
            .filter(|(_, s)| s.sub.is_some())
            .filter_map(|(ix, s)| self.render_row(*s, *ix, window, cx))
            .collect();
        let trail = theme.info;
        let open = !subs.is_empty();
        let line = div()
            .absolute()
            .left(px(TRAIL_X))
            .w(px(2.))
            .bg(trail)
            .top(px(if first { 16. } else { 0. }))
            .map(|d| {
                if open {
                    // An unfolded branch takes the trail out to its own lane
                    // and back, so the main line stops where it bends away.
                    d.h(px(if first { 12. } else { 28. }))
                } else if !last {
                    d.bottom_0()
                } else if self.has_more {
                    d.bottom_0().opacity(0.35)
                } else {
                    d.h(px(if first { 0. } else { 16. }))
                }
            });
        let branch = (!subs.is_empty()).then(|| {
            let bend = canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let x0 = f32::from(bounds.origin.x);
                    let y0 = f32::from(bounds.origin.y);
                    let pts: Vec<(f32, f32)> = (0..=8)
                        .map(|i| {
                            let t = i as f32 / 8.;
                            let e = t * t * (3. - 2. * t);
                            (x0 + TRAIL_X + 1. + (BRANCH_X - TRAIL_X) * e, y0 + 12. * t)
                        })
                        .collect();
                    wire_stroke(&pts, 1.5, trail, window);
                },
            )
            .absolute()
            .top(px(-4.))
            .left_0()
            .w(px(40.))
            .h(px(12.));
            v_flex()
                .relative()
                .pb(px(20.))
                .child(bend)
                .child(
                    div()
                        .absolute()
                        .left(px(BRANCH_X))
                        .top(px(8.))
                        .bottom(px(20.))
                        .w(px(1.5))
                        .bg(trail),
                )
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let x0 = f32::from(bounds.origin.x);
                            let y0 = f32::from(bounds.origin.y);
                            let pts: Vec<(f32, f32)> = (0..=8)
                                .map(|i| {
                                    let t = i as f32 / 8.;
                                    let e = t * t * (3. - 2. * t);
                                    (
                                        x0 + BRANCH_X + 0.75 - (BRANCH_X - TRAIL_X - 0.25) * e,
                                        y0 + 12. * t,
                                    )
                                })
                                .collect();
                            wire_stroke(&pts, 1.5, trail, window);
                        },
                    )
                    .absolute()
                    .bottom(px(8.))
                    .left_0()
                    .w(px(40.))
                    .h(px(12.)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(TRAIL_X))
                        .bottom_0()
                        .h(px(if last && !self.has_more { 0. } else { 8. }))
                        .w(px(2.))
                        .bg(trail),
                )
                .children(subs.into_iter().map(|row| {
                    div()
                        .relative()
                        .child(
                            div()
                                .absolute()
                                .left(px(BRANCH_X - 1.75))
                                .top(px(9.5))
                                .size(px(5.))
                                .rounded_full_style(cx)
                                .bg(trail),
                        )
                        .child(row)
                }))
        });
        v_flex()
            .relative()
            .child(line)
            .children(main)
            .children(branch)
            .into_any_element()
    }
}

impl Render for CommitTrail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spots: Vec<(usize, Spot)> = self.spots().into_iter().enumerate().collect();
        self.cursor = self.cursor.min(spots.len().saturating_sub(1));
        for (_, spot) in &spots {
            if let Some(id) = self.commit_at(*spot).map(|c| c.id.clone()) {
                self.row_handle(&id, cx);
            }
        }
        let groups: Vec<AnyElement> = (0..self.commits.len())
            .map(|top| {
                let mine: Vec<(usize, Spot)> = spots
                    .iter()
                    .filter(|(_, s)| s.top == top)
                    .copied()
                    .collect();
                self.render_group(top, &mine, window, cx)
            })
            .collect();
        let count: usize = self.commits.iter().map(|c| 1 + c.commits.len()).sum();
        let entity = cx.entity().downgrade();
        let branches = self.branches.clone();
        let current = self.branch.clone();
        let title = div()
            .text_body()
            .font_weight(FontWeight::MEDIUM)
            .text_color(look::ink::strong(cx))
            .child(self.branch.clone());
        v_flex()
            .id(self.key("root"))
            .role(Role::Group)
            .aria_label(format!("Commits on {}", self.branch))
            .w_full()
            .pt(px(4.))
            .px(px(8.))
            .pb(px(10.))
            .rounded(corner::xl(cx))
            .bg(Self::card_fill(cx))
            .shadow(look::surface::resting(cx))
            .child(
                h_flex()
                    .h(px(36.))
                    .px(px(8.))
                    .justify_between()
                    .gap(px(8.))
                    // Down on the branch switcher steps into the rows, at
                    // the cursor.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key != "down"
                            || event.keystroke.modifiers.modified()
                            || !this.branch_focus.is_focused(window)
                            || this.commits.is_empty()
                        {
                            return;
                        }
                        this.focus_cursor(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(if branches.len() > 1 {
                        Button::new(self.key("branch"))
                            .track_focus(&self.branch_focus)
                            .ghost()
                            .small()
                            .label(self.branch.clone())
                            .text_color(look::ink::strong(cx))
                            .dropdown_caret(true)
                            .accessibility_label(format!("Branch {}, switch branch", self.branch))
                            .dropdown_menu(move |mut menu, _, _| {
                                for branch in &branches {
                                    let name = branch.clone();
                                    let entity = entity.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(branch.clone())
                                            .checked(*branch == current)
                                            .on_click(move |_, _, cx| {
                                                let name = name.clone();
                                                _ = entity.update(cx, |_, cx| {
                                                    cx.emit(CommitTrailEvent::Branch(name))
                                                });
                                            }),
                                    );
                                }
                                menu
                            })
                            .into_any_element()
                    } else {
                        title.into_any_element()
                    })
                    .child(
                        div()
                            .id(self.key("count"))
                            .test_support()
                            .role(Role::Status)
                            .aria_label(format!("{count} commits"))
                            .text_body()
                            .text_color(look::ink::subtle(cx))
                            .child(if count == 1 {
                                "1 commit".to_string()
                            } else {
                                format!("{count} commits")
                            }),
                    ),
            )
            .child(
                v_flex()
                    .id(self.key("list"))
                    // The rows are the Tab stops; the list holds focus only
                    // when its owner hands it over.
                    .track_focus(&self.focus)
                    .role(Role::Tree)
                    .aria_label(format!("Commits on {}", self.branch))
                    .on_key_down(cx.listener(Self::on_key))
                    .when(self.commits.is_empty(), |d| {
                        d.child(
                            div()
                                .py(px(16.))
                                .text_center()
                                .text_body()
                                .text_color(look::ink::subtle(cx))
                                .child("No commits yet"),
                        )
                    })
                    .children(groups),
            )
            .when(self.has_more && !self.commits.is_empty(), |d| {
                d.child(
                    h_flex().pl(px(26.)).pt(px(4.)).child(
                        Button::new(self.key("more"))
                            .ghost()
                            .small()
                            .label("Show older commits")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(CommitTrailEvent::More))),
                    ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn tags_names_and_timestamps_remain_readable_on_a_held_commit(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use crate::contrast_color_picker::contrast_ratio;
        use isonomic_ui::component::{Theme, ThemeMode, press_fills};

        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let card = CommitTrail::card_fill(cx);
                let wash = look::ink::wash(cx);
                for rest in [cx.theme().transparent, wash] {
                    let ink = RowInk::new(rest, cx);
                    let (hover, held) = press_fills(rest, cx);
                    for state in [rest, hover, held] {
                        let row = card.blend(state);
                        for original in [
                            look::ink::strong(cx),
                            look::ink::muted(cx),
                            look::ink::subtle(cx),
                            look::ink::faint(cx),
                        ] {
                            let text = ink.plain(original, cx);
                            let ratio = contrast_ratio(row.blend(text), row);
                            assert!(
                                ratio >= 4.5,
                                "{mode:?} {original:?} on {row:?} reads at {ratio}"
                            );
                        }
                        let chip = row.blend(wash);
                        let text = ink.tinted(look::ink::muted(cx), wash, cx);
                        let ratio = contrast_ratio(chip.blend(text), chip);
                        assert!(
                            ratio >= 4.5,
                            "{mode:?} reference on {chip:?} reads at {ratio}"
                        );
                    }
                }
            });
        }
    }

    #[test]
    fn backticks_become_file_and_branch_chips() {
        assert_eq!(
            message_parts("Merge `invoice-pdf` into `main`"),
            vec![
                MessagePart::Text("Merge ".into()),
                MessagePart::Name("invoice-pdf".into()),
                MessagePart::Text(" into ".into()),
                MessagePart::Name("main".into()),
            ]
        );
        assert_eq!(
            message_parts("Fix `src/tax.rs`"),
            vec![
                MessagePart::Text("Fix ".into()),
                MessagePart::File("src/tax.rs".into()),
            ]
        );
        assert_eq!(
            message_parts("Odd ` tick"),
            vec![MessagePart::Text("Odd ` tick".into())]
        );
    }

    #[test]
    fn files_need_a_short_extension() {
        assert!(is_file("package.json"));
        assert!(is_file("src/queue.ts"));
        assert!(!is_file("release-3.1"));
        assert!(!is_file(".env"));
        assert!(!is_file("main"));
    }

    #[test]
    fn kinds_read_as_words() {
        assert_eq!(kind_label("feat"), "Feature");
        assert_eq!(kind_label("test"), "Tests");
        assert_eq!(kind_label("ui"), "Ui");
    }

    #[test]
    fn rows_say_who_and_whether_a_merge_is_folded() {
        let merge = TrailCommit::new("m", "Merge `a` into `main`", CommitPerson::new("Lea"))
            .kind("merge")
            .when("5m", "")
            .commits(vec![TrailCommit::new(
                "c",
                "Add a",
                CommitPerson::agent("Builder"),
            )]);
        assert_eq!(
            spoken_commit(&merge, false, Some(false)),
            "Merge a into main, by Lea, merge, 5m ago, 1 commits folded"
        );
        let pending = TrailCommit::new("p", "Try", CommitPerson::new("Lea"))
            .with(CommitPerson::agent("Builder"))
            .pending(true);
        assert_eq!(
            spoken_commit(&pending, true, None),
            "Try, by Lea with Builder, committing, open"
        );
    }
}
