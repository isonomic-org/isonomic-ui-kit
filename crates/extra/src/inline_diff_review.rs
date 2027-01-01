// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inline diff review: word-level changes to a text, accepted or rejected one at a time.
//!
//! The text reads as one paragraph with every change marked in place: what
//! goes is struck through in red, what comes is tinted green. One change is
//! current. A bar under the text says what it does and holds Reject and
//! Accept. Decided changes settle into plain text, so the paragraph turns
//! into the result as the review goes on.
//!
//! The review is a Tab stop. Left and Right (or K and J) move between the
//! changes still open, A or Enter accepts, R or Backspace rejects and U
//! reopens the current change.

use std::{ops::Range, rc::Rc};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, Size, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    App, ClickEvent, ElementId, FocusHandle, HighlightStyle, Hsla, InteractiveElement as _,
    InteractiveText, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Point, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StrikethroughStyle, StyleRefinement,
    Styled, StyledText, TestSupportExt as _, UnderlineStyle, Window, canvas, div,
    prelude::FluentBuilder as _, px,
};

use crate::common::{EscapeLetsGoExt as _, lifted_shadow, resting_shadow};

/// One piece of a word-level diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffPart {
    /// Text both versions share.
    Same(String),
    /// Text that changes: `removed` goes and `added` comes. Either may be
    /// empty for a pure insertion or deletion.
    Change {
        /// What the first version says.
        removed: String,
        /// What the second version says.
        added: String,
    },
}

/// Split text into words and the spaces between them, keeping both.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space = None;
    for (ix, ch) in text.char_indices() {
        let is_space = ch.is_whitespace();
        if space.is_some_and(|was| was != is_space) {
            out.push(&text[start..ix]);
            start = ix;
        }
        space = Some(is_space);
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Compare two texts word by word.
///
/// Changes only separated by spaces are joined, so "within thirty" to "in
/// 30" is one change rather than two.
pub fn word_diff(before: &str, after: &str) -> Vec<DiffPart> {
    let a = tokens(before);
    let b = tokens(after);
    // Longest common subsequence over the tokens, filled from the end.
    let mut lcs = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    let mut parts: Vec<DiffPart> = Vec::new();
    let push_change = |parts: &mut Vec<DiffPart>, removed: &str, added: &str| {
        if let Some(DiffPart::Change {
            removed: r,
            added: d,
        }) = parts.last_mut()
        {
            r.push_str(removed);
            d.push_str(added);
        } else {
            parts.push(DiffPart::Change {
                removed: removed.into(),
                added: added.into(),
            });
        }
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            match parts.last_mut() {
                Some(DiffPart::Same(text)) => text.push_str(a[i]),
                _ => parts.push(DiffPart::Same(a[i].into())),
            }
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i][j + 1] >= lcs[i + 1][j]) {
            push_change(&mut parts, "", b[j]);
            j += 1;
        } else {
            push_change(&mut parts, a[i], "");
            i += 1;
        }
    }

    // Join changes that only a space keeps apart.
    let mut joined: Vec<DiffPart> = Vec::new();
    for part in parts {
        let gap = match joined.as_slice() {
            [.., DiffPart::Change { .. }, DiffPart::Same(gap)]
                if gap.chars().all(char::is_whitespace)
                    && matches!(part, DiffPart::Change { .. }) =>
            {
                Some(gap.clone())
            }
            _ => None,
        };
        match (gap, part) {
            (Some(gap), DiffPart::Change { removed, added }) => {
                joined.pop();
                if let Some(DiffPart::Change {
                    removed: r,
                    added: d,
                }) = joined.last_mut()
                {
                    r.push_str(&gap);
                    r.push_str(&removed);
                    d.push_str(&gap);
                    d.push_str(&added);
                }
            }
            (_, part) => joined.push(part),
        }
    }
    joined
}

/// How many changes a diff has.
pub fn change_count(parts: &[DiffPart]) -> usize {
    parts
        .iter()
        .filter(|part| matches!(part, DiffPart::Change { .. }))
        .count()
}

