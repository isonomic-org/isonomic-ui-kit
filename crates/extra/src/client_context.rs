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

impl ClientInfo {
    /// A client, the line under its name, and its mark's color.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        color: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: detail.into(),
            color,
        }
    }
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

impl ClientFigure {
    /// A figure, already formatted, and last month's.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        previous: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            previous: previous.into(),
            change: 0.,
            up_is_good: true,
            points: Vec::new(),
        }
    }

    /// The change against last month, in percent.
    pub fn change(mut self, percent: f32) -> Self {
        self.change = percent;
        self
    }

    /// Whether a rise is good news; false for costs and burn.
    pub fn up_is_good(mut self, good: bool) -> Self {
        self.up_is_good = good;
        self
    }

    /// The recent values, oldest first, for the trend line.
    pub fn points(mut self, points: &[f32]) -> Self {
        self.points = points.to_vec();
        self
    }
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

impl EntryKind {
    fn icon(self) -> AssetIcon {
        match self {
            EntryKind::Note => AssetIcon::Chat,
            EntryKind::Report => AssetIcon::Report,
            EntryKind::Files => AssetIcon::Folder,
            EntryKind::Source => AssetIcon::Link,
        }
    }

    fn plural(self) -> &'static str {
        match self {
            EntryKind::Note => "Notes",
            EntryKind::Report => "Reports",
            EntryKind::Files => "Files",
            EntryKind::Source => "Connections",
        }
    }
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

impl ContextEntry {
    /// A note someone wrote; `@[Report]` in the text names a report.
    pub fn note(
        id: impl Into<SharedString>,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, EntryKind::Note, who, when).body(body)
    }

    /// A report someone generated.
    pub fn report(
        id: impl Into<SharedString>,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
        report: impl Into<SharedString>,
    ) -> Self {
        let mut entry = Self::new(id, EntryKind::Report, who, when);
        entry.target = Some(report.into());
        entry
    }

    /// Files someone added.
    pub fn files(
        id: impl Into<SharedString>,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
        files: &[&str],
    ) -> Self {
        let mut entry = Self::new(id, EntryKind::Files, who, when);
        entry.files = files
            .iter()
            .map(|f| SharedString::from(f.to_string()))
            .collect();
        entry
    }

    /// A source that was connected.
    pub fn source(
        id: impl Into<SharedString>,
        when: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        let mut entry = Self::new(id, EntryKind::Source, "", when);
        entry.target = Some(source.into());
        entry
    }

    fn new(
        id: impl Into<SharedString>,
        kind: EntryKind,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            who: who.into(),
            when: when.into(),
            target: None,
            files: Vec::new(),
            body: None,
        }
    }

    fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// The entry id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// What it records.
    pub fn kind(&self) -> EntryKind {
        self.kind
    }
}

/// A report kept for the client.
#[derive(Debug, Clone)]
pub struct ClientReport {
    id: SharedString,
    name: SharedString,
    meta: SharedString,
    summary: SharedString,
}

impl ClientReport {
    /// A report, a line about it, and what it says.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        meta: impl Into<SharedString>,
        summary: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            meta: meta.into(),
            summary: summary.into(),
        }
    }
}

/// A switch on the settings tab.
#[derive(Debug, Clone)]
pub struct ClientSetting {
    id: SharedString,
    label: SharedString,
    hint: SharedString,
    on: bool,
}

impl ClientSetting {
    /// A setting with a line on what it does.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        hint: impl Into<SharedString>,
        on: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: hint.into(),
            on,
        }
    }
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

impl ClientTab {
    const ALL: [ClientTab; 4] = [
        ClientTab::Context,
        ClientTab::Reports,
        ClientTab::Financials,
        ClientTab::Settings,
    ];

    fn word(self) -> &'static str {
        match self {
            ClientTab::Context => "Context",
            ClientTab::Reports => "Reports",
            ClientTab::Financials => "Financials",
            ClientTab::Settings => "Settings",
        }
    }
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

impl EventEmitter<ClientContextEvent> for ClientContext {}

