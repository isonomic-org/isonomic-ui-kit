// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Systems without a native panel: the overlay stays the pop-up window it was
//! opened as. In this crate's own tests the pointer, the cursor and the Space
//! are played by [`script`].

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
    #[cfg(test)]
    return script::CHANGES.get();
    #[cfg(not(test))]
    0
}

pub(crate) struct Panel;

impl Panel {
    pub(crate) fn new(_: &Window, _in_screen_sharing: bool) -> anyhow::Result<Self> {
        #[cfg(test)]
        anyhow::ensure!(!script::FAILS.get(), "told to fail");
        Ok(Self)
    }

    pub(crate) fn show(&self) {}

    pub(crate) fn pointer(&self) -> Option<Pointer> {
        #[cfg(test)]
        return script::POINTER.get();
        #[cfg(not(test))]
        None
    }

    pub(crate) fn take_pointer(&self, _: bool) {}

    pub(crate) fn set_hand_cursor(&self, _hand: bool) {
        #[cfg(test)]
        script::HAND.set(_hand);
    }
}

/// What a test makes the system say, on its own thread.
#[cfg(test)]
pub(crate) mod script {
    use std::cell::Cell;

    use super::Pointer;

    thread_local! {
        pub(crate) static POINTER: Cell<Option<Pointer>> = const { Cell::new(None) };
        pub(crate) static CHANGES: Cell<u64> = const { Cell::new(0) };
        pub(crate) static FAILS: Cell<bool> = const { Cell::new(false) };
        /// The cursor asked for last.
        pub(crate) static HAND: Cell<bool> = const { Cell::new(false) };
    }
}
