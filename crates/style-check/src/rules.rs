// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules read line by line: fixed colours, raw text sizes and weights,
//! fixed corners, the pointing hand set by hand, and fixed sizes.

use crate::{Rule, source::Code};

/// One rule broken on one line, with how to fix it.
pub(crate) struct Hit {
    pub rule: Rule,
    /// The line, from 0.
    pub line: usize,
    pub hint: String,
}

/// A source joined back into one text, as code with literals blanked and as
/// code with strings as written, so a call whose arguments run onto the next
/// lines is read whole.
pub(crate) struct Text {
    blank: String,
    code: String,
    blank_starts: Vec<usize>,
    code_starts: Vec<usize>,
}

impl Text {
    pub(crate) fn new(source: &Code) -> Text {
        let starts = |s: &str| -> Vec<usize> {
            std::iter::once(0)
                .chain(s.match_indices('\n').map(|(at, _)| at + 1))
                .collect()
        };
        let blank = source.blanked.join("\n");
        let code = source.lines.join("\n");
        Text {
            blank_starts: starts(&blank),
            code_starts: starts(&code),
            blank,
            code,
        }
    }

    /// The line, from 0, of an offset in the blanked text.
    fn line(&self, at: usize) -> usize {
        self.blank_starts.partition_point(|&s| s <= at) - 1
    }

    /// The line, from 0, of an offset in the text with its strings.
    fn code_line(&self, at: usize) -> usize {
        self.code_starts.partition_point(|&s| s <= at) - 1
    }
}

/// The rules `text` breaks, at most one finding per rule and line.
pub(crate) fn scan(text: &Text, enabled: &dyn Fn(Rule) -> bool) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    let mut push = |rule: Rule, found: Vec<(usize, String)>| {
        if !enabled(rule) {
            return;
        }
        for (line, hint) in found {
            if !hits.iter().any(|hit| hit.rule == rule && hit.line == line) {
                hits.push(Hit { rule, line, hint });
            }
        }
    };
    push(Rule::FixedColour, fixed_colour(text));
    push(Rule::RawTextSize, raw_text_size(text));
    push(Rule::RawFontWeight, raw_font_weight(text));
    push(Rule::FixedCorner, fixed_corner(text));
    push(Rule::PointerCursor, pointer_cursor(text));
    push(Rule::FixedSize, fixed_size(text));
    hits
}

/// Every offset of `needle` in `src`.
fn find_all<'a>(src: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    src.match_indices(needle).map(|(at, _)| at)
}

/// Every call `name(..)` in `src` that is a free function or a method
/// (`name` not part of a longer word), as (where `name` starts, whether it is
/// a method call, the text between its parentheses, over as many lines as it
/// takes).
fn calls<'a>(src: &'a str, name: &str) -> Vec<(usize, bool, &'a str)> {
    let mut out = Vec::new();
    let needle = format!("{name}(");
    let mut from = 0;
    while let Some(found) = src[from..].find(&needle) {
        let at = from + found;
        from = at + needle.len();
        let before = src[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        if src[..at].trim_end().ends_with("fn") {
            continue;
        }
        let method = before == Some('.');
        let args = &src[from..];
        let mut depth = 0usize;
        let mut end = args.len();
        for (i, c) in args.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => {
                    end = i;
                    break;
                }
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        out.push((at, method, &args[..end]));
    }
    out
}

/// The first number in `text`, as in `px(13.)` or `rems(0.75)`.
fn number(text: &str) -> Option<f32> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let rest = &text[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    rest[..end].trim_end_matches('.').parse().ok()
}

/// Whether `args` holds a length written out: `px(..)` or `rems(..)` with a
/// number or a name in it.
fn literal_length(args: &str) -> bool {
    args.contains("px(") || args.contains("rems(")
}

/// A length in pixels written in `args`, reading rems at 16px.
fn pixels(args: &str) -> Option<f32> {
    let n = number(args)?;
    Some(if args.contains("rems(") { n * 16. } else { n })
}

const COLOUR: &str = "take colours from the theme: `cx.theme().<token>` (foreground, \
     background, border, primary, muted, danger, ...), `look::ink::*` for text and \
     quiet fills (strong, muted, subtle, faint, wash, hairline, tray) and \
     `look::data_palette(cx)` for charts. Art that keeps its own colours (a logo, \
     an illustration) goes in the allow file with its reason";

/// The gpui colour functions that take nothing and give a fixed colour.
const NAMED: &[&str] = &[
    "black",
    "white",
    "red",
    "green",
    "blue",
    "yellow",
    "transparent_white",
    "transparent_black",
];

fn fixed_colour(text: &Text) -> Vec<(usize, String)> {
    let src = &text.blank;
    let mut at: Vec<usize> = Vec::new();
    for name in ["rgb", "rgba", "hsla", "opaque_grey"].iter().chain(NAMED) {
        for (found, method, args) in calls(src, name) {
            if !method && (!NAMED.contains(name) || args.trim().is_empty()) {
                at.push(found);
            }
        }
    }
    for ty in ["Hsla", "Rgba"] {
        at.extend(find_all(src, ty).filter(|&found| struct_literal(src, found, ty.len())));
    }
    let mut out: Vec<(usize, String)> = at
        .into_iter()
        .map(|found| (text.line(found), COLOUR.to_string()))
        .collect();
    out.extend(
        hex_strings(&text.code)
            .into_iter()
            .map(|found| (text.code_line(found), COLOUR.to_string())),
    );
    out
}

/// Whether the type name at `at` opens a struct literal (`Hsla { .. }` as
/// an expression, however it is laid out), not a type before a block
/// (`-> Hsla {`, `impl From<Rgba> for Hsla {`, `impl Hsla {`).
fn struct_literal(src: &str, at: usize, len: usize) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    if src[..at].chars().next_back().is_some_and(ident)
        || src[at + len..].chars().next().is_some_and(ident)
        || !src[at + len..].trim_start().starts_with('{')
    {
        return false;
    }
    // Step back over a path (`gpui::`).
    let mut before = src[..at].trim_end();
    while let Some(path) = before.strip_suffix("::") {
        before = path.trim_end_matches(ident).trim_end();
    }
    if before.ends_with("->") {
        return false;
    }
    let word: String = before
        .chars()
        .rev()
        .take_while(|&c| ident(c))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if !word.is_empty() {
        return matches!(word.as_str(), "return" | "break" | "in");
    }
    // An operand or an argument; a lone `:` is a field's value, as a type
    // is never followed by a brace.
    before.is_empty() || before.ends_with(|c: char| "(,[{=;|&:!".contains(c))
}

