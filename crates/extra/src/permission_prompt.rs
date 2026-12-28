// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Permission prompt: an assistant asks for one specific right.
//!
//! The prompt says who asks, for what, why, and exactly what will happen. The
//! right can be given just once, for this chat, for a while, or always. Once
//! answered the prompt folds into one line with the time left and a way to
//! revoke it.
//!
//! A preview shows long text whole, such as a full command, and can hold a
//! diff. For risky and destructive prompts the allow key is deliberate: only
//! the modified Enter allows, a plain Enter does nothing, and Escape denies.
//! A preview longer than its box has to be scrolled to its end before Allow
//! works, by pointer or by key, and the card says so.
//!
//! A read-only prompt, for a view that cannot act such as an old chat opened
//! to read, shows what was asked with no buttons and no shortcuts.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex,
    key_hint::{KeyHint, spoken_keystroke},
    v_flex,
};
use isonomic_ui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    Keystroke, ParentElement as _, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Task, TestSupportExt as _, Window,
    accesskit::Toggled, div, point, prelude::FluentBuilder as _, px, relative,
};

use crate::approval_card::IRREVERSIBLE_NOTE;
use crate::common::{Unanswered, resting_shadow};

/// How much harm the action can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionRisk {
    /// Easy to take back.
    Safe,
    /// Changes something others will see.
    Risky,
    /// Cannot be taken back. It can never be allowed for good.
    Destructive,
}

/// How long a right is given for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionScope {
    /// This one time.
    Once,
    /// Until this chat ends. The owner ends it with the chat.
    Chat,
    /// For a set time.
    Timed,
    /// Until it is revoked.
    Always,
}

/// The answer to a prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionDecision {
    /// Whether the right was given.
    pub allow: bool,
    /// For how long.
    pub scope: PermissionScope,
    /// When the answer was given.
    pub at: Instant,
    /// When a timed right runs out.
    pub until: Option<Instant>,
}

/// One thing that will happen: a file, a recipient, an amount.
#[derive(Clone)]
pub struct PermissionItem {
    label: SharedString,
    meta: Option<SharedString>,
    icon: IconName,
}

/// Long text shown whole, such as a full command or a file's new content.
///
/// The text is set in the mono face and wrapped, never cut with an ellipsis.
/// Past its height the box scrolls, by wheel or by the arrow keys once it has
/// focus. A diff can sit under the text, or stand alone.
pub struct PermissionPreview {
    title: SharedString,
    text: SharedString,
    diff: Option<AnyElement>,
    max_height: Pixels,
}

type DecisionHandler = Rc<dyn Fn(Option<&PermissionDecision>, &mut Window, &mut App)>;
type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type Decide = Rc<dyn Fn(Option<PermissionDecision>, &mut Window, &mut App)>;

/// A request for one right, with a choice of how long to give it.
#[derive(IntoElement)]
pub struct PermissionPrompt {
    id: ElementId,
    style: StyleRefinement,
    who: SharedString,
    action: SharedString,
    target: Option<SharedString>,
    target_icon: Option<IconName>,
    risk: PermissionRisk,
    reason: Option<SharedString>,
    items: Vec<PermissionItem>,
    preview_title: SharedString,
    preview_limit: usize,
    preview: Option<PermissionPreview>,
    scopes: Vec<PermissionScope>,
    default_scope: PermissionScope,
    duration: Duration,
    deliberate: Option<bool>,
    decision: Option<Option<PermissionDecision>>,
    on_decision_change: Option<DecisionHandler>,
    frozen: bool,
    read_only: bool,
    unanswered: Option<Unanswered>,
}

/// The choices on offer. A destructive action is never offered for good.
fn offered_scopes(scopes: &[PermissionScope], risk: PermissionRisk) -> Vec<PermissionScope> {
    scopes
        .iter()
        .copied()
        .filter(|scope| risk != PermissionRisk::Destructive || *scope != PermissionScope::Always)
        .collect()
}

