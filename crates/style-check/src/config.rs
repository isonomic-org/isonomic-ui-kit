// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The allow file and the baseline an app keeps in its repository.
//!
//! The allow file (`kit-style.txt` by default) lists known exceptions, one
//! to a line, each with its reason after a `#`:
//!
//! ```text
//! skip crates/stories                        # story harnesses, not the app
//! allow fixed-colour crates/ui/src/logo.rs   # the maker mark keeps its colours
//! allow * crates/ui/src/art/                 # illustrations
//! enable fixed-size                          # also report fixed sizes
//! disable pointer-cursor                     # checked elsewhere
//! ```
//!
//! The baseline (`kit-style-baseline.txt` by default) holds the findings an
//! app has not fixed yet, as `<rule> <count> <path>` (or `<path>::<fn>` for
//! the press rules). Only findings beyond these counts fail.

use std::collections::BTreeMap;

use crate::Rule;

/// An exception: `rule` (every rule when `None`) is not checked under `path`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Allow {
    pub rule: Option<Rule>,
    pub path: String,
    pub reason: String,
}

/// What the allow file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// Paths not read at all.
    pub skip: Vec<(String, String)>,
    /// Paths a rule does not apply to.
    pub allow: Vec<Allow>,
    /// Rules turned on that are off by default.
    pub enable: Vec<Rule>,
    /// Rules turned off, with why.
    pub disable: Vec<(Rule, String)>,
}

impl Config {
    /// Reads an allow file. Every `skip`, `allow` and `disable` line needs a
    /// reason after a `#`.
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut config = Config::default();
        for (n, raw) in text.lines().enumerate() {
            let (entry, reason) = match raw.split_once('#') {
                Some((entry, reason)) => (entry.trim(), reason.trim()),
                None => (raw.trim(), ""),
            };
            if entry.is_empty() {
                continue;
            }
            let at = |what: &str| format!("line {}: {what}: {raw}", n + 1);
            let words: Vec<&str> = entry.split_whitespace().collect();
            let rule = |name: &str| Rule::parse(name).ok_or_else(|| at("no such rule"));
            let reason = || {
                (!reason.is_empty())
                    .then(|| reason.to_string())
                    .ok_or_else(|| at("say why after a `#`"))
            };
            match words.as_slice() {
                ["skip", path] => config.skip.push((normal(path), reason()?)),
                ["allow", "*", path] => config.allow.push(Allow {
                    rule: None,
                    path: normal(path),
                    reason: reason()?,
                }),
                ["allow", name, path] => config.allow.push(Allow {
                    rule: Some(rule(name)?),
                    path: normal(path),
                    reason: reason()?,
                }),
                ["enable", name] => config.enable.push(rule(name)?),
                ["disable", name] => config.disable.push((rule(name)?, reason()?)),
                _ => {
                    return Err(at(
                        "expected `skip <path>`, `allow <rule|*> <path>`, `enable <rule>` or `disable <rule>`",
                    ));
                }
            }
        }
        Ok(config)
    }

    /// Whether the file or directory `path` is skipped.
    pub fn skips(&self, path: &str) -> bool {
        self.skip.iter().any(|(skip, _)| under(path, skip))
    }

    /// Whether `rule` is allowed at `path`.
    pub fn allows(&self, rule: Rule, path: &str) -> bool {
        self.allow
            .iter()
            .any(|allow| allow.rule.is_none_or(|r| r == rule) && under(path, &allow.path))
    }

    /// Whether `rule` runs.
    pub fn runs(&self, rule: Rule) -> bool {
        if self.disable.iter().any(|(r, _)| *r == rule) {
            return false;
        }
        rule.on_by_default() || self.enable.contains(&rule)
    }
}

/// A path as the check writes it: forward slashes, no leading `./`.
fn normal(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_string()
}

/// Whether `path` is `prefix` or inside the directory `prefix`.
pub(crate) fn under(path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');
    prefix.is_empty()
        || path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Counts of known findings, by rule and key.
pub type Baseline = BTreeMap<(Rule, String), usize>;

/// Reads a baseline. Unknown rules and malformed lines are errors, so a typo
/// cannot quietly let findings through.
pub fn parse_baseline(text: &str) -> Result<Baseline, String> {
    let mut out = Baseline::new();
    for (n, raw) in text.lines().enumerate() {
        let entry = raw.split('#').next().unwrap_or("").trim();
        if entry.is_empty() {
            continue;
        }
        let words: Vec<&str> = entry.split_whitespace().collect();
        let [name, count, key] = words.as_slice() else {
            return Err(format!(
                "baseline line {}: expected `<rule> <count> <path>`: {raw}",
                n + 1
            ));
        };
        let rule = Rule::parse(name)
            .ok_or_else(|| format!("baseline line {}: no such rule: {raw}", n + 1))?;
        let count = count
            .parse()
            .map_err(|_| format!("baseline line {}: bad count: {raw}", n + 1))?;
        out.insert((rule, (*key).to_string()), count);
    }
    Ok(out)
}

/// Writes a baseline, sorted by path and then rule.
pub fn render_baseline(counts: &Baseline) -> String {
    let mut out = String::from(
        "# Kit style findings not fixed yet, as `<rule> <count> <path>`. Only findings\n\
         # beyond these counts fail. Fix them and lower the counts; never raise one.\n\
         # Rewrite with `isonomic-style-check --write-baseline`.\n",
    );
    let mut rows: Vec<_> = counts.iter().filter(|(_, count)| **count > 0).collect();
    rows.sort_by(|a, b| (&a.0.1, a.0.0).cmp(&(&b.0.1, b.0.0)));
    for ((rule, key), count) in rows {
        out.push_str(&format!("{} {count} {key}\n", rule.name()));
    }
    out
}
