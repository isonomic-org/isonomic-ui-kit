// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review queue workspace: an assistant's proposals reviewed one at a time, riskiest first.
//!
//! The queue sits on the left, sorted by risk and then by age. The current
//! proposal fills the right: who proposed it, why, and each field it would
//! change from its old value to its new one. A decision moves on to the
//! next proposal still open, so a reviewer can work through the queue from
//! the keyboard alone.
//!
//! Keyboard: the workspace is a Tab stop. J and K (or Down and Up) move
//! through the queue, A approves, R rejects, S skips and U reopens.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    key_hint::KeyHint,
    look, v_flex,
};
use isonomic_ui::{
    App, Div, ElementId, HighlightStyle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    Keystroke, ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledText, Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, pixel_mark, resting_shadow};

/// How much could go wrong if a proposal is approved by mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProposalRisk {
    /// Easy to undo.
    Low,
    /// Worth a careful look.
    Medium,
    /// Moves money or can't be undone.
    High,
}

impl ProposalRisk {
    fn word(self) -> &'static str {
        match self {
            Self::Low => "Low risk",
            Self::Medium => "Medium risk",
            Self::High => "High risk",
        }
    }
}

/// What the reviewer decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewDecision {
    /// Go ahead.
    Approve,
    /// Don't.
    Reject,
    /// Leave it for later.
    Skip,
}

/// One field a proposal would change.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposedChange {
    /// What the field is.
    pub label: SharedString,
    /// Its value now, or `None` for a new value.
    pub before: Option<SharedString>,
    /// Its value after.
    pub after: SharedString,
}

impl ProposedChange {
    /// Create a change from one value to another.
    pub fn new(
        label: impl Into<SharedString>,
        before: Option<&str>,
        after: impl Into<SharedString>,
    ) -> Self {
        Self {
            label: label.into(),
            before: before.map(|before| before.to_string().into()),
            after: after.into(),
        }
    }
}

/// One line of a changed file.
#[derive(Debug, Clone, PartialEq)]
pub enum FileLine {
    /// Unchanged, with its number.
    Same(u32, SharedString),
    /// Taken out, with its old number.
    Removed(u32, SharedString),
    /// Put in, with its new number.
    Added(u32, SharedString),
}

/// A file a proposal would change.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposedFile {
    /// Where it is.
    pub path: SharedString,
    /// The lines to show; none lists the file with its counts alone.
    pub lines: Vec<FileLine>,
    /// How many lines go in and how many come out.
    pub counts: (usize, usize),
}

impl ProposedFile {
    /// Create a file, counting its lines.
    pub fn new(path: impl Into<SharedString>, lines: Vec<FileLine>) -> Self {
        let count = |added: bool| {
            lines
                .iter()
                .filter(|line| match line {
                    FileLine::Same(..) => false,
                    FileLine::Added(..) => added,
                    FileLine::Removed(..) => !added,
                })
                .count()
        };
        Self {
            path: path.into(),
            counts: (count(true), count(false)),
            lines,
        }
    }

    /// Set the counts, when only part of the file is shown.
    pub fn counts(mut self, added: usize, removed: usize) -> Self {
        self.counts = (added, removed);
        self
    }
}

/// One thing an assistant wants to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    /// Identifies it.
    pub id: SharedString,
    /// What it would do, in a few words.
    pub title: SharedString,
    /// Why, in a sentence or two.
    pub reason: SharedString,
    /// Who proposed it.
    pub source: SharedString,
    /// How long ago, as written, such as "12 min".
    pub age: SharedString,
    /// Its rank among proposals of the same risk: lower is older.
    pub order: u32,
    /// How much could go wrong.
    pub risk: ProposalRisk,
    /// The fields it would change.
    pub changes: Vec<ProposedChange>,
    /// What sort of change it is, such as "Payment".
    pub kind: SharedString,
    /// The files it would change.
    pub files: Vec<ProposedFile>,
    /// Something its assistant wants the reviewer to know.
    pub note: Option<SharedString>,
    /// Where it comes from, each with an icon.
    pub sources: Vec<(IconName, SharedString)>,
    /// What was decided, if anything.
    pub decision: Option<ReviewDecision>,
}