/// Every hex colour written as a string and parsed into one:
/// `Rgba::try_from("#..")` or `"#..".parse::<Rgba>()`. `code` has its
/// strings.
fn hex_strings(code: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for at in find_all(code, "Rgba::try_from(") {
        let ident_before = code[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        let arg = code[at + "Rgba::try_from(".len()..].trim_start();
        if !ident_before && arg.starts_with("\"#") {
            out.push(at);
        }
    }
    for needle in [".parse::<Rgba>()", ".parse::<gpui::Rgba>()"] {
        for at in find_all(code, needle) {
            let receiver = code[..at].trim_end();
            if let Some(string) = receiver.strip_suffix('"')
                && let Some(open) = string.rfind('"')
                && string[open + 1..].starts_with('#')
            {
                out.push(at);
            }
        }
    }
    out
}

/// The text role for text of `size` pixels.
pub(crate) fn text_role(size: f32) -> &'static str {
    const ROLES: &[(f32, &str)] = &[
        (10., "text_eyebrow"),
        (11., "text_badge"),
        (12., "text_caption, or text_label_small for a medium label"),
        (13., "text_body, or text_label for a medium label"),
        (14., "text_body_large, or text_message for reading"),
        (15., "text_title, text_lead or text_heading_small"),
        (16., "text_sheet_title"),
        (18., "text_subheading"),
        (20., "text_step_title"),
        (24., "text_heading"),
        (32., "text_display"),
    ];
    ROLES
        .iter()
        .min_by(|a, b| (a.0 - size).abs().total_cmp(&(b.0 - size).abs()))
        .map_or("text_body", |role| role.1)
}

fn raw_text_size(text: &Text) -> Vec<(usize, String)> {
    let src = &text.blank;
    let hint = |role: String| {
        format!(
            "size text with a text role from `look::TextRole`, which sets size, line height \
             and weight together; {role}"
        )
    };
    let mut out = Vec::new();
    for (at, method, args) in calls(src, "text_size") {
        if method && !args.contains("theme") && !args.contains("font_size") {
            let role = match pixels(args) {
                Some(px) => format!("for {px}px text: `.{}()`", text_role(px)),
                None => "pick the role by what the text is".to_string(),
            };
            out.push((text.line(at), hint(role)));
        }
    }
    for (at, method, args) in calls(src, "line_height") {
        if method && literal_length(args) {
            out.push((
                text.line(at),
                hint("pick the role by what the text is".to_string()),
            ));
        }
    }
    out
}

fn raw_font_weight(text: &Text) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (at, method, args) in calls(&text.blank, "font_weight") {
        if !(method && args.contains("FontWeight") && !args.contains("NORMAL")) {
            continue;
        }
        let role = if args.contains("MEDIUM") {
            "a medium weight comes with `text_label`, `text_label_small`, `text_badge`, \
             `text_eyebrow` and `text_title`"
        } else {
            "a heading's weight comes with `text_heading_small`, `text_sheet_title`, \
             `text_subheading`, `text_step_title`, `text_heading` and `text_display`"
        };
        out.push((
            text.line(at),
            format!("take the weight from a text role instead of setting it: {role}"),
        ));
    }
    out
}

