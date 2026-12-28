// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{ops::Range, rc::Rc};

use crate::look::corner;
use crate::{
    ActiveTheme as _, Icon, IconName, LayoutTokens, ResizableState, Sizable, Size, StyledExt,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle},
    group_box::GroupBoxVariant,
    h_resizable,
    input::{Escape, Input, InputState},
    resizable_panel,
    setting::{
        SelectIndex, SettingPage, SettingsSelection, page::PageChrome, selection::SettingsFilter,
    },
    sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem},
};
use gpui::{
    AnyElement, App, AppContext as _, Axis, ElementId, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, container_query, div, prelude::FluentBuilder as _, px, relative,
};
use rust_i18n::t;

const STACKED_LAYOUT_MAX_WIDTH: Pixels = px(480.);

/// The default width of the Settings sidebar, in the default theme. Settings
/// reads [`LayoutTokens::settings_sidebar_width`] from the theme.
pub const SETTINGS_SIDEBAR_WIDTH: Pixels = LayoutTokens::DEFAULT.settings_sidebar_width;

/// The text size the sidebar's width and resize range are given for.
const SIDEBAR_BASE_TEXT_SIZE: Pixels = px(16.);

/// How much wider than asked the sidebar is drawn at `font_size`: in step with
/// text larger than 16 px, never narrower than asked.
pub(super) fn sidebar_text_scale(font_size: Pixels) -> f32 {
    (font_size / SIDEBAR_BASE_TEXT_SIZE).max(1.)
}

/// The width of the centred column a page's header and groups keep to; see
/// [`Settings::column_width`].
pub const SETTINGS_COLUMN_WIDTH: Pixels = LayoutTokens::DEFAULT.settings_column_width;

/// The settings structure containing multiple pages for app settings.
///
/// The hierarchy of settings is as follows:
///
/// ```ignore
/// Settings
///   SettingPage     <- The single active page displayed
///     SettingGroup
///       SettingItem
///         Label
///         SettingField (e.g., Switch, Dropdown, Input)
/// ```
#[derive(IntoElement)]
pub struct Settings {
    id: ElementId,
    pages: Vec<SettingPage>,
    group_variant: GroupBoxVariant,
    size: Size,
    /// `None` reads the theme's [`LayoutTokens::settings_sidebar_width`].
    sidebar_width: Option<Pixels>,
    /// `None` reads the theme's settings sidebar range.
    sidebar_size_range: Option<Range<Pixels>>,
    sidebar_style: StyleRefinement,
    default_selected_index: SelectIndex,
    selection: Option<Entity<SettingsSelection>>,
    header_style: StyleRefinement,
    search_id: Option<ElementId>,
    flat_sidebar: bool,
    search_hint: Option<Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>>,
    column_width: Option<Pixels>,
    panel: bool,
    breadcrumb: bool,
    breadcrumb_root: Option<SharedString>,
    large_title: bool,
}

