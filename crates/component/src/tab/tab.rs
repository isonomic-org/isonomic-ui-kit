// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{rc::Rc, time::Duration};

use crate::ThemeStyled as _;
use crate::animation::{Lerp, ease_in_out_cubic};
use crate::{
    ActiveTheme, Icon, IconName, Selectable, Sizable, Size, StyledExt, TextRole as _, h_flex,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Background, ClickEvent, Edges, ElementId,
    FillOptions, Hsla, InteractiveElement, IntoElement, ParentElement, PathBuilder, PathStyle,
    Pixels, Point, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, canvas,
    div, point, px, relative,
};
use isonomic_ui_base::LogicalStyledExt as _;

/// The largest count a tab shows in full; larger counts read "99+".
pub const TAB_COUNT_MAX: usize = 99;

/// The text a tab's count pill shows.
pub fn format_tab_count(count: usize) -> String {
    if count > TAB_COUNT_MAX {
        format!("{TAB_COUNT_MAX}+")
    } else {
        count.to_string()
    }
}

/// What a screen reader says for a tab with a count: the label, then the
/// full number in words a listener can follow ("Inbox, 120 items").
pub fn tab_spoken_label(label: &str, count: usize) -> String {
    match count {
        0 => format!("{label}, no items"),
        1 => format!("{label}, 1 item"),
        n => format!("{label}, {n} items"),
    }
}

/// A switcher's inset surrounds the whole row. Each tab and the sliding
/// indicator fill the same height inside it.
#[derive(Clone, Copy)]
pub(super) struct SwitcherTray {
    pub(super) inset: Pixels,
    pub(super) height: Pixels,
    pub(super) padding_x: Pixels,
}

/// Room between two window tabs, see [`super::TabBar::window`].
pub(super) const WINDOW_TAB_GAP: Pixels = px(2.);
/// Corner radius of a window tab.
pub(super) const WINDOW_TAB_RADIUS: Pixels = px(8.);

/// Room between two [`TabVariant::Folder`] tabs, holding their separator.
pub(super) const FOLDER_TAB_GAP: Pixels = px(4.);

/// How far a disabled segmented control fades, like a disabled button.
pub(super) const DISABLED_SEGMENT_OPACITY: f32 = 0.4;

/// Geometry of [`TabVariant::Folder`].
#[derive(Clone, Copy)]
pub(super) struct FolderTabMetrics {
    /// Bar space above the tabs. The content sits this much above the tab's
    /// center so that it centers on the whole bar.
    pub(super) top_padding: Pixels,
    /// Radius of the top corners and of the curves joining the selected tab
    /// to the content below.
    pub(super) radius: Pixels,
    pub(super) padding_x: Pixels,
    pub(super) separator_height: Pixels,
}

/// Tab variants.
#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash)]
pub enum TabVariant {
    #[default]
    Tab,
    Outline,
    Pill,
    Segmented,
    Underline,
    /// Tabs shaped like a folder's index tabs, as in a web browser: the
    /// selected tab rises from the bar with rounded top corners and curves out
    /// into the content below it.
    Folder,
}

