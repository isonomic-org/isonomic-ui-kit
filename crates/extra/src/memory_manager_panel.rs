// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Memory manager panel: what an assistant remembers, to search, edit, pause or remove, with undo.
//!
//! Each remembered item shows what it says, where it came from and when it
//! last changed. Search narrows the list as you type. Edit opens the item in
//! place with Save and Cancel; pause keeps an item but stops it being used;
//! remove takes it out, with an undo line until the next change. The panel
//! reports each of these and shows whatever items its owner passes back.
//!
//! Items can carry a scope, such as one person, a workspace or a project.
//! When any do, tabs above the list filter by scope with a count each, every
//! row names its scope, editing offers to move an item to another scope,
//! and a filtered scope can be forgotten as a whole after a confirm step.
//! While editing, Enter saves, Shift with Enter starts a new line and
//! Escape cancels.
//!
//! The header holds the count and a switch that turns the whole memory off.
//! Rows sit under a heading for their scope and can be marked pinned, new or
//! paused. A last row adds something new, and the footer holds Undo for a
//! few seconds after something is forgotten.
//!
//! The switch and the New memory row can each be hidden, for an owner that
//! keeps neither. A bare panel drops its own title and card and fills the
//! page it sits on; its search, tabs and footer line can be hidden too, so a
//! page with its own head drives the list with `set_query` and `set_scope`.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::look::corner;
use isonomic_ui::base::{Presence, PressableExt as _, Transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    look,
    rolling_number::RollingNumber,
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use isonomic_ui::{
    AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable as _, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas,
    div, prelude::FluentBuilder as _, px,
};

use crate::common::{
    KeyStopExt as _, Tone, ease_out, hover_state, icon_tile, over, resting_shadow, track_hover,
};

/// How long Undo stays in the footer after something is forgotten.
pub const UNDO_WINDOW: Duration = Duration::from_secs(5);

/// One remembered item.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryItem {
    /// Identifies it.
    pub id: SharedString,
    /// What it says.
    pub text: SharedString,
    /// Where it came from, such as a conversation's name.
    pub source: SharedString,
    /// When it last changed, as written.
    pub updated: SharedString,
    /// Whether it's kept but not used.
    pub paused: bool,
    /// Who or what it applies to, such as a person, a workspace or a
    /// project; empty for none.
    pub scope: SharedString,
    /// Whether it's pinned, shown with a pin by its scope.
    pub pinned: bool,
    /// Whether it was added during this session, shown with a New pill.
    pub fresh: bool,
}

impl MemoryItem {
    /// Create an item in use.
    pub fn new(
        id: impl Into<SharedString>,
        text: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            source: source.into(),
            updated: SharedString::default(),
            paused: false,
            scope: SharedString::default(),
            pinned: false,
            fresh: false,
        }
    }

    /// Pin it.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Mark it as added during this session.
    pub fn fresh(mut self, fresh: bool) -> Self {
        self.fresh = fresh;
        self
    }

    /// Say when it last changed.
    pub fn updated(mut self, when: impl Into<SharedString>) -> Self {
        self.updated = when.into();
        self
    }

    /// Pause it.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// Say who or what it applies to.
    pub fn scope(mut self, scope: impl Into<SharedString>) -> Self {
        self.scope = scope.into();
        self
    }
}

/// What the panel reports.
#[derive(Debug, Clone, PartialEq)]
pub enum MemoryEvent {
    /// An item's text was changed.
    Edited {
        /// Which item.
        id: SharedString,
        /// Its new text.
        text: SharedString,
    },
    /// An item was paused (`true`) or resumed.
    Paused {
        /// Which item.
        id: SharedString,
        /// Whether it's paused now.
        paused: bool,
    },
    /// An item was removed.
    Removed(SharedString),
    /// The last removal was undone.
    Undo(SharedString),
    /// An item was moved to another scope while being edited.
    Rescoped {
        /// Which item.
        id: SharedString,
        /// Its new scope.
        scope: SharedString,
    },
    /// Everything in a scope was forgotten at once, after a confirm step.
    ForgotScope {
        /// Which scope.
        scope: SharedString,
        /// The items it held.
        ids: Vec<SharedString>,
    },
    /// Something new was written down to remember.
    Added {
        /// What to remember.
        text: SharedString,
        /// The scope being shown, if one was picked.
        scope: Option<SharedString>,
    },
    /// The assistant was told to use its memory (`true`) or leave it alone.
    Used(bool),
}

/// The scopes the items use, in first-seen order, with how many items each
/// holds. Items without a scope are not counted.
pub fn scopes_of(items: &[MemoryItem]) -> Vec<(SharedString, usize)> {
    let mut scopes: Vec<(SharedString, usize)> = Vec::new();
    for item in items.iter().filter(|i| !i.scope.is_empty()) {
        match scopes.iter_mut().find(|(scope, _)| *scope == item.scope) {
            Some((_, count)) => *count += 1,
            None => scopes.push((item.scope.clone(), 1)),
        }
    }
    scopes
}

/// What a key does while an item is being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKey {
    /// Keep the new text.
    Save,
    /// Throw it away.
    Cancel,
}

/// Map a key pressed while editing: Escape cancels, Enter saves (with or
/// without the secondary modifier); anything else is typing.
pub fn edit_key(key: &str, secondary: bool) -> Option<EditKey> {
    edit_key_with_shift(key, false, secondary)
}

/// Map a key pressed while editing, minding Shift: Shift with Enter is a
/// new line, so it is typing.
pub fn edit_key_with_shift(key: &str, shift: bool, secondary: bool) -> Option<EditKey> {
    match (key, shift, secondary) {
        ("escape", _, _) => Some(EditKey::Cancel),
        ("enter", false, _) | ("enter", _, true) => Some(EditKey::Save),
        _ => None,
    }
}

/// The count in the header: "1 memory", "12 memories".
pub fn count_words(count: usize) -> &'static str {
    if count == 1 { "memory" } else { "memories" }
}

/// The spoken name of a row: its text, scope and state.
pub fn memory_words(item: &MemoryItem) -> String {
    let mut words = item.text.to_string();
    if !item.scope.is_empty() {
        words.push_str(&format!(", for {}", item.scope));
    }
    if item.pinned {
        words.push_str(", pinned");
    }
    if item.fresh {
        words.push_str(", new");
    }
    if item.paused {
        words.push_str(", paused");
    }
    words
}