impl Settings {
    /// Create a new settings with the given ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            pages: vec![],
            group_variant: GroupBoxVariant::default(),
            size: Size::default(),
            sidebar_width: None,
            sidebar_size_range: None,
            sidebar_style: StyleRefinement::default(),
            default_selected_index: SelectIndex::default(),
            selection: None,
            header_style: StyleRefinement::default(),
            search_id: None,
            flat_sidebar: false,
            search_hint: None,
            column_width: None,
            panel: false,
            breadcrumb: false,
            breadcrumb_root: None,
            large_title: false,
        }
    }

    /// List only the pages in the sidebar, with no group rows under them and
    /// so no arrows to fold them, default is false.
    pub fn flat_sidebar(mut self, flat: bool) -> Self {
        self.flat_sidebar = flat;
        self
    }

    /// Put a hint at the end of the search field, such as the shortcut that
    /// focuses it.
    pub fn search_hint<F, E>(mut self, hint: F) -> Self
    where
        E: IntoElement,
        F: Fn(&mut Window, &mut App) -> E + 'static,
    {
        self.search_hint = Some(Rc::new(move |window, cx| {
            hint(window, cx).into_any_element()
        }));
        self
    }

    /// Keep each page's header and groups to a centred column this wide,
    /// such as [`SETTINGS_COLUMN_WIDTH`]; default is the full width.
    pub fn column_width(mut self, width: impl Into<Option<Pixels>>) -> Self {
        self.column_width = width.into();
        self
    }

    /// Lay the pages on an inset panel in the page colour (8 px in, radius 12, a 1 px
    /// border) over the window's grey, beside the sidebar; default is false.
    pub fn panel(mut self, panel: bool) -> Self {
        self.panel = panel;
        self
    }

    /// Head a sub-page with a breadcrumb of the pages it opens from, each one
    /// a way back, in place of the Back button; default is false.
    pub fn breadcrumb(mut self, breadcrumb: bool) -> Self {
        self.breadcrumb = breadcrumb;
        self
    }

    /// Lead the breadcrumb with this label, such as "Settings", so a
    /// top-level page shows one too ("Settings / General"); the label goes
    /// back to the outermost page. Needs [`Settings::breadcrumb`]; default
    /// is None.
    pub fn breadcrumb_root(mut self, root: impl Into<SharedString>) -> Self {
        self.breadcrumb_root = Some(root.into());
        self
    }

    /// Head each page with its title at 24/32 semibold and its description
    /// at 13/20 muted under it, the breadcrumb on its own line above, and no
    /// rule under the header; default is false.
    pub fn large_title(mut self, large: bool) -> Self {
        self.large_title = large;
        self
    }

    /// Give the search field at the top of the sidebar an element id of its
    /// own, so a test finds it by id rather than by its placeholder.
    pub fn search_id(mut self, id: impl Into<ElementId>) -> Self {
        self.search_id = Some(id.into());
        self
    }

    /// Set the width of the sidebar, default is the theme's
    /// [`LayoutTokens::settings_sidebar_width`] (272px in the default theme).
    ///
    /// The width, and the range of [`Self::sidebar_size_range`], are for the
    /// default 16 px text: with larger text in the theme both grow in step, so
    /// page names keep fitting.
    pub fn sidebar_width(mut self, width: impl Into<Pixels>) -> Self {
        self.sidebar_width = Some(width.into());
        self
    }

    /// Set the resize range of the sidebar, default is the theme's
    /// `settings_sidebar_min_width..settings_sidebar_max_width`
    /// (`160px..360px` in the default theme).
    pub fn sidebar_size_range(mut self, range: impl Into<Range<Pixels>>) -> Self {
        self.sidebar_size_range = Some(range.into());
        self
    }

    /// Add a page to the settings.
    pub fn page(mut self, page: SettingPage) -> Self {
        self.pages.push(page);
        self
    }

    /// Add pages to the settings.
    pub fn pages(mut self, pages: impl IntoIterator<Item = SettingPage>) -> Self {
        self.pages.extend(pages);
        self
    }

    /// Add pages under one section heading in the sidebar.
    pub fn section(
        mut self,
        title: impl Into<SharedString>,
        pages: impl IntoIterator<Item = SettingPage>,
    ) -> Self {
        let title = title.into();
        self.pages
            .extend(pages.into_iter().map(|page| page.section(title.clone())));
        self
    }

    /// Keep the page, tab and sub-page on display in an entity the app
    /// holds, so code can open a page and follow what people pick. Without
    /// one the screen keeps its own, starting at `default_selected_index`.
    pub fn selection(mut self, selection: &Entity<SettingsSelection>) -> Self {
        self.selection = Some(selection.clone());
        self
    }

    /// Set the default variant for all setting groups.
    ///
    /// All setting groups will use this variant unless overridden individually.
    pub fn with_group_variant(mut self, variant: GroupBoxVariant) -> Self {
        self.group_variant = variant;
        self
    }

    /// Set the style refinement for the sidebar.
    pub fn sidebar_style(mut self, style: &StyleRefinement) -> Self {
        self.sidebar_style = style.clone();
        self
    }

    /// Set the default index of the page to be selected. Ignored when the
    /// app passes its own [`Settings::selection`].
    pub fn default_selected_index(mut self, index: SelectIndex) -> Self {
        self.default_selected_index = index;
        self
    }

    /// Set the style refinement for the header.
    pub fn header_style(mut self, style: &StyleRefinement) -> Self {
        self.header_style = style.clone();
        self
    }

    fn render_active_page(
        &self,
        state: &Entity<SettingsState>,
        filter: &SettingsFilter,
        options: &RenderOptions,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::AnyElement {
        let selection = state.read(cx).selection.read(cx);
        let page_ix = selection.page_ix();
        let searching = !state.read(cx).search_input.read(cx).value().is_empty();
        if let Some(page) = self.pages.get(page_ix)
            && !filter.groups[page_ix].is_empty()
        {
            let sub_pages = selection.sub_pages().to_vec();
            if !searching
                && !sub_pages.is_empty()
                && let Some(sub_page) = page.sub_page_at(&sub_pages)
            {
                let groups = (0..sub_page.groups.len()).collect::<Vec<_>>();
                // The titles of the pages this sub-page opens from, outermost
                // first.
                let trail = (0..sub_pages.len())
                    .filter_map(|depth| page.sub_page_at(&sub_pages[..depth]))
                    .map(|page| page.title.clone())
                    .collect();
                let chrome = PageChrome {
                    page_ix,
                    list_key: format!("list-state:{page_ix}/{}", sub_pages.join("/")).into(),
                    tab_ix: None,
                    back: true,
                    track_scroll: false,
                    column_width: self.column_width,
                    trail: self.breadcrumb.then_some(trail),
                    root: self.breadcrumb_root.clone(),
                    large_title: self.large_title,
                };
                return sub_page
                    .render(&groups, state, chrome, options, window, cx)
                    .into_any_element();
            }

            // A search shows the matches of every tab together.
            let tab_ix = (!searching && !page.tabs.is_empty()).then(|| selection.tab_ix(page_ix));
            let groups = match tab_ix {
                Some(tab_ix) => page.groups_on_tab(&filter.groups[page_ix], tab_ix),
                None => filter.groups[page_ix].clone(),
            };
            let chrome = PageChrome {
                page_ix,
                list_key: format!("list-state:{page_ix}").into(),
                tab_ix,
                back: false,
                track_scroll: true,
                column_width: self.column_width,
                trail: (self.breadcrumb && self.breadcrumb_root.is_some()).then(Vec::new),
                root: self.breadcrumb_root.clone(),
                large_title: self.large_title,
            };
            return page
                .render(&groups, state, chrome, options, window, cx)
                .into_any_element();
        }

        if filter.visible_pages().next().is_none() {
            return div()
                .size_full()
                .debug_selector(|| "settings-no-results".into())
                .child(Self::render_no_results())
                .into_any_element();
        }

        div().into_any_element()
    }

    fn render_no_results() -> impl IntoElement {
        Empty::new().size_full().header(
            EmptyHeader::new()
                .media(
                    EmptyMedia::new()
                        .with_variant(EmptyMediaVariant::Icon)
                        .child(Icon::new(IconName::Search)),
                )
                .title(EmptyTitle::new().child(t!("Settings.no_results")))
                .description(EmptyDescription::new().child(t!("Settings.no_results_description"))),
        )
    }

    fn render_sidebar(
        &self,
        state: &Entity<SettingsState>,
        filter: &SettingsFilter,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let selection = state.read(cx).selection.clone();
        let search_input = state.read(cx).search_input.clone();

        // Pages next to each other with the same section share a heading.
        // Pages with no section form groups with no heading.
        let mut sections: Vec<(Option<SharedString>, Vec<usize>)> = Vec::new();
        for page_ix in filter.visible_pages() {
            let section = self.pages[page_ix].section.clone();
            match sections.last_mut() {
                Some((last, pages)) if *last == section => pages.push(page_ix),
                _ => sections.push((section, vec![page_ix])),
            }
        }

        Sidebar::new("settings-sidebar")
            .w(relative(1.))
            .border_0()
            .refine_style(&self.sidebar_style)
            .collapsible(false)
            .collapsed(false)
            .header(
                div()
                    .w_full()
                    .debug_selector(|| "settings-search".into())
                    .refine_style(&self.header_style)
                    // The input passes on an Escape it has no use for. Clear a
                    // non-empty query with it; otherwise let it reach an enclosing
                    // dialog or window. On Android, Escape is the back button,
                    // which never edits a field.
                    .on_action({
                        let search_input = search_input.clone();
                        move |_: &Escape, window, cx| {
                            if search_input.read(cx).value().is_empty()
                                || cfg!(target_os = "android")
                            {
                                cx.propagate();
                                return;
                            }
                            search_input.update(cx, |input, cx| input.clean(window, cx));
                        }
                    })
                    .child(
                        Input::new(&search_input)
                            // `Input::h` sizes a multi-line box; the 30 px row
                            // height goes on the field's own style.
                            .map(|this| Styled::h(this, px(30.)))
                            .when_some(self.search_id.clone(), |this, id| this.id(id))
                            .prefix(IconName::Search)
                            .when_some(self.search_hint.clone(), |this, hint| {
                                this.suffix(hint(window, cx))
                            }),
                    ),
            )
            .children(sections.into_iter().map(|(section, pages)| {
                SidebarGroup::new(section.unwrap_or_default()).child(
                    // 30 px rows on a 32 px pitch.
                    SidebarMenu::new().gap(px(2.)).children(
                        pages
                            .into_iter()
                            .map(|page_ix| self.render_page_item(page_ix, &selection, filter, cx)),
                    ),
                )
            }))
    }

    fn render_page_item(
        &self,
        page_ix: usize,
        selection: &Entity<SettingsSelection>,
        filter: &SettingsFilter,
        cx: &App,
    ) -> SidebarMenuItem {
        let selected_index = selection.read(cx).index();
        let page = &self.pages[page_ix];
        let groups = &filter.groups[page_ix];
        // A tabbed page's tabs are its contents; its groups are not listed.
        let groups_listed = !self.flat_sidebar && groups.len() > 1 && page.tabs.is_empty();
        let is_page_active = selected_index.page_ix == page_ix
            && (selected_index.group_ix.is_none() || !groups_listed);
        // Going to a page opens its groups; clicking the title of
        // the page on display again folds or unfolds them.
        let is_page_shown = selected_index.page_ix == page_ix;
        // Every page and group row is a Tab stop, so the list can be walked
        // and opened without a pointer.
        SidebarMenuItem::new(page.title.clone())
            .focusable(true)
            .when_some(page.sidebar_id.clone(), |this, id| this.id(id))
            .click_to_open(!is_page_shown)
            .click_to_toggle(is_page_shown)
            .when_some(page.icon.clone(), |this, icon| this.icon(icon))
            .default_open(page.default_open)
            .active(is_page_active)
            .on_click({
                let selection = selection.clone();
                move |_, _, cx| {
                    selection.update(cx, |selection, cx| selection.select_page(page_ix, cx))
                }
            })
            .when(groups_listed, |this| {
                this.children(
                    groups
                        .iter()
                        .copied()
                        .filter(|&ix| page.groups[ix].title.is_some())
                        .map(|group_ix| {
                            let group = &page.groups[group_ix];
                            let is_active = selected_index.page_ix == page_ix
                                && selected_index.group_ix == Some(group_ix);
                            let title = group.title.clone().unwrap_or_default();

                            SidebarMenuItem::new(title)
                                .focusable(true)
                                .active(is_active)
                                .on_click({
                                    let selection = selection.clone();
                                    move |_, _, cx| {
                                        selection.update(cx, |selection, cx| {
                                            selection.select_group(page_ix, group_ix, cx)
                                        })
                                    }
                                })
                        }),
                )
            })
    }
}

