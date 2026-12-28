// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::HashSet, time::Duration};

use crate::input::{InputEvent, InputState};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable as _, SharedString, Subscription,
    Task, Window,
};

use super::types::*;

/// How long a newly chosen single answer stays on screen, selected, before the
/// item confirms. Long enough to register the selection, short enough not to
/// read as a wait.
const CHOICE_CONFIRM_DELAY: Duration = Duration::from_millis(150);

struct ItemRuntime {
    disabled: bool,
    choice_disabled: Vec<bool>,
    input_disabled: bool,
    answer: QuestionnaireAnswer,
    initial_answer: QuestionnaireAnswer,
    initial_input_value: Option<SharedString>,
    skipped: bool,
    validation_attempted: bool,
    internal_error: Option<QuestionnaireValidationError>,
    external_error: Option<QuestionnaireValidationError>,
    focus_handle: FocusHandle,
    choice_focus_handles: Vec<FocusHandle>,
    input_focus_handle: Option<FocusHandle>,
}

/// Owns questionnaire answers, validation, navigation and focus state.
pub struct QuestionnaireState {
    items: Vec<QuestionnaireItemDefinition>,
    runtime: Vec<ItemRuntime>,
    current: Option<usize>,
    initial_current: Option<SharedString>,
    shortcut_mode: Option<QuestionnaireShortcutMode>,
    complete: bool,
    /// The confirm a chosen single answer scheduled. Changing an answer or the
    /// current item, or confirming by any other path, drops it first.
    pending_confirm: Option<Task<()>>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

mod accessors;
mod events;
mod logic;
mod logic_2;

#[cfg(test)]
mod tests;
