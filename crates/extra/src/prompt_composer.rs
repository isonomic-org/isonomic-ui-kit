// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prompt composer: the field where a person writes to an assistant.
//!
//! A growing text field sits over a row of controls: a plus menu for
//! attaching things, the working folder, the apps the assistant may use, the
//! model, a microphone and the send button. Attachments show as chips above
//! the field. While the assistant answers, send turns into stop.
//!
//! Typing "/" at the start of a line or "@" after a space opens a menu of
//! suggestions the owner supplies; Up and Down move, Enter or Tab picks and
//! Escape closes. Files dropped on the composer and images pasted into it
//! are reported, and the owner can put its own controls in slots before the
//! toolbar, before send, and above the field.
//!
//! The composer only shows what it is given and reports what the person
//! does. Its owner keeps the attachments, the models, the folder, the apps,
//! the suggestions, whether the assistant is busy and whether dictation is
//! listening.
//!
//! It can also offer ways of working, such as ask, plan and act, as a switch
//! at the start of the toolbar that Shift+Tab turns over; a context tray over
//! the field that sums what the assistant will read in tokens against a
//! budget and opens into a row per item; and, while the assistant is busy, a
//! queue: Enter then holds the message back in a list over the field, each
//! with edit, send now and remove.

mod tray;

pub use tray::{ComposerMode, ContextItem, QueuedMessage, token_words};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::spinner::Spinner;
use std::path::PathBuf;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyView, App, AppContext as _, ClipboardEntry, Context,
    ElementId, Entity, EntityInputHandler as _, EventEmitter, ExternalPaths, FocusHandle,
    Focusable, Hsla, Image, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div, hsla, prelude::FluentBuilder as _, px, relative,
};

use crate::common::resting_shadow;

/// Something attached to the next message.
#[derive(Debug, Clone, PartialEq)]
pub struct ComposerAttachment {
    /// Identifies it in [`PromptComposerEvent::RemoveAttachment`].
    pub id: SharedString,
    /// What the chip says, usually a file name.
    pub name: SharedString,
    /// A short line after the name, such as a size.
    pub detail: Option<SharedString>,
    /// Still on its way in: the chip shows a spinner and send waits.
    pub loading: bool,
}

/// One entry in a menu of the composer: a model, a folder or an app.
#[derive(Debug, Clone, PartialEq)]
pub struct ComposerChoice {
    /// Identifies it in the events.
    pub id: SharedString,
    /// Its name.
    pub label: SharedString,
    /// A quiet line under the name in the menu.
    pub note: Option<SharedString>,
}

/// What the person asked to attach from the plus menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachKind {
    /// Files from the computer.
    Files,
    /// Photos or screenshots.
    Images,
}

#[derive(Clone, Copy, Default)]
struct AttachKinds {
    files: bool,
    images: bool,
}

impl AttachKinds {
    fn any(self) -> bool {
        self.files || self.images
    }

    fn allows(self, kind: AttachKind) -> bool {
        match kind {
            AttachKind::Files => self.files,
            AttachKind::Images => self.images,
        }
    }

    fn accepts(self, path: &std::path::Path) -> bool {
        use isonomic_ui::component::attachment::FileFamily;

        if FileFamily::of(&path.to_string_lossy()) == FileFamily::Image {
            self.images
        } else {
            self.files
        }
    }
}

/// What opened a suggestion menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestTrigger {
    /// "/" at the start of a line, for commands.
    Slash,
    /// "@" at the start or after a space, for mentions.
    Mention,
}

/// The word being typed after a trigger at the end of `text`: the trigger,
/// the byte where the word starts, and what follows the trigger.
pub fn open_token(text: &str) -> Option<(SuggestTrigger, usize, String)> {
    if text.is_empty() || text.ends_with(char::is_whitespace) {
        return None;
    }
    let start = text
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(ix, c)| ix + c.len_utf8());
    let word = &text[start..];
    let line_start = start == 0 || text[..start].ends_with('\n');
    let mut chars = word.chars();
    match chars.next() {
        Some('/') if line_start => Some((SuggestTrigger::Slash, start, chars.as_str().to_string())),
        Some('@') => Some((SuggestTrigger::Mention, start, chars.as_str().to_string())),
        _ => None,
    }
}

