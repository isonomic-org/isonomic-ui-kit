// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The press rule: a press handler on a plain element sets a cursor, and a
//! plain element that shows the pointing hand answers the hover too.
//!
//! GPUI sets no cursor on its own: an element a person can press shows the
//! arrow unless it asks for something else. So every press handler on a
//! plain element (`div()`, `h_flex()`, `v_flex()` and the like) must sit in a
//! function that also sets a cursor, through `.pressable(enabled)`,
//! `.grabbable(dragging)` or a `cursor*` call. A plain element that shows the
//! pointing hand must also answer the hover or the press, through
//! `.press_tint(cx)` (the shared wash), `.hover`, `.active`, `group_hover`,
//! `on_hover` or a tracked hover.
//!
//! Handlers on library controls (`Button::new(..)`, `Checkbox::new(..)`, ...)
//! are left alone: those controls apply the rule themselves.
//!
//! The check reads text, not types, so it is coarse: it works per function.

use crate::source;

/// What a function is missing.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Gap {
    /// A press handler and no cursor.
    Cursor,
    /// A pointing hand and no hover or press state.
    Hover,
}

impl Gap {
    /// The name the kit's cursor baseline uses.
    pub fn name(self) -> &'static str {
        match self {
            Gap::Cursor => "cursor",
            Gap::Hover => "hover",
        }
    }
}

/// One press handler that breaks the rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PressGap {
    /// What is missing.
    pub gap: Gap,
    /// The function the handler is in.
    pub function: String,
    /// The handler's line, from 1.
    pub line: usize,
}

