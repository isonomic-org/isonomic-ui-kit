// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::App;
use std::ops::Deref;
use std::sync::LazyLock;

mod component_traits;
mod element_ext;
pub mod global_state;
mod icon;
mod index_path;
#[cfg(any(feature = "inspector", debug_assertions))]
mod inspector;
mod now_playing;
#[cfg(all(
    any(feature = "audio", all(feature = "video", target_os = "macos")),
    not(target_family = "wasm")
))]
mod output_device;
mod picture;
mod press_tint;
mod root;
mod sizing;
mod styled;
mod time;
mod title_bar;
mod touch_selection;
mod virtual_list;
mod window_border;
mod window_ext;

pub(crate) mod actions {
    pub use isonomic_ui_base::actions::*;
}

pub mod accordion;
pub mod alert;
pub mod app_bar;
pub mod aspect_ratio;
pub mod attachment;
pub mod audio_player;
pub mod avatar;
pub mod badge;
pub mod breadcrumb;
pub mod bubble;
pub mod button;
pub mod card_grid;
pub mod carousel;
pub mod chart;
pub mod checkbox;
pub mod collapsible;
pub mod color_picker;
pub mod color_swatches;
pub mod combobox;
pub mod command;
pub mod content_panel;
pub mod copy_button;
pub mod description_list;
pub mod dialog;
pub mod diff;
pub mod dock;
pub mod drawer;
pub mod empty;
pub mod form;
pub mod formatted_value;
pub mod grid_layout;
pub mod group_box;
pub mod highlighter;
pub mod history;
pub mod hover_card;
pub mod image_compare;
pub mod image_grid;
pub mod image_viewer;
pub mod image_wall;
pub mod inline_edit;
pub mod input;
pub mod key_hint;
pub mod label;
pub mod link;
pub mod list;
pub mod loading_overlay;
pub mod look;
pub mod marker;
pub mod menu;
pub mod message;
pub mod message_scroller;
pub mod meter;
pub mod native_menu;
pub mod notification;
pub mod overlay_caption;
pub mod page_heading;
pub mod pagination;
pub mod plot;
pub mod pointing_popover;
pub mod popover;
pub mod progress;
pub mod qr_code;
pub mod questionnaire;
pub mod radio;
pub mod rating;
pub mod resizable;
pub mod rolling_number;
pub mod scale_bar;
pub mod scroll;
pub mod searchable_list;
pub mod select;
pub mod separator;
pub mod setting;
pub mod shimmer;
pub mod sidebar;
pub mod skeleton;
pub mod slider;
pub mod speech;
pub mod spinner;
pub mod status_bar;
pub mod stepper;
pub mod switch;
pub mod tab;
pub mod table;
pub mod tag;
pub mod text;
pub mod theme;
pub mod timeline;
pub mod toolbar;
pub mod tooltip;
pub mod tour;
pub mod tree;
pub mod typeahead;
pub mod video_player;
pub mod wallet;

pub use crate::Disableable;
pub use element_ext::*;
pub use global_state::GlobalState;
pub use icon::*;
pub use index_path::IndexPath;
pub use input::{Rope, RopeExt, RopeLines};
#[cfg(any(feature = "inspector", debug_assertions))]
pub use inspector::*;
pub use isonomic_ui_base::Root;
pub use isonomic_ui_base::animation;
pub use isonomic_ui_base::{
    AxisExt, Edges, FocusTrapElement, InteractiveElementExt, LengthExt, Measure, OngoingScrollExt,
    Placement, Side, measure, measure_if,
};
pub use isonomic_ui_macros::icon_named;
pub use look::TextRole;
pub use press_tint::{PressTintExt, press_fills};
pub use resizable::{
    ResizablePanel, ResizablePanelEvent, ResizablePanelGroup, ResizableState, h_resizable,
    resizable_panel, resize_handle, resize_handle_appearance, v_resizable,
};
pub use styled::*;
pub use theme::*;
pub use time::{calendar, date_field, date_picker, time_field, time_picker};
pub use title_bar::*;
pub use virtual_list::{VirtualList, VirtualListScrollHandle, h_virtual_list, v_virtual_list};
pub use window_border::{WindowBorder, window_border, window_corner_radii, window_paddings};
pub use window_ext::WindowExt;

rust_i18n::i18n!("locales", fallback = "en");

/// Initialize the components.
///
/// You must initialize the components at your application's entry point.
pub fn init(cx: &mut App) {
    theme::init(cx);
    global_state::init(cx);
    #[cfg(any(feature = "inspector", debug_assertions))]
    inspector::init(cx);
    root::init(cx);
    audio_player::init(cx);
    video_player::init(cx);
    isonomic_ui_base::init(cx);
    input::init(cx);
    diff::init(cx);
    date_picker::init(cx);
    time_picker::init(cx);
    dock::init(cx);
    drawer::init(cx);
    list::init(cx);
    command::init(cx);
    carousel::init(cx);
    image_viewer::init(cx);
    image_wall::init(cx);
    notification::init(cx);
    popover::init(cx);
    questionnaire::init(cx);
    menu::init(cx);
    table::init(cx);
    tooltip::init(cx);
}

#[inline]
pub fn locale() -> impl Deref<Target = str> {
    rust_i18n::locale()
}

#[inline]
pub fn set_locale(locale: &str) {
    rust_i18n::set_locale(locale)
}

/// Whether measurement logging is enabled, read once per process.
///
/// Measurement is a startup debug flag, and the table queries it for every
/// rendered cell, so cache it instead of reading the environment each call.
#[inline]
pub(crate) fn measure_enable() -> bool {
    static MEASURE_ENABLED: LazyLock<bool> = LazyLock::new(isonomic_ui_base::measurement_enabled);
    *MEASURE_ENABLED
}

/// Draws a frame that re-renders every view. GPUI Fast replays retained
/// subtrees when nothing was invalidated, so a bare `window.draw` in a test
/// would skip `render`/`paint` and any side-channel recording they do.
#[cfg(test)]
pub(crate) fn test_redraw(window: &mut gpui::Window, cx: &mut gpui::App) {
    window.refresh();
    window.draw(cx).clear(cx);
}
