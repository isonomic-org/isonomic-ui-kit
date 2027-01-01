// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Layout sizes every app shares: the window's bars and gaps, sidebars,
//! columns, panes, overlays, rows and small marks.
//!
//! Some of the kit's parts read them through the theme (`cx.theme().layout`),
//! so an app that needs another size sets it once and those parts follow.
//! Each field says which parts read it; a field marked "for apps" is a shared
//! size no kit part reads yet. Edit them with [`Theme::update`], which
//! refreshes every window:
//!
//! ```
//! # use isonomic_ui_component::Theme;
//! # use gpui::{App, px};
//! fn narrower_settings(cx: &mut App) {
//!     Theme::update(cx, |theme| theme.layout.settings_sidebar_width = px(236.));
//! }
//! ```
//!
//! Change the top bar's height with [`Theme::set_top_bar_height`], which
//! moves the drawer and notifications that sit under the bar with it.
//!
//! [`LayoutTokens::DEFAULT`] holds the values a theme starts with. The kit's
//! older constants, such as `SIDEBAR_DEFAULT_WIDTH` and `TITLE_BAR_HEIGHT`,
//! are read from it, so there is one source for each default.

use gpui::{Pixels, Size, px};

use super::Theme;

/// Layout sizes shared by apps. Colours, text, corners and spacing steps are
/// elsewhere in the theme; these are the lengths of the window's regions and
/// of the parts that repeat across apps.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct LayoutTokens {
    /// The smallest a main window may be made: half of a 1440 wide screen.
    /// For apps; no kit part reads it yet.
    pub window_min_size: Size<Pixels>,
    /// The bar across the top of a window, which holds its title and
    /// controls. Read by the title bar (its height and its window controls'
    /// width), a dialog (no dismissing above it) and the inspector's header.
    /// The drawer's and notifications' top margins are settings of their
    /// own; [`Theme::set_top_bar_height`] keeps them in step.
    pub top_bar_height: Pixels,
    /// The room between a window's edges and its panels, and between two
    /// panels. For apps; no kit part reads it yet.
    pub panel_gap: Pixels,

    /// An app's sidebar, as it opens. Read by `Sidebar` when it is given no
    /// width.
    pub sidebar_width: Pixels,
    /// The narrowest and widest a person may drag an app's sidebar. Read by
    /// [`LayoutTokens::clamp_sidebar_width`] and `clamp_sidebar_width_in`.
    pub sidebar_min_width: Pixels,
    pub sidebar_max_width: Pixels,
    /// An app's sidebar folded to its icons. Read by `Sidebar`.
    pub sidebar_collapsed_width: Pixels,
    /// The Settings sidebar, and how narrow and wide it may be dragged. Read
    /// by `Settings` unless it is given a width or a range.
    pub settings_sidebar_width: Pixels,
    pub settings_sidebar_min_width: Pixels,
    pub settings_sidebar_max_width: Pixels,

    /// The column a conversation, its composer and a home screen keep to.
    /// For apps; no kit part reads it yet (the chat thread's
    /// `CHAT_COLUMN_WIDTH` is the same default, but fixed).
    pub reading_width: Pixels,
    /// The widest a page of text and controls grows. For apps; no kit part
    /// reads it yet.
    pub content_width: Pixels,
    /// The column a Settings page's header and groups keep to. For apps: pass
    /// it to `Settings::column_width`; Settings is full width unless given
    /// one, and does not read it.
    pub settings_column_width: Pixels,
    /// A page of cards, such as projects or a catalog. For apps; no kit part
    /// reads it yet.
    pub wide_width: Pixels,
    /// A dashboard of several columns. For apps; no kit part reads it yet.
    pub dashboard_width: Pixels,

    /// A pane beside the main column: details, progress, outputs. For apps;
    /// no kit part reads it yet.
    pub side_pane_width: Pixels,
    /// A sheet that slides over the side of a window. For apps; no kit part
    /// reads it yet (a drawer opens at its own 350 unless given a size).
    pub sheet_width: Pixels,

    /// A search or command palette: its width, its distance from the
    /// window's top as a share of the window's height, and the most its list
    /// takes. For apps; no kit part reads them yet (the command palette has
    /// its own sizes).
    pub palette_width: Pixels,
    pub palette_top_share: f32,
    pub palette_list_height: Pixels,
    /// A compact model picker. For apps; a picker with comparison columns
    /// can choose a wider menu.
    pub model_picker_width: Pixels,
    /// A menu opened from a row or a title. For apps; no kit part reads it
    /// yet.
    pub menu_width: Pixels,
    /// A dialog that asks one thing, and one that holds a form. For apps; no
    /// kit part reads them yet (a dialog opens at its own 480 unless given a
    /// width).
    pub dialog_width: Pixels,
    pub dialog_wide_width: Pixels,

    /// A field or slider at the end of a settings row, and a field renamed
    /// in place. For apps; no kit part reads it yet.
    pub control_width: Pixels,
    /// A short search field over a list. For apps; no kit part reads it yet.
    pub search_width: Pixels,
    /// The least width of a bar that shows how far a download or a task is.
    /// Read by the catalog card's download bar (and so the model row).
    pub progress_min_width: Pixels,

    /// A row of a list or palette with one line, and with a line under its
    /// name. For apps; no kit part reads them yet.
    pub row_height: Pixels,
    pub tall_row_height: Pixels,
    /// A square icon button in a bar. For apps; no kit part reads it yet.
    pub bar_button: Pixels,
    /// A status dot, and the box it sits in at a row's start. For apps; no
    /// kit part reads them yet.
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

        palette_width: px(600.),
        palette_top_share: 0.14,
        palette_list_height: px(420.),
        model_picker_width: px(320.),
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

    /// Keep a dragged sidebar width within
    /// [`sidebar_min_width`](Self::sidebar_min_width) and
    /// [`sidebar_max_width`](Self::sidebar_max_width).
    pub fn clamp_sidebar_width(&self, width: Pixels) -> Pixels {
        width.clamp(self.sidebar_min_width, self.sidebar_max_width)
    }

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

    /// Whether a window of `width` has room to keep the sidebar open.
    pub fn fits_sidebar(&self, width: Pixels) -> bool {
        width >= self.sidebar_breakpoint()
    }

    /// The narrowest window that also holds a side pane, with the gap beside
    /// it. Narrower, an app closes the pane.
    pub fn side_pane_breakpoint(&self) -> Pixels {
        self.sidebar_breakpoint() + self.side_pane_width + self.panel_gap
    }

    /// Whether the sidebar, reading column and side pane all fit at `width`.
    pub fn fits_side_pane(&self, width: Pixels) -> bool {
        width >= self.side_pane_breakpoint()
    }
}

