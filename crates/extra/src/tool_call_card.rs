// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool call card: one tool call of an assistant on a single line.
//!
//! The line shows the tool's name, a short summary and how the call stands: a
//! live timer while it runs, the time it took, or that it failed. It folds open
//! to the arguments and the result, each with a copy button, and to the error
//! with a retry. [`ToolCallGroup`] folds the calls of one turn into one quiet
//! line.
//!
//! Opt in to a one-line preview of the result under the folded line, and to
//! arguments that fold on their own, down to the names of their fields.

use std::{
    hash::{DefaultHasher, Hash as _, Hasher as _},
    ops::Range,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use isonomic_ui::base::Button as Pressable;
use isonomic_ui::base::{Easing, MotionReveal, Presence, transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Rope, Sizable as _, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    copy_button::CopyButton,
    h_flex,
    highlighter::SyntaxHighlighter,
    look, press_fills,
    shimmer::ShimmerText,
    spinner::Spinner,
    v_flex,
};
use isonomic_ui::{
    AnyElement, App, ClickEvent, Context, ElementId, HighlightStyle, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledText, Task, Window, canvas, div, percentage,
    prelude::FluentBuilder as _, px, relative, transparent_black,
};

use crate::common::{ease, ease_out, hover_state, over, paint_tick, resting_shadow, track_hover};

/// How often a running call redraws its timer.
const TICK: Duration = Duration::from_millis(100);
/// Code longer than this many lines is capped until "Show all" is pressed.
const CAPPED_LINES: usize = 12;
/// How much of a result the folded preview shows.
const PREVIEW_CHARS: usize = 140;

/// How a tool call stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCallStatus {
    /// Still running.
    Running,
    /// Returned a result.
    Success,
    /// Failed.
    Failed,
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type OpenHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Styles = Vec<(Range<usize>, HighlightStyle)>;

/// One tool call, folded to a line.
#[derive(IntoElement)]
pub struct ToolCallCard {
    id: ElementId,
    group_state: Option<isonomic_ui::Entity<CardState>>,
    style: StyleRefinement,
    name: SharedString,
    status: ToolCallStatus,
    summary: Option<SharedString>,
    icon: IconName,
    arguments: Option<SharedString>,
    result: Option<SharedString>,
    error: Option<SharedString>,
    started_at: Option<Instant>,
    duration: Option<Duration>,
    default_open: bool,
    open: Option<bool>,
    open_on_error: bool,
    on_open_change: Option<OpenHandler>,
    on_retry: Option<Handler>,
    result_preview: bool,
    foldable_arguments: bool,
    arguments_open: bool,
    question: Option<SharedString>,
    detail: Option<AnyElement>,
}

/// A duration the way a status shows it. A live timer always shows tenths of a
/// second below a minute; a finished call under a second shows milliseconds.
fn format_duration(elapsed: Duration, live: bool) -> String {
    let millis = elapsed.as_millis();
    if !live && millis < 1000 {
        return format!("{}ms", millis.max(1));
    }
    if millis < 60_000 {
        return format!("{}.{}s", millis / 1000, millis % 1000 / 100);
    }
    let seconds = elapsed.as_secs();
    let (minutes, hours) = (seconds / 60, seconds / 3600);
    if hours == 0 {
        format!("{minutes}m {:02}s", seconds % 60)
    } else if hours < 24 {
        format!("{hours}h {:02}m", minutes % 60)
    } else {
        format!("{}d {}h", hours / 24, hours % 24)
    }
}

/// Lay JSON out with one value per line. Returns `None` for text that does not
/// start like JSON or whose brackets do not close; that text is shown as it is.
fn pretty_json(text: &str) -> Option<String> {
    let text = text.trim();
    if !text.starts_with(['{', '[']) {
        return None;
    }
    let new_line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth));
    };
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '{' | '[' => {
                out.push(ch);
                while chars.peek().is_some_and(|next| next.is_whitespace()) {
                    chars.next();
                }
                // An empty object or list stays on one line.
                let close = if ch == '{' { '}' } else { ']' };
                if chars.peek() == Some(&close) {
                    out.push(close);
                    chars.next();
                } else {
                    depth += 1;
                    new_line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.checked_sub(1)?;
                new_line(&mut out, depth);
                out.push(ch);
            }
            ',' => {
                out.push(ch);
                new_line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            ch if ch.is_whitespace() => {}
            ch => out.push(ch),
        }
    }
    (depth == 0 && !in_string).then_some(out)
}

