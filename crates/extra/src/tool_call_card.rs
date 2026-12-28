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
use isonomic_ui::component::look::corner;
use isonomic_ui::base::{Easing, MotionReveal, Presence, transition};
use isonomic_ui::component::TextRole as _;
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

impl ToolCallCard {
    /// Create a card for a call, with the tool's name as the assistant calls it.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        status: ToolCallStatus,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            name: name.into(),
            status,
            summary: None,
            icon: IconName::SquareTerminal,
            arguments: None,
            result: None,
            error: None,
            started_at: None,
            duration: None,
            default_open: false,
            open: None,
            open_on_error: true,
            on_open_change: None,
            on_retry: None,
            result_preview: false,
            foldable_arguments: false,
            arguments_open: true,
            question: None,
            detail: None,
        }
    }

    /// Draw the call's line as a question the person answered: the question
    /// in the body face, wrapping onto as many lines as it needs, with the
    /// [`Self::summary`] under it as the answer, in the muted colour. The
    /// tool's name gives way to it; the status, the time and the fold stay.
    pub fn question(mut self, question: impl Into<SharedString>) -> Self {
        self.question = Some(question.into());
        self
    }

    /// An element shown when the card is open, above the result: the change
    /// a file edit made (a read-only [`crate::inline_diff_review::InlineDiffReview`]),
    /// or the output of a command. The arguments stay as they are.
    pub fn detail(mut self, detail: impl IntoElement) -> Self {
        self.detail = Some(detail.into_any_element());
        self
    }

    /// Show the start of the result on one line under the folded card, with
    /// how much came back, so it can be read without opening the card.
    pub fn result_preview(mut self, preview: bool) -> Self {
        self.result_preview = preview;
        self
    }

    /// Let the arguments fold on their own inside the open card. Folded,
    /// they show only the names of their fields. `open` is how they start.
    pub fn foldable_arguments(mut self, open: bool) -> Self {
        self.foldable_arguments = true;
        self.arguments_open = open;
        self
    }

    /// A short line in plain words: "Searching the ledger" while running,
    /// "Searched the ledger" when done.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// Set the icon on the left.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    /// The arguments the tool was called with. JSON is laid out and coloured;
    /// other text is shown as it is.
    pub fn arguments(mut self, arguments: impl Into<SharedString>) -> Self {
        self.arguments = Some(arguments.into());
        self
    }

    /// What the tool returned, treated like the arguments.
    pub fn result(mut self, result: impl Into<SharedString>) -> Self {
        self.result = Some(result.into());
        self
    }

    /// The error message, shown when the call failed.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// When the call started. Without it the timer counts from when the card
    /// first showed the call running.
    pub fn started_at(mut self, started_at: Instant) -> Self {
        self.started_at = Some(started_at);
        self
    }

    /// How long the call took. Without it the card shows the time it measured.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Start folded open.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Control whether the card is open. Pair it with `on_open_change`.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether a failed call opens by itself and closes again on the next run,
    /// unless someone toggled it by hand. On by default.
    pub fn open_on_error(mut self, open: bool) -> Self {
        self.open_on_error = open;
        self
    }

    /// Run when the line is pressed, with the state it asks for.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Show a Retry button next to the error.
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }
}

impl Styled for ToolCallCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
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
    label: &'static str,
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
                .child(CopyButton::new((id.clone(), "copy")).value(text.clone())),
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
                .when(is_long && !show_all, |this| {
                    this.max_h(px(CAPPED_LINES as f32 * 20. + 20.))
                        .overflow_hidden()
                })
                .child(StyledText::new(text).with_highlights(styles)),
        )
        .when(is_long, |this| {
            this.child(
                div().child(
                    Button::new((id, "more"))
                        .ghost()
                        .xsmall()
                        .label(if show_all { "Show less" } else { "Show all" })
                        .on_click(on_toggle),
                ),
            )
        })
}

