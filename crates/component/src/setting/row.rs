// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{App, ElementId, SharedString};

use crate::setting::{SettingItem, SettingPage};

/// One row of a [`SettingPage`], as [`SettingPage::rows`] lists it.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct SettingRow<'a> {
    /// The title of the page the row is on.
    pub page_title: &'a SharedString,
    /// The title of the row's group, when it has one.
    pub group_title: Option<&'a SharedString>,
    /// The position of the row's group in the page.
    pub group_ix: usize,
    /// The position of the row in its group.
    pub item_ix: usize,
    /// The row itself.
    pub item: &'a SettingItem,
}

impl SettingPage {
    /// The rows of the page in order, on every tab, so that a search outside
    /// the settings can offer each of them. Open the one that is picked with
    /// [`super::SettingsSelection::select_item_id`] or
    /// [`super::SettingsSelection::select_item`]. The rows of sub-pages are
    /// left out, as they are from the search in the settings.
    pub fn rows(&self) -> impl Iterator<Item = SettingRow<'_>> {
        self.groups
            .iter()
            .enumerate()
            .flat_map(move |(group_ix, group)| {
                group
                    .items
                    .iter()
                    .enumerate()
                    .map(move |(item_ix, item)| SettingRow {
                        page_title: &self.title,
                        group_title: group.title.as_ref(),
                        group_ix,
                        item_ix,
                        item,
                    })
            })
    }
}

impl SettingItem {
    /// The title. A [`SettingItem::render`] row has none, so it is found by
    /// its [`search_keywords`](Self::search_keywords) alone.
    pub fn title(&self) -> Option<&SharedString> {
        match self {
            SettingItem::Item { title, .. } | SettingItem::Link { title, .. } => Some(title),
            SettingItem::Element { .. } => None,
        }
    }

    /// The text of the description, when there is one.
    pub fn description_text(&self, cx: &App) -> Option<SharedString> {
        match self {
            SettingItem::Item { description, .. } | SettingItem::Link { description, .. } => {
                description.as_ref().map(|text| text.get_text(cx))
            }
            SettingItem::Element { .. } => None,
        }
    }

    /// The words set with [`SettingItem::keywords`].
    pub fn search_keywords(&self) -> &[SharedString] {
        match self {
            SettingItem::Item { keywords, .. }
            | SettingItem::Element { keywords, .. }
            | SettingItem::Link { keywords, .. } => keywords,
        }
    }

    /// The element id set with [`SettingItem::id`].
    pub fn element_id(&self) -> Option<&ElementId> {
        match self {
            SettingItem::Item { id, .. }
            | SettingItem::Element { id, .. }
            | SettingItem::Link { id, .. } => id.as_ref(),
        }
    }
}
