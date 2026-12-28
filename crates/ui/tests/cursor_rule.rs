// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cursor rule, checked in the sources.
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
//! The scan itself is `isonomic_ui_style_check::press`, the same one apps
//! run as the style check's `press-cursor` and `press-hover` rules. It reads
//! text, not types, so it is coarse. Functions that break the
//! rule on purpose (a press that only stops propagation, a background that
//! takes focus, a test view) are listed with their count in
//! `cursor_rule_baseline.txt`. The count can only go down: a new handler
//! without a cursor fails, and so does a fixed one left in the list.
//! `UPDATE_CURSOR_BASELINE=1 cargo test -p isonomic-ui --test cursor_rule`
//! rewrites the list; review what it adds.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use isonomic_ui_style_check::press::{self, Gap};

const CRATES: &[&str] = &["base", "component", "extra", "gallery", "fps", "overlay"];
const BASELINE: &str = "tests/cursor_rule_baseline.txt";

type Found = BTreeMap<(Gap, String), usize>;

#[test]
fn every_press_handler_sets_a_cursor_and_a_hover_state() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = manifest.join("..");
    let mut found = Found::new();
    for name in CRATES {
        let src = crates.join(name).join("src");
        let mut files = Vec::new();
        collect(&src, &mut files);
        files.sort();
        for file in files {
            let text = fs::read_to_string(&file).expect("read a source file");
            let rel = file
                .strip_prefix(&crates)
                .expect("under crates")
                .to_string_lossy()
                .replace('\\', "/");
            scan(&rel, &text, &mut found);
        }
    }

    let path = manifest.join(BASELINE);
    if std::env::var_os("UPDATE_CURSOR_BASELINE").is_some() {
        let old = fs::read_to_string(&path).unwrap_or_default();
        fs::write(&path, render(&found, &reasons(&old))).expect("write the baseline");
        return;
    }
    let text = fs::read_to_string(&path).unwrap_or_default();
    let baseline = parse(&text);
    let why = reasons(&text);
    let mut problems = Vec::new();
    for key in baseline.keys() {
        if why
            .get(key)
            .is_none_or(|why| why.is_empty() || why.starts_with("TODO"))
        {
            problems.push(format!(
                "{} is listed in {BASELINE} with no reason: say why after a `#`, or fix it.",
                key.1
            ));
        }
    }
    for (key, count) in &found {
        let allowed = baseline.get(key).copied().unwrap_or(0);
        if *count > allowed {
            problems.push(format!(
                "{} has {count} press handler(s) with no {} state (baseline {allowed}). \
                 Add .pressable(enabled) and a .hover/.active style.",
                key.1,
                key.0.name()
            ));
        }
    }
    for (key, allowed) in &baseline {
        let count = found.get(key).copied().unwrap_or(0);
        if count < *allowed {
            problems.push(format!(
                "{} now has {count} press handler(s) with no {} state, below its baseline of \
                 {allowed}: lower the count in {BASELINE}.",
                key.1,
                key.0.name()
            ));
        }
    }
    assert!(problems.is_empty(), "cursor rule:\n{}", problems.join("\n"));
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                collect(&path, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            out.push(path);
        }
    }
}

fn scan(rel: &str, text: &str, found: &mut Found) {
    for gap in press::scan(text) {
        *found
            .entry((gap.gap, format!("{rel}::{}", gap.function)))
            .or_default() += 1;
    }
}

fn render(found: &Found, reasons: &BTreeMap<(Gap, String), String>) -> String {
    let mut out = String::from(
        "# Functions with press handlers that set no cursor or hover state on purpose,\n\
         # or have not been fixed yet. See tests/cursor_rule.rs. Counts only go down.\n\
         # Each line ends with why, after a `#`; an update keeps those reasons.\n",
    );
    for ((gap, key), count) in found {
        let reason = reasons
            .get(&(*gap, key.clone()))
            .map_or(String::from("  # TODO: say why, or fix it"), |why| {
                format!("  # {why}")
            });
        out.push_str(&format!("{} {count} {key}{reason}\n", gap.name()));
    }
    out
}

/// The reason after each entry's `#`.
fn reasons(text: &str) -> BTreeMap<(Gap, String), String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let Some((entry, why)) = line.split_once('#') else {
            continue;
        };
        let mut parts = entry.split_whitespace();
        let (Some(gap), Some(_), Some(key)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let gap = match gap {
            "cursor" => Gap::Cursor,
            "hover" => Gap::Hover,
            _ => continue,
        };
        out.insert((gap, key.to_string()), why.trim().to_string());
    }
    out
}

fn parse(text: &str) -> BTreeMap<(Gap, String), usize> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let mut parts = line.split_whitespace();
        let (Some(gap), Some(count), Some(key)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let gap = match gap {
            "cursor" => Gap::Cursor,
            "hover" => Gap::Hover,
            _ => continue,
        };
        out.insert((gap, key.to_string()), count.parse().unwrap_or(0));
    }
    out
}

#[test]
fn the_check_finds_a_plain_press_with_no_cursor() {
    let mut found = Found::new();
    scan(
        "x.rs",
        "fn bad() -> Div {\n    div().id(\"a\").on_click(|_, _, _| {})\n}\n\
         fn good() -> Div {\n    div().id(\"b\").pressable(true).hover(|s| s).on_click(|_, _, _| {})\n}\n\
         fn bare() -> Div {\n    div().id(\"c\").pressable(true).on_click(|_, _, _| {})\n}\n\
         fn control() -> Button {\n    Button::new(\"d\").on_click(|_, _, _| {})\n}\n\
         fn closure() -> Div {\n    div().id(\"e\").when(true, |this| this.on_click(|_, _, _| {}))\n}\n\
         fn wrapped() -> Button {\n    Button::new(\"f\").when_some(x, |this, f| this.on_click(f))\n}\n\
         fn bound() -> Button {\n    let item = Button::new(\"g\");\n    item.on_click(|_, _, _| {})\n}\n\
         fn made() -> Div {\n    chip().on_click(|_, _, _| {})\n}\n\
         fn chip() -> Toggle {\n    Toggle::new(\"h\")\n}\n\
         fn maker() -> Div {\n    let chip = |id| Toggle::new(id);\n    chip(\"j\").on_click(|_, _, _| {})\n}\n\
         fn branch() -> Div {\n    if x { Toggle::new(\"k\") } else { Toggle::new(\"l\") }.on_click(|_, _, _| {})\n}\n\
         fn block() -> Button {\n    Button::new(\"m\").when(true, |this| {\n        let a = 1;\n        this.on_click(|_, _, _| {})\n    })\n}\n\
         fn tinted() -> Div {\n    div().id(\"i\").pressable(true).when(true, |this| this.on_click(|_, _, _| {}))\n}\n",
        &mut found,
    );
    assert_eq!(found.get(&(Gap::Cursor, "x.rs::bad".into())), Some(&1));
    assert_eq!(found.get(&(Gap::Hover, "x.rs::bare".into())), Some(&1));
    assert_eq!(found.get(&(Gap::Cursor, "x.rs::closure".into())), Some(&1));
    assert_eq!(found.get(&(Gap::Hover, "x.rs::tinted".into())), Some(&1));
    assert_eq!(found.len(), 4, "{found:?}");
}
