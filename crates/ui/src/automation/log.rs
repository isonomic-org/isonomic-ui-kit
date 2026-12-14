// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `port.jsonl`: every call and its answer, one JSON line each, written as
//! it happens, so a run that stops halfway still shows how far it got.
//!
//! A line holds the sequence number `n`, the wall-clock time `at` in
//! milliseconds since the Unix epoch, the time the call took in `ms`, the
//! request and the answer.

use std::{
    fs::{File, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

pub(crate) struct Log {
    path: PathBuf,
    file: File,
    entries: u64,
}

/// Opens the log for appending, owner-only. A symbolic link in its place is
/// refused, so nobody can point the log at a file of their choosing.
fn open(path: &Path) -> std::io::Result<File> {
    if std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{} is a symbolic link", path.display()),
        ));
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    // A log that existed before keeps its mode unless it is set again.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

impl Log {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        Ok(Self {
            path: path.to_path_buf(),
            file: open(path)?,
            entries: 0,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn entries(&self) -> u64 {
        self.entries
    }

    /// Continues the log in another file.
    pub fn switch(&mut self, path: &Path) -> std::io::Result<()> {
        self.file = open(path)?;
        self.path = path.to_path_buf();
        Ok(())
    }

    /// Appends one call. A write that fails does not fail the call.
    pub fn record(&mut self, request: &Value, answer: &Value, took: Duration) {
        self.entries += 1;
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        let line = json!({
            "n": self.entries,
            "at": at,
            "ms": took.as_secs_f64() * 1000.,
            "request": request,
            "answer": answer,
        });
        let _ = writeln!(self.file, "{line}").and_then(|()| self.file.flush());
    }
}