/// Every press handler in `text` that breaks the rule, in order. `text` is a
/// whole Rust source file; comments and a trailing test module are skipped.
pub fn scan(text: &str) -> Vec<PressGap> {
    let lines = source::clean(text);
    let mut out = Vec::new();
    let src = lines.join("\n");
    let starts: Vec<usize> = std::iter::once(0)
        .chain(src.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let line_of = |at: usize| starts.partition_point(|&s| s <= at) - 1;
    let mut at = 0;
    while let Some(hit) = next_handler(&src, at) {
        at = hit + 1;
        let root = chain_root(&src, hit);
        if is_component(&root) {
            continue;
        }
        let line = line_of(hit);
        let Some(first) = (0..=line).rev().find(|&l| is_fn_start(&lines[l])) else {
            continue;
        };
        let last = (line + 1..lines.len())
            .find(|&l| is_fn_start(&lines[l]) || lines[l].starts_with('}'))
            .unwrap_or(lines.len());
        let body = lines[first..last].join("\n");
        let function = fn_name(&lines[first]);
        let has_cursor = [".pressable(", ".grabbable(", ".cursor", "cursor("]
            .iter()
            .any(|needle| body.contains(needle));
        if !has_cursor {
            out.push(PressGap {
                gap: Gap::Cursor,
                function,
                line: line + 1,
            });
            continue;
        }
        // Resize and grab cursors carry their own feedback; a pointing hand
        // promises a press, so the surface must answer the hover too.
        let pointing = [".pressable(", "cursor_pointer", "PointingHand"]
            .iter()
            .any(|needle| body.contains(needle));
        let plain = ["div", "h_flex", "v_flex"].contains(&root.as_str());
        let has_hover = [
            "press_tint",
            ".hover(",
            ".active(",
            "group_hover(",
            "on_hover(",
            "tracked_hover",
            "hovered",
        ]
        .iter()
        .any(|needle| body.contains(needle));
        if plain && pointing && !has_hover {
            out.push(PressGap {
                gap: Gap::Hover,
                function,
                line: line + 1,
            });
        }
    }
    out
}

fn is_fn_start(line: &str) -> bool {
    let t = line.trim_start();
    let t = t.strip_prefix("pub(crate) ").unwrap_or(t);
    let t = t.strip_prefix("pub(super) ").unwrap_or(t);
    let t = t.strip_prefix("pub ").unwrap_or(t);
    t.starts_with("fn ")
}

fn fn_name(line: &str) -> String {
    let at = line.find("fn ").map_or(0, |at| at + 3);
    line[at..]
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

/// The next `.on_click(` or left-button `.on_mouse_down(` at or after `from`.
fn next_handler(src: &str, from: usize) -> Option<usize> {
    let mut at = from;
    loop {
        let rest = src.get(at..)?;
        let click = rest.find(".on_click(");
        let down = rest.find(".on_mouse_down(");
        let (offset, is_down) = match (click, down) {
            (None, None) => return None,
            (Some(c), None) => (c, false),
            (None, Some(d)) => (d, true),
            (Some(c), Some(d)) => (c.min(d), d < c),
        };
        let hit = at + offset;
        if !is_down {
            return Some(hit);
        }
        let window = &src[hit..(hit + 80).min(src.len())];
        if window.contains("MouseButton::Left") {
            return Some(hit);
        }
        at = hit + 1;
    }
}

/// The element the handler at `hit` is called on.
///
/// That is the first word of its method chain, followed through a closure
/// parameter (`.when(.., |this| this.on_click(..))` is called on whatever
/// `.when` is), a local binding (`let item = Button::new(..)`) and a helper in
/// the same file whose return type names the element.
fn chain_root(src: &str, hit: usize) -> String {
    let mut hit = hit;
    for _ in 0..16 {
        let start = chain_start(src, hit);
        if let Some(open) = start.closure
            && start.params.contains(&start.root)
            && let Some(dot) = call_of_argument(src, open)
        {
            hit = dot;
            continue;
        }
        return resolve_word(src, hit, start.root);
    }
    String::new()
}

/// Where a method chain starts.
struct ChainStart {
    /// The first word of the chain.
    root: String,
    /// When the chain is a closure's body: where its parameter list opens.
    closure: Option<usize>,
    /// That closure's parameter names.
    params: Vec<String>,
}

fn chain_start(src: &str, hit: usize) -> ChainStart {
    let bytes = src.as_bytes();
    let mut depth = 0usize;
    let mut i = hit;
    let mut closure = None;
    let mut params = Vec::new();
    while i > 0 {
        let c = bytes[i - 1];
        match c {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            b';' | b',' if depth == 0 => break,
            // The end of a closure's parameter list: the chain is its body.
            b'|' if depth == 0 => {
                let close = i - 1;
                let open = src[..close].rfind('|').unwrap_or(close);
                params = src[open + 1..close]
                    .split(',')
                    .filter_map(|param| {
                        let name = param.split(':').next()?.trim();
                        let name = name.trim_start_matches('&').trim_start_matches("mut ");
                        let name = name.trim();
                        (!name.is_empty()).then(|| name.to_string())
                    })
                    .collect();
                closure = Some(open);
                break;
            }
            b'=' if depth == 0 => {
                let next = bytes.get(i).copied().unwrap_or(b' ');
                let prev = if i >= 2 { bytes[i - 2] } else { b' ' };
                if next != b'=' && !matches!(prev, b'=' | b'!' | b'<' | b'>') {
                    break;
                }
            }
            _ => {}
        }
        i -= 1;
    }
    // A closure with a block body: `|this| { let x = ..; this.on_click(..) }`.
    if closure.is_none()
        && i > 0
        && matches!(bytes[i - 1], b'{' | b';')
        && let Some(open) = block_open(src, i)
    {
        let head = src[..open].trim_end();
        if let Some(head) = head.strip_suffix('|') {
            let close = head.len();
            return ChainStart {
                root: expression_root(&src[i..hit]),
                ..chain_start(src, close + 1)
            };
        }
    }
    ChainStart {
        root: expression_root(&src[i..hit]),
        closure,
        params,
    }
}

/// The `{` of the block that the statement ending just before `at` is in.
fn block_open(src: &str, at: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut depth = 0usize;
    let mut i = at;
    while i > 0 {
        match bytes[i - 1] {
            b')' | b']' | b'}' => depth += 1,
            b'{' if depth == 0 => return Some(i - 1),
            b'(' | b'[' if depth == 0 => return None,
            b'(' | b'[' | b'{' => depth -= 1,
            _ => {}
        }
        i -= 1;
    }
    None
}

/// The first word of an expression, looking into the first branch of an
/// `if` and into the body of a closure (`|id| Button::new(id)`).
fn expression_root(text: &str) -> String {
    let mut text = text.trim_start();
    for _ in 0..4 {
        let word = first_word(text);
        if word == "if" {
            match text.find('{') {
                Some(at) => text = text[at + 1..].trim_start(),
                None => return word,
            }
        } else if word == "move" || text.starts_with('|') {
            let rest = text.strip_prefix("move").unwrap_or(text).trim_start();
            let Some(rest) = rest.strip_prefix('|') else {
                return word;
            };
            let Some(at) = rest.find('|') else {
                return word;
            };
            let body = rest[at + 1..].trim_start();
            text = body.strip_prefix('{').unwrap_or(body).trim_start();
        } else {
            return word;
        }
    }
    first_word(text)
}

/// The leading path (`div`, `Button::new`, `self`) of `text`.
fn first_word(text: &str) -> String {
    text.trim_start()
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
        .collect()
}

/// For an argument starting at `at`, the `.` of the method call it is passed
/// to, if it is passed to a method.
fn call_of_argument(src: &str, at: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut depth = 0usize;
    let mut i = at;
    while i > 0 {
        match bytes[i - 1] {
            b')' | b']' | b'}' => depth += 1,
            b'[' | b'{' if depth == 0 => return None,
            b'(' if depth == 0 => break,
            b'(' | b'[' | b'{' => depth -= 1,
            b';' if depth == 0 => return None,
            _ => {}
        }
        i -= 1;
    }
    // `i - 1` is the call's `(`; before it, the method's name and its `.`.
    let name_end = i.checked_sub(1)?;
    let name_start = src[..name_end]
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(0, |at| at + 1);
    (name_start > 0 && bytes[name_start - 1] == b'.').then(|| name_start - 1)
}

/// Follows a lower-case root through a local binding before `hit` and
/// through a helper defined in the same file.
fn resolve_word(src: &str, hit: usize, word: String) -> String {
    let mut word = word;
    for _ in 0..4 {
        if is_component(&word) || word.is_empty() || word == "self" {
            break;
        }
        if let Some(bound) = binding_root(&src[..hit], &word)
            && bound != word
        {
            word = bound;
            continue;
        }
        if let Some(element) = helper_element(src, &word) {
            word = element;
        }
        break;
    }
    word
}

/// The root of the last `let word = ..` before the end of `before`. A
/// rebinding of the same name (`let button = if x { button.primary() } ..`)
/// or a `match` is followed back to the binding before it.
fn binding_root(before: &str, word: &str) -> Option<String> {
    let mut before = before;
    loop {
        let (start, at) = [format!("let {word} ="), format!("let mut {word} =")]
            .iter()
            .filter_map(|needle| {
                before
                    .rfind(needle.as_str())
                    .map(|at| (at, at + needle.len()))
            })
            .max()?;
        // `let item = if x { Button::new(..) } else { .. }` and
        // `let button = |id| Button::new(id)` both build a `Button`.
        let root = expression_root(&before[at..]);
        if !root.is_empty() && root != word && root != "match" {
            return Some(root);
        }
        before = &before[..start];
    }
}

/// What a helper `fn word(..) -> Type` in this file builds: `div` for a
/// plain element, the type's name for a library control, nothing when the
/// return type does not say (`impl IntoElement`).
fn helper_element(src: &str, word: &str) -> Option<String> {
    let name = word.rsplit("::").next()?;
    let at = src.find(&format!("fn {name}("))?;
    let signature = &src[at..at + src[at..].find('{')?];
    let returns = signature.split("->").nth(1)?.trim();
    let ty = first_word(returns);
    let base = ty.rsplit("::").next().unwrap_or(&ty);
    match base {
        "Div" | "Stateful" => Some("div".into()),
        "Self" | "AnyElement" | "" => None,
        _ if base.starts_with(char::is_uppercase) => Some(ty),
        _ => None,
    }
}

/// Whether a chain starts at a library control, which applies the rule.
fn is_component(root: &str) -> bool {
    root.split("::")
        .any(|segment| segment.chars().next().is_some_and(char::is_uppercase))
}
