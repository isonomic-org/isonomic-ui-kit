// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui_base::LogicalStyledExt as _;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, InteractiveElement as _, IntoElement,
    ListAlignment, ListOffset, ListState, ParentElement as _, Pixels, SharedString,
    StyleRefinement, Styled, Window, div, list, prelude::FluentBuilder as _, px,
};
use rust_i18n::t;

use crate::{
    ActiveTheme, Icon, IconName, Sizable, StyledExt,
    breadcrumb::{Breadcrumb, BreadcrumbItem},
    button::{Button, ButtonVariants},
    h_flex,
    label::Label,
    look::TextRole as _,
    scroll::ScrollableElement,
    setting::{
        RenderOptions, SettingGroup, SettingsSelection,
        group::OnRowLayout,
        settings::SettingsState,
        tab_edges::{self, TabEdges},
    },
    tab::{Tab, TabBar},
    v_flex,
};

/// The space kept under a row that is scrolled into view.
const REVEAL_MARGIN: Pixels = px(16.);

/// A setting page that can contain multiple setting groups.
#[derive(Clone)]
pub struct SettingPage {
    pub(super) icon: Option<Icon>,
    resettable: bool,
    pub(super) default_open: bool,
    pub(super) title: SharedString,
    pub(super) title_suffix: Option<Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>>,
    header_end: Option<Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>>,
    pub(super) description: Option<SharedString>,
    pub(super) groups: Vec<SettingGroup>,
    pub(super) header_style: StyleRefinement,
    pub(super) key: Option<SharedString>,
    pub(super) section: Option<SharedString>,
    pub(super) tabs: Vec<SharedString>,
    pub(super) sub_pages: Vec<SettingPage>,
    /// Element ids for the page's sidebar row, its tabs and its Back button.
    pub(super) sidebar_id: Option<ElementId>,
    tab_ids: Vec<ElementId>,
    back_id: Option<ElementId>,
}

/// How [`SettingPage::render`] presents a page: where it keeps its list, and
/// which of the controls around the groups it draws.
pub(super) struct PageChrome {
    /// The position of the page in the sidebar, or of the page a sub-page
    /// opens from.
    pub(super) page_ix: usize,
    /// The window state key of the page's scrolling list.
    pub(super) list_key: SharedString,
    /// The tab on display, when the page shows its tab bar.
    pub(super) tab_ix: Option<usize>,
    /// Draw a Back button that closes this sub-page.
    pub(super) back: bool,
    /// Mark the group at the top of the list in the sidebar as people scroll.
    pub(super) track_scroll: bool,
    /// Keep the header and groups to a centred column this wide.
    pub(super) column_width: Option<Pixels>,
    /// Head the page with a breadcrumb of these page titles, outermost
    /// first, in place of the Back button.
    pub(super) trail: Option<Vec<SharedString>>,
    /// Lead the breadcrumb with this label, a way back to the page's top.
    pub(super) root: Option<SharedString>,
    /// Head the page with a large title, the breadcrumb on its own line above
    /// it, and no rule under the header.
    pub(super) large_title: bool,
}

