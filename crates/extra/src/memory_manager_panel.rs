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
use isonomic_ui::base::{Presence, PressableExt as _, Transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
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
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task,
    Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::common::{
    EscapeLetsGoExt as _, KeyStopExt as _, ease_out, hover_state, icon_tile, over, resting_shadow,
    track_hover,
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
    /// The list's scroll, so a row whose action takes keyboard focus scrolls
    /// into view.
    list_scroll: ScrollHandle,
    /// The row last scrolled to for its focused action, so it is scrolled to
    /// once and the list then scrolls freely.
    revealed: Option<SharedString>,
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

mod render;
mod state;

#[cfg(test)]
mod tests;
