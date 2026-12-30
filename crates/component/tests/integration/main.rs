// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The component crate's integration tests, in one binary.
//!
//! Each file under `tests/` is a binary of its own, linked with GPUI and
//! every component, so these are modules of one.

mod accent_fill_rows;
mod base_compat;
mod controlled_change_callbacks;
mod field_layout;
mod full_window_page;
mod legacy_button_compat;
mod legacy_controls_compat;
mod legacy_language_config_compat;
#[cfg(all(target_os = "linux", not(feature = "gpui-fast")))]
mod linux_labels;
mod picker_layout;
mod sidebar_group_open;
mod table_dump_range;
mod table_fit_column;
mod table_keys;
mod table_selection;
mod theme_compat;