/// Text on one line for a preview: JSON laid out compactly, other text with
/// its lines joined, cut to `max` characters with an ellipsis.
fn one_line(text: &str, max: usize) -> String {
    let joined = match pretty_json(text) {
        Some(pretty) => pretty
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
            .replace("{ ", "{")
            .replace(" }", "}")
            .replace("[ ", "[")
            .replace(" ]", "]"),
        None => text.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    if joined.chars().count() <= max {
        joined
    } else {
        let cut: String = joined.chars().take(max).collect();
        format!("{}\u{2026}", cut.trim_end())
    }
}

/// How much a result holds, in words: "3 fields", "12 items", "4 lines".
/// `None` for a single line of plain text, which speaks for itself.
fn result_size(text: &str) -> Option<String> {
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let trimmed = text.trim();
    if pretty_json(trimmed).is_some() {
        let count = top_level_entries(trimmed);
        return Some(if trimmed.starts_with('{') {
            plural(count, "field", "fields")
        } else {
            plural(count, "item", "items")
        });
    }
    let lines = trimmed.lines().count();
    (lines > 1).then(|| plural(lines, "line", "lines"))
}

/// The number of values directly inside a JSON object or list.
fn top_level_entries(json: &str) -> usize {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut commas = 0;
    let mut any = false;
    for ch in json.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            if depth == 1 {
                any = true;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                if depth == 1 {
                    any = true;
                }
            }
            '{' | '[' => {
                if depth == 1 {
                    any = true;
                }
                depth += 1;
            }
            '}' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 1 => commas += 1,
            ch if depth == 1 && !ch.is_whitespace() => any = true,
            _ => {}
        }
    }
    if any { commas + 1 } else { 0 }
}

/// The names of the fields of a JSON object, in order, for the folded
/// arguments. Empty for anything that is not an object.
fn field_names(json: &str) -> Vec<String> {
    let json = json.trim();
    if !json.starts_with('{') || pretty_json(json).is_none() {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut current = String::new();
    // Whether the string being read sits where a field's name goes.
    let mut expecting_name = false;
    let mut reading_name = false;
    for ch in json.chars() {
        if in_string {
            if escaped {
                escaped = false;
                if reading_name {
                    current.push(ch);
                }
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
                if reading_name {
                    names.push(std::mem::take(&mut current));
                    reading_name = false;
                }
            } else if reading_name {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                reading_name = depth == 1 && expecting_name;
                expecting_name = false;
            }
            '{' | '[' => {
                depth += 1;
                expecting_name = depth == 1;
            }
            '}' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 1 => expecting_name = true,
            _ => {}
        }
    }
    names
}

/// What opening and closing by itself does when the status changes: a failed
/// call opens, and closes again on the next run if nobody touched it since.
/// Returns whether the card is open and whether it opened by itself.
fn after_status_change(
    previous: ToolCallStatus,
    next: ToolCallStatus,
    open: bool,
    auto_opened: bool,
) -> (bool, bool) {
    if next == ToolCallStatus::Failed && !open {
        (true, true)
    } else if previous == ToolCallStatus::Failed && auto_opened {
        (false, false)
    } else {
        (open, auto_opened)
    }
}

/// The time all calls took together, if every one of them says how long it took.
fn total_duration(durations: &[Option<Duration>]) -> Option<Duration> {
    if durations.is_empty() {
        return None;
    }
    durations.iter().copied().sum()
}

/// What a screen reader hears for the arguments' fold button.
fn arguments_words(open: bool, fields: usize) -> String {
    let fields = match fields {
        0 => String::new(),
        1 => ", 1 field".to_string(),
        n => format!(", {n} fields"),
    };
    format!(
        "Arguments{fields}, {}",
        if open { "expanded" } else { "collapsed" }
    )
}

/// The group's line from what its calls did, as in "Read plans.pdf,
/// searched the web", when each call says what it did and there are few
/// enough to read in one line.
fn summary_label<'a>(summaries: impl IntoIterator<Item = Option<&'a str>>) -> Option<String> {
    let summaries: Vec<&str> = summaries.into_iter().collect::<Option<_>>()?;
    if summaries.is_empty() || summaries.len() > 3 {
        return None;
    }
    let mut words = Vec::with_capacity(summaries.len());
    for (ix, summary) in summaries.into_iter().enumerate() {
        let summary = summary.trim();
        if summary.is_empty() {
            return None;
        }
        words.push(if ix == 0 {
            summary.to_string()
        } else {
            join_case(summary)
        });
    }
    Some(words.join(", "))
}