/// The text once the review is applied: accepted changes take the new words,
/// rejected and open ones keep the old.
pub fn resolved_text(parts: &[DiffPart], decisions: &[Option<bool>]) -> String {
    let mut out = String::new();
    let mut change = 0;
    for part in parts {
        match part {
            DiffPart::Same(text) => out.push_str(text),
            DiffPart::Change { removed, added } => {
                let accepted = decisions.get(change).copied().flatten() == Some(true);
                out.push_str(if accepted { added } else { removed });
                change += 1;
            }
        }
    }
    out
}

/// The next open change after `from` going `forward`, wrapping around.
fn next_open(decisions: &[Option<bool>], from: usize, forward: bool) -> Option<usize> {
    let count = decisions.len();
    (1..=count)
        .map(|step| {
            if forward {
                (from + step) % count
            } else {
                (from + count - step % count) % count
            }
        })
        .find(|ix| decisions[*ix].is_none())
}

type DecideHandler = Rc<dyn Fn(usize, Option<bool>, &mut Window, &mut App)>;
type DecideAllHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A text with its proposed changes, reviewed one at a time.
#[derive(IntoElement)]
pub struct InlineDiffReview {
    id: ElementId,
    style: StyleRefinement,
    title: Option<SharedString>,
    parts: Vec<DiffPart>,
    decisions: Option<Vec<Option<bool>>>,
    on_decide: Option<DecideHandler>,
    on_decide_all: Option<DecideAllHandler>,
    read_only: bool,
}

impl InlineDiffReview {
    /// Review the changes from `before` to `after`.
    pub fn new(id: impl Into<ElementId>, before: impl AsRef<str>, after: impl AsRef<str>) -> Self {
        Self::from_parts(id, word_diff(before.as_ref(), after.as_ref()))
    }

    /// Review a diff made elsewhere.
    pub fn from_parts(id: impl Into<ElementId>, parts: Vec<DiffPart>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: None,
            parts,
            decisions: None,
            on_decide: None,
            on_decide_all: None,
            read_only: false,
        }
    }

    /// Show the changes only, with nothing to accept or reject: no bar, no
    /// "Accept all" or "Reject all", and no keys that decide. For a change
    /// already made, such as the one a tool call wrote.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Control the decisions, one per change: `Some(true)` accepted,
    /// `Some(false)` rejected, `None` open. Pair it with `on_decide`.
    pub fn decisions(mut self, decisions: Vec<Option<bool>>) -> Self {
        self.decisions = Some(decisions);
        self
    }

    /// Run when a change is accepted, rejected or reopened (`None`).
    pub fn on_decide(
        mut self,
        handler: impl Fn(usize, Option<bool>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(handler));
        self
    }

    /// Run when Accept all or Reject all is pressed.
    pub fn on_decide_all(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide_all = Some(Rc::new(handler));
        self
    }
}