/// The selected [`TabVariant::Folder`] tab: rounded on top and curving out at
/// the bottom into the content below, traced after Chrome's tab path.
fn folder_tab_shape(metrics: FolderTabMetrics, bg: Background) -> impl IntoElement {
    let curve = metrics.radius;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (top, bottom) = (bounds.top(), bounds.bottom());
            let (left, right) = (bounds.left(), bounds.right());
            let (tab_left, tab_right) = (left + curve, right - curve);
            // Like Chrome, keep at least a third of the top flat on narrow tabs.
            let radius = ((bounds.size.width - curve * 2.) / 3.).clamp(px(0.), curve);

            let mut path =
                PathBuilder::fill().with_style(PathStyle::Fill(FillOptions::tolerance(0.02)));
            path.move_to(point(left, bottom));
            quarter_circle_to(
                &mut path,
                point(left, bottom),
                point(tab_left, bottom),
                point(tab_left, bottom - curve),
            );
            path.line_to(point(tab_left, top + radius));
            quarter_circle_to(
                &mut path,
                point(tab_left, top + radius),
                point(tab_left, top),
                point(tab_left + radius, top),
            );
            path.line_to(point(tab_right - radius, top));
            quarter_circle_to(
                &mut path,
                point(tab_right - radius, top),
                point(tab_right, top),
                point(tab_right, top + radius),
            );
            path.line_to(point(tab_right, bottom - curve));
            quarter_circle_to(
                &mut path,
                point(tab_right, bottom - curve),
                point(tab_right, bottom),
                point(right, bottom),
            );
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, bg);
            }
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .left(-curve)
    .right(-curve)
}

/// Adds a quarter circle from `from` to `to`, whose tangents meet at `corner`.
fn quarter_circle_to(
    path: &mut PathBuilder,
    from: Point<Pixels>,
    corner: Point<Pixels>,
    to: Point<Pixels>,
) {
    // Control point distance that makes a cubic Bézier a quarter circle.
    const K: f32 = 0.552_284_8;
    path.cubic_bezier_to(to, from + (corner - from) * K, to + (corner - to) * K);
}

#[allow(dead_code)]
struct TabStyle {
    borders: Edges<Pixels>,
    border_color: Hsla,
    bg: Background,
    fg: Hsla,
    shadow: bool,
    inner_bg: Background,
}

/// A Tab element for the [`super::TabBar`].
#[derive(IntoElement)]
pub struct Tab {
    ix: usize,
    /// The element id set with [`Tab::id`]; the tab's position otherwise.
    id: Option<ElementId>,
    base: isonomic_ui_base::Tab,
    active_style: Option<gpui::StyleRefinement>,
    hover_style: Option<gpui::StyleRefinement>,
    pub(super) label: Option<SharedString>,
    pub(super) aria_label: Option<SharedString>,
    pub(super) icon: Option<Icon>,
    prefix: Option<AnyElement>,
    pub(super) tab_bar_prefix: Option<bool>,
    pub(super) suffix: Option<AnyElement>,
    /// A count shown after the label, such as unread items.
    count: Option<usize>,
    children: Vec<AnyElement>,
    variant: TabVariant,
    size: Size,
    pub(super) disabled: bool,
    pub(super) selected: bool,
    pub(super) indicator_active: bool,
    pub(super) indicator_ready: bool,
    /// Set by an outlined segmented or a filled outline [`super::TabBar`]: the selected tab is
    /// filled grey instead of lifted white.
    pub(super) outlined: bool,
    /// Set by a window [`super::TabBar`]: the tab fills its height, with
    /// no track around it.
    pub(super) window: bool,
    pub(super) switcher_tray: Option<SwitcherTray>,
    /// Set by a [`super::TabBar`] with `on_close`: the close button follows
    /// the label.
    pub(super) closable: bool,
    /// Animation epoch of the [`super::TabBar`] indicator; increments on every
    /// tab switch. Used to key the selected tab's text color fade so it
    /// restarts in sync with the indicator slide.
    pub(super) indicator_epoch: u64,
    /// Whether a [`TabVariant::Folder`] tab draws the divider after it.
    pub(super) separator: bool,
    /// Whether the [`super::TabBar`] reports the pointer over this tab. Kept
    /// there rather than in a hover group, which would replace the caller's.
    pub(super) hovered: bool,
    /// Set by a segmented [`super::TabBar`] whose tabs are all disabled: the
    /// bar fades as a whole, so the tab does not fade again.
    pub(super) bar_dimmed: bool,
    pub(super) max_width: Option<Pixels>,
    pub(super) on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

mod events;
mod render;
mod state;
mod traits;

#[cfg(test)]
mod tests;
