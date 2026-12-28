// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The kit runs its own style check, with the allow file and baseline at the
//! repository's root, as an app does. A new fixed colour, raw text size or
//! weight, or fixed corner in a kit part fails here.
//! `cargo run -p isonomic-ui-style-check -- --write-baseline` rewrites the
//! baseline once counts go down; never to let a new finding in.

#[test]
fn the_kit_passes_its_own_style_check() {
    isonomic_ui_style_check::assert_clean(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
}