impl Styled for InlineDiffReview {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct ReviewState {
    current: usize,
    decisions: Vec<Option<bool>>,
    focus: FocusHandle,
    /// Where the current change starts in the paragraph, once laid out, and
    /// how wide the paragraph is.
    anchor: Option<(Point<Pixels>, Pixels)>,
    /// Escape put the floating choice away; moving or deciding brings it
    /// back.
    dismissed: bool,
}

/// How wide the floating choice is.
const CHOICE: f32 = 260.;

/// The paragraph, its highlights and the range each change covers.
fn paint(
    parts: &[DiffPart],
    decisions: &[Option<bool>],
    current: usize,
    colors: (Hsla, Hsla, Hsla),
    cx: &App,
) -> (
    String,
    Vec<(Range<usize>, HighlightStyle)>,
    Vec<Range<usize>>,
) {
    let (danger, success, quiet) = colors;
    let mut text = String::new();
    let mut highlights = Vec::new();
    let mut ranges = Vec::new();
    let mut change = 0;
    for part in parts {
        match part {
            DiffPart::Same(same) => text.push_str(same),
            DiffPart::Change { removed, added } => {
                let start = text.len();
                let is_current = change == current;
                match decisions.get(change).copied().flatten() {
                    None => {
                        let lift = if is_current { 0.24 } else { 0.12 };
                        if !removed.is_empty() {
                            let from = text.len();
                            text.push_str(removed);
                            highlights.push((
                                from..text.len(),
                                HighlightStyle {
                                    color: Some(danger),
                                    background_color: Some(danger.opacity(lift)),
                                    strikethrough: Some(StrikethroughStyle {
                                        thickness: px(1.),
                                        color: Some(danger),
                                    }),
                                    ..Default::default()
                                },
                            ));
                        }
                        if !added.is_empty() {
                            // Keep a gap between the two, so the old and the
                            // new words don't read as one.
                            if !removed.is_empty() && !removed.ends_with(char::is_whitespace) {
                                text.push(' ');
                            }
                            let from = text.len();
                            text.push_str(added);
                            highlights.push((
                                from..text.len(),
                                HighlightStyle {
                                    color: Some(crate::common::readable(
                                        success,
                                        success.opacity(lift),
                                        cx,
                                    )),
                                    background_color: Some(success.opacity(lift)),
                                    underline: is_current.then_some(UnderlineStyle {
                                        thickness: px(1.),
                                        color: Some(success),
                                        wavy: false,
                                    }),
                                    ..Default::default()
                                },
                            ));
                        }
                    }
                    Some(accepted) => {
                        let kept = if accepted { added } else { removed };
                        let from = text.len();
                        text.push_str(kept);
                        if !kept.is_empty() {
                            highlights.push((
                                from..text.len(),
                                HighlightStyle {
                                    underline: Some(UnderlineStyle {
                                        thickness: px(1.),
                                        color: Some(if accepted {
                                            success.opacity(0.5)
                                        } else {
                                            quiet.opacity(0.5)
                                        }),
                                        wavy: false,
                                    }),
                                    ..Default::default()
                                },
                            ));
                        }
                    }
                }
                ranges.push(start..text.len());
                change += 1;
            }
        }
    }
    (text, highlights, ranges)
}

/// The paragraph's line height.
const LINE: Pixels = px(26.);

/// The height of a roomy button, which also sets its label's size.
const ROOMY: Pixels = px(32.);

/// A button whose label reads near the paragraph's size, a step above the
/// usual control text, in a box as tall as a large button's.
fn roomy(button: Button) -> Button {
    button.with_size(Size::Size(ROOMY)).h(ROOMY).px_3()
}

/// The key that does what a button does, in the button.
fn key_letter(letter: &'static str, ink: Hsla) -> impl IntoElement {
    div()
        .ml_1()
        .px_1()
        .rounded(px(4.))
        .bg(ink.opacity(0.12))
        .text_eyebrow()
        .text_color(ink.opacity(0.7))
        .child(letter)
}

impl RenderOnce for InlineDiffReview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let danger = theme.danger;
        let success = theme.success;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;