impl Theme {
    /// Sets [`LayoutTokens::top_bar_height`] and moves the drawer's and the
    /// notifications' top margins, which sit under the bar, by the same
    /// amount. Call it inside [`Theme::update`]:
    ///
    /// ```
    /// # use isonomic_ui_component::Theme;
    /// # use gpui::{App, px};
    /// fn taller_bar(cx: &mut App) {
    ///     Theme::update(cx, |theme| theme.set_top_bar_height(px(44.)));
    /// }
    /// ```
    pub fn set_top_bar_height(&mut self, height: Pixels) {
        let shift = height - self.layout.top_bar_height;
        self.layout.top_bar_height = height;
        self.drawer.margin_top = self.drawer.margin_top + shift;
        self.notification.margins.top = self.notification.margins.top + shift;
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
    fn panels_fit_at_the_breakpoint_and_follow_the_theme() {
        let mut layout = LayoutTokens::default();
        assert!(!layout.fits_sidebar(px(1007.5)));
        assert!(layout.fits_sidebar(px(1008.)));
        assert!(!layout.fits_side_pane(px(1315.5)));
        assert!(layout.fits_side_pane(px(1316.)));

        layout.sidebar_width = px(240.);
        layout.reading_width = px(640.);
        layout.panel_gap = px(12.);
        layout.side_pane_width = px(320.);
        assert!(!layout.fits_sidebar(px(903.)));
        assert!(layout.fits_sidebar(px(904.)));
        assert!(!layout.fits_side_pane(px(1235.)));
        assert!(layout.fits_side_pane(px(1236.)));
    }

    #[test]
    fn a_dragged_sidebar_keeps_to_the_range() {
        let mut layout = LayoutTokens::default();
        assert_eq!(layout.clamp_sidebar_width(px(100.)), px(220.));
        assert_eq!(layout.clamp_sidebar_width(px(500.)), px(380.));
        layout.sidebar_max_width = px(320.);
        assert_eq!(layout.clamp_sidebar_width(px(500.)), px(320.));
    }

    #[test]
    fn a_taller_top_bar_moves_the_drawer_and_notifications_down() {
        let mut theme = super::Theme::default();
        let drawer = theme.drawer.margin_top;
        let notes = theme.notification.margins.top;
        theme.set_top_bar_height(px(44.));
        assert_eq!(theme.layout.top_bar_height, px(44.));
        assert_eq!(theme.drawer.margin_top, drawer + px(4.));
        assert_eq!(theme.notification.margins.top, notes + px(4.));
    }

    #[test]
    fn a_palette_sits_a_little_down_and_its_list_fits_a_short_window() {
        let layout = LayoutTokens::default();
        assert_eq!(layout.palette_width, px(600.));
        assert_eq!(layout.model_picker_width, px(320.));
        assert_eq!(layout.palette_top(px(900.)), px(126.));
        assert_eq!(layout.palette_list_max(px(900.)), px(420.));
        assert_eq!(layout.palette_list_max(px(500.)), px(300.));
    }
}