/// The theme radius for a corner of `px` pixels.
pub(crate) fn radius_for(px: f32) -> &'static str {
    match px {
        p if p <= 0. => "`.rounded_none()`",
        p if p <= 4. => "`cx.theme().radius_tokens().sm` (half the radius)",
        p if p <= 7. => "`cx.theme().radius` (controls, rows, chips)",
        p if p <= 10. => "`cx.theme().radius_lg` (cards, dialogs, menus)",
        p if p <= 13. => "`cx.theme().radius_tokens().xl`",
        p if p <= 16. => "`cx.theme().radius_2xl()`",
        p if p <= 19. => "`cx.theme().radius_3xl()`",
        p if p < 100. => "`cx.theme().radius_4xl()`",
        _ => "`.rounded_full_style(cx)` (`ThemeStyled`)",
    }
}

fn fixed_corner(text: &Text) -> Vec<(usize, String)> {
    const SIDES: &[&str] = &[
        "rounded",
        "rounded_t",
        "rounded_b",
        "rounded_l",
        "rounded_r",
        "rounded_tl",
        "rounded_tr",
        "rounded_bl",
        "rounded_br",
    ];
    let src = &text.blank;
    let hint = |what: &str| {
        format!(
            "corners follow the theme, so a squared or rounder theme changes every one: {what}. \
             A corner inside another is the outer radius less the gap: `radius - px(gap)`"
        )
    };
    let mut out = Vec::new();
    for side in SIDES {
        for (at, method, args) in calls(src, side) {
            if method && literal_length(args) && !args.contains("radius") {
                let what = pixels(args).map_or("use the theme's radius", radius_for);
                out.push((text.line(at), hint(what)));
            }
        }
    }
    // The named steps (`rounded_md()`, `rounded_full()`) are fixed too.
    for found in find_all(src, ".rounded_") {
        let at = found + 1;
        let name: String = src[at..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if src[at + name.len()..].starts_with("()") && !name.ends_with("_none") {
            let what = if name.ends_with("full") {
                "`.rounded_full_style(cx)` (`ThemeStyled`), which squares off with the theme"
            } else {
                "`cx.theme().radius` or `cx.theme().radius_lg`"
            };
            out.push((text.line(at), hint(what)));
        }
    }
    out
}

fn pointer_cursor(text: &Text) -> Vec<(usize, String)> {
    let src = &text.blank;
    find_all(src, ".cursor_pointer()")
        .chain(find_all(src, "CursorStyle::PointingHand"))
        .map(|at| {
            (
                text.line(at),
                "a pressable surface uses `.pressable(enabled)` (`PressableExt`) for its cursor \
                 and `.press_tint(cx)` (`PressTintExt`) for its hover and press"
                    .to_string(),
            )
        })
        .collect()
}

/// The spacing token for a gap of `px` pixels, if it is on the scale.
pub(crate) fn spacing_for(px: f32) -> Option<&'static str> {
    const SCALE: &[(f32, &str)] = &[
        (2., "xxs"),
        (4., "xs"),
        (8., "sm"),
        (12., "md"),
        (16., "lg"),
        (24., "xl"),
        (32., "xxl"),
    ];
    SCALE.iter().find(|(v, _)| *v == px).map(|(_, name)| *name)
}

fn fixed_size(text: &Text) -> Vec<(usize, String)> {
    const SPACING: &[&str] = &[
        "gap", "gap_x", "gap_y", "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt",
        "mb", "ml", "mr",
    ];
    const SIZES: &[&str] = &["w", "h", "size", "min_w", "min_h", "max_w", "max_h"];
    let src = &text.blank;
    let mut out = Vec::new();
    for name in SPACING {
        for (at, method, args) in calls(src, name) {
            if method && literal_length(args) && !args.contains("theme") {
                let token = pixels(args).and_then(spacing_for).map_or(
                    "the value is off the spacing scale (2, 4, 8, 12, 16, 24, 32): move it onto it"
                        .to_string(),
                    |token| format!("`cx.theme().spacing_tokens().{token}`"),
                );
                out.push((
                    text.line(at),
                    format!("spacing comes from the theme's scale: {token}"),
                ));
            }
        }
    }
    let sized = "a fixed size: take it from the part that owns it (a kit component's own size, \
                 the kit's layout sizes) or, if the app owns it, keep it in one place and allow \
                 that file";
    for name in SIZES {
        for (at, method, args) in calls(src, name) {
            if method && literal_length(args) {
                out.push((text.line(at), sized.to_string()));
            }
        }
    }
    for at in find_all(src, ": Pixels = px(") {
        out.push((text.line(at), sized.to_string()));
    }
    out
}
