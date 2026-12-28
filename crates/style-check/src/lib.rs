// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The kit's style check, for the kit and for every app built on it.
//!
//! It reads every Rust source under a repository (all crates, none left out)
//! and reports, with file and line, what the kit already has a role or a
//! token for: fixed colours, raw text sizes and weights, fixed corners, a
//! pointing hand set by hand, and press handlers with no cursor or hover.
//! Each finding says what to use instead. See `docs/style-check.md`.
//!
//! Known exceptions go in an allow file, and findings not fixed yet in a
//! baseline, so an app can take the check on before it is clean and only new
//! findings fail.

#![forbid(unsafe_code)]

pub mod config;
pub mod press;
mod rules;
pub mod source;

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
};

pub use config::{Baseline, Config, parse_baseline, render_baseline};

/// The allow file's name at a repository's root.
pub const CONFIG_FILE: &str = "kit-style.txt";
/// The baseline's name at a repository's root.
pub const BASELINE_FILE: &str = "kit-style-baseline.txt";

/// Directories never read: build output, other people's code, tests,
/// benchmarks and examples.
pub const SKIPPED_DIRS: &[&str] = &[
    "target",
    "vendor",
    "node_modules",
    "tests",
    "benches",
    "examples",
    "fixtures",
];

/// A style rule.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Rule {
    /// `rgb(..)`, `rgba(..)`, `hsla(..)`, `black()`, a `Hsla { .. }` literal.
    FixedColour,
    /// `.text_size(..)` other than the theme's, `.line_height(px(..))`.
    RawTextSize,
    /// `.font_weight(FontWeight::..)` other than normal.
    RawFontWeight,
    /// `.rounded(px(..))` and the named steps (`rounded_md()`, `rounded_full()`).
    FixedCorner,
    /// `.cursor_pointer()` or `CursorStyle::PointingHand` set by hand.
    PointerCursor,
    /// A press handler on a plain element in a function that sets no cursor.
    PressCursor,
    /// A plain element with the pointing hand and no hover or press state.
    PressHover,
    /// Spacing and sizes in pixels (off by default).
    FixedSize,
}

impl Rule {
    /// Every rule.
    pub const ALL: [Rule; 8] = [
        Rule::FixedColour,
        Rule::RawTextSize,
        Rule::RawFontWeight,
        Rule::FixedCorner,
        Rule::PointerCursor,
        Rule::PressCursor,
        Rule::PressHover,
        Rule::FixedSize,
    ];

    /// The rule's name in files and output.
    pub fn name(self) -> &'static str {
        match self {
            Rule::FixedColour => "fixed-colour",
            Rule::RawTextSize => "raw-text-size",
            Rule::RawFontWeight => "raw-font-weight",
            Rule::FixedCorner => "fixed-corner",
            Rule::PointerCursor => "pointer-cursor",
            Rule::PressCursor => "press-cursor",
            Rule::PressHover => "press-hover",
            Rule::FixedSize => "fixed-size",
        }
    }

    /// The rule named `name`.
    pub fn parse(name: &str) -> Option<Rule> {
        Rule::ALL.into_iter().find(|rule| rule.name() == name)
    }

    /// Whether the rule runs without being enabled. Fixed sizes are off until
    /// the kit has layout sizes for apps to take.
    pub fn on_by_default(self) -> bool {
        self != Rule::FixedSize
    }

    /// What the rule finds, in a line.
    pub fn about(self) -> &'static str {
        match self {
            Rule::FixedColour => "a colour written out instead of taken from the theme",
            Rule::RawTextSize => "a text size or line height in pixels instead of a text role",
            Rule::RawFontWeight => "a font weight set by hand instead of by a text role",
            Rule::FixedCorner => "a corner radius in pixels or a fixed step instead of the theme's",
            Rule::PointerCursor => "the pointing hand set by hand instead of `.pressable(..)`",
            Rule::PressCursor => "a press handler on a plain element that sets no cursor",
            Rule::PressHover => "a plain element with the pointing hand and no hover state",
            Rule::FixedSize => "spacing or a size in pixels (off by default)",
        }
    }
}

