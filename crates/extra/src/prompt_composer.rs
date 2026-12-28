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

impl ComposerAttachment {
    /// Create a finished attachment.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: None,
            loading: false,
        }
    }

    /// Add a short line after the name.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Mark it as still loading.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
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

impl ComposerChoice {
    /// Create an entry.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            note: None,
        }
    }

    /// Add a quiet line under the name.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    fn menu_label(&self) -> SharedString {
        match &self.note {
            Some(note) => format!("{}  \u{b7}  {note}", self.label).into(),
            None => self.label.clone(),
        }
    }
}

/// What the person asked to attach from the plus menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachKind {
    /// Files from the computer.
    Files,
    /// Photos or screenshots.
    Images,
}

/// What opened a suggestion menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestTrigger {
    /// "/" at the start of a line, for commands.
    Slash,
    /// "@" at the start or after a space, for mentions.
    Mention,
}

impl SuggestTrigger {
    fn mark(self) -> char {
        match self {
            Self::Slash => '/',
            Self::Mention => '@',
        }
    }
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
    /// Files were dropped on the composer. Upload state stays with the owner.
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
    attach: bool,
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

impl EventEmitter<PromptComposerEvent> for PromptComposer {}

impl Focusable for PromptComposer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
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

impl PromptComposer {
    /// Create a composer with a placeholder in the empty field.
    pub fn new(
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = placeholder.into();
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .placeholder(placeholder);
            field.set_submit_on_enter(true, cx);
            field
        });
        let field_events =
            cx.subscribe_in(
                &field,
                window,
                |this, field, event, window, cx| match event {
                    InputEvent::PressEnter { shift: false, .. } => {
                        // Enter ends a composition: a half-written message stays.
                        if !this.end_composition(window, cx) {
                            this.submit(window, cx);
                        }
                    }
                    InputEvent::Change => {
                        let text = field.read(cx).value();
                        this.track_query(&text, cx);
                        cx.emit(PromptComposerEvent::Changed(text));
                        cx.notify();
                    }
                    _ => {}
                },
            );
        Self {
            field,
            attachments: Vec::new(),
            models: Vec::new(),
            model: None,
            folders: Vec::new(),
            folder: None,
            apps: Vec::new(),
            busy: false,
            listening: false,
            disabled: false,
            dictation: true,
            attach: true,
            comfortable: false,
            min_height: None,
            apps_below: false,
            quiet_focus: false,
            max_chars: None,
            readonly: false,
            query: None,
            suggestions: Vec::new(),
            highlight: 0,
            leading: None,
            trailing: None,
            above: None,
            modes: Vec::new(),
            mode: None,
            context: Vec::new(),
            token_budget: None,
            tray_open: false,
            tray_hovered: false,
            queue: Vec::new(),
            queue_while_busy: false,
            _field_events: field_events,
        }
    }

    /// Offer these suggestions in the open menu, best first. An empty list
    /// hides the menu until the word changes.
    pub fn set_suggestions(&mut self, suggestions: Vec<ComposerChoice>, cx: &mut Context<Self>) {
        self.suggestions = if self.query.is_some() {
            suggestions
        } else {
            Vec::new()
        };
        self.highlight = 0;
        cx.notify();
    }

    /// Change the placeholder in the empty field.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = placeholder.into();
        self.field.update(cx, |field, cx| {
            field.set_placeholder(placeholder, window, cx)
        });
    }

    /// Empty the field and close any suggestion menu.
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.close_query(cx);
        cx.notify();
    }

    /// Keep the text but stop it being changed or sent.
    pub fn set_readonly(&mut self, readonly: bool, cx: &mut Context<Self>) {
        self.readonly = readonly;
        cx.notify();
    }

    /// Put the owner's controls after the plus menu, such as a voice button.
    pub fn set_leading_slot(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.leading = view;
        cx.notify();
    }

    /// Put the owner's controls just before send, such as a model picker.
    pub fn set_trailing_slot(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.trailing = view;
        cx.notify();
    }

    /// Put the owner's content above the field, such as file cards.
    pub fn set_above_slot(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.above = view;
        cx.notify();
    }

    /// Offer these modes on a switch at the start of the toolbar, with
    /// `selected` on. Shift+Tab in the field turns to the next one.
    pub fn set_modes(
        &mut self,
        modes: Vec<ComposerMode>,
        selected: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.modes = modes;
        self.mode = selected;
        cx.notify();
    }

    /// Show these items in the context tray over the field, and measure
    /// them against `budget` tokens when there is one. An empty list hides
    /// the tray.
    pub fn set_context(
        &mut self,
        items: Vec<ContextItem>,
        budget: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        self.context = items;
        self.token_budget = budget;
        cx.notify();
    }

    /// Open or close the context tray's list of items. Closed by default,
    /// where only its summary line shows.
    pub fn set_context_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.tray_open = open;
        cx.notify();
    }

    /// Let messages be written while the assistant is busy: Enter then sends
    /// [`PromptComposerEvent::Queue`] instead of nothing. Off by default.
    pub fn set_queue_while_busy(&mut self, queue: bool, cx: &mut Context<Self>) {
        self.queue_while_busy = queue;
        cx.notify();
    }

    /// Show these messages, in order, as waiting to be sent.
    pub fn set_queue(&mut self, queue: Vec<QueuedMessage>, cx: &mut Context<Self>) {
        self.queue = queue;
        cx.notify();
    }

    fn current_mode(&self) -> Option<usize> {
        self.mode
            .as_ref()
            .and_then(|id| self.modes.iter().position(|mode| &mode.id == id))
    }

    fn track_query(&mut self, text: &str, cx: &mut Context<Self>) {
        match open_token(text) {
            Some((trigger, start, query)) => {
                if self.query != Some((trigger, start)) {
                    self.suggestions.clear();
                }
                self.query = Some((trigger, start));
                self.highlight = 0;
                cx.emit(PromptComposerEvent::Query {
                    trigger,
                    query: query.into(),
                });
            }
            None => self.close_query(cx),
        }
    }

    fn close_query(&mut self, cx: &mut Context<Self>) {
        if self.query.take().is_some() {
            self.suggestions.clear();
            cx.emit(PromptComposerEvent::QueryClosed);
        }
    }

    fn accept(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some((trigger, start)), Some(choice)) =
            (self.query, self.suggestions.get(ix).cloned())
        else {
            return;
        };
        let text = self.field.read(cx).value();
        let head = text.get(..start).unwrap_or(&text);
        let next = format!("{head}{}{} ", trigger.mark(), choice.label);
        self.query = None;
        self.suggestions.clear();
        self.field
            .update(cx, |field, cx| field.set_value(next, window, cx));
        cx.emit(PromptComposerEvent::AcceptSuggestion {
            trigger,
            id: choice.id,
        });
        cx.notify();
    }

    fn capture_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if (keys.modifiers.platform || keys.modifiers.control) && keys.key == "v" {
            // With attaching off, a pasted image is left alone and text pastes as usual.
            if self.disabled || self.readonly || !self.attach {
                return;
            }
            let images: Vec<Image> = cx
                .read_from_clipboard()
                .map(|item| {
                    item.entries()
                        .iter()
                        .filter_map(|entry| match entry {
                            ClipboardEntry::Image(image) => Some(image.clone()),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !images.is_empty() {
                cx.emit(PromptComposerEvent::PasteImages(images));
                cx.stop_propagation();
            }
            return;
        }
        // Enter while composing belongs to the input method, not the menu.
        if keys.key == "enter" && self.query.is_some() && self.end_composition(window, cx) {
            cx.stop_propagation();
            return;
        }
        let count = self.suggestions.len();
        if keys.key == "tab"
            && keys.modifiers.shift
            && !self.modes.is_empty()
            && !self.disabled
            && (self.query.is_none() || count == 0)
        {
            // Shift+Tab turns to the next mode while there is no menu.
            if let Some(next) = tray::next_mode(self.current_mode(), self.modes.len(), false) {
                cx.emit(PromptComposerEvent::SelectMode(self.modes[next].id.clone()));
                cx.stop_propagation();
            }
            return;
        }
        if self.query.is_none() || count == 0 {
            return;
        }
        match keys.key.as_str() {
            "down" => self.highlight = (self.highlight + 1) % count,
            "up" => self.highlight = (self.highlight + count - 1) % count,
            "enter" | "tab" => {
                let ix = self.highlight;
                self.accept(ix, window, cx);
            }
            "escape" => self.close_query(cx),
            _ => return,
        }
        cx.notify();
        cx.stop_propagation();
    }

    /// Show these attachments as chips over the field.
    pub fn set_attachments(
        &mut self,
        attachments: Vec<ComposerAttachment>,
        cx: &mut Context<Self>,
    ) {
        self.attachments = attachments;
        cx.notify();
    }

    /// Offer these models, with `selected` shown on the model button.
    pub fn set_models(
        &mut self,
        models: Vec<ComposerChoice>,
        selected: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.models = models;
        self.model = selected;
        cx.notify();
    }

    /// Offer these working folders, with `selected` shown on the folder button.
    pub fn set_folders(
        &mut self,
        folders: Vec<ComposerChoice>,
        selected: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.folders = folders;
        self.folder = selected;
        cx.notify();
    }

    /// List these apps, each on or off.
    pub fn set_apps(&mut self, apps: Vec<(ComposerChoice, bool)>, cx: &mut Context<Self>) {
        self.apps = apps;
        cx.notify();
    }

    /// Say whether the assistant is answering: send turns into stop.
    pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        cx.notify();
    }

    /// Say whether dictation is listening: the microphone pulses.
    pub fn set_listening(&mut self, listening: bool, cx: &mut Context<Self>) {
        self.listening = listening;
        cx.notify();
    }

    /// Turn the whole composer off, such as while offline.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    /// Say whether things can be attached. On by default.
    ///
    /// Off hides the attach button, the plus that adds files and photos, and
    /// the composer no longer takes dropped files or pasted images, so
    /// [`PromptComposerEvent::Attach`], [`PromptComposerEvent::DropFiles`]
    /// and [`PromptComposerEvent::PasteImages`] are never sent. Use it where
    /// nothing can be attached.
    pub fn set_attach(&mut self, attach: bool, cx: &mut Context<Self>) {
        self.attach = attach;
        cx.notify();
    }

    /// Show focus quietly: a slightly darker neutral edge and no colour. Off
    /// by default, where a focused composer takes the theme's ring colour.
    ///
    /// For a composer that holds the keyboard whenever its screen is open,
    /// where a coloured edge would never go away.
    pub fn set_quiet_focus(&mut self, quiet: bool, cx: &mut Context<Self>) {
        self.quiet_focus = quiet;
        cx.notify();
    }

    /// Use the roomier size. Off by default, where the composer is compact.
    ///
    /// The comfortable composer has more padding (14 px above, 12 at the end,
    /// 10 below, 16 at the start), a 14 px gap between the field and the
    /// controls, a row of controls 32 px high, and round 32 px Send and Stop
    /// buttons, with Stop filled.
    pub fn set_comfortable(&mut self, comfortable: bool, cx: &mut Context<Self>) {
        self.comfortable = comfortable;
        cx.notify();
    }

    /// Hold the composer at least this tall, as on a home screen where it
    /// stands taller than in a chat. The room goes under the text; the
    /// controls stay at the bottom. `None`, the default, fits the content.
    pub fn set_min_height(&mut self, height: Option<Pixels>, cx: &mut Context<Self>) {
        self.min_height = height;
        cx.notify();
    }

    /// Move the folder and apps pickers out of the toolbar into a quiet tray
    /// under the composer. Off by default.
    pub fn set_apps_below(&mut self, below: bool, cx: &mut Context<Self>) {
        self.apps_below = below;
        cx.notify();
    }

    /// Show or hide the microphone. Shown by default.
    pub fn set_dictation(&mut self, dictation: bool, cx: &mut Context<Self>) {
        self.dictation = dictation;
        cx.notify();
    }

    /// Count characters down near this limit, and hold send past it.
    pub fn set_max_chars(&mut self, max: Option<usize>, cx: &mut Context<Self>) {
        self.max_chars = max;
        cx.notify();
    }

    /// Replace the text in the field.
    pub fn set_text(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.into();
        self.field
            .update(cx, |field, cx| field.set_value(text, window, cx));
    }

    /// Add text at the end of the field, such as words heard by dictation.
    pub fn insert_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.field.read(cx).value();
        let joined = if current.is_empty() || current.ends_with(' ') {
            format!("{current}{text}")
        } else {
            format!("{current} {text}")
        };
        self.field
            .update(cx, |field, cx| field.set_value(joined, window, cx));
    }

    /// The text in the field.
    pub fn text(&self, cx: &App) -> SharedString {
        self.field.read(cx).value()
    }

    /// Put the caret in the field.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.field.focus_handle(cx).focus(window, cx);
    }

    /// Keep any text still being composed, and say whether there was some.
    fn end_composition(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.field.update(cx, |field, cx| {
            let composing = field.marked_text_range(window, cx).is_some();
            if composing {
                field.unmark_text(window, cx);
            }
            composing
        })
    }

    /// Put `text` in the field as an input method does while it is composing,
    /// replacing what was composed before.
    #[cfg(feature = "test-support")]
    pub fn compose(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, text, None, window, cx)
        });
    }

    /// Commit the composition as `text`, as an input method does when the
    /// person picks a candidate.
    #[cfg(feature = "test-support")]
    pub fn commit_composition(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            field.replace_text_in_range(None, text, window, cx)
        });
    }

    /// Whether the field holds text that is still being composed.
    #[cfg(feature = "test-support")]
    pub fn is_composing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.field.update(cx, |field, cx| {
            field.marked_text_range(window, cx).is_some()
        })
    }

    fn over_limit(&self, text: &str) -> bool {
        self.max_chars.is_some_and(|max| text.chars().count() > max)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let queueing = self.busy && self.queue_while_busy;
        if (self.busy && !queueing) || self.disabled || self.readonly {
            return;
        }
        let text = self.field.read(cx).value();
        if !can_send(&text, &self.attachments, self.over_limit(&text)) {
            return;
        }
        let attachments = self.attachments.iter().map(|a| a.id.clone()).collect();
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
        let text: SharedString = text.trim().to_string().into();
        cx.emit(if queueing {
            PromptComposerEvent::Queue { text, attachments }
        } else {
            PromptComposerEvent::Submit { text, attachments }
        });
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // Escape stops an answer that is coming in.
        if event.keystroke.key == "escape" && self.busy {
            cx.emit(PromptComposerEvent::Stop);
            cx.stop_propagation();
        }
    }

    fn chip(&self, attachment: &ComposerAttachment, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let id = attachment.id.clone();
        h_flex()
            .flex_none()
            .max_w(px(220.))
            .gap_1p5()
            .h(px(30.))
            .pl_2()
            .pr_0p5()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted.opacity(0.5))
            .text_caption()
            .child(if attachment.loading {
                Spinner::new().xsmall().color(quiet).into_any_element()
            } else {
                Icon::new(IconName::File)
                    .xsmall()
                    .text_color(quiet)
                    .into_any_element()
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_medium()
                    .child(attachment.name.clone()),
            )
            .children(
                attachment
                    .detail
                    .clone()
                    .map(|detail| div().flex_none().text_color(quiet).child(detail)),
            )
            .child(
                Button::new(SharedString::from(format!("remove-{}", attachment.id)))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .disabled(self.disabled)
                    .accessibility_label(format!("Remove {}", attachment.name))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(PromptComposerEvent::RemoveAttachment(id.clone()))
                    })),
            )
    }
}

