// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Layout sizes every app shares: the window's bars and gaps, sidebars,
//! columns, panes, overlays, rows and small marks.
//!
//! The kit's own parts read them through the theme (`cx.theme().layout`), so
//! an app that needs another width sets it once on the theme and every part
//! follows:
//!
//! ```
//! # use isonomic_ui_component::Theme;
//! # use gpui::{App, px};
//! fn narrower_settings(cx: &mut App) {
//!     Theme::global_mut(cx).layout.settings_sidebar_width = px(236.);
//! }
//! ```
//!
//! [`LayoutTokens::DEFAULT`] holds the values a theme starts with. The kit's
//! older constants, such as `SIDEBAR_DEFAULT_WIDTH`, are read from it, so
//! there is one source for each size.

use gpui::{Pixels, Size, px};

/// Layout sizes shared by apps. Colours, text, corners and spacing steps are
/// elsewhere in the theme; these are the lengths of the window's regions and
/// of the parts that repeat across apps.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct LayoutTokens {
    /// The smallest a main window may be made: half of a 1440 wide screen.
    pub window_min_size: Size<Pixels>,
    /// The bar across the top of a window, which holds its title and
    /// controls.
    pub top_bar_height: Pixels,
    /// The room between a window's edges and its panels, and between two
    /// panels.
    pub panel_gap: Pixels,

    /// An app's sidebar, as it opens.
    pub sidebar_width: Pixels,
    /// The narrowest and widest a person may drag an app's sidebar.
    pub sidebar_min_width: Pixels,
    pub sidebar_max_width: Pixels,
    /// An app's sidebar folded to its icons.
    pub sidebar_collapsed_width: Pixels,
    /// The Settings sidebar, and how narrow and wide it may be dragged.
    pub settings_sidebar_width: Pixels,
    pub settings_sidebar_min_width: Pixels,
    pub settings_sidebar_max_width: Pixels,

    /// The column a conversation, its composer and a home screen keep to.
    pub reading_width: Pixels,
    /// The widest a page of text and controls grows.
    pub content_width: Pixels,
    /// The column a Settings page's header and groups keep to.
    pub settings_column_width: Pixels,
    /// A page of cards, such as projects or a catalog.
    pub wide_width: Pixels,
    /// A dashboard of several columns.
    pub dashboard_width: Pixels,

    /// A pane beside the main column: details, progress, outputs.
    pub side_pane_width: Pixels,
    /// A sheet that slides over the side of a window.
    pub sheet_width: Pixels,

    /// A search or command palette: its width, its distance from the
    /// window's top as a share of the window's height, and the most its list
    /// takes.
    pub palette_width: Pixels,
    pub palette_top_share: f32,
    pub palette_list_height: Pixels,
    /// A menu opened from a row or a title.
    pub menu_width: Pixels,
    /// A dialog that asks one thing, and one that holds a form.
    pub dialog_width: Pixels,
    pub dialog_wide_width: Pixels,

    /// A field or slider at the end of a settings row, and a field renamed
    /// in place.
    pub control_width: Pixels,
    /// A short search field over a list.
    pub search_width: Pixels,
    /// The least width of a bar that shows how far a download or a task is.
    pub progress_min_width: Pixels,

    /// A row of a list or palette with one line, and with a line under its
    /// name.
    pub row_height: Pixels,
    pub tall_row_height: Pixels,
    /// A square icon button in a bar.
    pub bar_button: Pixels,
    /// A status dot, and the box it sits in at a row's start.
    pub status_dot: Pixels,
    pub status_box: Pixels,
}

impl LayoutTokens {
    /// The sizes a theme starts with.
    pub const DEFAULT: Self = Self {
        window_min_size: Size {
            width: px(720.),
            height: px(600.),
        },
        top_bar_height: px(40.),
        panel_gap: px(8.),

        sidebar_width: px(272.),
        sidebar_min_width: px(220.),
        sidebar_max_width: px(380.),
        sidebar_collapsed_width: px(48.),
        settings_sidebar_width: px(272.),
        settings_sidebar_min_width: px(160.),
        settings_sidebar_max_width: px(360.),

        reading_width: px(720.),
        content_width: px(640.),
        settings_column_width: px(696.),
        wide_width: px(960.),
        dashboard_width: px(1080.),

        side_pane_width: px(300.),
        sheet_width: px(640.),

        palette_width: px(640.),
        palette_top_share: 0.14,
        palette_list_height: px(420.),
        menu_width: px(220.),
        dialog_width: px(440.),
        dialog_wide_width: px(560.),

        control_width: px(300.),
        search_width: px(172.),
        progress_min_width: px(80.),

        row_height: px(32.),
        tall_row_height: px(52.),
        bar_button: px(28.),
        status_dot: px(8.),
        status_box: px(20.),
    };

    /// How far down a window of `height` a palette begins.
    pub fn palette_top(&self, height: Pixels) -> Pixels {
        height * self.palette_top_share
    }

    /// The most height a palette's list takes in a window of `height`: its
    /// own height, and never more than six tenths of the window.
    pub fn palette_list_max(&self, height: Pixels) -> Pixels {
        self.palette_list_height.min(height * 0.6)
    }

    /// The narrowest window that holds a sidebar and a reading column, with
    /// the gaps at the window's edges. Narrower, an app folds its sidebar.
    pub fn sidebar_breakpoint(&self) -> Pixels {
        self.sidebar_width + self.reading_width + self.panel_gap * 2.
    }

    /// The narrowest window that also holds a side pane, with the gap beside
    /// it. Narrower, an app closes the pane.
    pub fn side_pane_breakpoint(&self) -> Pixels {
        self.sidebar_breakpoint() + self.side_pane_width + self.panel_gap
    }
}

impl Default for LayoutTokens {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::LayoutTokens;
    use gpui::px;

    #[test]
    fn the_breakpoints_follow_the_sizes() {
        let layout = LayoutTokens::default();
        assert_eq!(layout.sidebar_breakpoint(), px(1008.));
        assert_eq!(layout.side_pane_breakpoint(), px(1316.));
        let mut narrow = layout;
        narrow.sidebar_width = px(236.);
        assert_eq!(narrow.sidebar_breakpoint(), px(972.));
    }

    #[test]
    fn a_palette_sits_a_little_down_and_its_list_fits_a_short_window() {
        let layout = LayoutTokens::default();
        assert_eq!(layout.palette_top(px(900.)), px(126.));
        assert_eq!(layout.palette_list_max(px(900.)), px(420.));
        assert_eq!(layout.palette_list_max(px(500.)), px(300.));
    }
}
