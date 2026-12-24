// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A large picture with zoom, for looking closely at one picture or paging
//! through several.

mod bar;
mod geometry;
mod state;
mod view;

#[cfg(test)]
mod tests;

pub use state::{ImageViewerEvent, ImageViewerState, ViewerImage};
pub use view::ImageViewer;

use gpui::{App, KeyBinding, actions};

use crate::actions::{
    SelectDown, SelectFirst, SelectLast, SelectLeft, SelectPageDown, SelectPageUp, SelectRight,
    SelectUp,
};

actions!(image_viewer, [ZoomIn, ZoomOut, ZoomToFit, ActualSize]);

const CONTEXT: &str = "ImageViewer";

pub(crate) fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("+", ZoomIn, context),
        KeyBinding::new("=", ZoomIn, context),
        KeyBinding::new("-", ZoomOut, context),
        KeyBinding::new("0", ZoomToFit, context),
        KeyBinding::new("1", ActualSize, context),
        KeyBinding::new("left", SelectLeft, context),
        KeyBinding::new("right", SelectRight, context),
        KeyBinding::new("up", SelectUp, context),
        KeyBinding::new("down", SelectDown, context),
        KeyBinding::new("pageup", SelectPageUp, context),
        KeyBinding::new("pagedown", SelectPageDown, context),
        KeyBinding::new("home", SelectFirst, context),
        KeyBinding::new("end", SelectLast, context),
    ]);

    // The zoom shortcuts every app has.
    let [zoom_in, plus, zoom_out, fit, actual] = if cx.platform_info().is_mac() {
        ["cmd-=", "cmd-+", "cmd--", "cmd-0", "cmd-1"]
    } else {
        ["ctrl-=", "ctrl-+", "ctrl--", "ctrl-0", "ctrl-1"]
    };
    cx.bind_keys([
        KeyBinding::new(zoom_in, ZoomIn, context),
        KeyBinding::new(plus, ZoomIn, context),
        KeyBinding::new(zoom_out, ZoomOut, context),
        KeyBinding::new(fit, ZoomToFit, context),
        KeyBinding::new(actual, ActualSize, context),
    ]);
}