/// Whether an item matches a search, ignoring case, by its text or source.
pub fn matches_search(item: &MemoryItem, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || item.text.to_lowercase().contains(&query)
        || item.source.to_lowercase().contains(&query)
}

/// The rows to draw: the shown items in order, with each item that has just
/// gone (`leaving`) kept after the row it followed in `previous`, so it can
/// slide out where it was. The flag marks a leaving row.
fn rows_with_leaving(
    previous: &[MemoryItem],
    shown: &[MemoryItem],
    leaving: &HashSet<SharedString>,
) -> Vec<(MemoryItem, bool)> {
    let is_shown = |id: &SharedString| shown.iter().any(|i| &i.id == id);
    // Each leaving row hangs off the nearest row before it that stays.
    let mut anchored: Vec<(Option<SharedString>, MemoryItem)> = Vec::new();
    let mut anchor = None;
    for item in previous {
        if is_shown(&item.id) {
            anchor = Some(item.id.clone());
        } else if leaving.contains(&item.id) {
            anchored.push((anchor.clone(), item.clone()));
        }
    }
    let hanging = |anchor: Option<&SharedString>| -> Vec<(MemoryItem, bool)> {
        anchored
            .iter()
            .filter(|(a, _)| a.as_ref() == anchor)
            .map(|(_, item)| (item.clone(), true))
            .collect()
    };
    let mut rows = hanging(None);
    for item in shown {
        rows.push((item.clone(), false));
        rows.extend(hanging(Some(&item.id)));
    }
    rows
}

/// Rows on the first paint rise in one after another this far apart.
const CASCADE_STEP: Duration = Duration::from_millis(40);

/// How a row enters: the first paint cascades the rows in, later rows grow
/// open, and a row that goes collapses and slides toward the start edge.
fn row_transition(cascade: Option<usize>, leaving: bool) -> Transition {
    if leaving {
        // Exits run quicker than entrances.
        over(180, ease_out())
    } else if let Some(ix) = cascade {
        over(350, ease_out()).delay(CASCADE_STEP * ix.min(12) as u32)
    } else {
        over(350, ease_out())
    }
}

/// What an assistant remembers, to look after.
pub struct MemoryManagerPanel {
    items: Vec<MemoryItem>,
    search: Entity<InputState>,
    editing: Option<(SharedString, Entity<TextareaState>)>,
    removed: Option<MemoryItem>,
    scope: Option<SharedString>,
    edit_scope: Option<SharedString>,
    confirm_forget: bool,
    /// Whether the assistant reads any of this.
    in_use: bool,
    /// Whether the header shows the switch that turns memory off.
    show_in_use: bool,
    /// Whether the last row offers to add a new memory.
    show_add: bool,
    /// Drawn flat and full width, without its own title or card.
    bare: bool,
    /// Whether the search field and scope tabs show.
    show_toolbar: bool,
    /// Whether the search has opened from its icon into a field.
    search_open: bool,
    /// Whether the footer line under the list shows.
    show_footer: bool,
    /// The field a new memory is typed into, while it is open.
    adding: Option<(Entity<InputState>, Subscription)>,
    /// The New memory row, which takes the focus back from that field.
    add_focus: FocusHandle,
    /// The panel itself, which takes the focus back when the New memory row
    /// is hidden. Tab passes it by.
    focus: FocusHandle,
    _search_events: Subscription,
    _edit_events: Option<Subscription>,
    _undo_timer: Option<Task<()>>,
    /// The editing row's focus, so leaving the edit box cancels the edit.
    edit_focus: Option<FocusHandle>,
    _edit_blur: Option<Subscription>,
    /// Each row's Edit, Pause and Forget focus, so a focused action shows
    /// the row's actions.
    action_focus: HashMap<SharedString, [FocusHandle; 3]>,
    /// The rows drawn last time, leaving ones included.
    drawn: Vec<MemoryItem>,
    /// Each row's height as last laid out.
    row_heights: Rc<RefCell<HashMap<SharedString, f32>>>,
    /// Rows on the panel's first paint and their place, which cascade in.
    cascade: Option<HashMap<SharedString, usize>>,
}

impl EventEmitter<MemoryEvent> for MemoryManagerPanel {}

impl MemoryManagerPanel {
    /// Create a panel for these items.
    pub fn new(items: Vec<MemoryItem>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let search_events = cx.subscribe(&search, |this, state, event: &InputEvent, cx| {
            match event {
                InputEvent::Change => cx.notify(),
                // An empty search folds back into its icon when left.
                InputEvent::Blur if state.read(cx).value().is_empty() => {
                    this.search_open = false;
                    cx.notify();
                }
                _ => {}
            }
        });
        Self {
            items,
            search,
            editing: None,
            removed: None,
            scope: None,
            edit_scope: None,
            confirm_forget: false,
            in_use: true,
            show_in_use: true,
            show_add: true,
            bare: false,
            show_toolbar: true,
            search_open: false,
            show_footer: true,
            adding: None,
            add_focus: cx.focus_handle().tab_stop(true),
            focus: cx.focus_handle(),
            _search_events: search_events,
            _edit_events: None,
            _undo_timer: None,
            edit_focus: None,
            _edit_blur: None,
            action_focus: HashMap::new(),
            drawn: Vec::new(),
            row_heights: Rc::default(),
            cascade: None,
        }
    }

    /// Show these items.
    pub fn set_items(&mut self, items: Vec<MemoryItem>, cx: &mut Context<Self>) {
        self.items = items;
        cx.notify();
    }

    /// Say whether the assistant reads any of this. It does until told not
    /// to.
    pub fn set_in_use(&mut self, in_use: bool, cx: &mut Context<Self>) {
        self.in_use = in_use;
        cx.notify();
    }

    /// Show or hide the "Use memory" switch. Shown by default. Hide it when
    /// the owner has no way to turn memory off; when shown, each flip sends
    /// [`MemoryEvent::Used`].
    pub fn in_use_switch(mut self, shown: bool) -> Self {
        self.show_in_use = shown;
        self
    }