impl Sizable for Settings {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

pub(super) struct SettingsState {
    pub(super) selection: Entity<SettingsSelection>,
    pub(super) search_input: Entity<InputState>,
}

/// Options for rendering setting item.
///
/// The fields are private and reached through the methods below, so that a new
/// one can be added without breaking the item renderers. The setters take
/// `self` by value, so a nested renderer narrows a copy of its parent options:
///
/// ```ignore
/// item.render_item(&options.with_item_ix(item_ix), window, cx)
/// ```
#[derive(Clone, Copy)]
pub struct RenderOptions {
    page_ix: usize,
    group_ix: usize,
    item_ix: usize,
    size: Size,
    group_variant: GroupBoxVariant,
    layout: Axis,
    disabled: bool,
}

impl RenderOptions {
    pub fn new() -> Self {
        Self {
            page_ix: 0,
            group_ix: 0,
            item_ix: 0,
            size: Size::default(),
            group_variant: GroupBoxVariant::default(),
            layout: Axis::Horizontal,
            disabled: false,
        }
    }

    pub fn with_page_ix(mut self, page_ix: usize) -> Self {
        self.page_ix = page_ix;
        self
    }

    pub fn with_group_ix(mut self, group_ix: usize) -> Self {
        self.group_ix = group_ix;
        self
    }

