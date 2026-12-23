// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The native side of an overlay's window.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::*;

#[cfg(not(target_os = "macos"))]
mod other;
#[cfg(not(target_os = "macos"))]
pub(crate) use other::*;

use isonomic_ui::{Pixels, Point};

/// Where the pointer is, read from the system.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pointer {
    /// In the overlay's window, from its top left.
    pub(crate) position: Point<Pixels>,
    /// Whether a button is held.
    pub(crate) pressed: bool,
}