    /// Show or hide the "Use memory" switch after the panel is made.
    pub fn set_in_use_switch(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_in_use = shown;
        cx.notify();
    }

    /// Show or hide the "New memory" row. Shown by default. Hide it when the
    /// owner keeps nothing typed in; when shown, each memory typed sends
    /// [`MemoryEvent::Added`].
    pub fn add_row(mut self, shown: bool) -> Self {
        self.show_add = shown;
        self
    }

    /// Show or hide the "New memory" row after the panel is made.
    pub fn set_add_row(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_add = shown;
        if !shown {
            self.adding = None;
        }
        cx.notify();
    }

    /// Draw the panel bare: no title of its own, no card around it, full
    /// width, the list filling the height it is given. For a page that
    /// already has its own head with the title, count and actions.
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }

    /// Draw the panel bare, or as a card, after it is made.
    pub fn set_bare(&mut self, bare: bool, cx: &mut Context<Self>) {
        self.bare = bare;
        cx.notify();
    }

    /// Show or hide the panel's own search field and scope tabs. Shown by
    /// default. A page with its own search and tabs hides them and drives
    /// the list with [`Self::set_query`] and [`Self::set_scope`].
    pub fn toolbar(mut self, shown: bool) -> Self {
        self.show_toolbar = shown;
        self
    }

    /// Show or hide the search field and scope tabs after the panel is made.
    pub fn set_toolbar(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_toolbar = shown;
        cx.notify();
    }

    /// Show or hide the footer line under the list. Shown by default. Undo
    /// still shows there for a few seconds after something is forgotten.
    pub fn footer(mut self, shown: bool) -> Self {
        self.show_footer = shown;
        self
    }

    /// Show or hide the footer line after the panel is made.
    pub fn set_footer(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_footer = shown;
        cx.notify();
    }

    /// Narrow the list to items matching this text, as the panel's own
    /// search field does.
    pub fn set_query(
        &mut self,
        query: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = query.into();
        self.search
            .update(cx, |search, cx| search.set_value(query, window, cx));
        cx.notify();
    }

    /// Open the field for a new memory, as the "New memory" row does, for a
    /// page whose own button ("Remember") adds one. Works with the row
    /// hidden too.
    pub fn open_new_memory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.adding.is_none() {
            self.start_adding(window, cx);
        }
    }

    /// Turn memory on or off, as the switch does, and say so.
    fn turn_in_use(&mut self, on: bool, cx: &mut Context<Self>) {
        self.in_use = on;
        cx.emit(MemoryEvent::Used(on));
        cx.notify();
    }

    /// Open a field for a new memory. Enter adds it and leaves the field
    /// open for the next one; Escape closes it.
    fn start_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field =
            cx.new(|cx| InputState::new(window, cx).placeholder("Something worth remembering"));
        let events = cx.subscribe_in(&field, window, |this, field, event, window, cx| {
            if !matches!(event, InputEvent::PressEnter { .. }) {
                return;
            }
            let text = field.read(cx).value().trim().to_string();
            if text.is_empty() {
                return;
            }
            field.update(cx, |field, cx| field.set_value("", window, cx));
            cx.emit(MemoryEvent::Added {
                text: text.into(),
                scope: this.scope.clone(),
            });
        });
        field.focus_handle(cx).focus(window, cx);
        self.adding = Some((field, events));
        cx.notify();
    }

    fn start_edit(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.items.iter().find(|i| &i.id == id) else {
            return;
        };
        let text = item.text.clone();
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .submit_on_enter(true);
            field.set_value(text, window, cx);
            field
        });
        field.focus_handle(cx).focus(window, cx);
        // Enter saves; Shift with Enter is a new line inside the field.
        self._edit_events = Some(cx.subscribe(&field, |this, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { shift, secondary } = event
                && edit_key_with_shift("enter", *shift, *secondary) == Some(EditKey::Save)
            {
                this.save_edit(cx);
            }
        }));
        self.edit_scope = Some(item.scope.clone()).filter(|scope| !scope.is_empty());
        self.editing = Some((id.clone(), field));
        // Leaving the edit box, by keyboard or by pointer, cancels the edit.
        let row = cx.focus_handle();
        self._edit_blur = Some(cx.on_focus_out(&row, window, |this, _, _, cx| {
            this.cancel_edit(cx);
        }));
        self.edit_focus = Some(row);
        cx.notify();
    }

    fn save_edit(&mut self, cx: &mut Context<Self>) {
        self._edit_events = None;
        self._edit_blur = None;
        self.edit_focus = None;
        if let Some((id, field)) = self.editing.take() {
            let text = field.read(cx).value();
            let text = text.trim().to_string();
            let before = self.items.iter().find(|i| i.id == id);
            let scope = self.edit_scope.take();
            if let (Some(scope), Some(before)) = (scope, before)
                && scope != before.scope
            {
                cx.emit(MemoryEvent::Rescoped {
                    id: id.clone(),
                    scope,
                });
            }
            if !text.is_empty() {
                cx.emit(MemoryEvent::Edited {
                    id,
                    text: text.into(),
                });
            }
        }
        cx.notify();
    }

    fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        if self.editing.is_none() {
            return;
        }
        self._edit_events = None;
        self._edit_blur = None;
        self.edit_focus = None;
        self.editing = None;
        self.edit_scope = None;
        cx.notify();
    }

    /// Show only the items in this scope, or every item.
    pub fn set_scope(&mut self, scope: Option<SharedString>, cx: &mut Context<Self>) {
        self.scope = scope;
        self.confirm_forget = false;
        cx.notify();
    }

    fn forget_scope(&mut self, cx: &mut Context<Self>) {
        let Some(scope) = self.scope.clone() else {
            return;
        };
        if !self.confirm_forget {
            self.confirm_forget = true;
            cx.notify();
            return;
        }
        let ids = self
            .items
            .iter()
            .filter(|i| i.scope == scope)
            .map(|i| i.id.clone())
            .collect();
        self.confirm_forget = false;
        self.scope = None;
        cx.emit(MemoryEvent::ForgotScope { scope, ids });
        cx.notify();
    }

    fn remove(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.removed = self.items.iter().find(|i| &i.id == id).cloned();
        cx.emit(MemoryEvent::Removed(id.clone()));
        // Undo stays for a few seconds, then the footer settles.
        self._undo_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO_WINDOW).await;
            this.update(cx, |this, cx| {
                this.removed = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }
}