/// A later part of the summary sentence starts in lower case, unless its
/// first word looks like a name or an acronym ("GitHub", "PR", "I"): only a
/// word whose other letters are all lower case drops its capital.
fn join_case(summary: &str) -> String {
    let word = summary.split_whitespace().next().unwrap_or_default();
    let mut chars = summary.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let plain = word != "I" && !word.chars().skip(1).any(char::is_uppercase);
    if plain {
        first.to_lowercase().chain(chars).collect()
    } else {
        summary.to_string()
    }
}

fn count_label(count: usize) -> String {
    match count {
        1 => "Used 1 tool".into(),
        n => format!("Used {n} tools"),
    }
}

// Cards can sit inside a message whose prose uses the serif face.
// Both a call and the group above it use the theme's interface family.
fn style_call_header(header: Pressable, cx: &App) -> Pressable {
    header.font_family(cx.theme().font_family.clone())
}

/// What a screen reader hears for a call's header: the tool, what it does and
/// where it stands, as in "ledger.search, Search March, done in 1.4s".
fn call_name(
    name: &str,
    summary: Option<&str>,
    status: ToolCallStatus,
    time: Option<&str>,
) -> String {
    let state = match (status, time) {
        (ToolCallStatus::Running, Some(time)) => format!("running, {time}"),
        (ToolCallStatus::Running, None) => "running".into(),
        (ToolCallStatus::Success, Some(time)) => format!("done in {time}"),
        (ToolCallStatus::Success, None) => "done".into(),
        (ToolCallStatus::Failed, _) => "failed".into(),
    };
    [Some(name), summary, Some(state.as_str())]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

/// Redraw on every tick for as long as the task is kept.
fn ticker<T: 'static>(cx: &mut Context<T>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        }
    })
}

/// Arguments or a result, laid out and coloured once per text and theme.
#[derive(Default)]
struct Code {
    key: u64,
    text: SharedString,
    styles: Styles,
}

struct CardState {
    open: bool,
    /// The card opened by itself because the call failed.
    auto_opened: bool,
    last_status: ToolCallStatus,
    started: Instant,
    measured: Option<Duration>,
    /// Whether the arguments and the result show in full.
    show_all: [bool; 2],
    /// Whether foldable arguments are unfolded.
    arguments_open: bool,
    code: [Code; 2],
    ticker: Option<Task<()>>,
}

/// One labelled block of code with a copy button, capped when it is long.
fn code_section(
    id: ElementId,
    (label, copy_label): (&'static str, &'static str),
    text: SharedString,
    styles: Styles,
    show_all: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let quiet = theme.muted_foreground;
    let panel = look::ink::wash_strong(cx);
    let mono = theme.mono_font_family.clone();
    let is_long = text.lines().count() > CAPPED_LINES;

    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .child(div().text_body().pl_1().text_color(quiet).child(label))
                .child(div().flex_1())
                .child(
                    CopyButton::new((id.clone(), "copy"))
                        .accessibility_label(copy_label)
                        .tooltip(copy_label)
                        .value(text.clone()),
                ),
        )
        .child(
            div()
                .px_3()
                .py(px(10.))
                .rounded(cx.theme().radius + px(2.))
                .bg(panel)
                .font_family(mono)
                .text_size(px(12.))
                .line_height(px(20.))
                // Clip only the text. Padding on the clipping element would
                // expose half of the next line below the last complete row.
                .child(
                    div()
                        .when(is_long && !show_all, |this| {
                            this.max_h(px(CAPPED_LINES as f32 * 20.)).overflow_hidden()
                        })
                        .child(StyledText::new(text).with_highlights(styles)),
                ),
        )
        .when(is_long, |this| {
            this.child(
                div().child(
                    Button::new((id, "more"))
                        .ghost()
                        .small()
                        .label(if show_all { "Show less" } else { "Show all" })
                        .on_click(on_toggle),
                ),
            )
        })
}

/// The tool calls of one turn, folded into one line that sums them up.
#[derive(IntoElement)]
pub struct ToolCallGroup {
    id: ElementId,
    style: StyleRefinement,
    calls: Vec<ToolCallCard>,
    label: Option<SharedString>,
    in_reply: bool,
    running_label: SharedString,
    duration: Option<Duration>,
    default_open: bool,
}

struct GroupState {
    open: bool,
    /// When the calls that are running now started.
    started: Option<Instant>,
    /// Time spent with calls running in earlier stretches.
    accumulated: Duration,
    ticker: Option<Task<()>>,
}

#[cfg(test)]
mod tests;

mod render;
mod render_2;
mod state;
