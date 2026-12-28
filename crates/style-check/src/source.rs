// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a Rust source as code: comments removed, test modules left out,
//! and, for the rules, the inside of every string and character literal
//! blanked so a pattern quoted in a message or a test is not taken for code.
//!
//! The source is read as one text, so a string or a block comment that runs
//! over several lines keeps its state, raw strings end only at their own
//! number of `#`s, and `'"'` is a character, not the start of a string.

/// A source read as code, one entry per line, so an index is the line
/// number less one. A line inside a test module is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Code {
    /// Comments removed; strings as written.
    pub lines: Vec<String>,
    /// The same, with the inside of every string and character literal
    /// replaced by spaces (the quotes stay).
    pub blanked: Vec<String>,
}

/// Reads `text` as code.
pub fn read(text: &str) -> Code {
    let (code, blank) = lex(text);
    let split = |s: &str| {
        let mut out: Vec<String> = s.split('\n').map(str::to_string).collect();
        if out.last().is_some_and(String::is_empty) && (text.is_empty() || text.ends_with('\n')) {
            out.pop();
        }
        out
    };
    let mut lines = split(&code);
    let mut blanked = split(&blank);
    for (first, last) in test_modules(&blank) {
        for i in first..=last.min(lines.len().saturating_sub(1)) {
            lines[i].clear();
            blanked[i].clear();
        }
    }
    Code { lines, blanked }
}

/// The source without comments and test modules, strings as written, one
/// entry per line, so an index is the line number less one.
pub fn clean(text: &str) -> Vec<String> {
    read(text).lines
}

/// The source as (code, code with literals blanked), newlines kept.
fn lex(text: &str) -> (String, String) {
    let chars: Vec<char> = text.chars().filter(|&c| c != '\r').collect();
    let n = chars.len();
    let mut code = String::with_capacity(text.len());
    let mut blank = String::with_capacity(text.len());
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    // Pushes `c` as written to the code and blanked (but for a newline) to
    // the other.
    let quiet = |code: &mut String, blank: &mut String, c: char| {
        code.push(c);
        blank.push(if c == '\n' { '\n' } else { ' ' });
    };
    let mut i = 0;
    while i < n {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let after_ident = i > 0 && ident(chars[i - 1]);
        match c {
            '/' if next == Some('/') => {
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if next == Some('*') => {
                let mut depth = 0usize;
                while i < n {
                    if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                        depth += 1;
                        i += 2;
                    } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        if chars[i] == '\n' {
                            code.push('\n');
                            blank.push('\n');
                        }
                        i += 1;
                    }
                }
                code.push(' ');
                blank.push(' ');
            }
            '"' => {
                code.push('"');
                blank.push('"');
                i += 1;
                while i < n {
                    match chars[i] {
                        '\\' => {
                            quiet(&mut code, &mut blank, '\\');
                            if let Some(&e) = chars.get(i + 1) {
                                quiet(&mut code, &mut blank, e);
                            }
                            i += 2;
                        }
                        '"' => {
                            code.push('"');
                            blank.push('"');
                            i += 1;
                            break;
                        }
                        other => {
                            quiet(&mut code, &mut blank, other);
                            i += 1;
                        }
                    }
                }
            }
            'r' | 'b' | 'c' if !after_ident && raw_string(&chars, i).is_some() => {
                let (open, hashes) = raw_string(&chars, i).unwrap_or((i, 0));
                for &p in &chars[i..=open] {
                    code.push(p);
                    blank.push(p);
                }
                i = open + 1;
                while i < n {
                    let closes = chars[i] == '"'
                        && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#'));
                    if closes {
                        for &p in &chars[i..=i + hashes] {
                            code.push(p);
                            blank.push(p);
                        }
                        i += hashes + 1;
                        break;
                    }
                    quiet(&mut code, &mut blank, chars[i]);
                    i += 1;
                }
            }
            '\'' => match char_literal(&chars, i) {
                Some(end) => {
                    code.push('\'');
                    blank.push('\'');
                    for &p in &chars[i + 1..end] {
                        quiet(&mut code, &mut blank, p);
                    }
                    code.push('\'');
                    blank.push('\'');
                    i = end + 1;
                }
                // A lifetime or a loop label.
                None => {
                    code.push('\'');
                    blank.push('\'');
                    i += 1;
                }
            },
            _ => {
                code.push(c);
                blank.push(c);
                i += 1;
            }
        }
    }
    (code, blank)
}

/// For a raw string starting at `at` (`r"`, `r#"`, `br##"`, `cr"`), where
/// its opening quote is and how many `#`s close it.
fn raw_string(chars: &[char], at: usize) -> Option<(usize, usize)> {
    let mut i = at;
    if matches!(chars[i], 'b' | 'c') {
        i += 1;
    }
    if chars.get(i) != Some(&'r') {
        return None;
    }
    i += 1;
    let mut hashes = 0;
    while chars.get(i) == Some(&'#') {
        hashes += 1;
        i += 1;
    }
    (chars.get(i) == Some(&'"')).then_some((i, hashes))
}

/// For a character literal starting at `at` (`'a'`, `'"'`, `'\''`,
/// `'\u{1F600}'`), where its closing quote is. A lifetime is none.
fn char_literal(chars: &[char], at: usize) -> Option<usize> {
    match chars.get(at + 1)? {
        '\\' => {
            let mut i = at + 3;
            while i < chars.len() && i < at + 14 {
                match chars[i] {
                    '\'' => return Some(i),
                    '\n' => return None,
                    _ => i += 1,
                }
            }
            None
        }
        '\n' | '\'' => None,
        _ => (chars.get(at + 2) == Some(&'\'')).then_some(at + 2),
    }
}

/// The lines (first, last) of every `#[cfg(test)] mod x { .. }` in the
/// blanked source. A declaration (`#[cfg(test)] mod tests;`) is kept: the
/// rest of the file is still code.
fn test_modules(src: &str) -> Vec<(usize, usize)> {
    const ATTR: &str = "#[cfg(test)]";
    let line_of = |at: usize| src[..at].matches('\n').count();
    let bytes = src.as_bytes();
    let skip_space = |mut k: usize| {
        while k < bytes.len() && bytes[k].is_ascii_whitespace() {
            k += 1;
        }
        k
    };
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = src[from..].find(ATTR) {
        let at = from + found;
        from = at + ATTR.len();
        // Other attributes may sit between it and the module.
        let mut k = skip_space(from);
        while src[k..].starts_with("#[") {
            let Some(close) = matching(bytes, k + 1) else {
                return out;
            };
            k = skip_space(close + 1);
        }
        let mut rest = &src[k..];
        if let Some(vis) = rest.strip_prefix("pub") {
            rest = vis.trim_start();
            if rest.starts_with('(')
                && let Some(close) = rest.find(')')
            {
                rest = rest[close + 1..].trim_start();
            }
        }
        let Some(module) = rest.strip_prefix("mod ") else {
            continue;
        };
        let module = module.trim_start();
        let name_len = module
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(module.len());
        let after = module[name_len..].trim_start();
        if !after.starts_with('{') {
            continue;
        }
        let open = src.len() - after.len();
        let Some(close) = matching(bytes, open) else {
            out.push((line_of(at), line_of(src.len())));
            return out;
        };
        out.push((line_of(at), line_of(close)));
        from = close + 1;
    }
    out
}

/// The bracket that closes the one at `open` (`{`, `[` or `(`).
fn matching(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &b) in bytes.iter().enumerate().skip(open) {
        match b {
            b'{' | b'[' | b'(' => depth += 1,
            b'}' | b']' | b')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}
