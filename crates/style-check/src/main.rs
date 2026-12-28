// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `isonomic-style-check`: the kit's style check from the command line.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use isonomic_ui_style_check::{
    BASELINE_FILE, Baseline, CONFIG_FILE, Config, Report, Rule, check, parse_baseline,
    render_baseline,
};

const USAGE: &str = "\
isonomic-style-check [ROOT] [options]

Reads every Rust source under ROOT (default: the current directory) and
reports what the kit has a role or a token for. Fails on findings that the
allow file does not cover and the baseline does not hold.

  --config FILE      the allow file (default: ROOT/kit-style.txt, if there)
  --baseline FILE    the baseline (default: ROOT/kit-style-baseline.txt, if there)
  --no-baseline      report every finding
  --write-baseline   write today's findings to the baseline and pass
  --strict           also fail when the baseline holds more than is found
  --enable RULE,..   turn on rules that are off by default (fixed-size)
  --only RULE,..     run only these rules
  --format FORMAT    text (default) or github (annotations for a workflow)
  --counts           print findings by crate and rule, and pass
  --rules            list the rules
";

struct Args {
    root: PathBuf,
    config: Option<PathBuf>,
    baseline: Option<PathBuf>,
    no_baseline: bool,
    write_baseline: bool,
    strict: bool,
    enable: Vec<Rule>,
    only: Vec<Rule>,
    github: bool,
    counts: bool,
}

fn rules(list: &str) -> Result<Vec<Rule>, String> {
    list.split(',')
        .filter(|name| !name.is_empty())
        .map(|name| Rule::parse(name).ok_or_else(|| format!("no such rule: {name}")))
        .collect()
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut args = Args {
        root: PathBuf::from("."),
        config: None,
        baseline: None,
        no_baseline: false,
        write_baseline: false,
        strict: false,
        enable: Vec::new(),
        only: Vec::new(),
        github: false,
        counts: false,
    };
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        let mut value = |name: &str| iter.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(None);
            }
            "--rules" => {
                for rule in Rule::ALL {
                    println!("{:<16} {}", rule.name(), rule.about());
                }
                return Ok(None);
            }
            "--config" => args.config = Some(value("--config")?.into()),
            "--baseline" => args.baseline = Some(value("--baseline")?.into()),
            "--no-baseline" => args.no_baseline = true,
            "--write-baseline" => args.write_baseline = true,
            "--strict" => args.strict = true,
            "--enable" => args.enable.extend(rules(&value("--enable")?)?),
            "--only" => args.only.extend(rules(&value("--only")?)?),
            "--format" => match value("--format")?.as_str() {
                "text" => args.github = false,
                "github" => args.github = true,
                other => return Err(format!("unknown format: {other}")),
            },
            "--counts" => args.counts = true,
            other if other.starts_with('-') => return Err(format!("unknown option: {other}")),
            other => args.root = other.into(),
        }
    }
    Ok(Some(args))
}

/// The file at `given`, or `default` under the root when it exists.
fn read(given: Option<&Path>, default: PathBuf) -> Result<(PathBuf, String), String> {
    match given {
        Some(path) => fs::read_to_string(path)
            .map(|text| (path.to_path_buf(), text))
            .map_err(|e| format!("{}: {e}", path.display())),
        None => Ok((
            default.clone(),
            fs::read_to_string(&default).unwrap_or_default(),
        )),
    }
}

/// Findings by crate (`crates/<name>`, or the first directory) and rule.
fn counts(report: &Report) -> String {
    let mut table: BTreeMap<String, BTreeMap<Rule, usize>> = BTreeMap::new();
    for f in &report.findings {
        let parts: Vec<&str> = f.path.split('/').collect();
        let group = match parts.as_slice() {
            ["crates" | "bin", name, _, ..] => format!("{}/{name}", parts[0]),
            [dir, _, ..] => (*dir).to_string(),
            _ => ".".to_string(),
        };
        *table.entry(group).or_default().entry(f.rule).or_default() += 1;
    }
    let mut out = String::new();
    for (group, rules) in &table {
        let total: usize = rules.values().sum();
        let detail: Vec<String> = rules
            .iter()
            .map(|(rule, n)| format!("{} {n}", rule.name()))
            .collect();
        out.push_str(&format!("{group}: {total} ({})\n", detail.join(", ")));
    }
    out.push_str(&format!(
        "total: {} finding(s), {} allowed\n",
        report.findings.len(),
        report.allowed
    ));
    out
}

fn run(args: Args) -> Result<bool, String> {
    let (_, text) = read(args.config.as_deref(), args.root.join(CONFIG_FILE))?;
    let mut config = Config::parse(&text)?;
    config.enable.extend(args.enable.iter().copied());
    if !args.only.is_empty() {
        for rule in Rule::ALL {
            if !args.only.contains(&rule) {
                config.disable.push((rule, "--only".into()));
            } else {
                config.enable.push(rule);
            }
        }
    }
    let (baseline_path, text) = read(args.baseline.as_deref(), args.root.join(BASELINE_FILE))?;
    let baseline = if args.no_baseline || args.write_baseline {
        Baseline::new()
    } else {
        parse_baseline(&text)?
    };
    let report = check(&args.root, &config, &baseline)
        .map_err(|e| format!("reading {}: {e}", args.root.display()))?;
    if args.counts {
        print!("{}", counts(&report));
        return Ok(true);
    }
    if args.write_baseline {
        fs::write(&baseline_path, render_baseline(&report.counts()))
            .map_err(|e| format!("{}: {e}", baseline_path.display()))?;
        println!(
            "wrote {} ({} finding(s))",
            baseline_path.display(),
            report.findings.len()
        );
        return Ok(true);
    }
    if args.github {
        for excess in &report.excess {
            for f in &excess.findings {
                println!(
                    "::error file={},line={},title=kit style: {}::{}",
                    f.path,
                    f.line,
                    f.rule.name(),
                    f.hint.replace('\n', " ")
                );
            }
        }
    }
    print!("{}", report.render(args.strict));
    Ok(report.passes(args.strict))
}

fn main() -> ExitCode {
    match parse_args() {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some(args)) => match run(args) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(1),
            Err(e) => {
                eprintln!("isonomic-style-check: {e}");
                ExitCode::from(2)
            }
        },
        Err(e) => {
            eprintln!("isonomic-style-check: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
