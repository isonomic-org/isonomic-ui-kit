// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Systems without a native panel: the overlay stays the pop-up window it was
//! opened as.

use isonomic_ui::{DisplayId, Window};

use super::Pointer;

/// Whether the window stays hidden until [`Panel::show`].
pub(crate) const SHOWS_LATER: bool = false;

/// The screen the pointer is on.
pub(crate) fn pointer_display() -> Option<DisplayId> {
    None
}

/// Counts the changes of the active Space and of the screens.
pub(crate) fn desktop_changes() -> u64 {
    0
}

pub(crate) struct Panel;

impl Panel {
    pub(crate) fn new(_: &Window, _in_screen_sharing: bool) -> anyhow::Result<Self> {
        Ok(Self)
    }

    pub(crate) fn show(&self) {}

    pub(crate) fn pointer(&self) -> Option<Pointer> {
        None
    }

    pub(crate) fn take_pointer(&self, _: bool) {}

    pub(crate) fn set_hand_cursor(&self, _: bool) {}
}