/// A small tag in a tone.
fn pill(fill: Hsla, ink: Hsla, label: impl Into<SharedString>) -> isonomic_ui::Div {
    h_flex()
        .flex_none()
        .h(px(18.))
        .px_1p5()
        .rounded(px(5.))
        .bg(fill)
        .text_color(ink)
        .text_label_small()
        .child(label.into())
}

impl MemoryManagerPanel {
    /// Where the focus goes when the new-memory field closes: back to the
    /// New memory row, or to the panel while that row is hidden.
    fn focus_after_adding(&self) -> &FocusHandle {
        if self.show_add {
            &self.add_focus
        } else {
            &self.focus
        }
    }
}

impl Render for MemoryManagerPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().to_string();
        let scopes = scopes_of(&self.items);
        let scope = self
            .scope
            .clone()
            .filter(|scope| scopes.iter().any(|(s, _)| s == scope));
        let mut shown: Vec<MemoryItem> = self
            .items
            .iter()
            .filter(|i| matches_search(i, &query))
            .filter(|i| scope.as_ref().is_none_or(|scope| &i.scope == scope))
            .cloned()
            .collect();
        // Kept together under a heading for each scope, in the tabs' order.
        let place = |item: &MemoryItem| {
            scopes
                .iter()
                .position(|(s, _)| *s == item.scope)
                .unwrap_or(scopes.len())
        };
        shown.sort_by_key(place);
        // Rows that just went stay a moment to slide out where they were.
        let leaving: HashSet<SharedString> = self
            .drawn
            .iter()
            .filter(|d| !shown.iter().any(|i| i.id == d.id))
            .map(|d| d.id.clone())
            .collect();
        let entries = rows_with_leaving(&self.drawn, &shown, &leaving);
        let cascade = self
            .cascade
            .get_or_insert_with(|| {
                shown
                    .iter()
                    .enumerate()
                    .map(|(ix, i)| (i.id.clone(), ix))
                    .collect()
            })
            .clone();
        // Each row's entrance, hover and focus: a row's actions show while
        // the pointer is over it or one of them has keyboard focus.
        let mut motion = Vec::with_capacity(entries.len());
        let mut gone = HashSet::new();
        for (item, leaving) in &entries {
            let key = |part: &str| ElementId::Name(format!("memory-{part}-{}", item.id).into());
            let sample = Presence::new(key("presence"), !leaving)
                .transition(row_transition(cascade.get(&item.id).copied(), *leaving))
                .sample(window, cx);
            if !sample.should_render() {
                gone.insert(item.id.clone());
            }
            let focus = self
                .action_focus
                .entry(item.id.clone())
                .or_insert_with(|| [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()])
                .clone();
            let focused = focus.iter().any(|h| h.is_focused(window));
            let hovered = hover_state(key("hovered"), window, cx);
            let lit = !leaving && (*hovered.read(cx) || focused);
            let fade = look::hover_fade(key("lit"), lit, window, cx);
            motion.push(Some((sample.progress, fade, track_hover(hovered), focus)));
        }
        if let Some(cascade) = self.cascade.as_mut() {
            // A first-paint row that leaves comes back by growing open.
            cascade.retain(|id, _| !leaving.contains(id));
        }
        self.drawn = entries
            .iter()
            .filter(|(i, _)| !gone.contains(&i.id))
            .map(|(i, _)| i.clone())
            .collect();
        let drawn_ids: HashSet<SharedString> = self.drawn.iter().map(|i| i.id.clone()).collect();
        self.action_focus.retain(|id, _| drawn_ids.contains(id));
        self.row_heights
            .borrow_mut()
            .retain(|id, _| drawn_ids.contains(id));
        // One stored Tab stop per scope chip (All first), so the arrow keys
        // move focus along with the pick.
        let scope_stops: Vec<FocusHandle> = (0..=scopes.len())
            .map(|ix| {
                window
                    .use_keyed_state(
                        ElementId::Name(format!("memory-scope-focus-{ix}").into()),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let warning = Tone::Warning.color(cx);
        let danger = theme.danger;
        let success = theme.success;
        let wash = look::ink::wash(cx);
        let chip_on = look::ink::wash_strong(cx);
        let held = wash.blend(look::ink::wash_strong(cx));
        let paused = self.items.iter().filter(|i| i.paused).count();
        let total = self.items.len();
        let scope_tabs = (!scopes.is_empty()).then(|| {
            let at = scope
                .as_ref()
                .and_then(|scope| scopes.iter().position(|(s, _)| s == scope))
                .map_or(0, |ix| ix + 1);
            // One chip per scope after All: the name, then its count, quieter.
            let chips: Vec<(Option<SharedString>, SharedString, usize)> =
                std::iter::once((None, SharedString::from("All"), self.items.len()))
                    .chain(
                        scopes
                            .iter()
                            .map(|(name, count)| (Some(name.clone()), name.clone(), *count)),
                    )
                    .collect();
            let last = chips.len() - 1;
            let order: Vec<Option<SharedString>> =
                chips.iter().map(|(scope, _, _)| scope.clone()).collect();
            h_flex()
                .id("memory-scopes")
                .role(Role::TabList)
                .aria_label("Scopes")
                .flex_wrap()
                .gap_1()
                .on_key_down({
                    let stops = scope_stops.clone();
                    cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        let next = match event.keystroke.key.as_str() {
                            "left" => at.checked_sub(1),
                            "right" => (at < last).then_some(at + 1),
                            "home" => Some(0),
                            "end" => Some(last),
                            _ => return,
                        };
                        cx.stop_propagation();
                        if let Some(next) = next.filter(|next| *next != at) {
                            if let Some(stop) = stops.get(next) {
                                stop.focus(window, cx);
                            }
                            this.set_scope(order[next].clone(), cx);
                        }
                    })
                })
                .children(
                    chips
                        .into_iter()
                        .enumerate()
                        .map(|(ix, (pick, name, count))| {
                            let on = ix == at;
                            div()
                                .id(ElementId::Name(format!("memory-scope-{ix}").into()))
                                .when_some(scope_stops.get(ix), |this, stop| this.track_focus(stop))
                                .role(Role::Tab)
                                .aria_label(format!("{name} {count}"))
                                .aria_selected(on)
                                .h(px(28.))
                                .px_2p5()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .rounded(corner::md(cx))
                                .border_1()
                                .text_body()
                                .when(on, |this| {
                                    this.bg(chip_on)
                                        .border_color(chip_on)
                                        .text_color(ink)
                                        .press_tint_on(chip_on, cx)
                                })
                                .when(!on, |this| {
                                    this.border_color(look::ink::hairline(cx))
                                        .text_color(look::ink::subtle(cx))
                                        .press_tint(cx)
                                })
                                .key_stop(cx)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_scope(pick.clone(), cx);
                                }))
                                .child(name)
                                .child(
                                    div()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(count.to_string()),
                                )
                        }),
                )
        });
        let forget = scope.clone().map(|scope| {
            let count = scopes
                .iter()
                .find(|(s, _)| *s == scope)
                .map_or(0, |(_, n)| *n);
            let confirm = self.confirm_forget;
            h_flex()
                .gap_1()
                .when(confirm, |this| {
                    this.child(
                        Button::new("memory-forget-cancel")
                            .xsmall()
                            .ghost()
                            .label("Keep them")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_forget = false;
                                cx.notify();
                            })),
                    )
                })
                .child(
                    Button::new("memory-forget-scope")
                        .xsmall()
                        .when(confirm, |this| this.danger())
                        .when(!confirm, |this| this.ghost())
                        .icon(IconName::Delete)
                        .label(if confirm {
                            format!("Forget {count} for good")
                        } else {
                            format!("Forget all in {scope}")
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.forget_scope(cx))),
                )
        });

        // A heading goes above the first row of each scope.
        let mut heading_over: HashMap<SharedString, SharedString> = HashMap::new();
        if !scopes.is_empty() {
            let mut last: Option<&SharedString> = None;
            for (item, _) in entries.iter().filter(|(i, _)| !gone.contains(&i.id)) {
                if last != Some(&item.scope) {
                    let words = if item.scope.is_empty() {
                        "Everything else".into()
                    } else {
                        item.scope.clone()
                    };
                    heading_over.insert(item.id.clone(), words);
                }
                last = Some(&item.scope);
            }
        }

        let rows: Vec<_> =
            entries
                .iter()
                .enumerate()
                .filter(|(_, (item, _))| !gone.contains(&item.id))
                .map(|(ix, (item, leaving))| {
                    let leaving = *leaving;
                    let editing = self
                        .editing
                        .as_ref()
                        .filter(|(id, _)| id == &item.id)
                        .map(|(_, f)| f.clone());
                    let is_editing = editing.is_some();
                    let id = item.id.clone();
                    // `motion` is filled from the same entries, one per row, and each is taken once.
                    let (progress, fade, on_hover, focus) =
                        motion[ix].take().expect("one motion per row");
                    let first_paint = cascade.contains_key(&item.id) && !leaving;
                    let meta = h_flex()
                        .mt_0p5()
                        .flex_wrap()
                        .gap_1p5()
                        .text_caption()
                        .text_color(quiet)
                        .when(item.paused, |this| {
                            this.child(pill(warning.opacity(0.15), warning, "Paused"))
                        })
                        .when(item.fresh, |this| {
                            this.child(pill(success.opacity(0.15), success, "New"))
                        })
                        .when(item.pinned, |this| {
                            this.child(
                                h_flex()
                                    .gap_1()
                                    .child(Icon::new(CatalogIcon::PinFilled).size(px(12.)))
                                    .child("Pinned"),
                            )
                        })
                        .when(!is_editing, |this| {
                            this.child(div().min_w_0().truncate().child(
                                if item.updated.is_empty() {
                                    item.source.to_string()
                                } else {
                                    format!("{} \u{b7} {}", item.source, item.updated)
                                },
                            ))
                        });
                    let row = h_flex()
                        .id(ElementId::Name(format!("memory-{}", item.id).into()))
                        .items_start()
                        .gap_3()
                        .px_2p5()
                        .py_2()
                        .rounded(corner::lg(cx))
                        .bg(look::mix(wash.opacity(0.), wash, fade))
                        .when(!leaving, |this| this.on_hover(on_hover))
                        // Pressing a row opens it for editing, as its Edit
                        // button does.
                        .when(!leaving && editing.is_none(), |this| {
                            let id = item.id.clone();
                            this.cursor_pointer()
                                .active(move |this| this.bg(held))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.start_edit(&id, window, cx)
                                }))
                        })
                        .role(Role::ListItem)
                        .aria_label(memory_words(item));
                    let [edit_focus, pause_focus, remove_focus] = focus;
                    let row =
                        match editing {
                            Some(field) => row
                                .when_some(self.edit_focus.as_ref(), |this, focus| {
                                    this.track_focus(focus)
                                })
                                // A press outside the row leaves the edit box too.
                                .on_mouse_down_out(
                                    cx.listener(|this, _, _, cx| this.cancel_edit(cx)),
                                )
                                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                    let modifiers = event.keystroke.modifiers;
                                    match edit_key_with_shift(
                                        event.keystroke.key.as_str(),
                                        modifiers.shift,
                                        modifiers.secondary(cx),
                                    ) {
                                        Some(EditKey::Cancel) => this.cancel_edit(cx),
                                        // Enter arrives from the field as a submit.
                                        _ => return,
                                    }
                                    cx.stop_propagation();
                                }))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(Textarea::new(&field).aria_label("Edit memory"))
                                        .child(
                                            meta.when(!scopes.is_empty(), |this| {
                                                let names: Vec<SharedString> =
                                                    scopes.iter().map(|(s, _)| s.clone()).collect();
                                                let at = self
                                                    .edit_scope
                                                    .as_ref()
                                                    .and_then(|s| names.iter().position(|n| n == s))
                                                    .unwrap_or(0);
                                                this.child(
                                                    TabBar::new(ElementId::Name(
                                                        format!("scope-{}", item.id).into(),
                                                    ))
                                                    .segmented()
                                                    .xsmall()
                                                    .selected_index(at)
                                                    .on_click(cx.listener(
                                                        move |this, ix: &usize, _, cx| {
                                                            this.edit_scope =
                                                                names.get(*ix).cloned();
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .children(scopes.iter().map(|(name, _)| {
                                                        Tab::new().label(name.clone())
                                                    })),
                                                )
                                            })
                                            .child(div().flex_1())
                                            .child("Enter to save \u{b7} Esc to cancel"),
                                        ),
                                ),
                            None => {
                                let (edit_id, pause_id, remove_id) = (id.clone(), id.clone(), id);
                                let was_paused = item.paused;
                                row.child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_body()
                                                .line_height(px(19.))
                                                .when(item.paused, |this| this.text_color(quiet))
                                                .child(item.text.clone()),
                                        )
                                        .child(meta),
                                )
                                .child(
                                    h_flex()
                                        .flex_none()
                                        .items_start()
                                        .gap_0p5()
                                        // Hidden at rest; shown on hover or when one
                                        // has focus, and always in the tab order.
                                        .opacity(fade)
                                        .child(
                                            Button::new(ElementId::Name(
                                                format!("edit-{}", item.id).into(),
                                            ))
                                            .small()
                                            .ghost()
                                            .icon(CatalogIcon::Edit)
                                            .accessibility_label(format!("Edit: {}", item.text))
                                            .track_focus(&edit_focus)
                                            .pressable(true)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.start_edit(&edit_id, window, cx)
                                            })),
                                        )
                                        .child(
                                            Button::new(ElementId::Name(
                                                format!("pause-{}", item.id).into(),
                                            ))
                                            .small()
                                            .ghost()
                                            .icon(if was_paused {
                                                IconName::Play
                                            } else {
                                                IconName::Pause
                                            })
                                            .accessibility_label(format!(
                                                "{}: {}",
                                                if was_paused { "Use again" } else { "Pause" },
                                                item.text
                                            ))
                                            .track_focus(&pause_focus)
                                            .pressable(true)
                                            .on_click(cx.listener(move |_, _, _, cx| {
                                                cx.stop_propagation();
                                                cx.emit(MemoryEvent::Paused {
                                                    id: pause_id.clone(),
                                                    paused: !was_paused,
                                                });
                                            })),
                                        )
                                        .child(
                                            Button::new(ElementId::Name(
                                                format!("remove-{}", item.id).into(),
                                            ))
                                            .small()
                                            .custom(
                                                ButtonCustomVariant::new(cx)
                                                    .color(danger.opacity(0.))
                                                    .foreground(look::ink::icon(cx))
                                                    .hover(danger.opacity(0.15))
                                                    .active(danger.opacity(0.22)),
                                            )
                                            .icon(IconName::Delete)
                                            .accessibility_label(format!("Forget: {}", item.text))
                                            .track_focus(&remove_focus)
                                            .pressable(true)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.remove(&remove_id, cx)
                                            })),
                                        ),
                                )
                            }
                        };
                    // First paint: the row fades and rises 6px into place. Later
                    // rows grow open; a row that goes collapses and slides 16px
                    // toward the start edge as it fades.
                    let reveal = if first_paint { 1. } else { progress };
                    let shift = 1. - progress;
                    // The row's height as laid out, kept for when it grows
                    // in or collapses out.
                    let heights = self.row_heights.clone();
                    let known = heights.borrow().get(&item.id).copied();
                    let measured_id = item.id.clone();
                    let row = div().relative().child(row).child(
                        canvas(
                            move |bounds, _, _| {
                                heights
                                    .borrow_mut()
                                    .insert(measured_id, f32::from(bounds.size.height));
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    );
                    let moved = div()
                        .relative()
                        .opacity(progress)
                        .when(first_paint, |this| this.top(px(6. * shift)))
                        .when(leaving, |this| this.left(px(-16. * shift)))
                        .child(row);
                    // Clipping drops the row's minimum height, so keep the
                    // scrolling list from squeezing it further.
                    let heading = heading_over.remove(&item.id).map(|words| {
                        div()
                            .px_2p5()
                            .pt_3()
                            .pb_1()
                            .text_eyebrow()
                            .text_color(quiet)
                            .child(words.to_uppercase())
                    });
                    let row = div()
                        .flex_shrink_0()
                        .when(reveal < 1., |this| {
                            this.h(px(known.unwrap_or(0.) * reveal)).overflow_hidden()
                        })
                        .child(moved);
                    v_flex().flex_shrink_0().children(heading).child(row)
                })
                .collect();

        let undo = self
            .removed
            .clone()
            .filter(|gone| !self.items.iter().any(|i| i.id == gone.id));
        let filtered = !query.trim().is_empty() || scope.is_some();
        let empty = shown.is_empty().then(|| {
            v_flex()
                .items_center()
                .gap_1()
                .px_4()
                .py_6()
                .child(
                    icon_tile(
                        if filtered {
                            Icon::new(IconName::Search)
                        } else {
                            Icon::new(CatalogIcon::MachineLearning)
                        },
                        cx,
                    )
                    .mb_2(),
                )
                .child(div().text_label().child(if filtered {
                    "No memories match"
                } else {
                    "Nothing remembered yet"
                }))
                .child(div().text_caption().text_color(quiet).child(if filtered {
                    "Try another search or scope."
                } else {
                    "Memories appear as the assistant learns."
                }))
        });
        let in_use = self.in_use;
        let count = h_flex()
            .flex_none()
            .h(px(18.))
            .px_1p5()
            .rounded(corner::sm(cx))
            .bg(look::ink::wash_strong(cx))
            .text_label_small()
            .text_color(quiet)
            .child(RollingNumber::new("memory-count", total.to_string()));
        let footer = match (in_use, paused) {
            (false, _) => "Memory is off. Nothing here is being used.".to_string(),
            (true, 0) => format!(
                "{total} {}, read at the start of every run",
                count_words(total)
            ),
            (true, paused) => {
                format!("{total} {}, {paused} paused", count_words(total))
            }
        };
        let add = match self.adding.as_ref().map(|(field, _)| field.clone()) {
            Some(field) => Some(
                div()
                    .px_1()
                    .py_1()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            this.adding = None;
                            this.focus_after_adding().focus(window, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    .child(
                        Input::new(&field)
                            .id("memory-new")
                            .small()
                            .aria_label("New memory"),
                    )
                    .into_any_element(),
            ),
            None if self.show_add => Some(
                h_flex()
                    .id("memory-add")
                    .role(Role::Button)
                    .aria_label("New memory")
                    .gap_2()
                    .px_2p5()
                    .py_2()
                    .rounded(corner::lg(cx))
                    .cursor_pointer()
                    .press_tint(cx)
                    .key_stop(cx)
                    .track_focus(&self.add_focus)
                    .text_color(quiet)
                    .child(Icon::new(IconName::Plus).xsmall())
                    .child("New memory")
                    .on_click(cx.listener(|this, _, window, cx| this.start_adding(window, cx)))
                    .into_any_element(),
            ),
            None => None,
        };
        let bare = self.bare;
        let switch = self.show_in_use.then(|| {
            h_flex()
                .flex_none()
                .gap_2()
                .child(div().text_caption().text_color(quiet).child("Use memory"))
                .child(
                    Switch::new("memory-in-use")
                        .small()
                        .color(cx.theme().info)
                        .checked(in_use)
                        .accessibility_label("Use memory")
                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                            this.turn_in_use(*on, cx);
                        })),
                )
        });
        // The card's own head; a bare panel leaves the title to its page.
        let (head, toolbar_switch) = if bare {
            (None, switch)
        } else {
            let head = h_flex()
                .gap_2()
                .pl_4()
                .pr_3()
                .pt_3()
                .pb_2()
                .child(div().text_title().child("Memory"))
                .child(count)
                .child(div().flex_1())
                .children(switch);
            (Some(head), None)
        };
        let search_open = self.search_open || !self.search.read(cx).value().is_empty();
        let search = self.show_toolbar.then(|| {
            if search_open {
                div()
                    .flex_1()
                    .min_w(px(140.))
                    .child(
                        Input::new(&self.search)
                            .small()
                            .prefix(Icon::new(IconName::Search).xsmall().text_color(quiet))
                            .cleanable(true),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .flex_1()
                    .justify_end()
                    .child(
                        Button::new("memory-search-open")
                            .ghost()
                            .small()
                            .icon(IconName::Search)
                            .accessibility_label("Search")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.search_open = true;
                                this.search
                                    .update(cx, |search, cx| search.focus(window, cx));
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
        });
        let scope_tabs = scope_tabs.filter(|_| self.show_toolbar);
        let toolbar =
            (search.is_some() || forget.is_some() || toolbar_switch.is_some()).then(|| {
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(!bare, |this| this.px_3())
                    .when(bare || head.is_none(), |this| this.pt_3())
                    .pb_3()
                    .border_b_1()
                    .border_color(look::ink::hairline(cx))
                    .children(scope_tabs)
                    .children(search)
                    // With the search hidden, the rest keeps to the end.
                    .when(!self.show_toolbar, |this| this.child(div().flex_1()))
                    .children(forget)
                    .children(toolbar_switch)
            });
        let undo = undo.map(|gone| {
            let id = gone.id.clone();
            Button::new("memory-undo")
                .small()
                .icon(IconName::Undo2)
                .label("Undo forget")
                .accessibility_label(format!("Undo forget: {}", gone.text))
                .pressable(true)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.removed = None;
                    this._undo_timer = None;
                    cx.emit(MemoryEvent::Undo(id.clone()));
                    cx.notify();
                }))
        });
        // Undo keeps its line for a few seconds even with the footer hidden.
        let footer = (self.show_footer || undo.is_some()).then(|| {
            h_flex()
                .justify_between()
                .gap_3()
                .min_h(px(40.))
                .py_1()
                .when(!bare, |this| this.pl_4().pr_1p5())
                .when(bare, |this| this.px_2p5())
                .border_t_1()
                .border_color(look::ink::hairline(cx))
                .text_caption()
                .text_color(quiet)
                .child(
                    div()
                        .min_w_0()
                        .when(self.show_footer, |this| this.child(footer)),
                )
                .children(undo)
        });
        // A bare list scrolls with its last row, so the add row goes inside.
        let (inner_add, outer_add) = if bare { (add, None) } else { (None, add) };
        let list = v_flex()
            .id("memory-list")
            .when(!bare, |this| this.px_1p5().max_h(px(400.)))
            .when(bare, |this| this.flex_1().min_h_0())
            .pb_1()
            .overflow_y_scroll()
            .when(!in_use, |this| this.opacity(0.5))
            .children(rows)
            .children(empty)
            .children(inner_add);

        v_flex()
            .track_focus(&self.focus)
            .w_full()
            .text_color(ink)
            .text_body()
            .when(!bare, |this| {
                this.max_w(px(512.))
                    .rounded(cx.theme().radius_lg)
                    .bg(cx.theme().background)
                    .shadow(resting_shadow(cx))
            })
            .when(bare, |this| this.h_full())
            .children(head)
            .children(toolbar)
            .child(list)
            .children(outer_add.map(|add| div().px_1p5().pb_1().child(add)))
            .children(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_reads_text_and_source() {
        let item = MemoryItem::new("a", "Pays suppliers on Fridays", "March close");
        assert!(matches_search(&item, "friday"));
        assert!(matches_search(&item, "MARCH"));
        assert!(matches_search(&item, "  "));
        assert!(!matches_search(&item, "payroll"));
    }

    #[test]
    fn scopes_count_in_first_seen_order() {
        let items = [
            MemoryItem::new("a", "A", "x").scope("Team"),
            MemoryItem::new("b", "B", "x"),
            MemoryItem::new("c", "C", "x").scope("Me"),
            MemoryItem::new("d", "D", "x").scope("Team"),
        ];
        assert_eq!(
            scopes_of(&items),
            [("Team".into(), 2), ("Me".into(), 1)] as [(SharedString, usize); 2]
        );
        assert!(scopes_of(&items[1..2]).is_empty());
    }

    #[test]
    fn edit_keys_save_and_cancel() {
        assert_eq!(edit_key("escape", false), Some(EditKey::Cancel));
        assert_eq!(edit_key("enter", true), Some(EditKey::Save));
        assert_eq!(edit_key("enter", false), Some(EditKey::Save));
        assert_eq!(edit_key("a", true), None);
        assert_eq!(edit_key_with_shift("enter", true, false), None);
        assert_eq!(
            edit_key_with_shift("enter", true, true),
            Some(EditKey::Save)
        );
    }

    #[test]
    fn leaving_rows_stay_where_they_were() {
        let item = |id: &str| MemoryItem::new(id, id, "");
        let ids = |rows: Vec<(MemoryItem, bool)>| {
            rows.into_iter()
                .map(|(i, leaving)| format!("{}{}", i.id, if leaving { "-" } else { "" }))
                .collect::<Vec<_>>()
        };
        let previous = [item("a"), item("b"), item("c"), item("d")];
        let leaving: HashSet<SharedString> = ["a".into(), "c".into()].into_iter().collect();
        let shown = [item("b"), item("d"), item("e")];
        assert_eq!(
            ids(rows_with_leaving(&previous, &shown, &leaving)),
            ["a-", "b", "c-", "d", "e"]
        );
        // Nothing leaving: just the shown rows.
        assert_eq!(
            ids(rows_with_leaving(&previous, &shown, &HashSet::new())),
            ["b", "d", "e"]
        );
    }

    #[test]
    fn rows_say_scope_and_state() {
        let item = MemoryItem::new("a", "Year end is December", "Setup")
            .scope("Workspace")
            .paused(true);
        assert_eq!(
            memory_words(&item),
            "Year end is December, for Workspace, paused"
        );
        assert_eq!(memory_words(&MemoryItem::new("b", "Hi", "x")), "Hi");
        let pinned = MemoryItem::new("c", "Hi", "x").pinned(true).fresh(true);
        assert_eq!(memory_words(&pinned), "Hi, pinned, new");
    }

    #[test]
    fn the_count_agrees_with_its_number() {
        assert_eq!(count_words(1), "memory");
        assert_eq!(count_words(0), "memories");
        assert_eq!(count_words(12), "memories");
    }

    struct Page(Entity<MemoryManagerPanel>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(806.)).h(px(600.)).child(self.0.clone())
        }
    }

    fn page(
        cx: &mut isonomic_ui::TestAppContext,
        make: impl FnOnce(MemoryManagerPanel) -> MemoryManagerPanel + 'static,
    ) -> (
        Entity<MemoryManagerPanel>,
        &mut isonomic_ui::VisualTestContext,
    ) {
        cx.update(isonomic_ui::init);
        let (page, cx) = cx.add_window_view(|window, cx| {
            let items = vec![
                MemoryItem::new("a", "Year end is December", "Setup").scope("Business"),
                MemoryItem::new("b", "Maya approves", "Approvals").scope("About you"),
            ];
            Page(cx.new(|cx| make(MemoryManagerPanel::new(items, window, cx))))
        });
        let panel = page.read_with(cx, |page, _| page.0.clone());
        (panel, cx)
    }

    fn events(
        panel: &Entity<MemoryManagerPanel>,
        cx: &mut isonomic_ui::VisualTestContext,
    ) -> Rc<RefCell<Vec<MemoryEvent>>> {
        let seen: Rc<RefCell<Vec<MemoryEvent>>> = Rc::default();
        let sink = seen.clone();
        cx.update(|_, cx| {
            cx.subscribe(panel, move |_, event: &MemoryEvent, _| {
                sink.borrow_mut().push(event.clone())
            })
            .detach();
        });
        seen
    }

    #[isonomic_ui::test]
    fn the_switch_and_new_memory_row_can_be_hidden(cx: &mut isonomic_ui::TestAppContext) {
        let (panel, cx) = page(cx, |panel| panel.in_use_switch(false).add_row(false));
        panel.read_with(cx, |panel, _| {
            assert!(!panel.show_in_use);
            assert!(!panel.show_add);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        // Shown again later, both draw.
        panel.update(cx, |panel, cx| {
            panel.set_in_use_switch(true, cx);
            panel.set_add_row(true, cx);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        panel.read_with(cx, |panel, _| assert!(panel.show_in_use && panel.show_add));
    }

    #[isonomic_ui::test]
    fn closing_the_new_memory_field_keeps_the_focus_on_what_is_drawn(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        let (panel, cx) = page(cx, |panel| panel);
        panel.read_with(cx, |panel, _| {
            assert_eq!(panel.focus_after_adding(), &panel.add_focus)
        });
        panel.update(cx, |panel, cx| panel.set_add_row(false, cx));
        panel.read_with(cx, |panel, _| {
            assert_eq!(panel.focus_after_adding(), &panel.focus)
        });
    }

    #[isonomic_ui::test]
    fn the_switch_and_a_typed_memory_reach_the_owner(cx: &mut isonomic_ui::TestAppContext) {
        let (panel, cx) = page(cx, |panel| panel);
        let seen = events(&panel, cx);
        panel.update(cx, |panel, cx| panel.turn_in_use(false, cx));
        panel.read_with(cx, |panel, _| assert!(!panel.in_use));
        // The page's own button opens the field, with the row hidden too.
        panel.update_in(cx, |panel, window, cx| {
            panel.set_add_row(false, cx);
            panel.set_scope(Some("About you".into()), cx);
            panel.open_new_memory(window, cx);
        });
        let field = panel.read_with(cx, |panel, _| {
            panel.adding.as_ref().map(|(field, _)| field.clone())
        });
        let field = field.expect("the field opens");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        field.update_in(cx, |field, window, cx| {
            field.set_value("Likes short replies", window, cx);
            cx.emit(InputEvent::PressEnter {
                secondary: false,
                shift: false,
            });
        });
        cx.run_until_parked();
        assert_eq!(
            *seen.borrow(),
            [
                MemoryEvent::Used(false),
                MemoryEvent::Added {
                    text: "Likes short replies".into(),
                    scope: Some("About you".into()),
                },
            ]
        );
    }

    #[isonomic_ui::test]
    fn a_bare_panel_draws_without_its_own_chrome(cx: &mut isonomic_ui::TestAppContext) {
        let (panel, cx) = page(cx, |panel| {
            panel
                .bare(true)
                .toolbar(false)
                .footer(false)
                .in_use_switch(false)
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        // The page's own search drives the list.
        panel.update_in(cx, |panel, window, cx| panel.set_query("maya", window, cx));
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.search.read(cx).value().as_str(), "maya");
            assert!(panel.bare && !panel.show_toolbar && !panel.show_footer);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}
