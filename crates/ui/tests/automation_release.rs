// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The automation port never compiles into a release build.
//!
//! The proof has two halves. The guard crate, which the `automation`
//! feature requires, is compiled here both ways: with debug assertions it
//! builds, and without them, as Cargo's `release` profile builds, it stops
//! with its error. And the manifests are read: the feature pulls the guard
//! in, is not a default, and nothing in the workspace turns it on outside
//! its tests.

use std::{path::Path, process::Command};

fn crates() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

/// The compiler next to the Cargo that runs this test, so both come from
/// the same toolchain.
fn rustc() -> Command {
    let cargo = std::env::var_os("CARGO").map(std::path::PathBuf::from);
    let sibling = cargo
        .as_deref()
        .map(|cargo| cargo.with_file_name(format!("rustc{}", std::env::consts::EXE_SUFFIX)))
        .filter(|rustc| rustc.exists());
    Command::new(sibling.unwrap_or_else(|| "rustc".into()))
}

fn compile_guard(debug_assertions: bool) -> std::process::Output {
    let out = std::env::temp_dir().join(format!(
        "iu-guard-{}-{debug_assertions}",
        std::process::id()
    ));
    std::fs::create_dir_all(&out).expect("a scratch folder");
    let output = rustc()
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .args(["--crate-name", "isonomic_ui_automation_guard"])
        .arg("-C")
        .arg(format!(
            "debug-assertions={}",
            if debug_assertions { "on" } else { "off" }
        ))
        .arg("--out-dir")
        .arg(&out)
        .arg(crates().join("automation-guard/src/lib.rs"))
        .output()
        .expect("rustc runs");
    let _ = std::fs::remove_dir_all(&out);
    output
}

#[test]
fn the_guard_stops_a_build_without_debug_assertions() {
    let check = compile_guard(true);
    assert!(
        check.status.success(),
        "the guard must build with debug assertions:\n{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let release = compile_guard(false);
    let stderr = String::from_utf8_lossy(&release.stderr);
    assert!(
        !release.status.success(),
        "a build without debug assertions must stop"
    );
    assert!(
        stderr.contains("never compiles into a release build"),
        "the build stops with the guard's own error, not another one:\n{stderr}"
    );
}

/// The lines of a manifest's `[features]` table.
fn features(manifest: &str) -> Vec<&str> {
    manifest
        .lines()
        .skip_while(|line| line.trim() != "[features]")
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .collect()
}

#[test]
fn only_tests_and_check_builds_turn_the_port_on() {
    let ui = std::fs::read_to_string(crates().join("ui/Cargo.toml")).expect("the manifest");
    let features = features(&ui);
    let automation = features
        .iter()
        .find(|line| line.starts_with("automation ="))
        .expect("isonomic-ui has an `automation` feature");
    assert!(
        automation.contains("\"dep:isonomic-ui-automation-guard\""),
        "the feature requires the guard: {automation}"
    );
    let default = features
        .iter()
        .find(|line| line.starts_with("default ="))
        .expect("a default feature list");
    assert!(
        !default.contains("automation"),
        "the port is never on by default"
    );
    for (name, list) in features.iter().filter_map(|line| line.split_once('=')) {
        if name.trim() != "automation" {
            assert!(
                !list.contains("\"automation\""),
                "feature {} must not turn the port on",
                name.trim()
            );
        }
    }

    // No manifest of the workspace or the QA apps turns the port on
    // outside its tests, except an opt-in feature that is not the default.
    for manifest in manifests() {
        let text = std::fs::read_to_string(&manifest).expect("a manifest");
        let mut section = String::new();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                section = line.to_string();
                continue;
            }
            let problem = if section == "[features]" {
                let (name, list) = line.split_once('=').unwrap_or((line, ""));
                let forwards = list.contains("isonomic-ui/automation")
                    || list.contains("isonomic-ui?/automation");
                (name.trim() == "default" && (forwards || list.contains("\"automation\"")))
                    .then(|| "turns the port on by default".to_string())
            } else if section.contains("dependencies") && !section.contains("dev-dependencies") {
                let table = section.trim_end_matches(']').ends_with(".isonomic-ui");
                let inline = line.starts_with("isonomic-ui ") || line.starts_with("isonomic-ui=");
                let features = line.starts_with("features");
                ((inline || (table && features)) && line.contains("\"automation\""))
                    .then(|| format!("turns the port on in {section}"))
            } else {
                None
            };
            if let Some(problem) = problem {
                panic!("{} {problem}: {line}", manifest.display());
            }
        }
    }
}

/// Every manifest under `crates/` and `qa/`, and the workspace root.
fn manifests() -> Vec<std::path::PathBuf> {
    let root = crates().join("..");
    let mut found = vec![root.join("Cargo.toml")];
    for folder in ["crates", "qa"] {
        let Ok(entries) = std::fs::read_dir(root.join(folder)) else {
            continue;
        };
        for entry in entries {
            let manifest = entry.expect("an entry").path().join("Cargo.toml");
            if manifest.is_file() {
                found.push(manifest);
            }
        }
    }
    found.push(root.join("qa/Cargo.toml"));
    found.retain(|path| path.is_file());
    found.sort();
    found.dedup();
    assert!(found.len() > 3, "found the workspace manifests");
    found
}