/// The side of a compact composer's tool and send buttons.
const TOOL_BUTTON: f32 = 28.;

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

impl Render for PromptComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let corner_lg = corner::lg(cx);
        let corner_sm = corner::sm(cx);
        let corner_full = corner::full(cx);
        let theme = cx.theme();
        let fill = theme.background;
        let line = theme.border;
        let quiet = theme.muted_foreground;
        let danger = theme.danger;
        // The composer's corners are rounder than a card's.
        let radius = composer_radius(theme.radius_lg);
        let focused = self.field.focus_handle(cx).contains_focused(window, cx);

        let text = self.field.read(cx).value();
        let over = self.over_limit(&text);
        let sendable = can_send(&text, &self.attachments, over) && !self.disabled;
        let left = chars_left(&text, self.max_chars);
        let disabled = self.disabled;
        let readonly = self.readonly;
        let entity = cx.entity();

        let menu = (self.query.is_some() && !self.suggestions.is_empty()).then(|| {
            let highlight = self.highlight;
            let chip = theme.muted;
            let trigger = self.query.map(|(trigger, _)| trigger);
            v_flex()
                .id("suggestions")
                .role(Role::ListBox)
                .aria_label(match trigger {
                    Some(SuggestTrigger::Slash) => "Commands",
                    _ => "Mentions",
                })
                .mx_1()
                .p_1()
                .gap_0p5()
                .max_h(px(220.))
                .overflow_y_scroll()
                .rounded(theme.radius)
                .border_1()
                .border_color(line)
                .children(self.suggestions.iter().enumerate().map(|(ix, choice)| {
                    let on = ix == highlight;
                    h_flex()
                        .id(ElementId::Name(format!("suggestion-{ix}").into()))
                        .role(Role::ListBoxOption)
                        .aria_label(choice.menu_label())
                        .aria_selected(on)
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(theme.radius)
                        .cursor_pointer()
                        .when(!on, |this| this.press_tint(cx))
                        .when(on, |this| this.bg(chip))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.accept(ix, window, cx)),
                        )
                        .child(div().font_medium().child(choice.label.clone()))
                        .children(
                            choice
                                .note
                                .clone()
                                .map(|note| div().text_caption().text_color(quiet).child(note)),
                        )
                }))
        });

        let chips: Vec<_> = self
            .attachments
            .clone()
            .iter()
            .map(|attachment| self.chip(attachment, cx).into_any_element())
            .collect();

        let comfortable = self.comfortable;
        let square = move |button: Button| {
            if comfortable {
                button
            } else {
                button
                    .size(px(TOOL_BUTTON))
                    .rounded(corner_lg)
                    .icon_size(isonomic_ui::component::Size::Medium)
            }
        };
        let plus = self.attach.then(|| {
            Button::new("attach")
                .ghost()
                .small()
                .map(square)
                .icon(IconName::Plus)
                .disabled(disabled)
                .tooltip("Add files and more")
                .accessibility_label("Add files and more")
                .dropdown_menu({
                    let entity = entity.clone();
                    move |menu, _, _| {
                        let files = entity.clone();
                        let images = entity.clone();
                        menu.item(
                            PopupMenuItem::new("Add files")
                                .icon(IconName::File)
                                .on_click(move |_, _, cx| {
                                    files.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::Attach(AttachKind::Files))
                                    })
                                }),
                        )
                        .item(
                            PopupMenuItem::new("Add photos and screenshots")
                                .icon(isonomic_ui::assets::IconName::Image)
                                .on_click(move |_, _, cx| {
                                    images.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::Attach(AttachKind::Images))
                                    })
                                }),
                        )
                    }
                })
        });

        let comfortable = self.comfortable;
        let below = self.apps_below;
        let folder = (!self.folders.is_empty()).then(|| {
            let current = self
                .folder
                .as_ref()
                .and_then(|id| self.folders.iter().find(|folder| &folder.id == id))
                .map(|folder| folder.label.clone())
                .unwrap_or_else(|| "No folder".into());
            let folders = self.folders.clone();
            let selected = self.folder.clone();
            let entity = entity.clone();
            Button::new("folder")
                .ghost()
                .map(|b| if comfortable { b } else { b.small() })
                .disabled(disabled)
                .icon(IconName::Folder)
                .label(current.clone())
                .accessibility_label(format!("Working folder: {current}"))
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu.label("Working folder");
                    for folder in &folders {
                        let entity = entity.clone();
                        let id = folder.id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(folder.menu_label())
                                .checked(selected.as_ref() == Some(&folder.id))
                                .on_click(move |_, _, cx| {
                                    let id = id.clone();
                                    entity.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::SelectFolder(id))
                                    })
                                }),
                        );
                    }
                    menu
                })
        });

        let apps = (!self.apps.is_empty()).then(|| {
            let on = self.apps.iter().filter(|(_, on)| *on).count();
            let apps = self.apps.clone();
            let entity = entity.clone();
            let label = format!("Apps {on}/{}", apps.len());
            // In the tray under the composer the apps read as an invitation
            // with a small mark for each app that is on.
            let marks: Vec<SharedString> = apps
                .iter()
                .filter(|(_, on)| *on)
                .map(|(app, _)| {
                    app.label
                        .chars()
                        .next()
                        .map(String::from)
                        .unwrap_or_default()
                        .into()
                })
                .collect();
            let chip = cx.theme().muted;
            let ink = cx.theme().foreground;
            Button::new("apps")
                .ghost()
                .map(|b| if comfortable { b } else { b.small() })
                .disabled(disabled)
                .map(|b| {
                    if below {
                        b.child(h_flex().gap_2().child("Connect apps").child(
                            h_flex().gap_1().children(marks.into_iter().map(|mark| {
                                div()
                                    .size(px(16.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(corner_sm)
                                    .bg(chip)
                                    .text_size(px(10.))
                                    .font_weight(isonomic_ui::FontWeight::SEMIBOLD)
                                    .text_color(ink)
                                    .child(mark)
                            })),
                        ))
                    } else {
                        b.icon(IconName::LayoutDashboard).label(label)
                    }
                })
                .accessibility_label(format!("Apps, {on} of {} on", apps.len()))
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu.label("Apps the assistant may use");
                    for (app, is_on) in &apps {
                        let entity = entity.clone();
                        let id = app.id.clone();
                        let next = !is_on;
                        menu = menu.item(
                            PopupMenuItem::new(app.menu_label())
                                .checked(*is_on)
                                .on_click(move |_, _, cx| {
                                    let id = id.clone();
                                    entity.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::ToggleApp { id, on: next })
                                    })
                                }),
                        );
                    }
                    menu
                })
        });

        let model = (!self.models.is_empty()).then(|| {
            let current = self
                .model
                .as_ref()
                .and_then(|id| self.models.iter().find(|model| &model.id == id))
                .map(|model| model.label.clone())
                .unwrap_or_else(|| "Model".into());
            let models = self.models.clone();
            let selected = self.model.clone();
            let entity = entity.clone();
            Button::new("model")
                .ghost()
                .map(|b| if comfortable { b } else { b.small() })
                .when(!comfortable, |this| this.h(px(TOOL_BUTTON)))
                .disabled(disabled)
                .label(current.clone())
                .dropdown_caret(true)
                .accessibility_label(format!("Model: {current}"))
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu.label("Model");
                    for model in &models {
                        let entity = entity.clone();
                        let id = model.id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(model.menu_label())
                                .checked(selected.as_ref() == Some(&model.id))
                                .on_click(move |_, _, cx| {
                                    let id = id.clone();
                                    entity.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::SelectModel(id))
                                    })
                                }),
                        );
                    }
                    menu
                })
        });

        let listening = self.listening;
        let mic = self.dictation.then(|| {
            let button = Button::new("dictate")
                .small()
                .map(square)
                .icon(IconName::Mic)
                .disabled(disabled)
                .map(|this| {
                    if listening {
                        this.danger()
                    } else {
                        this.ghost()
                    }
                })
                .tooltip(if listening {
                    "Stop dictating"
                } else {
                    "Dictate"
                })
                .accessibility_label(if listening {
                    "Stop dictating"
                } else {
                    "Dictate"
                })
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(PromptComposerEvent::Dictate(!listening))
                }));
            if listening && !cx.reduce_motion() {
                div()
                    .child(button)
                    .with_animation(
                        "listening",
                        Animation::new(std::time::Duration::from_millis(1200)).repeat(),
                        |this, time| {
                            let wave = (time * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                            this.opacity(0.65 + 0.35 * wave)
                        },
                    )
                    .into_any_element()
            } else {
                button.into_any_element()
            }
        });

        let comfortable = self.comfortable;
        // Round and 32 px across in the comfortable size; otherwise 28px
        // squares with 8px corners and a 16px glyph.
        let round = move |button: Button| {
            if comfortable {
                button.size(px(32.)).rounded(corner_full)
            } else {
                button
                    .size(px(TOOL_BUTTON))
                    .rounded(corner_lg)
                    .icon_size(isonomic_ui::component::Size::Medium)
            }
        };
        let (idle_fill, idle_ink) = idle_send_colors(cx);
        let send = if self.busy {
            // A round button in ink with a small filled square, in both
            // sizes: never a white box that reads as a checkbox.
            let size = if comfortable { 32. } else { TOOL_BUTTON };
            Button::new("stop")
                .small()
                .primary()
                .icon(Icon::new(CatalogIcon::SquareSolid).size(px(10.)))
                .tooltip("Stop  Esc")
                .accessibility_label("Stop the answer")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PromptComposerEvent::Stop)))
                .size(px(size))
                .rounded(corner_full)
        } else {
            Button::new("send")
                .small()
                .map(|this| {
                    // With nothing to send it is a quiet grey square, not a
                    // faded black one. It skips the 40% disabled fade: a
                    // faded arrow falls below 3:1. Both sizes wait this way.
                    if sendable {
                        this.primary()
                    } else {
                        this.ghost().bg(idle_fill).text_color(idle_ink).opacity(1.)
                    }
                })
                .icon(IconName::ArrowUp)
                .disabled(!sendable)
                .tooltip("Send  \u{21b5}")
                .accessibility_label("Send")
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
        };
        let send = if self.busy { send } else { round(send) };
        // While busy with queueing on, a message can wait its turn.
        let queue_button = (self.busy && self.queue_while_busy && sendable).then(|| {
            Button::new("queue")
                .small()
                .ghost()
                .icon(IconName::Plus)
                .label("Queue")
                .tooltip("Send when the answer is done  \u{21b5}")
                .accessibility_label("Queue this message")
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
        });
        let modes = self.render_modes(cx);
        let tray = self.render_tray(window, cx);
        let queue = self.render_queue(cx);
        // With the pickers below, they leave the toolbar for a tray the
        // composer sits on.
        let below = self.apps_below && (folder.is_some() || apps.is_some());
        let (folder, apps, tray_row) = if below {
            let row = h_flex()
                .h(px(40.))
                .px(px(10.))
                .gap_1()
                .text_color(cx.theme().muted_foreground)
                .children(folder)
                .child(div().flex_1())
                .children(apps);
            (None, None, Some(row))
        } else {
            (folder, apps, None)
        };
        let hairline = isonomic_ui::component::look::ink::hairline(cx);
        let tray_fill = isonomic_ui::component::look::ink::tray(cx);

        let composer = v_flex()
            .id("prompt-composer")
            .key_context("PromptComposer")
            .capture_key_down(cx.listener(Self::capture_key))
            .on_key_down(cx.listener(Self::key_down))
            .when(self.attach, |this| {
                this.drag_over::<ExternalPaths>(|style, _, _, cx| {
                    style.border_color(cx.theme().ring)
                })
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if !this.disabled && !this.readonly && this.attach {
                    cx.emit(PromptComposerEvent::DropFiles(paths.paths().to_vec()));
                }
            }))
            .w_full()
            // Compact: 92 px with one line. The text starts 14 px in, in line
            // with the tools under it, and its line 10 px down; 10 px at the
            // sides of the tools and below them.
            .gap(px(18.))
            .pt(px(8.))
            .px(px(10.))
            .pb(px(10.))
            .when_some(self.min_height, |this, height| this.min_h(height))
            .when(comfortable, |this| {
                this.gap(px(14.))
                    .pt(px(14.))
                    .pr(px(12.))
                    .pb(px(10.))
                    .pl(px(16.))
            })
            .rounded(radius)
            .bg(fill)
            .text_body()
            .line_height(relative(1.5))
            // The composer is a field: its ring firms while it holds the caret,
            // a full pixel unless the caller asked for a quiet focus.
            .shadow(match (focused, self.quiet_focus) {
                (true, false) => isonomic_ui::component::look::surface::field_focus(cx),
                // Quiet: barely firmer than at rest, never the hover edge.
                (true, true) => isonomic_ui::component::look::surface::resting_hover(cx),
                (false, _) => resting_shadow(cx),
            })
            // Over the pointer, an idle composer firms its edge as a field does.
            .when(!focused && !disabled, |this| {
                let firm = isonomic_ui::component::look::surface::field_hover(cx);
                this.hover(move |style| style.shadow(firm))
            })
            .when(disabled, |this| this.opacity(0.6))
            .children(self.above.clone())
            .children(queue)
            .children(tray)
            .when(!chips.is_empty(), |this| {
                this.child(h_flex().flex_wrap().gap_1p5().px_1().pt_1().children(chips))
            })
            .children(menu)
            .child(
                // In the comfortable size the field is exactly one line high
                // when empty, so the whole composer is 96 px; it grows with
                // the text as before.
                // The small field has 2 px above and below one line of text and
                // 8 px at the sides, which the wrapper takes back so the text
                // starts at the composer's own padding.
                div()
                    .flex_1()
                    .when(!comfortable, |this| this.mx(px(-4.)))
                    .when(comfortable, |this| this.mx(px(-8.)))
                    .child(
                        Textarea::new(&self.field)
                            .appearance(false)
                            .map(|t| if comfortable { t } else { t.small() })
                            .disabled(disabled || readonly)
                            .aria_label("Message"),
                    ),
            )
            .child(
                // Two groups that wrap: in a narrow column the model, the
                // microphone and Send drop to a second line instead of
                // running past the edge.
                h_flex()
                    .flex_wrap()
                    .gap_1()
                    .when(comfortable, |this| this.min_h(px(32.)))
                    .child(
                        h_flex()
                            .gap_1()
                            .children(plus)
                            .children(modes)
                            .children(self.leading.clone())
                            .children(folder)
                            .children(apps),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .ml_auto()
                            .gap_1()
                            .children(left.map(|left| {
                                div()
                                    .flex_none()
                                    .px_1()
                                    .text_caption()
                                    .text_color(if left < 0 { danger } else { quiet })
                                    .child(left.to_string())
                            }))
                            .children(self.trailing.clone())
                            .children(model)
                            .children(mic)
                            .children(queue_button)
                            .child(send),
                    ),
            );
        match tray_row {
            Some(row) => v_flex()
                .w_full()
                .rounded(radius)
                .border_1()
                .border_color(hairline)
                .bg(tray_fill)
                .child(composer)
                .child(row)
                .into_any_element(),
            None => composer.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_composer_rounds_past_a_card() {
        assert_eq!(composer_radius(px(10.)), px(16.));
    }

    #[isonomic_ui::test]
    fn an_idle_send_lands_on_a_quiet_wash(cx: &mut isonomic_ui::TestAppContext) {
        cx.update(isonomic_ui::init);
        cx.update(|cx| {
            let (fill, ink) = idle_send_colors(cx);
            assert!((fill.a - 0.06).abs() < 1e-6);
            // The wash over the composer's own fill, then the arrow on it.
            let under = cx.theme().background.to_rgb();
            let wash = fill.to_rgb();
            let mix = |a: f32, b: f32| a * (1. - fill.a) + b * fill.a;
            let wash = isonomic_ui::Rgba {
                r: mix(under.r, wash.r),
                g: mix(under.g, wash.g),
                b: mix(under.b, wash.b),
                a: 1.,
            };
            let ratio = crate::contrast_color_picker::contrast_ratio(ink, wash.into());
            assert!(ratio >= 3., "idle send arrow at {ratio}:1");
        });
    }

    #[test]
    fn something_must_be_there_to_send() {
        assert!(!can_send("", &[], false));
        assert!(!can_send("   ", &[], false));
        assert!(can_send("Close March", &[], false));
        assert!(can_send(
            "",
            &[ComposerAttachment::new("a", "march.csv")],
            false
        ));
    }

    #[test]
    fn a_loading_attachment_or_too_much_text_holds_send() {
        let loading = ComposerAttachment::new("a", "march.csv").loading(true);
        assert!(!can_send("Close March", &[loading], false));
        assert!(!can_send("Close March", &[], true));
    }

    #[test]
    fn the_count_shows_near_the_limit() {
        assert_eq!(chars_left("abc", None), None);
        assert_eq!(chars_left("abc", Some(100)), None);
        assert_eq!(chars_left(&"a".repeat(80), Some(100)), Some(20));
        assert_eq!(chars_left(&"a".repeat(103), Some(100)), Some(-3));
    }

    #[test]
    fn triggers_open_only_where_they_belong() {
        assert_eq!(
            open_token("/clo"),
            Some((SuggestTrigger::Slash, 0, "clo".into()))
        );
        assert_eq!(
            open_token("Ask \n/sum"),
            Some((SuggestTrigger::Slash, 5, "sum".into()))
        );
        assert_eq!(open_token("Ask /sum"), None);
        assert_eq!(
            open_token("Ask @Da"),
            Some((SuggestTrigger::Mention, 4, "Da".into()))
        );
        assert_eq!(
            open_token("@"),
            Some((SuggestTrigger::Mention, 0, String::new()))
        );
        assert_eq!(open_token("mail@x"), None);
        assert_eq!(open_token("Ask @Dana "), None);
        assert_eq!(open_token(""), None);
    }

    #[test]
    fn menu_entries_carry_their_note() {
        let model = ComposerChoice::new("fast", "Ledger Fast").note("Quick answers");
        assert_eq!(
            model.menu_label().as_ref(),
            "Ledger Fast  \u{b7}  Quick answers"
        );
        assert_eq!(
            ComposerChoice::new("x", "Plain").menu_label().as_ref(),
            "Plain"
        );
    }
}