impl SettingPage {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            icon: None,
            resettable: true,
            default_open: false,
            title: title.into(),
            title_suffix: None,
            header_end: None,
            description: None,
            groups: Vec::new(),
            header_style: StyleRefinement::default(),
            key: None,
            section: None,
            tabs: Vec::new(),
            sub_pages: Vec::new(),
            sidebar_id: None,
            tab_ids: Vec::new(),
            back_id: None,
        }
    }

    /// Name the page, so code can open it with
    /// [`super::SettingsSelection::select_page_key`], and so a sub-page can
    /// be opened with [`super::SettingsSelection::open_sub_page`].
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Give the page's row in the sidebar an element id of its own, so a test
    /// finds it by id rather than by its title. Without one the row's id is
    /// "item".
    pub fn sidebar_id(mut self, id: impl Into<ElementId>) -> Self {
        self.sidebar_id = Some(id.into());
        self
    }

    /// Give the page's tabs element ids of their own, in the order of
    /// [`SettingPage::tabs`]. A tab with no id here keeps its position as
    /// its id.
    pub fn tab_ids<I, S>(mut self, ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<ElementId>,
    {
        self.tab_ids = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Give a sub-page's Back button an element id of its own. Without one
    /// its id is "back".
    pub fn back_id(mut self, id: impl Into<ElementId>) -> Self {
        self.back_id = Some(id.into());
        self
    }

    /// Put the page under a section heading in the sidebar. Pages next to
    /// each other with the same section share one heading; see also
    /// [`super::Settings::section`].
    pub fn section(mut self, section: impl Into<SharedString>) -> Self {
        self.section = Some(section.into());
        self
    }

    /// Split the page into tabs with these titles, shown in a tab bar under
    /// its title. Each group sits on the tab set by [`SettingGroup::tab`],
    /// the first by default. A search shows the matching groups of every
    /// tab together. Tabs apply to pages in the sidebar, not to sub-pages.
    pub fn tabs<I, S>(mut self, titles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<SharedString>,
    {
        self.tabs = titles.into_iter().map(Into::into).collect();
        self
    }

    /// Add a page that opens in place of this one, with a Back button, when
    /// code calls [`super::SettingsSelection::open_sub_page`] with its key;
    /// usually from a [`super::SettingItem::link`] row. The sub-page needs a
    /// [`SettingPage::key`], and can hold sub-pages of its own. Sub-pages are
    /// not searched: the search covers the pages in the sidebar.
    pub fn sub_page(mut self, page: SettingPage) -> Self {
        self.sub_pages.push(page);
        self
    }

    /// How many of `keys` lead from this page through its sub-pages.
    pub(super) fn sub_page_depth(&self, keys: &[SharedString]) -> usize {
        let mut page = self;
        for (depth, key) in keys.iter().enumerate() {
            match page.find_sub_page(key) {
                Some(next) => page = next,
                None => return depth,
            }
        }
        keys.len()
    }

    /// The sub-page reached by following `keys`, or None if they lead nowhere.
    pub(super) fn sub_page_at(&self, keys: &[SharedString]) -> Option<&SettingPage> {
        keys.iter()
            .try_fold(self, |page, key| page.find_sub_page(key))
    }

    fn find_sub_page(&self, key: &SharedString) -> Option<&SettingPage> {
        self.sub_pages
            .iter()
            .find(|page| page.key.as_ref() == Some(key))
    }

    /// The groups of `group_indices` that sit on the tab at `tab_ix`.
    pub(super) fn groups_on_tab(&self, group_indices: &[usize], tab_ix: usize) -> Vec<usize> {
        group_indices
            .iter()
            .copied()
            .filter(|&ix| self.groups[ix].tab == tab_ix)
            .collect()
    }

    /// Set the title of the setting page.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Set a custom element to render after the title in the page header.
    ///
    /// For example, an info icon button that opens the help documentation.
    pub fn title_suffix<F, E>(mut self, suffix: F) -> Self
    where
        E: IntoElement,
        F: Fn(&mut Window, &mut App) -> E + 'static,
    {
        self.title_suffix = Some(Rc::new(move |window, cx| {
            suffix(window, cx).into_any_element()
        }));
        self
    }

    /// Set a custom element to render at the right end of the page header,
    /// before the Reset button, such as a page's own action.
    pub fn header_end<F, E>(mut self, end: F) -> Self
    where
        E: IntoElement,
        F: Fn(&mut Window, &mut App) -> E + 'static,
    {
        self.header_end = Some(Rc::new(move |window, cx| {
            end(window, cx).into_any_element()
        }));
        self
    }

    /// Set the icon of the setting page.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Set the description of the setting page, default is None.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the default open state of the setting page, default is false.
    pub fn default_open(mut self, default_open: bool) -> Self {
        self.default_open = default_open;
        self
    }

    /// Set whether the setting page is resettable, default is true.
    ///
    /// If true and the items in this page has changed, the reset button will appear.
    pub fn resettable(mut self, resettable: bool) -> Self {
        self.resettable = resettable;
        self
    }

    /// Add a setting group to the page.
    pub fn group(mut self, group: SettingGroup) -> Self {
        self.groups.push(group);
        self
    }

    /// Add multiple setting groups to the page.
    pub fn groups(mut self, groups: impl IntoIterator<Item = SettingGroup>) -> Self {
        self.groups.extend(groups);
        self
    }

    /// Set the style refinement for the header of the setting page.
    pub fn header_style(mut self, style: &StyleRefinement) -> Self {
        self.header_style = style.clone();
        self
    }

    fn is_resettable(&self, query: &str, cx: &App) -> bool {
        self.resettable
            && self
                .groups
                .iter()
                .any(|group| group.is_resettable(query, cx))
    }

    fn reset_all(&self, query: &str, window: &mut Window, cx: &mut App) {
        for group in &self.groups {
            group.reset(query, window, cx);
        }
    }

    /// The group the sidebar marks for the given scroll position: the titled
    /// group at or above the top of the viewport. At the end of the list the
    /// last groups cannot reach the top, so a group selected below the top
    /// stays marked, and the last group is marked otherwise. `None` marks the
    /// page itself.
    fn group_at_scroll_top(
        &self,
        group_indices: &[usize],
        selected_group_ix: Option<usize>,
        scroll_top: ListOffset,
        is_scrolled_to_end: bool,
    ) -> Option<usize> {
        let selected_pos =
            selected_group_ix.and_then(|ix| group_indices.iter().position(|&g| g == ix));
        if is_scrolled_to_end && selected_pos.is_some_and(|pos| pos > scroll_top.item_ix) {
            return selected_group_ix;
        }

        let top_pos = if is_scrolled_to_end {
            group_indices.len().saturating_sub(1)
        } else {
            scroll_top.item_ix
        };
        group_indices
            .iter()
            .take(top_pos + 1)
            .rev()
            .copied()
            .find(|&ix| self.groups[ix].title.is_some())
    }

    pub(super) fn render(
        &self,
        group_indices: &[usize],
        state: &Entity<SettingsState>,
        chrome: PageChrome,
        options: &RenderOptions,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let search_input = state.read(cx).search_input.clone();
        let selection = state.read(cx).selection.clone();
        let ix = chrome.page_ix;
        let query = search_input.read(cx).value();
        let groups = group_indices
            .iter()
            .map(|&ix| (ix, self.groups[ix].clone()))
            .collect::<Vec<_>>();
        let groups_count = groups.len();

        let page_state = window.use_keyed_state(chrome.list_key.clone(), cx, |_, cx| PageState {
            tab_edges: TabEdges::new(cx),
            list: ListState::new(groups_count, ListAlignment::Top, px(100.)),
            query: query.clone(),
            groups: group_indices.to_vec(),
            scroll_top: ListOffset::default(),
            scrolled_programmatically: false,
            reveal: None,
        });
        let changed =
            page_state.read(cx).query != query || page_state.read(cx).groups != group_indices;
        let list_state = page_state.read(cx).list.clone();
        if changed {
            page_state.update(cx, |state, _| {
                state.list.reset(groups_count);
                state.query = query.clone();
                state.groups = group_indices.to_vec();
            });
        }

        let track_scroll = chrome.track_scroll;
        let deferred_scroll_group_ix = track_scroll
            .then(|| selection.read(cx).scroll_to_group)
            .flatten();
        let scroll_group_ix = deferred_scroll_group_ix.or_else(|| {
            (changed && track_scroll)
                .then_some(selection.read(cx).index.group_ix)
                .flatten()
        });
        if deferred_scroll_group_ix.is_some() {
            let item_ix = selection.update(cx, |selection, _| {
                selection.scroll_to_group = None;
                selection.scroll_to_item.take()
            });
            page_state.update(cx, |state, _| {
                state.reveal = item_ix.zip(deferred_scroll_group_ix);
            });
        }
        if let Some(group_ix) = scroll_group_ix
            && let Some(visible_ix) = group_indices.iter().position(|&ix| ix == group_ix)
        {
            // Scroll by index: after a page switch the list is rebuilt unmeasured,
            // and `scroll_to_reveal_item` would resolve to the top.
            list_state.scroll_to(ListOffset {
                item_ix: visible_ix,
                offset_in_item: px(0.),
            });
        }

        // Tab and Shift+Tab reach the groups the list has not drawn.
        tab_edges::track(
            &page_state,
            |state| &mut state.tab_edges,
            &list_state,
            window,
            cx,
        );
        let (tab_before, tab_after) = {
            let edges = &page_state.read(cx).tab_edges;
            (edges.before.clone(), edges.after.clone())
        };

        // Follow the scroll position in the sidebar, like a table of contents.
        let scroll_top = list_state.logical_scroll_top();
        let programmatic = changed || scroll_group_ix.is_some();
        let reveal = page_state.read(cx).reveal;
        let scrolled = track_scroll
            && !programmatic
            && !page_state.read(cx).scrolled_programmatically
            && page_state.read(cx).scroll_top != scroll_top;
        page_state.update(cx, |state, _| {
            state.scroll_top = scroll_top;
            state.scrolled_programmatically = programmatic;
        });
        if scrolled {
            let selected_group_ix = selection.read(cx).index.group_ix;
            let group_ix = self.group_at_scroll_top(
                group_indices,
                selected_group_ix,
                scroll_top,
                list_state.is_scrolled_to_end() == Some(true),
            );
            if group_ix != selected_group_ix {
                selection.update(cx, |selection, _| selection.index.group_ix = group_ix);
                // The sidebar has already been rendered in this frame.
                window.refresh();
            }
        }

        let column = chrome.column_width;
        let trail = chrome.trail.clone();
        let header_end = self.header_end.clone();
        let large = chrome.large_title;
        // A large title leaves the breadcrumb a line of its own above it.
        let (crumbs, trail) = if large { (trail, None) } else { (None, trail) };
        let title = if large {
            div()
                .debug_selector(|| "settings-title".into())
                .text_heading()
                .text_color(crate::look::ink::strong(cx))
                .child(self.title.clone())
                .into_any_element()
        } else {
            self.title.clone().into_any_element()
        };
        v_flex()
            .id(ix)
            .size_full()
            .child(
                v_flex()
                    .p_4()
                    .gap_3()
                    .when(!large, |this| {
                        this.border_b_1().border_color(cx.theme().border)
                    })
                    .refine_style(&self.header_style)
                    // In a column, each line keeps to it, centred.
                    .when(column.is_some(), |this| this.items_center())
                    .when_some(crumbs, |this, crumbs| {
                        this.child(div().w_full().child(self.render_breadcrumb(
                            crumbs,
                            chrome.root.clone(),
                            &selection,
                        )))
                    })
                    .child(
                        h_flex()
                            .w_full()
                            .when_some(column, |this, width| this.max_w(width))
                            .flex_row_dir(cx)
                            .justify_between()
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .gap_1()
                                    .map(|this| match trail {
                                        Some(trail) => this.child(self.render_breadcrumb(
                                            trail,
                                            chrome.root.clone(),
                                            &selection,
                                        )),
                                        None => this
                                            .when(chrome.back && chrome.trail.is_none(), |this| {
                                                this.child(self.render_back(&selection))
                                            })
                                            .child(title),
                                    })
                                    .when_some(self.title_suffix.clone(), |this, suffix| {
                                        this.child(suffix(window, cx))
                                    }),
                            )
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .gap_1()
                                    .when_some(header_end, |this, end| this.child(end(window, cx)))
                                    .when(self.is_resettable(&query, cx), |this| {
                                        this.child(
                                            Button::new("reset")
                                                .icon(IconName::Undo2)
                                                .ghost()
                                                .small()
                                                .tooltip(t!("Settings.Reset All"))
                                                .on_click({
                                                    let page = self.clone();
                                                    let query = query.clone();
                                                    move |_, window, cx| {
                                                        page.reset_all(&query, window, cx);
                                                    }
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .when_some(self.description.clone(), |this, description| {
                        this.child(
                            Label::new(description)
                                .w_full()
                                .when_some(column, |this, width| this.max_w(width))
                                .map(|this| {
                                    if large {
                                        this.text_body()
                                    } else {
                                        this.text_sm()
                                    }
                                })
                                .text_color(cx.theme().muted_foreground),
                        )
                    })
                    .when_some(chrome.tab_ix, |this, tab_ix| {
                        this.child(
                            div()
                                .w_full()
                                .when_some(column, |this, width| this.max_w(width))
                                .child(self.render_tabs(ix, tab_ix, &selection)),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .w_full()
                    // Groups scrolled up, and their shadows, stay under the
                    // header rather than drawing over its tabs.
                    .overflow_hidden()
                    .child(
                        div()
                            .id("tab-before-list")
                            .absolute()
                            .size_0()
                            .track_focus(&tab_before),
                    )
                    .child(isonomic_ui_base::ScrollBounce::new(
                        "bounce",
                        &list_state,
                        list(list_state.clone(), {
                            let query = query.clone();
                            let options = *options;
                            move |visible_ix, window, cx| {
                                let (group_ix, group) = groups[visible_ix].clone();
                                let reveal = reveal
                                    .filter(|(_, revealed)| *revealed == group_ix)
                                    .map(|(item_ix, _)| {
                                        let page_state = page_state.clone();
                                        let on_layout: OnRowLayout =
                                            Box::new(move |row, window, cx| {
                                                // The list knows its own height once
                                                // this frame is done.
                                                window.defer(cx, move |window, cx| {
                                                    reveal_row(&page_state, row, window, cx)
                                                });
                                            });
                                        (item_ix, on_layout)
                                    });
                                // Keep horizontal padding inside the list's clip bounds
                                // so focus rings can extend beyond the group's edges.
                                div()
                                    .w_full()
                                    .px_4()
                                    .child(
                                        div()
                                            .w_full()
                                            .when_some(column, |this, width| {
                                                this.max_w(width).mx_auto()
                                            })
                                            // In a column, sections stand 36 px apart.
                                            .child(
                                                match column {
                                                    Some(_) => group.py(px(18.)),
                                                    None => group.py_4(),
                                                }
                                                .render(
                                                    &query,
                                                    &options
                                                        .with_page_ix(ix)
                                                        .with_group_ix(group_ix),
                                                    reveal,
                                                    window,
                                                    cx,
                                                ),
                                            ),
                                    )
                                    .into_any_element()
                            }
                        })
                        .size_full(),
                    ))
                    .child(
                        div()
                            .id("tab-after-list")
                            .absolute()
                            .size_0()
                            .track_focus(&tab_after),
                    )
                    .vertical_scrollbar(&list_state),
            )
    }
}

impl SettingPage {
    fn render_back(&self, selection: &Entity<SettingsSelection>) -> impl IntoElement {
        let id = self.back_id.clone().unwrap_or_else(|| "back".into());
        div().debug_selector(|| "settings-back".into()).child(
            Button::new(id)
                .icon(IconName::ChevronLeft)
                .ghost()
                .small()
                .tooltip(t!("Settings.Back"))
                .on_click({
                    let selection = selection.clone();
                    move |_, _, cx| {
                        selection.update(cx, |selection, cx| {
                            selection.back(cx);
                        })
                    }
                }),
        )
    }

    /// The pages this one opens from, each a way back to it, then this
    /// page's own title. A root crumb, when there is one, leads them and goes
    /// back to the outermost page.
    fn render_breadcrumb(
        &self,
        trail: Vec<SharedString>,
        root: Option<SharedString>,
        selection: &Entity<SettingsSelection>,
    ) -> impl IntoElement {
        let depth = trail.len();
        let crumbs = root
            .map(|root| (0, root))
            .into_iter()
            .chain(trail.into_iter().enumerate());
        div().debug_selector(|| "settings-breadcrumb".into()).child(
            Breadcrumb::new()
                .children(crumbs.map(|(level, title)| {
                    let selection = selection.clone();
                    BreadcrumbItem::new(title).on_click(move |_, _, cx| {
                        selection.update(cx, |selection, cx| {
                            for _ in level..depth {
                                selection.back(cx);
                            }
                        })
                    })
                }))
                .child(BreadcrumbItem::new(self.title.clone())),
        )
    }

    fn render_tabs(
        &self,
        page_ix: usize,
        tab_ix: usize,
        selection: &Entity<SettingsSelection>,
    ) -> impl IntoElement {
        TabBar::new(SharedString::from(format!("tabs-{page_ix}")))
            .underline()
            .small()
            .selected_index(tab_ix)
            .children(self.tabs.iter().cloned().enumerate().map(|(ix, title)| {
                let tab = Tab::from(title);
                match self.tab_ids.get(ix) {
                    Some(id) => tab.id(id.clone()),
                    None => tab,
                }
            }))
            .on_click({
                let selection = selection.clone();
                move |&tab_ix, _, cx| {
                    selection.update(cx, |selection, cx| {
                        selection.select_tab(page_ix, tab_ix, cx)
                    })
                }
            })
    }
}

struct PageState {
    tab_edges: TabEdges,
    list: ListState,
    query: SharedString,
    groups: Vec<usize>,
    /// The scroll position seen by the last render.
    scroll_top: ListOffset,
    /// Set when the page scrolls itself, so the clamping applied by the next
    /// layout is not mistaken for the user moving through the page.
    scrolled_programmatically: bool,
    /// The row, by its position and its group's, to bring into view once it
    /// has been laid out.
    reveal: Option<(usize, usize)>,
}

/// Bring a row that was just laid out at `row` into view, if it is the one
/// waited for. The page has already been scrolled to its group, so only a row
/// further down than the page is tall needs more.
fn reveal_row(
    page_state: &Entity<PageState>,
    row: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    page_state.update(cx, |state, _| {
        if state.reveal.take().is_none() {
            return;
        }
        let viewport = state.list.viewport_bounds();
        let below = row.bottom() + REVEAL_MARGIN - viewport.bottom();
        let above = row.top() - viewport.top();
        let distance = below.min(above);
        if distance > px(0.) {
            state.list.scroll_by(distance);
            state.scrolled_programmatically = true;
            window.refresh();
        }
    });
}