impl Proposal {
    /// Create an open proposal.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        risk: ProposalRisk,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            reason: SharedString::default(),
            source: SharedString::default(),
            age: SharedString::default(),
            order: 0,
            risk,
            changes: Vec::new(),
            kind: SharedString::default(),
            files: Vec::new(),
            note: None,
            sources: Vec::new(),
            decision: None,
        }
    }

    /// Say why.
    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = reason.into();
        self
    }

    /// Say who proposed it and how long ago. `order` ranks it by age.
    pub fn from(
        mut self,
        source: impl Into<SharedString>,
        age: impl Into<SharedString>,
        order: u32,
    ) -> Self {
        self.source = source.into();
        self.age = age.into();
        self.order = order;
        self
    }

    /// Add a field it would change.
    pub fn change(mut self, change: ProposedChange) -> Self {
        self.changes.push(change);
        self
    }

    /// Say what sort of change it is.
    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = kind.into();
        self
    }

    /// Add a file it would change.
    pub fn file(mut self, file: ProposedFile) -> Self {
        self.files.push(file);
        self
    }

    /// Pass on something its assistant wants the reviewer to know.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Add something it is based on.
    pub fn based_on(mut self, icon: IconName, name: impl Into<SharedString>) -> Self {
        self.sources.push((icon, name.into()));
        self
    }

    /// Set what was decided.
    pub fn decision(mut self, decision: Option<ReviewDecision>) -> Self {
        self.decision = decision;
        self
    }
}

/// The queue's order: riskiest first, then oldest.
pub fn queue_order(proposals: &[Proposal]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..proposals.len()).collect();
    order.sort_by(|a, b| {
        let (a, b) = (&proposals[*a], &proposals[*b]);
        b.risk.cmp(&a.risk).then(a.order.cmp(&b.order))
    });
    order
}

/// The next open proposal after `from` in the queue's order, wrapping.
/// Skipped proposals count as open only when nothing else is.
pub fn next_open(proposals: &[Proposal], from: Option<&str>) -> Option<SharedString> {
    let order = queue_order(proposals);
    let start = from
        .and_then(|id| order.iter().position(|ix| proposals[*ix].id.as_ref() == id))
        .map(|at| at + 1)
        .unwrap_or(0);
    let walk = |skipped_too: bool| {
        (0..order.len())
            .map(|step| &proposals[order[(start + step) % order.len()]])
            .find(|p| {
                p.decision.is_none() || skipped_too && p.decision == Some(ReviewDecision::Skip)
            })
            .map(|p| p.id.clone())
    };
    if order.is_empty() {
        return None;
    }
    walk(false).or_else(|| walk(true))
}

/// Which proposals the queue lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum QueueFilter {
    #[default]
    All,
    High,
    Skipped,
}

impl QueueFilter {
    fn keeps(self, proposal: &Proposal) -> bool {
        match self {
            Self::All => true,
            Self::High => proposal.risk == ProposalRisk::High,
            Self::Skipped => proposal.decision == Some(ReviewDecision::Skip),
        }
    }
}

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type DecideHandler = Rc<dyn Fn(&SharedString, Option<ReviewDecision>, &mut Window, &mut App)>;

/// A queue of proposals and the one being reviewed.
#[derive(IntoElement)]
pub struct ReviewQueueWorkspace {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    proposals: Vec<Proposal>,
    current: Option<SharedString>,
    on_select: Option<SelectHandler>,
    on_decide: Option<DecideHandler>,
    on_edit: Option<SelectHandler>,
}

