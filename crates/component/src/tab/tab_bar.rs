// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    Anchor, AnyElement, App, Background, Bounds, ClickEvent, Edges, ElementId, Entity, EntityId,
    InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, point,
    prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::{LayoutDirection, LogicalStyledExt as _, spring};
use rust_i18n::t;
use smallvec::SmallVec;

use super::{
    Tab, TabVariant,
    tab::{FOLDER_TAB_GAP, FolderTabMetrics, SwitcherTray, WINDOW_TAB_GAP, WINDOW_TAB_RADIUS},
};
use crate::button::{Button, ButtonVariants as _};
use crate::menu::{DropdownMenu as _, PopupMenuItem};
use crate::scroll::ScrollableMask;
use crate::{
    ActiveTheme, ElementExt, Icon, IconName, InteractiveElementExt as _, Selectable, Sizable, Size,
    StyledExt, h_flex,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SwitcherLayout {
    Track,
    Joined,
    Spaced,
}

struct TabIndicatorBounds {
    container: Bounds<Pixels>,
    tabs: Vec<Bounds<Pixels>>,
    /// Where the last render placed the indicator: its left edge from the
    /// first tab's, and its width (zero before the tabs were measured).
    placed: (Pixels, Pixels),
}

/// A TabBar element that contains multiple [`Tab`] items.
#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    base: isonomic_ui_base::Tabs,
    style: StyleRefinement,
    scroll_handle: Option<ScrollHandle>,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    children: SmallVec<[Tab; 2]>,
    last_empty_space: AnyElement,
    selected_index: Option<usize>,
    variant: TabVariant,
    outlined: bool,
    window: bool,
    switcher_layout: SwitcherLayout,
    size: Size,
    menu: bool,
    max_width: Option<Pixels>,
    on_click: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
    on_close: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
}

/// Keep `state` on the tab under the pointer, `ix` reporting its own hover.
fn track_hover(
    state: Entity<Option<usize>>,
    ix: usize,
) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    move |hovered, _, cx| {
        state.update(cx, |state, cx| {
            let next = match *hovered {
                true => Some(ix),
                false if *state == Some(ix) => None,
                false => *state,
            };
            if next != *state {
                *state = next;
                cx.notify();
            }
        });
    }
}

/// Whether a tab was activated with Enter or Space rather than the pointer.
fn is_keyboard_click(event: &ClickEvent) -> bool {
    matches!(event, ClickEvent::Keyboard(_))
}

type TabClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Scrolls a clicked tab into view, the way an `NSScrollView` reveals a
/// clicked row, and leaves part of the tab beyond it showing so the strip
/// visibly continues. Only a click starts this; selection, tab and layout
/// changes leave the offset where the user put it.
#[derive(Clone)]
struct TabReveal {
    spring_id: SharedString,
    /// The offset a reveal is travelling to, while one is.
    target: Entity<Option<RevealTarget>>,
    scroll_handle: ScrollHandle,
    view: EntityId,
    /// How much of the neighbouring tab stays visible.
    peek: Pixels,
    num_tabs: usize,
    /// Whether the strip is laid out right to left, last tab first.
    rtl: bool,
    /// Strip children before the tabs: the trailing space in RTL.
    leading: usize,
}

#[derive(Clone, Copy)]
struct RevealTarget {
    to: Pixels,
    /// The offset the previous frame set, `None` before the first frame.
    last: Option<Pixels>,
}

mod render;
mod render_indicator;
mod state;

#[cfg(test)]
mod tests;