impl RenderOnce for ToolCallCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let theme_success = theme.success;
        let theme_info = theme.info;
        let danger = theme.danger;
        let mono = theme.mono_font_family.clone();
        let highlight_theme = theme.highlight_theme.clone();

        let status = self.status;
        let opens_itself = self.open_on_error && status == ToolCallStatus::Failed;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| CardState {
            open: self.default_open || opens_itself,
            auto_opened: !self.default_open && opens_itself,
            last_status: status,
            started: Instant::now(),
            measured: None,
            show_all: [false; 2],
            arguments_open: self.arguments_open,
            code: Default::default(),
            ticker: None,
        });
        let (open, elapsed, show_all) = state.update(cx, |state, cx| {
            if state.last_status != status {
                if status == ToolCallStatus::Running {
                    state.started = Instant::now();
                    state.measured = None;
                } else if state.last_status == ToolCallStatus::Running {
                    state.measured = Some(state.started.elapsed());
                }
                if self.open_on_error {
                    (state.open, state.auto_opened) = after_status_change(
                        state.last_status,
                        status,
                        state.open,
                        state.auto_opened,
                    );
                }
                state.last_status = status;
            }
            if status == ToolCallStatus::Running {
                if let Some(started_at) = self.started_at {
                    state.started = started_at;
                }
                if state.ticker.is_none() {
                    state.ticker = Some(ticker(cx));
                }
                (state.open, Some(state.started.elapsed()), state.show_all)
            } else {
                state.ticker = None;
                (state.open, state.measured, state.show_all)
            }
        });
        let open = self.open.unwrap_or(open);
        let child_id = |name: &'static str| ElementId::from((self.id.clone(), name));
        let height = transition(
            child_id("body-height"),
            if open { 1.0_f32 } else { 0. },
            over(380, ease_out()),
            window,
            cx,
        );
        let shown = transition(
            child_id("body-fade"),
            if open { 1.0_f32 } else { 0. },
            over(240, ease()),
            window,
            cx,
        );
        let turn = transition(
            child_id("chevron"),
            if open { 0.5_f32 } else { 0. },
            over(360, ease_out()),
            window,
            cx,
        );
        let showing = open || height > 0.;
        let hovered = hover_state(child_id("hover"), window, cx);
        let lit = transition(
            child_id("hover-fade"),
            if *hovered.read(cx) { 1.0_f32 } else { 0. },
            over(160, ease()),
            window,
            cx,
        );
        let arguments_open = state.read(cx).arguments_open;
        // The folded preview of what came back.
        let preview = self
            .result
            .as_deref()
            .filter(|_| self.result_preview && !open && status == ToolCallStatus::Success)
            .map(|result| (one_line(result, PREVIEW_CHARS), result_size(result)));
        let fields = self
            .arguments
            .as_deref()
            .filter(|_| self.foldable_arguments)
            .map(field_names)
            .unwrap_or_default();

        // Lay out and colour the code only while it shows.
        let mut code: [Option<(SharedString, Styles)>; 2] = [None, None];
        if showing {
            for (ix, raw) in [&self.arguments, &self.result].into_iter().enumerate() {
                let Some(raw) = raw else {
                    continue;
                };
                let key = {
                    let mut hasher = DefaultHasher::new();
                    raw.hash(&mut hasher);
                    (Arc::as_ptr(&highlight_theme) as usize).hash(&mut hasher);
                    hasher.finish()
                };
                code[ix] = Some(state.update(cx, |state, _| {
                    let cached = &mut state.code[ix];
                    if cached.key != key {
                        let (text, styles) = match pretty_json(raw) {
                            Some(text) => {
                                let mut highlighter = SyntaxHighlighter::new("json");
                                highlighter.update(None, &Rope::from_str(&text), None);
                                let styles =
                                    highlighter.styles(&(0..text.len()), highlight_theme.as_ref());
                                (text, styles)
                            }
                            None => (raw.to_string(), Vec::new()),
                        };
                        *cached = Code {
                            key,
                            text: text.into(),
                            styles,
                        };
                    }
                    (cached.text.clone(), cached.styles.clone())
                }));
            }
        }

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        let time = match status {
            ToolCallStatus::Running => elapsed.map(|elapsed| format_duration(elapsed, true)),
            ToolCallStatus::Success => self
                .duration
                .or(elapsed)
                .map(|elapsed| format_duration(elapsed, false)),
            ToolCallStatus::Failed => Some("Failed".into()),
        };

        let status_key = match status {
            ToolCallStatus::Running => "running",
            ToolCallStatus::Success => "done",
            ToolCallStatus::Failed => "failed",
        };
        let entered = Presence::new(ElementId::from((self.id.clone(), status_key)), true)
            .transition(over(360, Easing::Linear))
            .sample(window, cx)
            .progress;
        let drawn = transition(
            child_id("check"),
            if status == ToolCallStatus::Success {
                1.0_f32
            } else {
                0.
            },
            over(360, ease_out()),
            window,
            cx,
        );
        // The same hover and press fills as every other pressable surface, so
        // the line visibly answers the pointer.
        let (wash, held) = press_fills(transparent_black(), cx);
        let ok = theme_success;
        let brand = theme_info;
        let glyph: AnyElement = match status {
            ToolCallStatus::Running => Spinner::new().xsmall().color(brand).into_any_element(),
            ToolCallStatus::Success => div()
                .flex_none()
                .size(px(16.))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| paint_tick(bounds, drawn, ok, window),
                    )
                    .size_full(),
                )
                .into_any_element(),
            ToolCallStatus::Failed => Icon::new(IconName::Close)
                .size(px(14.))
                .text_color(danger)
                .into_any_element(),
        };
        // The state's glyph sits at the start of the line.
        let mark = div()
            .debug_selector(|| "tool-call-mark".into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(16.))
            .opacity(entered)
            .child(glyph);

        let mut head_words = call_name(
            self.question.as_ref().unwrap_or(&self.name),
            self.summary.as_deref(),
            status,
            time.as_deref(),
        );
        if let Some((_, size)) = &preview {
            head_words.push_str(&match size {
                Some(size) => format!(", returned {size}"),
                None => ", returned a result".to_string(),
            });
        }
        let asks = self.question.is_some();
        let head = Pressable::new((self.id.clone(), "head"))
            .accessibility_label(head_words)
            .aria_expanded(open)
            .track_focus(&focus)
            .on_click({
                let state = state.clone();
                let on_open_change = self.on_open_change.clone();
                let controlled = self.open.is_some();
                move |_, window, cx| {
                    if !controlled {
                        state.update(cx, |state, cx| {
                            state.open = !open;
                            state.auto_opened = false;
                            cx.notify();
                        });
                    }
                    if let Some(handler) = &on_open_change {
                        handler(!open, window, cx);
                    }
                }
            })
            .on_hover(track_hover(hovered))
            .debug_selector(|| "tool-call-head".into())
            .justify_start()
            .gap_2p5()
            .w_full()
            .py(px(8.))
            .pl(px(10.))
            .pr(px(10.))
            .line_height(px(20.))
            .rounded(cx.theme().radius)
            .bg(look::mix(wash.opacity(0.), wash, lit))
            // The eased hover wash above, and a firmer one while held.
            .active(move |style| style.bg(held))
            .when(is_focused, |this| this.focus_ring_style(window, cx))
            .when(asks, |this| this.items_start())
            .child(mark)
            .map(|this| match self.question.clone() {
                // A question and its answer, on two lines or more.
                Some(question) => this.child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .pt(px(2.))
                        .child(
                            div()
                                .debug_selector(|| "tool-call-question".into())
                                .text_body()
                                .child(question),
                        )
                        .children(self.summary.clone().map(|answer| {
                            div()
                                .debug_selector(|| "tool-call-answer".into())
                                .text_body()
                                .text_color(quiet)
                                .child(answer)
                        })),
                ),
                None => this
                    .child(
                        div()
                            .flex_none()
                            .max_w(relative(0.5))
                            .truncate()
                            .font_family(mono.clone())
                            .text_size(px(13.))
                            .font_medium()
                            .child(self.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(mono.clone())
                            .text_size(px(12.))
                            .text_color(quiet)
                            .children(self.summary.clone()),
                    ),
            })
            .children(time.map(|time| {
                div()
                    .flex_none()
                    // Beside a question, level with the disc's middle.
                    .when(asks, |this| this.mt(px(2.)))
                    .debug_selector(|| "tool-call-time".into())
                    .font_family(mono.clone())
                    .text_size(px(12.))
                    .text_color(if status == ToolCallStatus::Failed {
                        danger
                    } else {
                        quiet
                    })
                    .child(time)
            }))
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(px(16.))
                    .flex_none()
                    .when(asks, |this| this.mt(px(4.)))
                    .text_color(quiet)
                    .rotate(percentage(turn * 0.5)),
            );

        let body = showing.then(|| {
            let [arguments, result] = code;
            let has_arguments = arguments.is_some();
            let has_result = result.is_some();
            let has_detail = self.detail.is_some();
            let toggle = |ix: usize| {
                let state = state.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| {
                        state.show_all[ix] = !state.show_all[ix];
                        cx.notify();
                    })
                }
            };
            let note = |text: &'static str| div().text_color(quiet).child(text);

            let content = v_flex()
                .debug_selector(|| "tool-call-content".into())
                .w_full()
                .gap_3()
                .p_3()
                .border_t_1()
                .border_color(look::ink::hairline(cx))
                .opacity(shown)
                .when(status == ToolCallStatus::Failed, |this| {
                    let message = self.error.unwrap_or_else(|| "The tool call failed.".into());
                    this.child(
                        h_flex()
                            .items_start()
                            .gap_2()
                            .py_2()
                            .pl_3()
                            .pr_2()
                            .rounded(cx.theme().radius)
                            .bg(danger.opacity(0.1))
                            .text_color(danger)
                            .child(
                                Icon::new(IconName::Close)
                                    .size(px(14.))
                                    .mt(px(3.))
                                    .flex_none()
                                    .text_color(danger),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(mono.clone())
                                    .text_size(px(12.))
                                    .line_height(px(20.))
                                    .child(message),
                            )
                            .when_some(self.on_retry, |this, on_retry| {
                                this.child(
                                    Button::new((self.id.clone(), "retry"))
                                        .danger()
                                        .rounded_full_style(cx)
                                        .h(px(28.))
                                        .px_3()
                                        .icon(IconName::RefreshCw)
                                        .label("Retry")
                                        .on_click(move |_, window, cx| on_retry(window, cx)),
                                )
                            }),
                    )
                })
                .when_some(arguments, |this, (text, styles)| {
                    let id = ElementId::from((self.id.clone(), "arguments"));
                    if !self.foldable_arguments {
                        return this.child(code_section(
                            id,
                            "Arguments",
                            text,
                            styles,
                            show_all[0],
                            toggle(0),
                            cx,
                        ));
                    }
                    let fold = {
                        let state = state.clone();
                        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            state.update(cx, |state, cx| {
                                state.arguments_open = !state.arguments_open;
                                cx.notify();
                            })
                        }
                    };
                    let names = fields.join(", ");
                    let disclosure = Button::new((id.clone(), "fold"))
                        .ghost()
                        .xsmall()
                        .icon(if arguments_open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .label("Arguments")
                        .accessibility_label(arguments_words(arguments_open, fields.len()))
                        .on_click(fold);
                    if arguments_open {
                        this.child(v_flex().gap_1().child(h_flex().child(disclosure)).child(
                            code_section(id, "", text, styles, show_all[0], toggle(0), cx),
                        ))
                    } else {
                        this.child(
                            h_flex().gap_2().child(disclosure).child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(mono.clone())
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(names),
                            ),
                        )
                    }
                })
                .children(self.detail)
                .when_some(result, |this, (text, styles)| {
                    let id = ElementId::from((self.id.clone(), "result"));
                    this.child(code_section(
                        id,
                        "Result",
                        text,
                        styles,
                        show_all[1],
                        toggle(1),
                        cx,
                    ))
                })
                .when(!has_result && status == ToolCallStatus::Running, |this| {
                    this.child(note("Waiting for the result…"))
                })
                .when(
                    !has_arguments
                        && !has_result
                        && !has_detail
                        && status == ToolCallStatus::Success,
                    |this| this.child(note("No arguments or result.")),
                );
            MotionReveal::new(child_id("body"), height, content.into_any_element())
        });

        let preview = preview.map(|(line, size)| {
            h_flex()
                .gap_2()
                .mt(px(-2.))
                .pl(px(40.))
                .pr_3()
                .pb_2p5()
                .text_caption()
                .text_color(quiet)
                // Fades in as the body folds away.
                .opacity(1. - shown)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(mono.clone())
                        .child(line),
                )
                .children(size.map(|size| div().flex_none().child(size)))
        });

        v_flex()
            .id(self.id.clone())
            .debug_selector(|| "tool-call-card".into())
            .w_full()
            .p_1()
            .rounded(cx.theme().radius_lg)
            .bg(fill)
            .shadow(resting_shadow(cx))
            .text_color(ink)
            .text_body()
            .line_height(relative(1.45))
            .on_key_down({
                let state = state.clone();
                let on_open_change = self.on_open_change.clone();
                let controlled = self.open.is_some();
                move |event, window, cx| {
                    // Escape anywhere in an open card folds it and puts focus
                    // back on its head; with nothing open it goes on to
                    // whatever holds the card.
                    if event.keystroke.key != "escape" || !open {
                        return;
                    }
                    // A card held open by its owner with no way to ask it
                    // to close lets Escape go on.
                    if controlled && on_open_change.is_none() {
                        return;
                    }
                    if !controlled {
                        state.update(cx, |state, cx| {
                            state.open = false;
                            state.auto_opened = false;
                            cx.notify();
                        });
                    }
                    if let Some(handler) = &on_open_change {
                        handler(false, window, cx);
                    }
                    focus.focus(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(head)
            .children(preview)
            .children(body)
            .refine_style(&self.style)
    }
}

/// The tool calls of one turn, folded into one line that sums them up.
#[derive(IntoElement)]
pub struct ToolCallGroup {
    id: ElementId,
    style: StyleRefinement,
    calls: Vec<ToolCallCard>,
    label: Option<SharedString>,
    running_label: SharedString,
    duration: Option<Duration>,
    default_open: bool,
}

impl ToolCallGroup {
    /// Create an empty group, folded shut.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            calls: Vec::new(),
            label: None,
            running_label: "Using tools…".into(),
            duration: None,
            default_open: false,
        }
    }

    /// Add a call after the ones already added.
    pub fn call(mut self, call: ToolCallCard) -> Self {
        self.calls.push(call);
        self
    }

    /// Set the label shown once nothing is running. Defaults to what the
    /// calls did, from their summaries ("Read plans.pdf, searched the
    /// web"), when each of up to three calls has one; "Used 4 tools"
    /// otherwise.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the label shown while any call is running.
    pub fn running_label(mut self, label: impl Into<SharedString>) -> Self {
        self.running_label = label.into();
        self
    }

    /// Set the total time. Without it the group adds up the calls' durations,
    /// or shows the time it measured while calls were running.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Start folded open.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }
}