/// A length of time in words: "45 minutes", "1 hour", "2 hours".
fn duration_words(duration: Duration) -> String {
    let minutes = duration.as_secs().div_ceil(60).max(1);
    match (minutes / 60, minutes % 60) {
        (0, 1) => "1 minute".into(),
        (0, minutes) => format!("{minutes} minutes"),
        (1, 0) => "1 hour".into(),
        (hours, 0) => format!("{hours} hours"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// The time a right has left, in a few characters.
fn time_left(left: Duration) -> String {
    let seconds = left.as_secs();
    if seconds < 60 {
        format!("{seconds} s left")
    } else if seconds < 3600 {
        format!("{} min left", seconds / 60)
    } else {
        format!("{} h {} min left", seconds / 3600, seconds % 3600 / 60)
    }
}

/// The choice an arrow key moves to. It stops at the ends; Home and End
/// jump to them.
fn step_scope(
    scopes: &[PermissionScope],
    current: PermissionScope,
    key: &str,
) -> Option<PermissionScope> {
    let ix = scopes.iter().position(|scope| *scope == current)?;
    let next = match key {
        "right" => (ix + 1).min(scopes.len() - 1),
        "left" => ix.saturating_sub(1),
        "home" => 0,
        "end" => scopes.len() - 1,
        _ => return None,
    };
    Some(scopes[next])
}

/// Whether only the modified Enter allows: on for risky and destructive
/// prompts unless the owner says otherwise.
fn is_deliberate(setting: Option<bool>, risk: PermissionRisk) -> bool {
    setting.unwrap_or(risk != PermissionRisk::Safe)
}

/// What a key pressed inside the prompt does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyOutcome {
    /// Give the right.
    Allow,
    /// Refuse it.
    Deny,
    /// Pick another choice of how long.
    Pick(PermissionScope),
    /// Do nothing, and let nothing around the prompt act on it either.
    Swallow,
    /// Not the prompt's key: let it go on.
    Pass,
}

/// A key pressed somewhere inside the prompt.
#[derive(Debug, Clone, Copy)]
struct PromptKey<'a> {
    key: &'a str,
    /// Any modifier is held.
    modified: bool,
    /// The platform's main modifier is held: Command on a Mac, Control
    /// elsewhere.
    secondary: bool,
    /// The prompt itself has focus, not a button inside it.
    on_prompt: bool,
}

/// What a key does. The modified Enter always allows. A plain Enter allows
/// only on the prompt itself, and never when the allow key is deliberate.
fn key_outcome(
    press: PromptKey<'_>,
    deliberate: bool,
    scopes: &[PermissionScope],
    current: PermissionScope,
) -> KeyOutcome {
    if press.key == "enter" && press.secondary {
        return KeyOutcome::Allow;
    }
    if press.modified {
        return KeyOutcome::Pass;
    }
    match press.key {
        // A focused button answers Enter itself: Deny must deny.
        "enter" if !press.on_prompt => KeyOutcome::Pass,
        "enter" if deliberate => KeyOutcome::Swallow,
        "enter" => KeyOutcome::Allow,
        "escape" => KeyOutcome::Deny,
        key => step_scope(scopes, current, key).map_or(KeyOutcome::Pass, KeyOutcome::Pick),
    }
}

/// How far a key scrolls the preview, in pixels down, given its height.
fn preview_scroll(key: &str, height: Pixels) -> Option<Pixels> {
    let line = px(36.);
    let page = (height - line).max(line);
    match key {
        "down" => Some(line),
        "up" => Some(-line),
        "pagedown" | "space" => Some(page),
        "pageup" => Some(-page),
        // The offset is clamped, so these land on the top or the bottom.
        "home" => Some(px(-1.0e6)),
        "end" => Some(px(1.0e6)),
        _ => None,
    }
}

/// The line that says why Allow waits.
const READ_TO_THE_END: &str = "Scroll to the end of the preview to allow";

/// Whether part of a scrolled preview was never on show: it is taller than
/// its box and has not been scrolled to its end. A preview that fits, or that
/// has not been laid out yet, has nothing left unseen.
fn unseen_below(offset_y: Pixels, most: Pixels) -> bool {
    let slack = px(1.);
    most > slack && -offset_y < most - slack
}

/// Whether Allow has to wait for the preview to be read.
fn allow_waits(has_preview: bool, read: bool, scroll: &ScrollHandle) -> bool {
    has_preview && !read && unseen_below(scroll.offset().y, scroll.max_offset().y)
}

/// A count with commas between thousands: "2,000".
fn group_thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (ix, ch) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Two capitals that stand for whoever asks.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().find(|ch| ch.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

struct PromptState {
    scope: PermissionScope,
    decision: Option<PermissionDecision>,
    show_all: bool,
    /// Redraws once a second while a timed right runs.
    ticker: Option<Task<()>>,
    /// The prompt's own focus. Enter only allows while the prompt itself has
    /// it, never while a button inside it does.
    focus: FocusHandle,
    /// The preview's focus, so the keyboard can scroll it.
    preview_focus: FocusHandle,
    preview_scroll: ScrollHandle,
    /// The preview has been seen to its end, or was seen to fit its box.
    preview_read: bool,
}

mod render;
mod state;

#[cfg(test)]
mod tests;
