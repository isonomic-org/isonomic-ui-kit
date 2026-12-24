// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use gpui::{App, Context, ElementId, SharedString};

use crate::setting::SettingPage;

/// A page, and optionally one of its groups, by position in the settings.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct SelectIndex {
    pub page_ix: usize,
    pub group_ix: Option<usize>,
}

/// A row asked for from code, found when the screen next renders.
#[derive(Clone)]
enum PendingItem {
    At {
        page_ix: usize,
        group_ix: usize,
        item_ix: usize,
    },
    Id(ElementId),
}

/// Where a [`super::Settings`] screen is: the page on display, the tab shown
/// on each tabbed page, and the sub-pages opened from the current page.
///
/// The screen keeps one of these itself. To open a page from code, or to
/// follow what people pick, create one with `cx.new(|_| SettingsSelection::new())`,
/// hand it to [`super::Settings::selection`], and update or observe it like any
/// other entity:
///
/// ```ignore
/// selection.update(cx, |selection, cx| selection.select_page_key("billing", cx));
/// cx.observe(&selection, |this, selection, cx| { /* follow it */ }).detach();
/// ```
#[derive(Default)]
pub struct SettingsSelection {
    pub(super) index: SelectIndex,
    /// A page asked for by key, found when the screen next renders.
    pub(super) pending_key: Option<SharedString>,
    /// Scroll to this group of the page on display once it renders.
    pub(super) scroll_to_group: Option<usize>,
    pending_item: Option<PendingItem>,
    /// Bring this row of the group at `scroll_to_group` into view.
    pub(super) scroll_to_item: Option<usize>,
    tabs: HashMap<usize, usize>,
    pub(super) sub_pages: Vec<SharedString>,
}

impl SettingsSelection {
    /// A selection on the first page.
    pub fn new() -> Self {
        Self::default()
    }

    /// A selection that starts on the given page and group.
    pub fn with_index(index: SelectIndex) -> Self {
        Self {
            index,
            ..Self::default()
        }
    }

    /// The page and group on display.
    pub fn index(&self) -> SelectIndex {
        self.index
    }

    /// The position of the page on display.
    pub fn page_ix(&self) -> usize {
        self.index.page_ix
    }

    /// Show the page at `page_ix` from its top, closing any open sub-page.
    pub fn select_page(&mut self, page_ix: usize, cx: &mut Context<Self>) {
        self.select(SelectIndex {
            page_ix,
            group_ix: None,
        });
        cx.notify();
    }

    /// Show the page whose key is `key` (see [`SettingPage::key`]). A key no
    /// page has leaves the selection as it is.
    pub fn select_page_key(&mut self, key: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.pending_item = None;
        self.pending_key = Some(key.into());
        cx.notify();
    }

    /// The row still to be scrolled to, as its page, group and position.
    pub(super) fn target_item(&self) -> Option<(usize, usize, usize)> {
        Some((
            self.index.page_ix,
            self.scroll_to_group?,
            self.scroll_to_item?,
        ))
    }

    /// Show the page at `page_ix` scrolled to its group at `group_ix`.
    pub fn select_group(&mut self, page_ix: usize, group_ix: usize, cx: &mut Context<Self>) {
        self.select(SelectIndex {
            page_ix,
            group_ix: Some(group_ix),
        });
        self.scroll_to_group = Some(group_ix);
        cx.notify();
    }

    /// Show the row whose element id is `id` (see [`super::SettingItem::id`]):
    /// its page, on its tab, scrolled to the row. A query in the search box
    /// that hides the row is cleared. An id no row has leaves the selection
    /// as it is; rows of sub-pages are not looked through.
    pub fn select_item_id(&mut self, id: impl Into<ElementId>, cx: &mut Context<Self>) {
        self.pending_key = None;
        self.pending_item = Some(PendingItem::Id(id.into()));
        cx.notify();
    }

    /// Show the row at `item_ix` in the group at `group_ix` of the page at
    /// `page_ix`, the positions [`SettingPage::rows`] gives, as
    /// [`Self::select_item_id`] does.
    pub fn select_item(
        &mut self,
        page_ix: usize,
        group_ix: usize,
        item_ix: usize,
        cx: &mut Context<Self>,
    ) {
        self.pending_key = None;
        self.pending_item = Some(PendingItem::At {
            page_ix,
            group_ix,
            item_ix,
        });
        cx.notify();
    }

    /// The tab shown on the page at `page_ix`; the first until one is picked.
    pub fn tab_ix(&self, page_ix: usize) -> usize {
        self.tabs.get(&page_ix).copied().unwrap_or(0)
    }