impl Focusable for ClientContext {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ClientContext {
    /// A workspace for this client; `me` is who writes new notes.
    pub fn new(
        client: ClientInfo,
        me: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .placeholder("Add a goal, request or decision")
        });
        let subs = vec![
            cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&composer, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            id: client.id.clone(),
            client,
            clients: Vec::new(),
            synced: "Synced just now".into(),
            figures: Vec::new(),
            picked: None,
            entries: Vec::new(),
            reports: Vec::new(),
            open_report: None,
            source: None,
            settings: Vec::new(),
            me: me.into(),
            tab: ClientTab::Context,
            kind: None,
            search,
            composer,
            added: 0,
            focus: cx.focus_handle(),
            stops: HashMap::new(),
            fig_focus: cx.focus_handle().tab_stop(true),
            sync_focus: cx.focus_handle().tab_stop(true),
            fig_cursor: 0,
            width: Rc::new(Cell::new(0.)),
            _subs: subs,
        }
    }

    /// The clients the switch offers.
    pub fn clients(mut self, clients: Vec<ClientInfo>) -> Self {
        self.clients = clients;
        self
    }

    /// When the numbers last synced, such as "Synced 3m ago".
    pub fn synced(mut self, synced: impl Into<SharedString>) -> Self {
        self.synced = synced.into();
        self
    }

    /// The headline figures.
    pub fn figures(mut self, figures: Vec<ClientFigure>) -> Self {
        self.figures = figures;
        self
    }

    /// The timeline, newest first.
    pub fn entries(mut self, entries: Vec<ContextEntry>) -> Self {
        self.entries = entries;
        self
    }

    /// The reports.
    pub fn reports(mut self, reports: Vec<ClientReport>) -> Self {
        self.reports = reports;
        self
    }

    /// The connected source, with a line on what it does.
    pub fn source(mut self, name: impl Into<SharedString>, hint: impl Into<SharedString>) -> Self {
        self.source = Some((name.into(), hint.into()));
        self
    }

    /// The switches on the settings tab.
    pub fn settings(mut self, settings: Vec<ClientSetting>) -> Self {
        self.settings = settings;
        self
    }

    /// The tab to open on.
    pub fn tab(mut self, tab: ClientTab) -> Self {
        self.tab = tab;
        self
    }

    /// Show another client with its own figures and timeline.
    pub fn set_client(
        &mut self,
        client: ClientInfo,
        figures: Vec<ClientFigure>,
        entries: Vec<ContextEntry>,
        cx: &mut Context<Self>,
    ) {
        self.client = client;
        self.figures = figures;
        self.entries = entries;
        self.picked = None;
        cx.notify();
    }

    /// Say when the numbers last synced.
    pub fn set_synced(&mut self, synced: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.synced = synced.into();
        cx.notify();
    }

    /// Open a tab.
    pub fn set_tab(&mut self, tab: ClientTab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    /// The timeline as it stands, newest first.
    pub fn timeline(&self) -> &[ContextEntry] {
        &self.entries
    }

    /// The tab open now.
    pub fn current_tab(&self) -> ClientTab {
        self.tab
    }

    /// The figure picked, if any.
    pub fn picked(&self) -> Option<&SharedString> {
        self.picked.as_ref()
    }

    /// Make sure every report has its own tab stop.
    fn ensure_stops(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = self
            .reports
            .iter()
            .map(|r| SharedString::from(format!("report-{}", r.id)))
            .collect();
        for id in ids {
            self.stops
                .entry(id)
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
    }

    fn stop(&self, part: &str) -> Option<FocusHandle> {
        self.stops.get(part).cloned()
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("cctx-{}-{part}", self.id).into())
    }

    fn add_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.added += 1;
        let id: SharedString = format!("added-{}", self.added).into();
        self.entries.insert(
            0,
            ContextEntry::note(id, self.me.clone(), "just now", text.clone()),
        );
        self.composer
            .update(cx, |c, cx| c.set_value("", window, cx));
        cx.emit(ClientContextEvent::Added(text.into()));
        cx.notify();
    }

    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    fn render_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().downgrade();
        let clients = self.clients.clone();
        let current = self.client.id.clone();
        h_flex()
            .flex_wrap()
            .gap(px(12.))
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(220.))
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_none()
                            .size(px(36.))
                            .rounded(corner::container(cx))
                            .bg(self.client.color)
                            .text_size(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(isonomic_ui::hsla(0., 0., 1., 1.))
                            .child(self.client.name.chars().next().unwrap_or('?').to_string()),
                    )
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(self.client.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(look::ink::subtle(cx))
                                    .child(self.client.detail.clone()),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    // The two buttons read as a small toolbar: the arrows,
                    // Home and End move between them, and Escape steps out.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let on_sync = this.sync_focus.is_focused(window);
                        let two = !this.clients.is_empty();
                        match event.keystroke.key.as_str() {
                            "right" | "down" | "left" | "up" if two => {
                                if on_sync {
                                    window.focus_next(cx);
                                } else {
                                    this.sync_focus.focus(window, cx);
                                }
                            }
                            "end" if two && on_sync => window.focus_next(cx),
                            "home" if two && !on_sync => this.sync_focus.focus(window, cx),
                            "escape"
                                if this.picked.is_none()
                                    && this.search.read(cx).value().is_empty() =>
                            {
                                this.focus.focus(window, cx);
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(
                        Button::new(self.key("sync"))
                            .track_focus(&self.sync_focus)
                            .small()
                            .outline()
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .size(px(6.))
                                            .rounded_full_style(cx)
                                            .bg(look::ink::faint(cx)),
                                    )
                                    .child(
                                        div()
                                            .text_color(look::ink::muted(cx))
                                            .child(self.synced.clone()),
                                    )
                                    .child(
                                        Icon::new(AssetIcon::Renew)
                                            .size(px(13.))
                                            .text_color(look::ink::icon(cx)),
                                    ),
                            )
                            .accessibility_label(format!("{}, sync now", self.synced))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ClientContextEvent::Sync))),
                    )
                    .when(!self.clients.is_empty(), |d| {
                        d.child(
                            Button::new(self.key("switch"))
                                .small()
                                .outline()
                                .child(
                                    h_flex().gap(px(6.)).child("Switch client").child(
                                        Icon::new(AssetIcon::ChevronSort)
                                            .size(px(13.))
                                            .text_color(look::ink::icon(cx)),
                                    ),
                                )
                                .accessibility_label("Switch client")
                                .dropdown_menu(move |mut menu, _, _| {
                                    for client in &clients {
                                        let id = client.id.clone();
                                        let entity = entity.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new(client.name.clone())
                                                .id(SharedString::from(format!(
                                                    "client-{}",
                                                    client.id
                                                )))
                                                .checked(client.id == current)
                                                .on_click(move |_, _, cx| {
                                                    let id = id.clone();
                                                    _ = entity.update(cx, |_, cx| {
                                                        cx.emit(ClientContextEvent::Switch(id))
                                                    });
                                                }),
                                        );
                                    }
                                    menu
                                }),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_figures(
        &self,
        four: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let count = self.figures.len();
        let cursor = self.fig_cursor.min(count.saturating_sub(1));
        let cards: Vec<AnyElement> = self
            .figures
            .iter()
            .enumerate()
            .map(|(ix, figure)| {
                let id = figure.id.clone();
                let key = self.key(format!("fig-{id}"));
                let (hover, on_hover) = look::tracked_hover(key.clone(), true, window, cx);
                let picked = self.picked.as_ref() == Some(&figure.id);
                let dim = self.picked.is_some() && !picked;
                let good = (figure.change >= 0.) == figure.up_is_good;
                let line = if figure.change.abs() < 0.05 {
                    look::ink::faint_mark(cx)
                } else if good {
                    theme.info
                } else {
                    theme.danger
                };
                let points = figure.points.clone();
                let fill = Self::card_fill(cx);
                let spark = canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let pts: Vec<(f32, f32)> = spark_points(&points, SPARK_W, SPARK_H)
                            .into_iter()
                            .map(|(x, y)| {
                                (
                                    f32::from(bounds.origin.x) + x,
                                    f32::from(bounds.origin.y) + y,
                                )
                            })
                            .collect();
                        wire_stroke(&pts, 1.5, line, window);
                        if let Some(&last) = pts.last() {
                            wire_port(last, fill, line, window);
                        }
                    },
                )
                .w(px(SPARK_W))
                .h(px(SPARK_H));
                // The strip is one Tab stop: the ring marks the figure the
                // arrows, Home and End are on.
                let focused = ix == cursor
                    && self.fig_focus.is_focused(window)
                    && window.last_input_was_keyboard();
                let (_, held) = isonomic_ui::component::press_fills(fill, cx);
                v_flex()
                    .id(key)
                    .test_support()
                    .when(focused, |d| d.focus_ring_style(window, cx))
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {}, {} against last month{}",
                        figure.label,
                        figure.value,
                        signed(figure.change),
                        if picked { ", picked" } else { "" }
                    ))
                    .aria_selected(picked)
                    .min_w_0()
                    .flex_1()
                    .gap(px(8.))
                    .p(px(16.))
                    .rounded(corner::container(cx))
                    .bg(fill)
                    .shadow(look::mix_shadows(
                        &look::surface::resting(cx),
                        &look::surface::resting_hover(cx),
                        hover.max(if picked { 1. } else { 0. }),
                    ))
                    .opacity(if dim { 0.5 + 0.3 * hover } else { 1. })
                    .cursor_pointer()
                    .active(move |s| s.bg(held))
                    .on_hover(on_hover)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.fig_cursor = ix;
                        this.fig_focus.focus(window, cx);
                        this.picked = if this.picked.as_ref() == Some(&id) {
                            None
                        } else {
                            Some(id.clone())
                        };
                        cx.notify();
                    }))
                    .child(
                        div()
                            .truncate()
                            .text_body()
                            .text_color(look::ink::muted(cx))
                            .child(figure.label.clone()),
                    )
                    .child(
                        h_flex()
                            .items_end()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(figure.value.clone()),
                            )
                            .child(div().mb(px(3.)).child(spark)),
                    )
                    .into_any_element()
            })
            .collect();
        let mut grid = v_flex()
            .id(self.key("figures"))
            .track_focus(&self.fig_focus)
            .role(Role::Group)
            .aria_label("Figures")
            .aria_description("Arrow keys move between figures, Enter picks one.")
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let last = count.saturating_sub(1);
                let at = this.fig_cursor.min(last);
                let to = match event.keystroke.key.as_str() {
                    "right" | "down" => (at + 1).min(last),
                    "left" | "up" => at.saturating_sub(1),
                    "home" => 0,
                    "end" => last,
                    "enter" | "space" => {
                        if let Some(figure) = this.figures.get(at) {
                            let id = figure.id.clone();
                            this.picked = if this.picked.as_ref() == Some(&id) {
                                None
                            } else {
                                Some(id)
                            };
                            cx.notify();
                        }
                        cx.stop_propagation();
                        return;
                    }
                    _ => return,
                };
                cx.stop_propagation();
                if to != at {
                    this.fig_cursor = to;
                    cx.notify();
                }
            }))
            .gap(px(12.));
        let per_row = if four { 4 } else { 2 };
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let mut row = h_flex().gap(px(12.));
            for _ in 0..per_row {
                row = row.children(cards.next());
            }
            grid = grid.child(row);
        }
        grid.into_any_element()
    }

    /// Show the Reports tab with the report of this name open.
    fn open_report_named(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(report) = self.reports.iter().find(|r| r.name.as_ref() == name) {
            self.open_report = Some(report.id.clone());
        }
        self.set_tab(ClientTab::Reports, cx);
    }

    fn render_note_body(&self, owner: &str, text: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let chip = theme.info.opacity(0.14);
        let (hover, held) = isonomic_ui::component::press_fills(chip, cx);
        h_flex()
            .flex_wrap()
            .items_center()
            .text_body()
            .text_color(look::ink::strong(cx))
            .children(
                pieces(text)
                    .into_iter()
                    .enumerate()
                    .flat_map(|(ix, (report, run))| {
                        if report {
                            let jump = run.clone();
                            vec![
                                h_flex()
                                    .id(self.key(format!("chip-{owner}-{ix}")))
                                    .role(Role::Link)
                                    .aria_label(format!("Open {run}"))
                                    .key_stop(cx)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .active(move |s| s.bg(held))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_report_named(&jump, cx)
                                    }))
                                    .h(px(20.))
                                    .mx(px(2.))
                                    .pl(px(5.))
                                    .pr(px(6.))
                                    .gap(px(4.))
                                    .rounded(corner::sm(cx))
                                    .bg(chip)
                                    .text_color(theme.info)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(
                                        Icon::new(AssetIcon::Document)
                                            .size(px(12.))
                                            .text_color(theme.info),
                                    )
                                    .child(run)
                                    .into_any_element(),
                            ]
                        } else {
                            run.split_inclusive(' ')
                                .map(|word| {
                                    div()
                                        .whitespace_nowrap()
                                        .child(word.to_string())
                                        .into_any_element()
                                })
                                .collect()
                        }
                    }),
            )
            .into_any_element()
    }

    fn render_entry(
        &self,
        entry: &ContextEntry,
        last: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = self.key(format!("entry-{}", entry.id));
        let (hover, on_hover) = look::tracked_hover(key.clone(), true, window, cx);
        let strong = look::ink::strong(cx);
        let muted = look::ink::muted(cx);
        let name = |text: SharedString| {
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(strong)
                .child(text)
        };
        let reference = |text: SharedString| {
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(strong)
                .underline()
                .child(text)
        };
        let mut line = h_flex().flex_wrap().gap(px(4.)).text_color(muted);
        let spoken;
        match entry.kind {
            EntryKind::Note => {
                line = line.child(name(entry.who.clone())).child("added context");
                spoken = format!("{} added context, {}", entry.who, entry.when);
            }
            EntryKind::Report => {
                let report = entry.target.clone().unwrap_or_default();
                let jump = report.clone();
                line =
                    line.child(name(entry.who.clone()))
                        .child("generated")
                        .child(
                            reference(report.clone())
                                .id(self.key(format!("ref-{}", entry.id)))
                                .rounded(corner::xs(cx))
                                .cursor_pointer()
                                .press_tint(cx)
                                .role(Role::Link)
                                .aria_label(format!("Open {report}"))
                                .key_stop(cx)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_report_named(&jump, cx)
                                })),
                        );
                spoken = format!("{} generated {report}, {}", entry.who, entry.when);
            }
            EntryKind::Files => {
                line = line.child(name(entry.who.clone())).child("added");
                for (i, file) in entry.files.iter().enumerate() {
                    if i > 0 {
                        line = line.child(if i + 1 == entry.files.len() {
                            "and"
                        } else {
                            ","
                        });
                    }
                    // A file wears its type's colour: red for a PDF,
                    // green for a spreadsheet, quiet for anything else.
                    let lower = file.to_lowercase();
                    let (glyph, tint) = if lower.ends_with(".pdf") {
                        (AssetIcon::DocumentPdf, cx.theme().danger)
                    } else if [".xlsx", ".xls", ".csv"]
                        .iter()
                        .any(|ext| lower.ends_with(ext))
                    {
                        (AssetIcon::DataTable, cx.theme().success)
                    } else {
                        (AssetIcon::Document, muted)
                    };
                    line = line.child(
                        h_flex()
                            .gap(px(4.))
                            .child(Icon::new(glyph).size(px(12.)).text_color(tint))
                            .child(reference(file.clone())),
                    );
                }
                spoken = format!(
                    "{} added {}, {}",
                    entry.who,
                    entry.files.join(", "),
                    entry.when
                );
            }
            EntryKind::Source => {
                let source = entry.target.clone().unwrap_or_default();
                line = line.child("Connected").child(name(source.clone()));
                spoken = format!("Connected {source}, {}", entry.when);
            }
        }
        let remove_id = entry.id.clone();
        h_flex()
            .id(key)
            .test_support()
            .role(Role::ListItem)
            .aria_label(spoken)
            .items_start()
            .gap(px(12.))
            .on_hover(on_hover)
            .child(
                v_flex().flex_none().items_center().self_stretch().child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(corner::lg(cx))
                        .bg(Self::card_fill(cx))
                        .shadow(look::surface::resting(cx))
                        .child(
                            Icon::new(entry.kind.icon())
                                .size(px(14.))
                                .text_color(look::ink::icon(cx)),
                        ),
                ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .pt(px(4.))
                    .pb(px(if last { 0. } else { 16. }))
                    .child(
                        h_flex()
                            .items_start()
                            .gap(px(8.))
                            .text_body()
                            .when(!entry.who.is_empty(), |d| {
                                d.child(Avatar::new().name(entry.who.clone()).with_size(px(20.)))
                            })
                            .child(
                                line.child(
                                    div()
                                        .ml(px(4.))
                                        .text_size(px(12.))
                                        .text_color(look::ink::subtle(cx))
                                        .child(entry.when.clone()),
                                )
                                .flex_1()
                                .min_w_0(),
                            )
                            .when(entry.kind == EntryKind::Note, |d| {
                                d.child(
                                    div().opacity(hover).child(
                                        Button::new(self.key(format!("remove-{}", entry.id)))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(AssetIcon::Close))
                                            .accessibility_label("Remove note")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.entries.retain(|e| e.id != remove_id);
                                                cx.emit(ClientContextEvent::Removed(
                                                    remove_id.clone(),
                                                ));
                                                cx.notify();
                                            })),
                                    ),
                                )
                            }),
                    )
                    .children(entry.body.as_ref().map(|b| {
                        div()
                            .mt(px(2.))
                            .child(self.render_note_body(&entry.id, b, cx))
                    })),
            )
            .into_any_element()
    }

    /// The search and the kind filter, on the tab row's end.
    fn render_find(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().downgrade();
        let kind = self.kind;
        h_flex()
            .gap(px(8.))
            .child(
                div().w(px(180.)).min_w_0().child(
                    Input::new(&self.search)
                        .id(self.key("find"))
                        .accessibility_label("Find in context")
                        .small()
                        .prefix(
                            Icon::new(AssetIcon::Search)
                                .size(px(14.))
                                .text_color(look::ink::icon(cx)),
                        ),
                ),
            )
            .child(
                Button::new(self.key("kind"))
                    .small()
                    .outline()
                    .icon(Icon::new(AssetIcon::Filter))
                    .label(kind.map_or("All", |k| k.plural()))
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        let choices = [
                            None,
                            Some(EntryKind::Note),
                            Some(EntryKind::Report),
                            Some(EntryKind::Files),
                            Some(EntryKind::Source),
                        ];
                        for choice in choices {
                            let entity = entity.clone();
                            menu = menu.item(
                                PopupMenuItem::new(choice.map_or("All", |k| k.plural()))
                                    .id(SharedString::from(format!(
                                        "kind-{}",
                                        choice.map_or("all", |k| k.plural())
                                    )))
                                    .checked(kind == choice)
                                    .on_click(move |_, _, cx| {
                                        _ = entity.update(cx, |this, cx| {
                                            this.kind = choice;
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu
                    }),
            )
            .into_any_element()
    }

    fn render_context(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let query = self.search.read(cx).value();
        let shown: Vec<ContextEntry> = self
            .entries
            .iter()
            .filter(|e| keeps(e, &query, self.kind))
            .cloned()
            .collect();
        let can_add = !self.composer.read(cx).value().trim().is_empty();
        let submit = submit_keys();
        let count = shown.len();
        let items: Vec<AnyElement> = shown
            .iter()
            .enumerate()
            .map(|(i, e)| self.render_entry(e, i + 1 == count, window, cx))
            .collect();
        v_flex()
            .gap(px(16.))
            .child(
                h_flex()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        div()
                            .mt(px(8.))
                            .child(Avatar::new().name(self.me.clone()).with_size(px(28.))),
                    )
                    .child(
                        v_flex()
                            .id(self.key("composer"))
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                // The shortcut the hint shows adds the note.
                                if event.keystroke.key == "enter"
                                    && event.keystroke.modifiers.secondary(cx)
                                {
                                    cx.stop_propagation();
                                    this.add_note(window, cx);
                                }
                            }))
                            .rounded(corner::container(cx))
                            .bg(Self::card_fill(cx))
                            .shadow(look::surface::resting(cx))
                            .child(
                                Textarea::new(&self.composer)
                                    .appearance(false)
                                    .aria_label("New context"),
                            )
                            .child(
                                h_flex()
                                    .p(px(6.))
                                    .child(
                                        Button::new(self.key("attach"))
                                            .ghost()
                                            .small()
                                            .icon(Icon::new(AssetIcon::Attachment))
                                            .accessibility_label("Attach a file"),
                                    )
                                    .child(div().flex_1())
                                    .child(div().mr(px(8.)).child(KeyHint::new(submit)))
                                    .child(
                                        Button::new(self.key("add"))
                                            .small()
                                            .primary()
                                            .label("Add context")
                                            .disabled(!can_add)
                                            // A disabled button keeps its fill, only faded.
                                            .when(!can_add, |b| {
                                                b.bg(look::ink::strong(cx))
                                                    .text_color(cx.theme().background)
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.add_note(window, cx)
                                            })),
                                    ),
                            ),
                    ),
            )
            .child(if items.is_empty() {
                div()
                    .py(px(32.))
                    .text_center()
                    .text_size(px(13.))
                    .text_color(look::ink::subtle(cx))
                    .child("Nothing matches")
                    .into_any_element()
            } else {
                v_flex()
                    .id(self.key("timeline"))
                    .role(Role::List)
                    .aria_label("Context timeline")
                    .pt(px(8.))
                    .children(items)
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_reports(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap(px(2.))
            .children(self.reports.iter().map(|report| {
                let open = self.open_report.as_ref() == Some(&report.id);
                let focused = self
                    .stop(&format!("report-{}", report.id))
                    .is_some_and(|h| h.is_focused(window))
                    && window.last_input_was_keyboard();
                let id = report.id.clone();
                v_flex()
                    .rounded(corner::lg(cx))
                    .when(open, |d| d.bg(look::ink::wash(cx)))
                    .child(
                        h_flex()
                            .id(self.key(format!("report-{}", report.id)))
                            .test_support()
                            .when_some(self.stop(&format!("report-{}", report.id)), |d, h| {
                                d.track_focus(&h)
                            })
                            .when(focused, |d| d.focus_ring_style(window, cx))
                            .role(Role::Button)
                            .aria_label(format!(
                                "{}, {}",
                                report.name,
                                if open { "open" } else { "closed" }
                            ))
                            .aria_expanded(open)
                            .min_h(px(56.))
                            .p(px(8.))
                            .gap(px(12.))
                            .rounded(corner::lg(cx))
                            .cursor_pointer()
                            .when(!open, |d| d.hover(|s| s.bg(look::ink::wash(cx))))
                            .active(|s| s.bg(look::ink::wash_strong(cx)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_report = if this.open_report.as_ref() == Some(&id) {
                                    None
                                } else {
                                    Some(id.clone())
                                };
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_none()
                                    .size(px(32.))
                                    .rounded(corner::lg(cx))
                                    .bg(Self::card_fill(cx))
                                    .shadow(look::surface::resting(cx))
                                    .child(
                                        Icon::new(AssetIcon::Report)
                                            .size(px(16.))
                                            .text_color(look::ink::icon(cx)),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_body()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look::ink::strong(cx))
                                            .child(report.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_caption()
                                            .text_color(look::ink::subtle(cx))
                                            .child(report.meta.clone()),
                                    ),
                            )
                            .child(
                                Icon::new(if open {
                                    AssetIcon::ChevronUp
                                } else {
                                    AssetIcon::ChevronDown
                                })
                                .size(px(16.))
                                .text_color(look::ink::icon(cx)),
                            ),
                    )
                    .when(open, |d| {
                        d.child(
                            div()
                                .px(px(52.))
                                .pb(px(14.))
                                .text_body()
                                .text_color(look::ink::muted(cx))
                                .child(report.summary.clone()),
                        )
                    })
            }))
            .into_any_element()
    }

    fn render_financials(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        v_flex()
            .gap(px(2.))
            .children(self.figures.iter().map(|figure| {
                let good = (figure.change >= 0.) == figure.up_is_good;
                let tone = if good { theme.success } else { theme.danger };
                let picked = self.picked.as_ref() == Some(&figure.id);
                let id = figure.id.clone();
                h_flex()
                    .id(self.key(format!("fin-{}", figure.id)))
                    .test_support()
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {}, previous month {}, {}",
                        figure.label,
                        figure.value,
                        figure.previous,
                        signed(figure.change)
                    ))
                    .min_h(px(56.))
                    .p(px(8.))
                    .gap(px(16.))
                    .rounded(corner::lg(cx))
                    .cursor_pointer()
                    .when(picked, |d| d.bg(look::ink::wash(cx)))
                    .hover(|s| s.bg(look::ink::wash(cx)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.picked = if this.picked.as_ref() == Some(&id) {
                            None
                        } else {
                            Some(id.clone())
                        };
                        cx.notify();
                    }))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(figure.label.clone()),
                            )
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(look::ink::subtle(cx))
                                    .child(format!("Previous month {}", figure.previous)),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(figure.value.clone()),
                            )
                            .child(
                                div()
                                    .px(px(5.))
                                    .rounded(corner::sm(cx))
                                    .bg(tone.opacity(0.14))
                                    .text_size(px(11.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(tone)
                                    .child(signed(figure.change)),
                            ),
                    )
            }))
            .into_any_element()
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let row = |label: SharedString, hint: SharedString, end: AnyElement| {
            h_flex()
                .min_h(px(56.))
                .p(px(8.))
                .gap(px(16.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(label),
                        )
                        .child(
                            div()
                                .text_caption()
                                .text_color(look::ink::subtle(cx))
                                .child(hint),
                        ),
                )
                .child(end)
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some((name, hint)) = &self.source {
            rows.push(
                row(
                    name.clone(),
                    hint.clone(),
                    Button::new(self.key("disconnect"))
                        .small()
                        .ghost()
                        .label("Disconnect")
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.emit(ClientContextEvent::Disconnect)),
                        )
                        .into_any_element(),
                )
                .into_any_element(),
            );
        }
        for (ix, setting) in self.settings.iter().enumerate() {
            let id = setting.id.clone();
            rows.push(
                row(
                    setting.label.clone(),
                    setting.hint.clone(),
                    Switch::new(self.key(format!("set-{}", setting.id)))
                        .checked(setting.on)
                        .accessibility_label(setting.label.clone())
                        .on_click(cx.listener(move |this, on: &bool, _, cx| {
                            if let Some(s) = this.settings.get_mut(ix) {
                                s.on = *on;
                            }
                            cx.emit(ClientContextEvent::Setting(id.clone(), *on));
                            cx.notify();
                        }))
                        .into_any_element(),
                )
                .into_any_element(),
            );
        }
        v_flex().gap(px(2.)).children(rows).into_any_element()
    }
}