    pub fn with_item_ix(mut self, item_ix: usize) -> Self {
        self.item_ix = item_ix;
        self
    }

    pub fn with_size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn with_group_variant(mut self, group_variant: GroupBoxVariant) -> Self {
        self.group_variant = group_variant;
        self
    }

    pub fn with_layout(mut self, layout: Axis) -> Self {
        self.layout = layout;
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn page_ix(&self) -> usize {
        self.page_ix
    }

    pub fn group_ix(&self) -> usize {
        self.group_ix
    }

    pub fn item_ix(&self) -> usize {
        self.item_ix
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn group_variant(&self) -> GroupBoxVariant {
        self.group_variant
    }

    pub fn layout(&self) -> Axis {
        self.layout
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Settings {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let search_input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(t!("Settings.search_placeholder"))
                    .default_value("")
            });

            SettingsState {
                search_input,
                selection: match &self.selection {
                    Some(selection) => selection.clone(),
                    None => cx.new(|_| SettingsSelection::with_index(self.default_selected_index)),
                },
            }
        });
        // Follow the app's selection if it hands over a different one.
        if let Some(selection) = &self.selection
            && state.read(cx).selection != *selection
        {
            state.update(cx, |state, _| state.selection = selection.clone());
        }

        // The placeholder is localized when the state is created, and rebuilding
        // the state would lose the selected page, so follow a runtime locale
        // change here. `set_placeholder` notifies, so only write on a change.
        let placeholder = t!("Settings.search_placeholder");
        let search_input = state.read(cx).search_input.clone();
        if search_input.read(cx).presentation().placeholder() != &*placeholder {
            search_input.update(cx, |input, cx| {
                input.set_placeholder(placeholder, window, cx);
            });
        }