    /// Show the tab at `tab_ix` on the page at `page_ix`. A page keeps its
    /// tab while people visit other pages.
    pub fn select_tab(&mut self, page_ix: usize, tab_ix: usize, cx: &mut Context<Self>) {
        self.tabs.insert(page_ix, tab_ix);
        cx.notify();
    }

    /// The keys of the sub-pages open on the current page, outermost first.
    pub fn sub_pages(&self) -> &[SharedString] {
        &self.sub_pages
    }

    /// Open the sub-page whose key is `key` in place of the page on display.
    /// It is looked up among the sub-pages of the innermost page now shown
    /// (see [`SettingPage::sub_page`]), so sub-pages can lead to their own.
    pub fn open_sub_page(&mut self, key: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.sub_pages.push(key.into());
        cx.notify();
    }

    /// Close the innermost open sub-page. Returns false when none was open.
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = self.sub_pages.pop().is_some();
        if closed {
            cx.notify();
        }
        closed
    }

    fn select(&mut self, index: SelectIndex) {
        self.index = index;
        self.pending_key = None;
        self.pending_item = None;
        self.scroll_to_group = None;
        self.scroll_to_item = None;
        self.sub_pages.clear();
    }

    /// Go to the row asked for, if it is on one of `pages`.
    fn resolve_item(&mut self, pages: &[SettingPage]) -> bool {
        let Some(pending) = self.pending_item.take() else {
            return false;
        };
        let found = pages.iter().enumerate().find_map(|(page_ix, page)| {
            page.rows()
                .find(|row| match &pending {
                    PendingItem::Id(id) => row.item.element_id() == Some(id),
                    PendingItem::At {
                        page_ix: page,
                        group_ix,
                        item_ix,
                    } => (*page, *group_ix, *item_ix) == (page_ix, row.group_ix, row.item_ix),
                })
                .map(|row| (page_ix, row.group_ix, row.item_ix))
        });
        let Some((page_ix, group_ix, item_ix)) = found else {
            return false;
        };

        let page = &pages[page_ix];
        let group = &page.groups[group_ix];
        self.select(SelectIndex {
            page_ix,
            // The sidebar marks the page itself for a group it doesn't list.
            group_ix: group.title.is_some().then_some(group_ix),
        });
        if !page.tabs.is_empty() {
            self.tabs.insert(page_ix, group.tab);
        }
        self.scroll_to_group = Some(group_ix);
        self.scroll_to_item = Some(item_ix);
        true
    }

    /// Settle what the last updates asked for against the pages on display.
    /// Returns true when anything changed.
    pub(super) fn resolve(&mut self, pages: &[SettingPage]) -> bool {
        let mut changed = false;
        if let Some(key) = self.pending_key.take()
            && let Some(page_ix) = pages.iter().position(|p| p.key.as_ref() == Some(&key))
        {
            self.select(SelectIndex {
                page_ix,
                group_ix: None,
            });
            changed = true;
        }
        changed |= self.resolve_item(pages);
        // Keep only the sub-pages that still lead from one to the next.
        if let Some(page) = pages.get(self.index.page_ix) {
            let depth = page.sub_page_depth(&self.sub_pages);
            if depth < self.sub_pages.len() {
                self.sub_pages.truncate(depth);
                changed = true;
            }
        } else if !self.sub_pages.is_empty() {
            self.sub_pages.clear();
            changed = true;
        }
        changed
    }
}

/// Visible groups in each original page. Filtering never renumbers source data.
pub(super) struct SettingsFilter {
    pub(super) groups: Vec<Vec<usize>>,
}

impl SettingsFilter {
    pub(super) fn new(pages: &[SettingPage], query: &str, cx: &App) -> Self {
        Self {
            groups: pages
                .iter()
                .map(|page| {
                    page.groups
                        .iter()
                        .enumerate()
                        .filter_map(|(ix, group)| group.is_match(query, cx).then_some(ix))
                        .collect()
                })
                .collect(),
        }
    }

    pub(super) fn visible_pages(&self) -> impl Iterator<Item = usize> + '_ {
        self.groups
            .iter()
            .enumerate()
            .filter_map(|(ix, groups)| (!groups.is_empty()).then_some(ix))
    }

    pub(super) fn selected_index(&self, selected: SelectIndex) -> SelectIndex {
        let page_ix = self
            .visible_pages()
            .find(|&ix| ix == selected.page_ix)
            .or_else(|| self.visible_pages().next());
        let Some(page_ix) = page_ix else {
            // Keep the selection while there are no results so clearing the query
            // can restore it. The empty filter prevents rendering a stale page.
            return selected;
        };

        SelectIndex {
            page_ix,
            group_ix: selected
                .group_ix
                .filter(|ix| page_ix == selected.page_ix && self.groups[page_ix].contains(ix)),
        }
    }
}