impl ReviewQueueWorkspace {
    /// Create a workspace for these proposals.
    pub fn new(id: impl Into<ElementId>, proposals: Vec<Proposal>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Review queue".into(),
            proposals,
            current: None,
            on_select: None,
            on_decide: None,
            on_edit: None,
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The proposal being reviewed. The first open one when not given.
    pub fn current(mut self, id: Option<SharedString>) -> Self {
        self.current = id;
        self
    }

    /// Run when a proposal is picked from the queue or reached by key.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Run with a decision, or `None` when one is reopened. The owner moves
    /// on with [`next_open`].
    pub fn on_decide(
        mut self,
        handler: impl Fn(&SharedString, Option<ReviewDecision>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(handler));
        self
    }

    /// Offer to change a proposal before deciding on it, and run this when
    /// that is asked for.
    pub fn on_edit(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }
}

impl Styled for ReviewQueueWorkspace {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn risk_color(risk: ProposalRisk, cx: &App) -> Hsla {
    let theme = cx.theme();
    match risk {
        ProposalRisk::Low => theme.success,
        ProposalRisk::Medium => theme.warning,
        ProposalRisk::High => theme.danger,
    }
}

/// The files a proposal would change: each with its counts, and the lines
/// that go out and come in.
fn files_view(proposal: &Proposal, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (quiet, success, danger) = (theme.muted_foreground, theme.success, theme.danger);
    let line = look::ink::hairline(cx);
    let mono = theme.mono_font_family.clone();
    let paint = CodePaint {
        keyword: theme.magenta,
        call: crate::common::readable(theme.blue, theme.background, cx),
        string: theme.success,
        number: theme.warning,
    };
    v_flex()
        .rounded(theme.radius)
        .border_1()
        .border_color(line)
        .overflow_hidden()
        .children(proposal.files.iter().enumerate().map(|(ix, file)| {
            let (folder, name) = match file.path.rsplit_once('/') {
                Some((folder, name)) => (format!("{folder}/"), name.to_string()),
                None => (String::new(), file.path.to_string()),
            };
            v_flex()
                .when(ix > 0, |this| this.border_t_1().border_color(line))
                .child(
                    h_flex()
                        .gap_2()
                        .px_3()
                        .h(px(36.))
                        .text_body_large()
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_color(quiet).child(folder))
                                .child(name),
                        )
                        .child(
                            div()
                                .text_color(success)
                                .child(format!("+{}", file.counts.0)),
                        )
                        .child(
                            div()
                                .text_color(danger)
                                .child(format!("\u{2212}{}", file.counts.1)),
                        ),
                )
                .when(!file.lines.is_empty(), |this| {
                    this.child(
                        v_flex()
                            .py_1()
                            .border_t_1()
                            .border_color(line)
                            .font_family(mono.clone())
                            .text_body()
                            .line_height(px(22.))
                            .children(file.lines.iter().map(|entry| {
                                let (at, sign, tone, words) = match entry {
                                    FileLine::Same(at, words) => (at, "", None, words),
                                    FileLine::Removed(at, words) => {
                                        (at, "\u{2212}", Some(danger), words)
                                    }
                                    FileLine::Added(at, words) => (at, "+", Some(success), words),
                                };
                                h_flex()
                                    .items_start()
                                    .gap_2()
                                    .pl_2()
                                    .pr_3()
                                    .when_some(tone, |this, tone| this.bg(tone.opacity(0.08)))
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(10.))
                                            .text_color(tone.unwrap_or(quiet))
                                            .child(sign),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(24.))
                                            .text_right()
                                            .text_color(crate::common::readable(
                                                tone.unwrap_or(quiet).opacity(0.7),
                                                tone.map_or(theme.background, |color| {
                                                    color.opacity(0.08)
                                                }),
                                                cx,
                                            ))
                                            .child(at.to_string()),
                                    )
                                    .child(
                                        div().flex_1().min_w_0().child(
                                            StyledText::new(words.clone())
                                                .with_highlights(code_colors(words, &paint)),
                                        ),
                                    )
                            })),
                    )
                })
        }))
}

/// The colours a line of code is drawn in.
struct CodePaint {
    keyword: Hsla,
    call: Hsla,
    string: Hsla,
    number: Hsla,
}

const KEYWORDS: &[&str] = &[
    "const", "let", "var", "if", "else", "return", "await", "async", "fn", "function", "for",
    "while", "import", "from", "export", "new", "true", "false", "null", "pub", "use", "match",
    "def", "class",
];