        let selection = state.read(cx).selection.clone();
        let pages = &self.pages;
        selection.update(cx, |selection, _| selection.resolve(pages));
        // A row asked for from code is shown even if the search would hide it.
        if let Some((page_ix, group_ix, item_ix)) = selection.read(cx).target_item() {
            let query = search_input.read(cx).value();
            let hidden = pages
                .get(page_ix)
                .and_then(|page| page.groups.get(group_ix)?.items.get(item_ix))
                .is_some_and(|item| !item.is_match(&query, cx));
            if hidden {
                search_input.update(cx, |input, cx| input.set_value("", window, cx));
            }
        }
        let query = search_input.read(cx).value();
        let filter = SettingsFilter::new(&self.pages, &query, cx);
        let previous = selection.read(cx).index();
        let selected = filter.selected_index(previous);
        if selected != previous {
            selection.update(cx, |selection, _| {
                if selected.page_ix != previous.page_ix {
                    selection.sub_pages.clear();
                }
                selection.index = selected;
                selection.scroll_to_group = None;
                selection.scroll_to_item = None;
            });
        }
        let options = RenderOptions::new()
            .with_size(self.size)
            .with_group_variant(self.group_variant);
        // The sidebar's page names grow with the text size, so its width does
        // too: at the default 16 px text it is the width asked for.
        let text_scale = sidebar_text_scale(cx.theme().font_size);
        let layout = cx.theme().layout;
        let range = self
            .sidebar_size_range
            .clone()
            .unwrap_or(layout.settings_sidebar_min_width..layout.settings_sidebar_max_width);
        let sidebar_size_range = range.start * text_scale..range.end * text_scale;
        let sidebar_width =
            self.sidebar_width.unwrap_or(layout.settings_sidebar_width) * text_scale;
        let sidebar = self
            .render_sidebar(&state, &filter, window, cx)
            .into_any_element();