/// What happened in the composer.
#[derive(Debug, Clone, PartialEq)]
pub enum PromptComposerEvent {
    /// Send was pressed, or Enter in the field. Carries the text and the ids
    /// of the attachments. The field clears itself.
    Submit {
        /// The message, trimmed.
        text: SharedString,
        /// The attachments sent with it.
        attachments: Vec<SharedString>,
    },
    /// Stop was pressed while the assistant was busy.
    Stop,
    /// The plus menu asked for something to attach.
    Attach(AttachKind),
    /// An attachment's remove button was pressed.
    RemoveAttachment(SharedString),
    /// Another model was picked.
    SelectModel(SharedString),
    /// Another working folder was picked.
    SelectFolder(SharedString),
    /// An app was switched on or off.
    ToggleApp {
        /// The app.
        id: SharedString,
        /// Whether it is now on.
        on: bool,
    },
    /// The microphone was pressed. Start or stop your recogniser, then pass
    /// [`PromptComposer::set_listening`] and what it hears to
    /// [`PromptComposer::insert_text`].
    Dictate(bool),
    /// The text changed.
    Changed(SharedString),
    /// A suggestion menu opened, or the word after its trigger changed.
    /// Offer matches with [`PromptComposer::set_suggestions`].
    Query {
        /// What opened the menu.
        trigger: SuggestTrigger,
        /// What follows the trigger so far.
        query: SharedString,
    },
    /// The suggestion menu closed without a pick.
    QueryClosed,
    /// A suggestion was picked. Its word in the field became the trigger and
    /// the suggestion's label.
    AcceptSuggestion {
        /// What opened the menu.
        trigger: SuggestTrigger,
        /// The suggestion picked.
        id: SharedString,
    },
    /// Files were dropped or pasted into the composer. Upload state stays with the owner.
    DropFiles(Vec<PathBuf>),
    /// Images were pasted into the field.
    PasteImages(Vec<Image>),
    /// Another mode was picked, by click or with Shift+Tab.
    SelectMode(SharedString),
    /// An item's remove button in the context tray was pressed.
    RemoveContext(SharedString),
    /// Enter or Queue was pressed while the assistant was busy and queueing
    /// is on. Add the message to the list passed to
    /// [`PromptComposer::set_queue`]. The field clears itself.
    Queue {
        /// The message, trimmed.
        text: SharedString,
        /// The attachments sent with it.
        attachments: Vec<SharedString>,
    },
    /// A queued message's remove button was pressed.
    RemoveQueued(SharedString),
    /// A queued message's send now button was pressed.
    SendQueuedNow(SharedString),
    /// A queued message's edit button was pressed. Take it out of the queue
    /// and put its text back with [`PromptComposer::set_text`].
    EditQueued(SharedString),
}

/// The field where a person writes to an assistant.
pub struct PromptComposer {
    field: Entity<TextareaState>,
    attachments: Vec<ComposerAttachment>,
    models: Vec<ComposerChoice>,
    model: Option<SharedString>,
    folders: Vec<ComposerChoice>,
    folder: Option<SharedString>,
    apps: Vec<(ComposerChoice, bool)>,
    busy: bool,
    listening: bool,
    disabled: bool,
    dictation: bool,
    attach: AttachKinds,
    comfortable: bool,
    min_height: Option<Pixels>,
    apps_below: bool,
    quiet_focus: bool,
    max_chars: Option<usize>,
    readonly: bool,
    query: Option<(SuggestTrigger, usize)>,
    suggestions: Vec<ComposerChoice>,
    highlight: usize,
    leading: Option<AnyView>,
    trailing: Option<AnyView>,
    above: Option<AnyView>,
    modes: Vec<ComposerMode>,
    mode: Option<SharedString>,
    context: Vec<ContextItem>,
    token_budget: Option<u64>,
    tray_open: bool,
    tray_hovered: bool,
    queue: Vec<QueuedMessage>,
    queue_while_busy: bool,
    _field_events: Subscription,
}

/// Whether there is something to send: text, or a finished attachment with
/// nothing still loading.
fn can_send(text: &str, attachments: &[ComposerAttachment], over_limit: bool) -> bool {
    let loading = attachments.iter().any(|attachment| attachment.loading);
    let has_something = !text.trim().is_empty() || !attachments.is_empty();
    has_something && !loading && !over_limit
}

/// How many characters are left before the limit, once it is near.
fn chars_left(text: &str, max: Option<usize>) -> Option<i64> {
    let max = max? as i64;
    let used = text.chars().count() as i64;
    (used * 5 >= max * 4).then_some(max - used)
}

/// The side of a compact composer's tool and send buttons.
const TOOL_BUTTON: f32 = 28.;

/// Put `text` on a toolbar button: at the comfortable size it is set a size
/// up from a button's own label, to sit with the field's larger text.
fn comfortable_label(button: Button, text: SharedString, comfortable: bool) -> Button {
    if comfortable {
        button.child(div().text_lead().child(text))
    } else {
        button.label(text)
    }
}

/// The composer's corner radius: 6px rounder than a card's.
fn composer_radius(card: Pixels) -> Pixels {
    card + px(6.)
}

/// The fill and ink of the send button with nothing to send. The button
/// skips the disabled fade, so these land as they are: a 6% wash and the
/// muted ink, which keeps the arrow above 3:1 on the wash.
fn idle_send_colors(cx: &App) -> (Hsla, Hsla) {
    let base = if cx.theme().mode.is_dark() {
        hsla(0., 0., 1., 1.)
    } else {
        hsla(0., 0., 0., 1.)
    };
    (base.alpha(0.06), cx.theme().muted_foreground)
}

mod accessors;
mod events;
mod render;

#[cfg(test)]
mod tests;