/// A light colouring for a line of code: keywords, called names and keys,
/// strings and numbers.
fn code_colors(line: &str, paint: &CodePaint) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let color = |c: Hsla| HighlightStyle {
        color: Some(c),
        ..Default::default()
    };
    let bytes = line.as_bytes();
    // A `key: value` line names its key before the first colon.
    let key_end = line.find(':').filter(|&at| {
        line[..at]
            .chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || c == '_')
    });
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' || b == b'`' {
            let end = bytes[i + 1..]
                .iter()
                .position(|&c| c == b)
                .map_or(bytes.len(), |n| i + n + 2);
            out.push((i..end, color(paint.string)));
            i = end;
        } else if b.is_ascii_digit() {
            let end = bytes[i..]
                .iter()
                .position(|c| !(c.is_ascii_digit() || *c == b'.'))
                .map_or(bytes.len(), |n| i + n);
            out.push((i..end, color(paint.number)));
            i = end;
        } else if b.is_ascii_alphabetic() || b == b'_' {
            let end = bytes[i..]
                .iter()
                .position(|c| !(c.is_ascii_alphanumeric() || *c == b'_'))
                .map_or(bytes.len(), |n| i + n);
            let word = &line[i..end];
            let next = bytes.get(end).copied();
            if KEYWORDS.contains(&word) {
                out.push((i..end, color(paint.keyword)));
            } else if next == Some(b'(') || key_end.is_some_and(|at| end <= at) {
                out.push((i..end, color(paint.call)));
            }
            i = end;
        } else {
            i += line[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// A note from the assistant that made the proposal: a small card that
/// floats over the diff it is about.
fn note_view(from: &SharedString, note: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap_1()
        .w(px(300.))
        .max_w_full()
        .px_3()
        .py_2p5()
        .rounded(corner::lg(cx))
        .bg(theme.background)
        .shadow(look::surface::floating(cx))
        .child(
            h_flex()
                .gap_1p5()
                .text_eyebrow()
                .text_color(theme.warning)
                .child(Icon::new(IconName::TriangleAlert).xsmall())
                .child(format!("NOTE FROM {}", from.to_uppercase())),
        )
        .child(div().text_body_large().child(note))
}

/// How far down the diff the note floats: just under the first changed line
/// of the first file, or under its header when it shows no lines.
fn note_offset(proposal: &Proposal) -> f32 {
    const HEADER: f32 = 36.;
    const LINE: f32 = 22.;
    let first_change = proposal.files.first().map_or(0, |file| {
        file.lines
            .iter()
            .position(|line| !matches!(line, FileLine::Same(..)))
            .map_or(0, |at| at + 1)
    });
    HEADER + 4. + LINE * first_change as f32
}

fn key(text: &'static str) -> Option<KeyHint> {
    Keystroke::parse(text).ok().map(KeyHint::new)
}

impl RenderOnce for ReviewQueueWorkspace {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let chip = look::ink::wash_strong(cx);
        let warning = theme.warning;
        let accent = theme.info;
        let success = theme.success;
        let danger = theme.danger;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);

        let filter = window.use_keyed_state((self.id.clone(), "filter"), cx, |_, _| {
            QueueFilter::default()
        });
        let shown = *filter.read(cx);

        let order = queue_order(&self.proposals);
        let current = self
            .current
            .clone()
            .filter(|id| self.proposals.iter().any(|p| &p.id == id))
            .or_else(|| next_open(&self.proposals, None))
            .or_else(|| order.first().map(|ix| self.proposals[*ix].id.clone()));
        let total = self.proposals.len();
        let decided = self
            .proposals
            .iter()
            .filter(|p| {
                matches!(
                    p.decision,
                    Some(ReviewDecision::Approve | ReviewDecision::Reject)
                )
            })
            .count();
        let count = |decision| {
            self.proposals
                .iter()
                .filter(|p| p.decision == Some(decision))
                .count()
        };
        let (approved, rejected, skipped) = (
            count(ReviewDecision::Approve),
            count(ReviewDecision::Reject),
            count(ReviewDecision::Skip),
        );
        let key_down = {
            let proposals = self.proposals.clone();
            let current = current.clone();
            let select = self.on_select.clone();
            let decide = self.on_decide.clone();
            let edit = self.on_edit.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let mut order = queue_order(&proposals);
                order.retain(|ix| shown.keeps(&proposals[*ix]));
                let at = current
                    .as_ref()
                    .and_then(|id| order.iter().position(|ix| &proposals[*ix].id == id));
                let decision = match event.keystroke.key.as_str() {
                    "a" => Some(Some(ReviewDecision::Approve)),
                    "r" => Some(Some(ReviewDecision::Reject)),
                    "s" => Some(Some(ReviewDecision::Skip)),
                    "u" => Some(None),
                    "e" => {
                        // A decided one is reopened first.
                        let open = proposals
                            .iter()
                            .any(|p| Some(&p.id) == current.as_ref() && p.decision.is_none());
                        if let (true, Some(id), Some(edit)) = (open, &current, &edit) {
                            edit(id, window, cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    "j" | "down" | "k" | "up" => {
                        let down = matches!(event.keystroke.key.as_str(), "j" | "down");
                        let next = match at {
                            None => 0,
                            Some(at) if down => (at + 1).min(order.len().saturating_sub(1)),
                            Some(at) => at.saturating_sub(1),
                        };
                        if let (Some(ix), Some(select)) = (order.get(next), &select) {
                            select(&proposals[*ix].id, window, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    _ => return,
                };
                if let (Some(decision), Some(id), Some(decide)) = (decision, &current, &decide) {
                    decide(id, decision, window, cx);
                    cx.stop_propagation();
                }
            }
        };

        // The mark of whoever proposed it, the same for all they propose.
        let palette = look::data_palette(cx);
        let mut askers: Vec<SharedString> = Vec::new();
        for proposal in &self.proposals {
            if !askers.contains(&proposal.source) {
                askers.push(proposal.source.clone());
            }
        }
        let asker = |proposal: &Proposal, cell: f32| {
            let at = askers
                .iter()
                .position(|a| a == &proposal.source)
                .unwrap_or(0);
            pixel_mark(
                ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("mark-{}-{cell}", proposal.id).into(),
                ),
                &proposal.source,
                palette[at % palette.len()],
                false,
                true,
                cell,
            )
        };

        let rows: Vec<_> = order
            .iter()
            .filter(|ix| shown.keeps(&self.proposals[**ix]))
            .map(|ix| {
                let proposal = &self.proposals[*ix];
                let is_current = current.as_ref() == Some(&proposal.id);
                let select = self.on_select.clone();
                let id = proposal.id.clone();
                let mark = match proposal.decision {
                    Some(ReviewDecision::Approve) => {
                        Some(Icon::new(IconName::Check).xsmall().text_color(success))
                    }
                    Some(ReviewDecision::Reject) => {
                        Some(Icon::new(IconName::Close).xsmall().text_color(danger))
                    }
                    Some(ReviewDecision::Skip) => {
                        Some(Icon::new(IconName::ArrowRight).xsmall().text_color(quiet))
                    }
                    None => None,
                };
                let decided = proposal.decision.is_some();
                h_flex()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("row-{}", proposal.id).into(),
                    ))
                    .gap_2p5()
                    .px_2p5()
                    .py_2p5()
                    .rounded(radius)
                    .cursor_pointer()
                    .when(is_current, |this| {
                        this.bg(fill)
                            .shadow(resting_shadow(cx))
                            .press_tint_on(fill, cx)
                    })
                    .when(!is_current, |this| this.press_tint(cx))
                    .role(Role::ListItem)
                    .aria_label(format!(
                        "{}, {}{}",
                        proposal.title,
                        proposal.risk.word(),
                        match proposal.decision {
                            Some(ReviewDecision::Approve) => ", approved",
                            Some(ReviewDecision::Reject) => ", rejected",
                            Some(ReviewDecision::Skip) => ", skipped",
                            None => "",
                        }
                    ))
                    .aria_selected(is_current)
                    .on_click(move |_, window, cx| {
                        if let Some(select) = &select {
                            select(&id, window, cx);
                        }
                    })
                    .child(div().flex_none().child(asker(proposal, 4.)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_body_large()
                                    .when(decided, |this| this.text_color(quiet))
                                    .child(proposal.title.clone()),
                            )
                            .when(!proposal.kind.is_empty(), |this| {
                                this.child(
                                    div()
                                        .truncate()
                                        .text_body()
                                        .text_color(quiet)
                                        .child(proposal.kind.clone()),
                                )
                            }),
                    )
                    .children(mark)
                    .child(
                        div()
                            .flex_none()
                            .text_body()
                            .text_color(if proposal.risk == ProposalRisk::High && !decided {
                                warning
                            } else {
                                quiet
                            })
                            .child(proposal.age.clone()),
                    )
            })
            .collect();

        let detail = current
            .as_ref()
            .and_then(|id| self.proposals.iter().find(|p| &p.id == id))
            .cloned();
        let detail = detail.map(|proposal| {
            let decide = self.on_decide.clone();
            let button = |label: &'static str,
                          icon: Option<IconName>,
                          hint: &'static str,
                          decision: Option<ReviewDecision>,
                          primary: bool| {
                let decide = decide.clone();
                let id = proposal.id.clone();
                Button::new(ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("decide-{label}").into(),
                ))
                .map(|this| {
                    if primary {
                        this.primary()
                    } else {
                        this.outline()
                    }
                })
                .child(
                    h_flex()
                        .gap_1p5()
                        .children(icon.map(|icon| Icon::new(icon).xsmall()))
                        .child(label)
                        .children(key(hint).map(|key_hint| key_hint.appearance(false))),
                )
                .accessibility_label(format!("{label} {}", proposal.title))
                .on_click(move |_, window, cx| {
                    if let Some(decide) = &decide {
                        decide(&id, decision, window, cx);
                    }
                })
            };
            let state = match proposal.decision {
                Some(ReviewDecision::Approve) => Some(("Approved", success)),
                Some(ReviewDecision::Reject) => Some(("Rejected", danger)),
                Some(ReviewDecision::Skip) => Some(("Skipped for now", quiet)),
                None => None,
            };
            let edit = self.on_edit.clone().map(|edit| {
                let id = proposal.id.clone();
                Button::new(ElementId::NamedChild(self.id.clone().into(), "edit".into()))
                    .outline()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(Icon::new(CatalogIcon::Edit).xsmall())
                            .child("Edit")
                            .children(key("e").map(|hint| hint.appearance(false))),
                    )
                    .accessibility_label(format!("Edit {}", proposal.title))
                    .on_click(move |_, window, cx| edit(&id, window, cx))
            });
            let actions = h_flex()
                .flex_wrap()
                .gap_2()
                .px_4()
                .py_2p5()
                .border_t_1()
                .border_color(line)
                .map(|this| match state {
                    Some((word, color)) => this
                        .child(div().text_color(color).font_medium().child(word))
                        .child(div().flex_1())
                        .child(button("Reopen", None, "u", None, false)),
                    None => this
                        .child(button(
                            "Approve",
                            Some(IconName::Check),
                            "a",
                            Some(ReviewDecision::Approve),
                            true,
                        ))
                        .children(edit)
                        .child(button(
                            "Reject",
                            Some(IconName::Close),
                            "r",
                            Some(ReviewDecision::Reject),
                            false,
                        ))
                        .child(button(
                            "Skip",
                            Some(IconName::ChevronRight),
                            "s",
                            Some(ReviewDecision::Skip),
                            false,
                        )),
                });
            let body = v_flex()
                .flex_1()
                .gap_3()
                .p_4()
                .child(
                    h_flex().gap_2p5().child(asker(&proposal, 5.)).child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_body_large()
                                            .font_medium()
                                            .child(proposal.source.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .px_1p5()
                                            .rounded(corner::sm(cx))
                                            .bg(risk_color(proposal.risk, cx).opacity(0.13))
                                            .text_color(risk_color(proposal.risk, cx))
                                            .text_label_small()
                                            .child(proposal.risk.word()),
                                    ),
                            )
                            .child(div().truncate().text_body().text_color(quiet).child(
                                if proposal.kind.is_empty() {
                                    format!("{} ago", proposal.age)
                                } else {
                                    format!("{} \u{b7} {} ago", proposal.kind, proposal.age)
                                },
                            )),
                    ),
                )
                .child(
                    div()
                        .text_sheet_title()
                        .line_height(relative(1.3))
                        .child(proposal.title.clone()),
                )
                .when(!proposal.reason.is_empty(), |this| {
                    this.child(div().text_color(quiet).child(proposal.reason.clone()))
                })
                .when(!proposal.changes.is_empty(), |this| {
                    this.child(
                        v_flex()
                            .rounded(radius)
                            .border_1()
                            .border_color(line)
                            .children(proposal.changes.iter().enumerate().map(|(ix, change)| {
                                h_flex()
                                    .gap_3()
                                    .px_3()
                                    .py_2()
                                    .when(ix > 0, |this| this.border_t_1().border_color(line))
                                    .child(
                                        div()
                                            .w(px(110.))
                                            .flex_none()
                                            .text_body()
                                            .text_color(quiet)
                                            .child(change.label.clone()),
                                    )
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .flex_wrap()
                                            .gap_x_2()
                                            .children(change.before.clone().map(|before| {
                                                div()
                                                    .text_color(danger)
                                                    .line_through()
                                                    .child(before)
                                            }))
                                            .children(change.before.as_ref().map(|_| {
                                                Icon::new(IconName::ArrowRight)
                                                    .xsmall()
                                                    .text_color(quiet)
                                            }))
                                            .child(
                                                div()
                                                    .text_color(success)
                                                    .font_medium()
                                                    .child(change.after.clone()),
                                            ),
                                    )
                            })),
                    )
                })
                .map(|this| {
                    let note = proposal
                        .note
                        .clone()
                        .map(|note| note_view(&proposal.source, note, cx));
                    if proposal.files.is_empty() {
                        return this.children(note);
                    }
                    // Over the diff, the note floats by the lines it is about.
                    let top = note_offset(&proposal);
                    this.child(
                        div()
                            .relative()
                            .child(files_view(&proposal, cx))
                            .children(note.map(|note| note.absolute().top(px(top)).left(px(12.)))),
                    )
                })
                .when(!proposal.sources.is_empty(), |this| {
                    this.child(
                        h_flex()
                            .flex_wrap()
                            .gap_3()
                            .children(proposal.sources.iter().map(|(icon, name)| {
                                h_flex()
                                    .gap_1p5()
                                    .text_body()
                                    .text_color(quiet)
                                    .child(Icon::new(icon.clone()).xsmall())
                                    .child(name.clone())
                            })),
                    )
                });
            v_flex().size_full().child(body).child(actions)
        });

        let done = total > 0 && decided == total;
        let oldest = self
            .proposals
            .iter()
            .filter(|p| p.decision.is_none())
            .min_by_key(|p| p.order)
            .map(|p| p.age.clone())
            .filter(|age| !age.is_empty());
        let tabs: Vec<_> = [
            (QueueFilter::All, "All"),
            (QueueFilter::High, "High risk"),
            (QueueFilter::Skipped, "Skipped"),
        ]
        .into_iter()
        .map(|(which, words)| {
            let count = self.proposals.iter().filter(|p| which.keeps(p)).count();
            let on = shown == which;
            let filter = filter.clone();
            h_flex()
                .id(ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("filter-{words}").into(),
                ))
                .role(Role::Tab)
                .aria_label(format!("{words}, {count}"))
                .aria_selected(on)
                .gap_1p5()
                .h(px(28.))
                .px_2()
                .rounded(radius)
                .cursor_pointer()
                .text_body()
                .when(on, |this| {
                    this.bg(fill)
                        .shadow(resting_shadow(cx))
                        .press_tint_on(fill, cx)
                })
                .when(!on, |this| this.press_tint(cx).text_color(quiet))
                .key_stop(cx)
                .child(words)
                .child(
                    div()
                        .text_color(quiet)
                        .font_weight(isonomic_ui::FontWeight::NORMAL)
                        .child(count.to_string()),
                )
                .on_click(move |_, _, cx| {
                    filter.update(cx, |filter, cx| {
                        *filter = which;
                        cx.notify();
                    })
                })
        })
        .collect();
        let progress = if total == 0 {
            0.
        } else {
            decided as f32 / total as f32
        };

        v_flex()
            .id(self.id.clone())
            .track_focus(&focus)
            .on_key_down(key_down)
            .role(Role::Region)
            .aria_label(format!("{}, {} of {total} decided", self.title, decided))
            .w_full()
            .max_w(px(820.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body_large()
            .line_height(relative(1.45))
            .shadow(resting_shadow(cx))
            .when(is_focused, |this| this.focus_ring_style(window, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_x_3()
                    .gap_y_1()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(line)
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Icon::new(CatalogIcon::CheckmarkOutline)
                                    .small()
                                    .text_color(accent),
                            )
                            .child(div().text_body_large().font_medium().child(self.title)),
                    )
                    .child(
                        div()
                            .w(px(72.))
                            .h(px(5.))
                            .rounded_full_style(cx)
                            .bg(chip)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full_style(cx)
                                    .bg(accent)
                                    .w(relative(progress)),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .text_body()
                            .text_color(quiet)
                            .child(format!("{decided} of {total} reviewed"))
                            .children(oldest.map(|age| {
                                h_flex()
                                    .gap_1()
                                    .child("\u{b7} oldest")
                                    .child(div().text_color(warning).child(age))
                            })),
                    ),
            )
            .child(
                h_flex()
                    .items_stretch()
                    .flex_wrap()
                    .child(
                        v_flex()
                            .w(px(270.))
                            .flex_grow(1.)
                            .max_w_full()
                            .bg(look::ink::tray(cx))
                            .child(
                                h_flex()
                                    .gap_1()
                                    .px_2()
                                    .py_2()
                                    .border_b_1()
                                    .border_color(line)
                                    .children(tabs),
                            )
                            .child(v_flex().gap_0p5().p_2().map(|this| {
                                if rows.is_empty() {
                                    this.child(
                                        div()
                                            .px_2()
                                            .py_3()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child("Nothing here"),
                                    )
                                } else {
                                    this.children(rows)
                                }
                            })),
                    )
                    .child(
                        div()
                            .w(px(440.))
                            .flex_grow(2.)
                            .max_w_full()
                            .border_l_1()
                            .border_color(line)
                            .map(|this| match detail {
                                Some(detail) => this.child(detail),
                                None => this.child(
                                    div().p_4().text_color(quiet).child("Nothing to review"),
                                ),
                            }),
                    ),
            )
            .when(done, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .px_4()
                        .py_2()
                        .border_t_1()
                        .border_color(line)
                        .text_caption()
                        .text_color(quiet)
                        .child(
                            Icon::new(IconName::CircleCheck)
                                .xsmall()
                                .text_color(success),
                        )
                        .child(format!(
                            "{approved} approved, {rejected} rejected{}",
                            if skipped > 0 {
                                format!(", {skipped} skipped")
                            } else {
                                String::new()
                            }
                        )),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue() -> Vec<Proposal> {
        vec![
            Proposal::new("a", "Rename a category", ProposalRisk::Low).from("Tidy", "2 h", 1),
            Proposal::new("b", "Pay a supplier", ProposalRisk::High).from("Payables", "5 min", 3),
            Proposal::new("c", "Void an invoice", ProposalRisk::High).from("Billing", "1 h", 2),
            Proposal::new("d", "Merge two contacts", ProposalRisk::Medium).from("CRM", "3 h", 0),
        ]
    }

    #[test]
    fn the_queue_puts_the_riskiest_and_oldest_first() {
        let proposals = queue();
        let ids: Vec<_> = queue_order(&proposals)
            .into_iter()
            .map(|ix| proposals[ix].id.to_string())
            .collect();
        assert_eq!(ids, ["c", "b", "d", "a"]);
    }

    #[test]
    fn moving_on_skips_decided_proposals() {
        let mut proposals = queue();
        proposals[1].decision = Some(ReviewDecision::Approve);
        assert_eq!(next_open(&proposals, Some("c")).as_deref(), Some("d"));
        assert_eq!(next_open(&proposals, None).as_deref(), Some("c"));
    }

    #[test]
    fn skipped_proposals_come_back_last() {
        let mut proposals = queue();
        for (ix, proposal) in proposals.iter_mut().enumerate() {
            proposal.decision = Some(if ix == 3 {
                ReviewDecision::Skip
            } else {
                ReviewDecision::Reject
            });
        }
        assert_eq!(next_open(&proposals, Some("c")).as_deref(), Some("d"));
        proposals[3].decision = Some(ReviewDecision::Approve);
        assert_eq!(next_open(&proposals, None), None);
    }
}