        let count = change_count(&self.parts);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| ReviewState {
            current: 0,
            decisions: vec![None; count],
            focus: cx.focus_handle().tab_stop(true),
            anchor: None,
            dismissed: false,
        });
        if let Some(given) = &self.decisions {
            state.update(cx, |state, _| state.decisions = given.clone());
        }
        state.update(cx, |state, _| {
            state.decisions.resize(count, None);
            if state.current >= count {
                state.current = count.saturating_sub(1);
            }
        });
        let (current, decisions, focus) = {
            let state = state.read(cx);
            (state.current, state.decisions.clone(), state.focus.clone())
        };
        let open = decisions.iter().filter(|d| d.is_none()).count();
        let is_focused = focus.is_focused(window);

        // Deciding updates the kept state, moves to the next open change and
        // tells the owner.
        let decide: Rc<dyn Fn(usize, Option<bool>, &mut Window, &mut App)> = {
            let state = state.clone();
            let on_decide = self.on_decide.clone();
            Rc::new(move |ix, decision, window, cx| {
                state.update(cx, |state, cx| {
                    state.dismissed = false;
                    if let Some(slot) = state.decisions.get_mut(ix) {
                        *slot = decision;
                    }
                    if decision.is_some()
                        && let Some(next) = next_open(&state.decisions, ix, true)
                    {
                        state.current = next;
                    }
                    cx.notify();
                });
                if let Some(handler) = &on_decide {
                    handler(ix, decision, window, cx);
                }
            })
        };
        let decide_all: Rc<dyn Fn(bool, &mut Window, &mut App)> = {
            let state = state.clone();
            let on_all = self.on_decide_all.clone();
            Rc::new(move |accept, window, cx| {
                state.update(cx, |state, cx| {
                    for slot in &mut state.decisions {
                        if slot.is_none() {
                            *slot = Some(accept);
                        }
                    }
                    cx.notify();
                });
                if let Some(handler) = &on_all {
                    handler(accept, window, cx);
                }
            })
        };

        let read_only = self.read_only;
        // A change already made reads as one, not as a suggestion.
        let title = self.title.clone().unwrap_or_else(|| {
            if read_only {
                "Changes".into()
            } else {
                "Suggested edits".into()
            }
        });
        // A read-only review marks no change as the current one.
        let marked = if read_only { usize::MAX } else { current };
        let (text, highlights, ranges) = paint(
            &self.parts,
            &decisions,
            marked,
            (danger, success, quiet),
            cx,
        );
        let current_start = ranges.get(current).map(|range| range.start);
        let styled = StyledText::new(text).with_highlights(highlights);
        // The choice floats under the change it is about, so its place is
        // read once the text is laid out.
        let find_anchor = {
            let layout = styled.layout().clone();
            let state = state.clone();
            canvas(
                move |bounds, window, cx| {
                    let found = current_start
                        .and_then(|at| layout.position_for_index(at))
                        .map(|at| (at - bounds.origin, bounds.size.width));
                    if state.read(cx).anchor != found {
                        let state = state;
                        window.defer(cx, move |_, cx| {
                            state.update(cx, |state, cx| {
                                state.anchor = found;
                                cx.notify();
                            })
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full()
        };
        let paragraph = InteractiveText::new((self.id.clone(), "text"), styled);
        // A read-only review has no change to pick.
        let paragraph = if read_only {
            paragraph
        } else {
            paragraph.on_click(ranges, {
                let state = state.clone();
                let focus = focus.clone();
                move |ix, window, cx| {
                    focus.focus(window, cx);
                    state.update(cx, |state, cx| {
                        state.current = ix;
                        cx.notify();
                    })
                }
            })
        };

        let current_decision = decisions.get(current).copied().flatten();

        let key_down = {
            let focus_for_keys = focus.clone();
            let state = state.clone();
            let decide = decide.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() || count == 0 {
                    return;
                }
                let (current, decisions) = {
                    let state = state.read(cx);
                    (state.current, state.decisions.clone())
                };
                // Enter on one of the buttons inside belongs to that button.
                let own = focus_for_keys.is_focused(window);
                let step = |forward: bool, cx: &mut App| {
                    let next = next_open(&decisions, current, forward).unwrap_or_else(|| {
                        if forward {
                            (current + 1).min(count - 1)
                        } else {
                            current.saturating_sub(1)
                        }
                    });
                    state.update(cx, |state, cx| {
                        state.current = next;
                        state.dismissed = false;
                        cx.notify();
                    });
                };
                match event.keystroke.key.as_str() {
                    // Escape puts the floating choice away; with it away
                    // already, the key goes on.
                    "escape" => {
                        let put_away = state.update(cx, |state, cx| {
                            let was = !state.dismissed && state.anchor.is_some();
                            state.dismissed = true;
                            if was {
                                cx.notify();
                            }
                            was
                        });
                        if !put_away {
                            return;
                        }
                    }
                    "right" | "down" | "j" => step(true, cx),
                    "left" | "up" | "k" => step(false, cx),
                    "enter" if !own => return,
                    "a" | "y" | "enter" => decide(current, Some(true), window, cx),
                    "r" | "n" | "backspace" => decide(current, Some(false), window, cx),
                    "u" => decide(current, None, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }
        };

        let anchor = state.read(cx).anchor.filter(|_| !state.read(cx).dismissed);
        let choice = anchor
            .filter(|_| count > 0 && !read_only)
            .map(|(at, width)| {
                let decide_reject = decide.clone();
                let decide_accept = decide.clone();
                let decide_undo = decide.clone();
                let left = at.x.min(width - px(CHOICE)).max(px(0.));
                h_flex()
                    .id((self.id.clone(), "choice"))
                    .occlude()
                    .absolute()
                    .left(left)
                    .top(at.y + LINE + px(3.))
                    .gap_1()
                    .p_1()
                    .rounded(radius_lg)
                    .bg(fill)
                    .shadow(lifted_shadow(cx))
                    .map(|this| match current_decision {
                        None => this
                            .child(
                                Button::new((self.id.clone(), "accept"))
                                    .primary()
                                    .map(roomy)
                                    .icon_size(Size::Size(px(14.)))
                                    .icon(IconName::Check)
                                    .label("Accept")
                                    .child(key_letter("Y", theme.primary_foreground))
                                    .accessibility_label(format!(
                                        "Accept change {} of {count}",
                                        current + 1
                                    ))
                                    .on_click(move |_, window, cx| {
                                        decide_accept(current, Some(true), window, cx)
                                    }),
                            )
                            .child(
                                Button::new((self.id.clone(), "reject"))
                                    .ghost()
                                    .map(roomy)
                                    .icon_size(Size::Size(px(14.)))
                                    .icon(IconName::Close)
                                    .label("Reject")
                                    .child(key_letter("N", ink))
                                    .accessibility_label(format!(
                                        "Reject change {} of {count}",
                                        current + 1
                                    ))
                                    .on_click(move |_, window, cx| {
                                        decide_reject(current, Some(false), window, cx)
                                    }),
                            ),
                        Some(accepted) => this
                            .child(
                                div()
                                    .flex_none()
                                    .px_2()
                                    .text_caption()
                                    .text_color(if accepted { success } else { quiet })
                                    .child(if accepted { "Accepted" } else { "Rejected" }),
                            )
                            .child(
                                Button::new((self.id.clone(), "undo"))
                                    .ghost()
                                    .small()
                                    .icon(IconName::Undo)
                                    .label("Undo")
                                    .on_click(move |_, window, cx| {
                                        decide_undo(current, None, window, cx)
                                    }),
                            ),
                    })
            });

        let go = |forward: bool| {
            let state = state.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.current = if forward {
                        (state.current + 1) % count
                    } else {
                        (state.current + count - 1) % count
                    };
                    cx.notify();
                })
            }
        };
        let reject_all = decide_all.clone();
        let accept_all = decide_all;
        let bar =
            (count > 0 && !read_only).then(|| {
                h_flex()
                    .gap_1p5()
                    .pl_4()
                    .pr_2p5()
                    .py_2p5()
                    .border_t_1()
                    .border_color(line)
                    .child(
                        div()
                            .flex_none()
                            .px_1p5()
                            .rounded(corner::sm(cx))
                            .bg(look::ink::wash_strong(cx))
                            .text_label_small()
                            .child(open.to_string()),
                    )
                    .child(div().flex_1().min_w_0().truncate().text_color(quiet).child(
                        match open {
                            0 => "left, all reviewed",
                            1 => "suggestion",
                            _ => "suggestions",
                        },
                    ))
                    .child(
                        Button::new((self.id.clone(), "previous"))
                            .ghost()
                            .small()
                            .icon(IconName::ChevronLeft)
                            .accessibility_label("Previous change")
                            .on_click(go(false)),
                    )
                    .child(
                        Button::new((self.id.clone(), "next"))
                            .ghost()
                            .small()
                            .icon(IconName::ChevronRight)
                            .accessibility_label("Next change")
                            .on_click(go(true)),
                    )
                    .child(
                        Button::new((self.id.clone(), "reject-all"))
                            .outline()
                            .map(roomy)
                            .label("Reject all")
                            .disabled(open == 0)
                            .on_click(move |_, window, cx| reject_all(false, window, cx)),
                    )
                    .child(
                        Button::new((self.id.clone(), "accept-all"))
                            .primary()
                            .map(roomy)
                            .label("Accept all")
                            .disabled(open == 0)
                            .on_click(move |_, window, cx| accept_all(true, window, cx)),
                    )
            });

        let label = if read_only {
            match count {
                1 => format!("{title}, 1 change"),
                n => format!("{title}, {n} changes"),
            }
        } else {
            format!("{title}, {open} of {count} changes left")
        };
        v_flex()
            .id(self.id.clone())
            .escape_lets_go()
            .w_full()
            .max_w(px(560.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_size(px(17.))
            .line_height(LINE)
            .shadow(resting_shadow(cx))
            .child(
                h_flex()
                    .gap_2()
                    .px_4()
                    .pt_3()
                    .pb_1()
                    .child(
                        Icon::new(CatalogIcon::AiGenerate)
                            .small()
                            .text_color(theme.info),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body_large()
                            .text_color(quiet)
                            .child(title),
                    )
                    .when(read_only, |this| {
                        this.child(div().flex_none().text_caption().text_color(quiet).child(
                            match count {
                                1 => "1 change".to_string(),
                                n => format!("{n} changes"),
                            },
                        ))
                    }),
            )
            .child(
                div()
                    .id((self.id.clone(), "paragraph"))
                    .test_support()
                    // Nothing to decide, so no Tab stop.
                    .when(!read_only, |this| this.track_focus(&focus))
                    .role(Role::Group)
                    .aria_label(label)
                    .when(!read_only, |this| this.on_key_down(key_down))
                    .mx_2()
                    .mb_2()
                    .px_2()
                    .py_1p5()
                    // Room for the choice under the last line.
                    .when(choice.is_some(), |this| this.pb(px(26.)))
                    .rounded(radius)
                    .when(is_focused, |this| this.focus_ring_style(window, cx))
                    .child(
                        div()
                            .relative()
                            .child(paragraph)
                            .when(!read_only, |this| this.child(find_anchor))
                            .children(choice),
                    ),
            )
            .children(bar)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_spaces_split_apart() {
        assert_eq!(tokens("pay  in 30"), ["pay", "  ", "in", " ", "30"]);
    }

    #[test]
    fn a_swapped_word_is_one_change() {
        let parts = word_diff("pay in thirty days", "pay in 30 days");
        assert_eq!(
            parts,
            [
                DiffPart::Same("pay in ".into()),
                DiffPart::Change {
                    removed: "thirty".into(),
                    added: "30".into()
                },
                DiffPart::Same(" days".into()),
            ]
        );
    }

    #[test]
    fn neighbouring_changes_join() {
        let parts = word_diff("pay within thirty days", "pay in 30 days");
        assert_eq!(change_count(&parts), 1);
        assert_eq!(resolved_text(&parts, &[Some(true)]), "pay in 30 days");
        assert_eq!(
            resolved_text(&parts, &[Some(false)]),
            "pay within thirty days"
        );
    }

    #[test]
    fn insertions_and_deletions_resolve_both_ways() {
        let parts = word_diff("Thanks for the payment.", "Thanks again for the payment.");
        assert_eq!(change_count(&parts), 1);
        assert_eq!(resolved_text(&parts, &[None]), "Thanks for the payment.");
        assert_eq!(
            resolved_text(&parts, &[Some(true)]),
            "Thanks again for the payment."
        );
    }

    #[test]
    fn moving_skips_decided_changes() {
        let decisions = [Some(true), None, Some(false), None];
        assert_eq!(next_open(&decisions, 1, true), Some(3));
        assert_eq!(next_open(&decisions, 3, true), Some(1));
        assert_eq!(next_open(&decisions, 1, false), Some(3));
        assert_eq!(next_open(&[Some(true)], 0, true), None);
    }
}