impl Render for ClientContext {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.width.get();
        let four = width == 0. || width >= FOUR_ACROSS;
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
        self.ensure_stops(cx);
        let head = self.render_head(cx);
        let find = self.render_find(cx);
        let figures = self.render_figures(four, window, cx);
        let body = match self.tab {
            ClientTab::Context => self.render_context(window, cx),
            ClientTab::Reports => self.render_reports(window, cx),
            ClientTab::Financials => self.render_financials(cx),
            ClientTab::Settings => self.render_settings(cx),
        };
        let entity = cx.entity().downgrade();
        let (_, tab_held) = isonomic_ui::component::press_fills(gpui::transparent_black(), cx);
        let selected = ClientTab::ALL
            .iter()
            .position(|t| *t == self.tab)
            .unwrap_or(0);
        v_flex()
            .id(self.key("root"))
            .track_focus(&self.focus)
            // Escape lets go of a picked figure, then clears the search, then
            // steps out of the figure strip.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                if this.picked.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                } else if !this.search.read(cx).value().is_empty() {
                    cx.stop_propagation();
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    cx.notify();
                } else if this.fig_focus.is_focused(window) {
                    // Then it steps out of the figure strip.
                    cx.stop_propagation();
                    this.focus.focus(window, cx);
                    cx.notify();
                }
            }))
            .role(Role::Group)
            .aria_label(format!("{} workspace", self.client.name))
            .relative()
            .w_full()
            .gap(px(16.))
            .child(ruler)
            .child(head)
            .child(figures)
            .child(
                v_flex()
                    .p(px(12.))
                    .rounded(corner::xl(cx))
                    .bg(Self::card_fill(cx))
                    .shadow(look::surface::resting(cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(
                                TabBar::new(self.key("tabs"))
                                    .segmented()
                                    .small()
                                    .activate_on_focus(true)
                                    .selected_index(selected)
                                    .children(ClientTab::ALL.map(|t| {
                                        Tab::new().label(t.word()).active(move |s| s.bg(tab_held))
                                    }))
                                    .on_click(move |ix: &usize, _, cx| {
                                        let tab = ClientTab::ALL[*ix];
                                        _ = entity.update(cx, |this, cx| this.set_tab(tab, cx));
                                    }),
                            )
                            .child(div().flex_1())
                            .when(self.tab == ClientTab::Context, |d| d.child(find)),
                    )
                    .child(div().pt(px(16.)).px(px(4.)).pb(px(4.)).child(body)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_split_into_text_and_report_names() {
        assert_eq!(
            pieces("Every figure in the @[Monthly P&L] in euros"),
            vec![
                (false, "Every figure in the ".to_string()),
                (true, "Monthly P&L".to_string()),
                (false, " in euros".to_string()),
            ]
        );
        assert_eq!(pieces("plain"), vec![(false, "plain".to_string())]);
        assert_eq!(
            pieces("open @[ended"),
            vec![(false, "open @[ended".to_string())]
        );
    }

    #[test]
    fn changes_carry_a_real_sign() {
        assert_eq!(signed(7.44), "+7.4%");
        assert_eq!(signed(-13.3), "\u{2212}13.3%");
    }

    #[test]
    fn the_timeline_filters_by_kind_and_words() {
        let note = ContextEntry::note("a", "Ada", "today", "Renewal talks in November");
        let files = ContextEntry::files("b", "Ben", "2d ago", &["budget.pdf"]);
        assert!(keeps(&note, "renewal", None));
        assert!(!keeps(&note, "renewal", Some(EntryKind::Files)));
        assert!(keeps(&files, "BUDGET", Some(EntryKind::Files)));
        assert!(!keeps(&files, "renewal", None));
    }

    #[test]
    fn trend_lines_fill_their_box() {
        let pts = spark_points(&[1., 3., 2.], 56., 22.);
        assert_eq!(pts.len(), 3);
        assert_eq!(pts[0], (2., 20.));
        assert_eq!(pts[1], (28., 2.));
        assert!(spark_points(&[1.], 56., 22.).is_empty());
    }
}
