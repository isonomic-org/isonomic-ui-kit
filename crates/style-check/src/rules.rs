// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules read line by line: fixed colours, raw text sizes and weights,
//! fixed corners, the pointing hand set by hand, and fixed sizes.

use crate::Rule;

/// One rule broken on one line, with how to fix it.
pub(crate) struct Hit {
    pub rule: Rule,
    pub hint: String,
}

/// The rules `line` breaks, at most one finding per rule. `line` is code
/// with comments removed and strings blanked.
pub(crate) fn scan_line(line: &str, enabled: &dyn Fn(Rule) -> bool) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut push = |rule: Rule, hint: Option<String>| {
        if let Some(hint) = hint
            && enabled(rule)
            && !hits.iter().any(|hit: &Hit| hit.rule == rule)
        {
            hits.push(Hit { rule, hint });
        }
    };
    push(Rule::FixedColour, fixed_colour(line));
    push(Rule::RawTextSize, raw_text_size(line));
    push(Rule::RawFontWeight, raw_font_weight(line));
    push(Rule::FixedCorner, fixed_corner(line));
    push(Rule::PointerCursor, pointer_cursor(line));
    push(Rule::FixedSize, fixed_size(line));
    hits
}

/// Every call `name(..)` in `line` that is a free function or a method
/// (`name` not part of a longer word), as (whether it is a method call, the
/// text between its parentheses). An argument that runs past the line is
/// cut at its end.
fn calls<'a>(line: &'a str, name: &str) -> Vec<(bool, &'a str)> {
    let mut out = Vec::new();
    let needle = format!("{name}(");
    let mut from = 0;
    while let Some(found) = line[from..].find(&needle) {
        let at = from + found;
        from = at + needle.len();
        let before = line[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        if line[..at].trim_end().ends_with("fn") {
            continue;
        }
        let method = before == Some('.');
        let args = &line[from..];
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
        out.push((method, &args[..end]));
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

fn fixed_colour(line: &str) -> Option<String> {
    let functions = ["rgb", "rgba", "hsla", "opaque_grey", "black", "white"];
    let call = functions.iter().find(|name| {
        calls(line, name).iter().any(|(method, args)| {
            !method && (**name != "black" && **name != "white" || args.is_empty())
        })
    });
    let literal = line.contains("Hsla { h:") || line.contains("Rgba { r:");
    (call.is_some() || literal).then(|| COLOUR.to_string())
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

fn raw_text_size(line: &str) -> Option<String> {
    let size = calls(line, "text_size")
        .into_iter()
        .find(|(method, args)| *method && !args.contains("theme") && !args.contains("font_size"));
    let line_height = calls(line, "line_height")
        .into_iter()
        .find(|(method, args)| *method && literal_length(args));
    size.or(line_height)?;
    let role = match size.and_then(|(_, args)| pixels(args)) {
        Some(px) => format!("for {px}px text: `.{}()`", text_role(px)),
        None => "pick the role by what the text is".to_string(),
    };
    Some(format!(
        "size text with a text role from `look::TextRole`, which sets size, line height \
         and weight together; {role}"
    ))
}

fn raw_font_weight(line: &str) -> Option<String> {
    let (_, args) = calls(line, "font_weight")
        .into_iter()
        .find(|(method, args)| {
            *method && args.contains("FontWeight") && !args.contains("NORMAL")
        })?;
    let role = if args.contains("MEDIUM") {
        "a medium weight comes with `text_label`, `text_label_small`, `text_badge`, \
         `text_eyebrow` and `text_title`"
    } else {
        "a heading's weight comes with `text_heading_small`, `text_sheet_title`, \
         `text_subheading`, `text_step_title`, `text_heading` and `text_display`"
    };
    Some(format!(
        "take the weight from a text role instead of setting it: {role}"
    ))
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

fn fixed_corner(line: &str) -> Option<String> {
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
    let hint = |what: String| {
        format!(
            "corners follow the theme, so a squared or rounder theme changes every one: {what}. \
             A corner inside another is the outer radius less the gap: `radius - px(gap)`"
        )
    };
    for side in SIDES {
        for (method, args) in calls(line, side) {
            if method && literal_length(args) && !args.contains("radius") {
                let what = pixels(args).map_or("use the theme's radius", radius_for);
                return Some(hint(what.to_string()));
            }
        }
    }
    // The named steps (`rounded_md()`, `rounded_full()`) are fixed too.
    let mut from = 0;
    while let Some(found) = line[from..].find(".rounded_") {
        let at = from + found + 1;
        from = at;
        let name: String = line[at..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if line[at + name.len()..].starts_with("()") && !name.ends_with("_none") {
            let what = if name.ends_with("full") {
                "`.rounded_full_style(cx)` (`ThemeStyled`), which squares off with the theme"
            } else {
                "`cx.theme().radius` or `cx.theme().radius_lg`"
            };
            return Some(hint(what.to_string()));
        }
    }
    None
}

fn pointer_cursor(line: &str) -> Option<String> {
    (line.contains(".cursor_pointer()") || line.contains("CursorStyle::PointingHand")).then(|| {
        "a pressable surface uses `.pressable(enabled)` (`PressableExt`) for its cursor and \
         `.press_tint(cx)` (`PressTintExt`) for its hover and press"
            .to_string()
    })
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

fn fixed_size(line: &str) -> Option<String> {
    const SPACING: &[&str] = &[
        "gap", "gap_x", "gap_y", "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt",
        "mb", "ml", "mr",
    ];
    const SIZES: &[&str] = &["w", "h", "size", "min_w", "min_h", "max_w", "max_h"];
    let constant = line.contains(": Pixels = px(");
    for name in SPACING {
        for (method, args) in calls(line, name) {
            if method && literal_length(args) && !args.contains("theme") {
                let token = pixels(args).and_then(spacing_for).map_or(
                    "the value is off the spacing scale (2, 4, 8, 12, 16, 24, 32): move it onto it"
                        .to_string(),
                    |token| format!("`cx.theme().spacing_tokens().{token}`"),
                );
                return Some(format!("spacing comes from the theme's scale: {token}"));
            }
        }
    }
    let sized = SIZES.iter().any(|name| {
        calls(line, name)
            .iter()
            .any(|(method, args)| *method && literal_length(args))
    });
    (sized || constant).then(|| {
        "a fixed size: take it from the part that owns it (a kit component's own size, the \
         kit's layout sizes) or, if the app owns it, keep it in one place and allow that file"
            .to_string()
    })
}
