// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! This repository holds the library, its tests and the documents a user of
//! the library needs, and nothing else.
//!
//! The check reads the files git tracks. `docs/` may hold only the documents
//! listed in [`DOCS`], and the component documents the gallery shows, one
//! Markdown file per panel directly in [`COMPONENT_DOCS`]: a new document is
//! added there on purpose. The folders
//! in [`INPUT_FOLDERS`] and the files in [`INPUT_FILES`] are optional inputs
//! of the QA tools (see `qa/README.md`) and are never tracked. `qa/ci/` holds
//! the scripts the workflows run and the files in [`CI_DATA`], and no compiled
//! Python file is tracked anywhere.
//!
//! The documents at the root may only point at documents that are listed, so
//! a rule or a readme never sends a reader to a file the check forbids.

use std::{fs, path::Path, process::Command};

/// The documents `docs/` holds.
const DOCS: &[&str] = &[
    "docs/brand.md",
    "docs/design-language.md",
    "docs/style-check.md",
];

/// The folder of the component documents the gallery builds in.
const COMPONENT_DOCS: &str = "docs/components";

/// A component document: a Markdown file directly in [`COMPONENT_DOCS`].
fn is_component_doc(path: &str) -> bool {
    path.strip_prefix(COMPONENT_DOCS)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|name| !name.contains('/') && name.ends_with(".md") && name.len() > 3)
}

/// Folders of optional QA inputs: no file in them is tracked.
const INPUT_FOLDERS: &[&str] = &["qa/review", "qa/parity/specs"];

/// Single optional QA input files that are not tracked.
const INPUT_FILES: &[&str] = &["qa/parity/references.yaml"];

/// The files of `qa/ci/` that are not scripts.
const CI_DATA: &[&str] = &["qa/ci/machines.json"];

/// Python's compiled files: written when a script runs, never a source.
fn is_compiled_python(path: &str) -> bool {
    path.split('/').any(|part| part == "__pycache__")
        || path.ends_with(".pyc")
        || path.ends_with(".pyo")
}

/// A file of `qa/ci/` that is neither a script nor listed in [`CI_DATA`].
fn is_stray_ci_file(path: &str) -> bool {
    let script = path.ends_with(".py") || path.ends_with(".sh");
    path.starts_with("qa/ci/") && !script && !CI_DATA.contains(&path)
}

fn is_untracked_kind(path: &str) -> bool {
    let in_folder = INPUT_FOLDERS
        .iter()
        .any(|folder| path.starts_with(&format!("{folder}/")));
    let stray_doc = path.starts_with("docs/") && !DOCS.contains(&path) && !is_component_doc(path);
    in_folder
        || stray_doc
        || INPUT_FILES.contains(&path)
        || is_compiled_python(path)
        || is_stray_ci_file(path)
}

/// Every `docs/...` path a text names, in order.
fn docs_named(text: &str) -> Vec<&str> {
    let is_path = |ch: char| ch.is_ascii_alphanumeric() || "/._-".contains(ch);
    text.match_indices("docs/")
        .filter(|(at, _)| !text[..*at].ends_with(is_path))
        .map(|(at, _)| {
            let rest = &text[at..];
            let end = rest.find(|ch| !is_path(ch)).unwrap_or(rest.len());
            rest[..end].trim_end_matches('.')
        })
        .filter(|path| *path != "docs/")
        .collect()
}

#[test]
fn no_unlisted_document_or_qa_input_is_tracked() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let listed = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["ls-files", "--", ".", ":!vendor"])
        .output();
    // Outside a git checkout (a source archive) there is nothing to read.
    let Ok(listed) = listed else { return };
    if !listed.status.success() {
        return;
    }
    let files = String::from_utf8_lossy(&listed.stdout);
    let found: Vec<&str> = files
        .lines()
        .filter(|path| is_untracked_kind(path))
        .collect();
    assert!(
        found.is_empty(),
        "these files may not be tracked:\n{}",
        found.join("\n")
    );
}

#[test]
fn every_listed_file_exists() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for doc in DOCS.iter().chain(CI_DATA) {
        assert!(root.join(doc).is_file(), "{doc} is listed but missing");
    }
}

#[test]
fn the_root_documents_name_only_listed_documents() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut read = 0;
    for entry in fs::read_dir(&root).expect("the repository root") {
        let path = entry.expect("a root entry").path();
        if path.extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let text = fs::read_to_string(&path).expect("a readable document");
        read += 1;
        for doc in docs_named(&text) {
            assert!(
                DOCS.contains(&doc)
                    || is_component_doc(doc)
                    || doc.trim_end_matches('/') == COMPONENT_DOCS,
                "{name} names {doc}, which docs/ may not hold: list it in DOCS or drop the mention"
            );
        }
    }
    assert!(read > 0, "the root has its readme");
}

#[test]
fn documents_are_found_in_a_text() {
    assert_eq!(
        docs_named("See [the design](docs/design-language.md) and `docs/guide.md`."),
        ["docs/design-language.md", "docs/guide.md"]
    );
    assert_eq!(
        docs_named("read docs/sample.md, or docs/review/notes.md."),
        ["docs/sample.md", "docs/review/notes.md"]
    );
    // Part of a longer path, or the folder alone, is not a document here.
    assert!(docs_named("crates/gallery/docs/x.md and vendor-docs/y.md").is_empty());
    assert!(docs_named("everything under docs/ is listed").is_empty());
}

#[test]
fn the_rule_tells_what_may_be_tracked() {
    for path in [
        "docs/review/notes.md",
        "docs/catalog.md",
        "docs/guide.md",
        "docs/sample.md",
        "docs/components/nested/button.md",
        "docs/components/button.txt",
        "docs/components/.md",
        "qa/review/notes.yaml",
        "qa/review/issues.json",
        "qa/parity/specs/card.yaml",
        "qa/parity/references.yaml",
        "qa/ci/README.md",
        "qa/ci/notes/setup.md",
        "qa/ci/policy.json",
        "qa/report/__pycache__/status.cpython-312.pyc",
        "qa/runner/driver/__pycache__/x",
        "script/tool.pyc",
    ] {
        assert!(is_untracked_kind(path), "{path} should not be tracked");
    }
    for path in [
        "docs/brand.md",
        "docs/design-language.md",
        "docs/components/accordion.md",
        "docs/components/otp-input.md",
        "docs/components/stepper.md",
        "crates/component/src/diff/review_tests.rs",
        "crates/component/src/review/mod.rs",
        "crates/gallery/src/stories/duplicates/sets.rs",
        "qa/parity/parity.py",
        "qa/report/review.py",
        "qa/ci/machines.json",
        "qa/ci/run.sh",
        "qa/ci/test_runners.py",
        "qa/README.md",
        "README.md",
    ] {
        assert!(!is_untracked_kind(path), "{path} should be tracked");
    }
}