/// One place that breaks a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    /// The file, from the repository's root, with forward slashes.
    pub path: String,
    /// From 1.
    pub line: usize,
    /// What the baseline counts it under: the path, or `path::function` for
    /// the press rules.
    pub key: String,
    /// The line of code, trimmed.
    pub code: String,
    /// What to use instead.
    pub hint: String,
}

/// The findings in one source file. `path` is how the file is named in the
/// findings; `runs` says which rules to apply.
pub fn scan_source(path: &str, text: &str, runs: &dyn Fn(Rule) -> bool) -> Vec<Finding> {
    let raw: Vec<&str> = text.lines().collect();
    let code_at = |line: usize| raw.get(line - 1).map_or("", |l| l.trim()).to_string();
    let mut out = Vec::new();
    for (i, line) in source::clean(text).iter().enumerate() {
        let line = source::blank_strings(line);
        for hit in rules::scan_line(&line, runs) {
            out.push(Finding {
                rule: hit.rule,
                path: path.to_string(),
                line: i + 1,
                key: path.to_string(),
                code: code_at(i + 1),
                hint: hit.hint,
            });
        }
    }
    if runs(Rule::PressCursor) || runs(Rule::PressHover) {
        for gap in press::scan(text) {
            let (rule, hint) = match gap.gap {
                press::Gap::Cursor => (
                    Rule::PressCursor,
                    "a pressable plain element sets `.pressable(enabled)` (or a library control \
                     takes the press); a drag sets `.grabbable(dragging)`",
                ),
                press::Gap::Hover => (
                    Rule::PressHover,
                    "a surface with the pointing hand answers the pointer: `.press_tint(cx)`, or \
                     `.hover(..)` and `.active(..)`",
                ),
            };
            if runs(rule) {
                out.push(Finding {
                    rule,
                    path: path.to_string(),
                    line: gap.line,
                    key: format!("{path}::{}", gap.function),
                    code: code_at(gap.line),
                    hint: hint.to_string(),
                });
            }
        }
    }
    out.sort_by_key(|f| (f.line, f.rule));
    out
}

/// Every Rust source under `root` the check reads, sorted, as paths from
/// `root`. Hidden directories, [`SKIPPED_DIRS`], test files (`tests.rs`,
/// `*_tests.rs`), build scripts and the config's skipped paths are left out.
pub fn sources(root: &Path, config: &Config) -> io::Result<Vec<String>> {
    fn walk(root: &Path, dir: &Path, config: &Config, out: &mut Vec<String>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = relative(root, &path);
            if name.starts_with('.') || config.skips(&rel) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if !SKIPPED_DIRS.contains(&name.as_str()) {
                    walk(root, &path, config, out)?;
                }
            } else if name.ends_with(".rs")
                && name != "tests.rs"
                && !name.ends_with("_tests.rs")
                && name != "build.rs"
            {
                out.push(rel);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, config, &mut out)?;
    out.sort();
    Ok(out)
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Every finding under `root`, allowed ones included.
pub fn scan_root(root: &Path, config: &Config) -> io::Result<Vec<Finding>> {
    let runs = |rule| config.runs(rule);
    let mut out = Vec::new();
    for rel in sources(root, config)? {
        let text = fs::read_to_string(root.join(&rel))?;
        out.extend(scan_source(&rel, &text, &runs));
    }
    Ok(out)
}

/// The findings over the baseline under one key.
#[derive(Clone, Debug)]
pub struct Excess {
    pub rule: Rule,
    pub key: String,
    pub count: usize,
    pub allowed: usize,
    /// Every finding under the key: which of them is new cannot be told.
    pub findings: Vec<Finding>,
}

/// The result of a check.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Every finding the allow file does not cover.
    pub findings: Vec<Finding>,
    /// How many the allow file covers.
    pub allowed: usize,
    /// Keys with more findings than the baseline holds.
    pub excess: Vec<Excess>,
    /// Keys with fewer findings than the baseline holds: (rule, key, now, baseline).
    pub stale: Vec<(Rule, String, usize, usize)>,
}

impl Report {
    /// Whether nothing new was found (and, when `strict`, the baseline is
    /// no higher than it needs to be).
    pub fn passes(&self, strict: bool) -> bool {
        self.excess.is_empty() && (!strict || self.stale.is_empty())
    }