impl Styled for ToolCallGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct GroupState {
    open: bool,
    /// When the calls that are running now started.
    started: Option<Instant>,
    /// Time spent with calls running in earlier stretches.
    accumulated: Duration,
    ticker: Option<Task<()>>,
}

impl RenderOnce for ToolCallGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let subtle = isonomic_ui::component::look::ink::subtle(cx);
        let faint = isonomic_ui::component::look::ink::faint(cx);
        let raised = theme.popover;
        let danger = theme.danger;
        let radius = theme.radius;

        let is_running = |call: &&ToolCallCard| call.status == ToolCallStatus::Running;
        let running = self.calls.iter().any(|call| is_running(&call));
        let failed = self
            .calls
            .iter()
            .filter(|call| call.status == ToolCallStatus::Failed)
            .count();
        let earliest = self
            .calls
            .iter()
            .filter(is_running)
            .filter_map(|call| call.started_at)
            .min();
        let durations: Vec<_> = self.calls.iter().map(|call| call.duration).collect();
        let icons: Vec<_> = self
            .calls
            .iter()
            .rev()
            .take(3)
            .rev()
            .map(|call| call.icon.clone())
            .collect();

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| GroupState {
            open: self.default_open,
            started: None,
            accumulated: Duration::ZERO,
            ticker: None,
        });
        let (open, measured) = state.update(cx, |state, cx| {
            if running {
                // Count from the earliest running call that knows when it
                // started, so the group never shows less than its calls.
                if state.started.is_none() {
                    state.started = Some(earliest.unwrap_or_else(Instant::now));
                }
                if state.ticker.is_none() {
                    state.ticker = Some(ticker(cx));
                }
            } else {
                if let Some(started) = state.started.take() {
                    state.accumulated += started.elapsed();
                }
                state.ticker = None;
            }
            let live = state
                .started
                .map_or(Duration::ZERO, |started| started.elapsed());
            (state.open, state.accumulated + live)
        });
        let total = if running {
            Some(measured)
        } else {
            self.duration
                .or_else(|| total_duration(&durations))
                .or_else(|| (!measured.is_zero()).then_some(measured))
        };

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        let title = if running {
            self.running_label.clone()
        } else {
            self.label.clone().unwrap_or_else(|| {
                summary_label(self.calls.iter().map(|call| call.summary.as_deref()))
                    .unwrap_or_else(|| count_label(self.calls.len()))
                    .into()
            })
        };

        // Read as one line: "Used 4 tools, 1 failed, 3.1s".
        let name = [
            Some(title.to_string()),
            (!running && failed > 0).then(|| format!("{failed} failed")),
            total.map(|total| format_duration(total, running)),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
        let child_id = |name: &'static str| ElementId::from((self.id.clone(), name));
        let height = transition(
            child_id("calls-height"),
            if open { 1.0_f32 } else { 0. },
            over(380, ease_out()),
            window,
            cx,
        );
        let shown = transition(
            child_id("calls-fade"),
            if open { 1.0_f32 } else { 0. },
            over(240, ease()),
            window,
            cx,
        );
        let turn = transition(
            child_id("chevron"),
            if open { 0.5_f32 } else { 0. },
            over(360, ease_out()),
            window,
            cx,
        );
        let head = Pressable::new((self.id.clone(), "head"))
            .accessibility_label(name)
            .aria_expanded(open)
            .track_focus(&focus)
            .on_click({
                let state = state.clone();
                move |_, _, cx| {
                    state.update(cx, |state, cx| {
                        state.open = !state.open;
                        cx.notify();
                    })
                }
            })
            .justify_start()
            .gap_2()
            .h(px(32.))
            .pr_1()
            .rounded(radius)
            .press_tint(cx)
            .when(is_focused, |this| this.focus_ring_style(window, cx))
            .child(
                // The tools overlap like a hand of cards: raised tiles, each
                // tucked 4px under the next.
                h_flex()
                    .flex_none()
                    .children(icons.into_iter().enumerate().map(|(ix, icon)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .when(ix > 0, |this| this.ml(px(-4.)))
                            .rounded(corner::md(cx))
                            .bg(raised)
                            .shadow(resting_shadow(cx))
                            .text_color(quiet)
                            .child(Icon::new(icon).xsmall())
                    })),
            )
            .map(|this| {
                if running {
                    this.child(ShimmerText::new(title).id((self.id.clone(), "title")))
                } else {
                    this.child(div().font_medium().text_color(subtle).child(title))
                }
            })
            .when(!running && failed > 0, |this| {
                this.child(div().text_color(danger).child(format!("· {failed} failed")))
            })
            .children(total.map(|total| {
                div()
                    .text_color(faint)
                    .child(format!("· {}", format_duration(total, running)))
            }))
            .child(
                Icon::new(IconName::ChevronDown)
                    .xsmall()
                    .flex_none()
                    .text_color(quiet)
                    .rotate(percentage(turn)),
            );

        v_flex()
            .id(self.id.clone())
            .w_full()
            .gap_1p5()
            .text_color(ink)
            .text_body()
            .line_height(relative(1.45))
            .on_key_down({
                let state = state.clone();
                move |event, window, cx| {
                    // Escape in an open list folds it and puts focus back on
                    // its head; only then does it stop there.
                    if event.keystroke.key == "escape" && open {
                        state.update(cx, |state, cx| {
                            state.open = false;
                            cx.notify();
                        });
                        focus.focus(window, cx);
                        cx.stop_propagation();
                    }
                }
            })
            .child(h_flex().child(head))
            .when(open || height > 0., |this| {
                // The reveal clips, so leave the cards' shadows room inside it.
                this.child(
                    div().m(px(-4.)).child(MotionReveal::new(
                        child_id("calls"),
                        height,
                        v_flex()
                            .w_full()
                            .gap_2()
                            .p(px(4.))
                            .opacity(shown)
                            .children(self.calls)
                            .into_any_element(),
                    )),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
