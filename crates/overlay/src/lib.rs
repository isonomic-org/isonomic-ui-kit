// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Panels that float over other applications.
//!
//! An [`Overlay`] is a small transparent window that sits above every other
//! application, on every Space and over full-screen windows, and never takes
//! the keyboard: the field someone is typing in keeps its caret while the
//! panel is shown, hovered and clicked. What it draws goes in one or more
//! [`OverlaySurface`]s. Only those take the pointer; a click anywhere else in
//! the window lands on whatever is behind it.
//!
//! ```no_run
//! use isonomic_ui::{App, IntoElement, ParentElement, Styled, px, size};
//! use isonomic_ui_overlay::{Overlay, OverlaySurface};
//!
//! fn show_status(cx: &mut App) -> anyhow::Result<Overlay> {
//!     let overlay = Overlay::new(size(px(240.), px(48.)), |_, _| {
//!         OverlaySurface::new().px_3().py_2().child("Saving").into_any_element()
//!     });
//!     overlay.show(cx)?;
//!     Ok(overlay)
//! }
//! ```
//!
//! Every [`Overlay::show`] opens a new window, and a shown overlay moves to a
//! new window when the active Space or the screens change. A window kept
//! from an earlier show can be missing from the Space the person is on.
//!
//! The guarantees above are made with the native window on macOS. On other
//! systems the overlay is a plain pop-up window: it opens without focus, but
//! its transparent parts take clicks, and it appears in screen sharing.

mod native;
mod overlay;
mod placement;
mod surface;

pub use overlay::Overlay;
pub use placement::OverlayPosition;
pub use surface::{OverlaySurface, overlay_control};