        let panel = self.panel;
        let (window_bg, page_bg, border) = {
            let theme = cx.theme();
            (theme.sidebar, theme.background, theme.border)
        };
        // When the text size changes while the sidebar has a width of its own,
        // from a drag or an earlier frame, scale that width with the text.
        let resizable_state = window.use_keyed_state(
            SharedString::from(format!("{}-sidebar", self.id)),
            cx,
            |_, _| ResizableState::default(),
        );
        let drawn_scale = window.use_keyed_state(
            SharedString::from(format!("{}-sidebar-text-scale", self.id)),
            cx,
            |_, _| text_scale,
        );
        let previous_scale = *drawn_scale.read(cx);
        if previous_scale != text_scale {
            drawn_scale.update(cx, |scale, _| *scale = text_scale);
            // After this frame, which gives the panel its new resize range.
            let resizable_state = resizable_state.clone();
            window.defer(cx, move |window, cx| {
                resizable_state.update(cx, |state, cx| {
                    if let Some(&width) = state.sizes().first() {
                        state.resize_panel(0, width * (text_scale / previous_scale), window, cx);
                    }
                });
                window.refresh();
            });
        }
        let resizable = h_resizable(self.id.clone())
            .with_state(&resizable_state)
            .child(
                resizable_panel()
                    .size(sidebar_width)
                    .size_range(sidebar_size_range)
                    .child(sidebar),
            )
            .child(
                resizable_panel().child(
                    // On a panel the pages sit on a sheet in the page colour, inset from the
                    // window's grey; elsewhere they fill the space.
                    div()
                        .size_full()
                        .when(panel, |this| this.py_2().pr_2())
                        .child(
                            div()
                                .size_full()
                                .when(panel, |this| {
                                    this.bg(page_bg)
                                        .border_1()
                                        .border_color(border)
                                        .rounded(corner::xl(cx))
                                        .overflow_hidden()
                                        .debug_selector(|| "settings-panel".into())
                                })
                                .child(container_query(move |size, window, cx| {
                                    let options = options.with_layout(
                                        if size.width <= STACKED_LAYOUT_MAX_WIDTH {
                                            Axis::Vertical
                                        } else {
                                            Axis::Horizontal
                                        },
                                    );
                                    self.render_active_page(&state, &filter, &options, window, cx)
                                })),
                        ),
                ),
            );
        div()
            .size_full()
            .when(panel, |this| this.bg(window_bg))
            .child(resizable)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tests_nav.rs"]
mod tests_nav;

#[cfg(test)]
#[path = "tests_layout.rs"]
mod tests_layout;