    /// The counts the baseline would hold now.
    pub fn counts(&self) -> Baseline {
        let mut counts = Baseline::new();
        for f in &self.findings {
            *counts.entry((f.rule, f.key.clone())).or_default() += 1;
        }
        counts
    }

    /// Findings by rule, for a summary.
    pub fn by_rule(&self) -> BTreeMap<Rule, usize> {
        let mut out = BTreeMap::new();
        for f in &self.findings {
            *out.entry(f.rule).or_default() += 1;
        }
        out
    }

    /// The report as text: each new finding with its fix, then stale
    /// baseline lines, then a summary.
    pub fn render(&self, strict: bool) -> String {
        let mut out = String::new();
        for excess in &self.excess {
            let _ = writeln!(
                out,
                "{} {}: {} found, baseline {}",
                excess.rule.name(),
                excess.key,
                excess.count,
                excess.allowed
            );
            for f in &excess.findings {
                let _ = writeln!(out, "  {}:{}: {}", f.path, f.line, f.code);
            }
            if let Some(f) = excess.findings.first() {
                let _ = writeln!(out, "  fix: {}", f.hint);
            }
        }
        for (rule, key, now, was) in &self.stale {
            let _ = writeln!(
                out,
                "{}: {} {key} now has {now}, below its baseline of {was}: lower the count",
                if strict { "error" } else { "note" },
                rule.name()
            );
        }
        let new: usize = self.excess.iter().map(|e| e.count - e.allowed).sum();
        let _ = writeln!(
            out,
            "kit style: {} finding(s), {} over the baseline, {} allowed",
            self.findings.len(),
            new,
            self.allowed
        );
        for (rule, count) in self.by_rule() {
            let _ = writeln!(out, "  {:<16} {count}", rule.name());
        }
        out
    }
}

/// Compares the findings under `root` with the allow file and `baseline`.
pub fn check(root: &Path, config: &Config, baseline: &Baseline) -> io::Result<Report> {
    let all = scan_root(root, config)?;
    let mut report = Report::default();
    for f in all {
        if config.allows(f.rule, &f.path) {
            report.allowed += 1;
        } else {
            report.findings.push(f);
        }
    }
    let counts = report.counts();
    for ((rule, key), count) in &counts {
        let allowed = baseline.get(&(*rule, key.clone())).copied().unwrap_or(0);
        if *count > allowed {
            report.excess.push(Excess {
                rule: *rule,
                key: key.clone(),
                count: *count,
                allowed,
                findings: report
                    .findings
                    .iter()
                    .filter(|f| f.rule == *rule && &f.key == key)
                    .cloned()
                    .collect(),
            });
        }
    }
    for ((rule, key), was) in baseline {
        let now = counts.get(&(*rule, key.clone())).copied().unwrap_or(0);
        if now < *was {
            report.stale.push((*rule, key.clone(), now, *was));
        }
    }
    Ok(report)
}

/// Reads `root`'s allow file and baseline, if it has them.
pub fn load(root: &Path) -> Result<(Config, Baseline), String> {
    let read = |name: &str| -> Result<String, String> {
        let path: PathBuf = root.join(name);
        match fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    };
    let config = Config::parse(&read(CONFIG_FILE)?).map_err(|e| format!("{CONFIG_FILE}: {e}"))?;
    let baseline =
        parse_baseline(&read(BASELINE_FILE)?).map_err(|e| format!("{BASELINE_FILE}: {e}"))?;
    Ok((config, baseline))
}

/// Checks the repository at `root` with its own allow file and baseline,
/// and panics with the report when something new is found. For an app's
/// test:
///
/// ```no_run
/// #[test]
/// fn kit_style() {
///     isonomic_ui_style_check::assert_clean(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
/// }
/// ```
pub fn assert_clean(root: impl AsRef<Path>) {
    let root = root.as_ref();
    let (config, baseline) = load(root).unwrap_or_else(|e| panic!("kit style: {e}"));
    let files = sources(root, &config).unwrap_or_default();
    assert!(
        !files.is_empty(),
        "kit style: no Rust sources under {}",
        root.display()
    );
    let report = check(root, &config, &baseline)
        .unwrap_or_else(|e| panic!("kit style: reading {}: {e}", root.display()));
    assert!(report.passes(false), "{}", report.render(false));
}
