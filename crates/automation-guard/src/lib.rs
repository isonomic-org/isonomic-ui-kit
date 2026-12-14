// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The build guard of `isonomic-ui`'s `automation` feature.
//!
//! The automation port drives an application from outside its process, so it
//! must never ship. `isonomic-ui` makes this crate a required dependency of
//! the feature, and this crate refuses to compile without debug assertions.
//! Cargo's `release` profile turns debug assertions off, so a release build
//! with the port turned on stops here with the error below, whichever crate
//! asked for the feature.
//!
//! A check build that wants the port uses a profile with debug assertions
//! on, for example:
//!
//! ```toml
//! [profile.check]
//! inherits = "release"
//! debug-assertions = true
//! ```
//!
//! `crates/ui/tests/automation_release.rs` compiles this file both ways and
//! fails if the release build does not stop.

#![no_std]

#[cfg(not(debug_assertions))]
compile_error!(
    "isonomic-ui's `automation` feature is on in a build without debug assertions. \
     The automation port never compiles into a release build: turn the feature off, \
     or build a check build with a profile that keeps debug assertions on."
);

/// True in every build this crate compiles in: debug assertions are on.
pub const DEBUG_ASSERTIONS: bool = cfg!(debug_assertions);
