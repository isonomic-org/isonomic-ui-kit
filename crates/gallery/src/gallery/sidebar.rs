// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sidebar: the search, the library, the documentation, the design
//! system, and every component by name.

use super::chrome::{Chrome, Glyph, label, menu_item, menu_panel, menu_title, text};
use super::*;
use crate::categories::Category;
use isonomic_ui::assets::IconName;
use isonomic_ui::component::Icon;

/// The room between the sidebar's edges and its rows.
const SIDEBAR_PADDING: Pixels = px(10.);

/// A row's height, and the room between rows.
const ROW_HEIGHT: Pixels = px(28.);
const ROW_GAP: Pixels = px(2.);

/// Where a row under another starts its label: past the room of a chevron,
/// so that it lines up with the label of the row above.
const CHILD_INDENT: Pixels = px(32.);

use super::library::LibraryTab;

/// A row under Design System: a page of the documentation, or a story by
/// its panel key, under a title of its own.
#[derive(Clone, Copy)]
enum DesignEntry {
    Doc(DocPage),
    Story(&'static str, &'static str),
}

/// The rows under Design System, in order.
const DESIGN_ENTRIES: [DesignEntry; 10] = [
    DesignEntry::Doc(DocPage::Overview),
    DesignEntry::Story("theme_colors", "Colors"),
    DesignEntry::Story("typography", "Typography"),
    DesignEntry::Doc(DocPage::Radius),
    DesignEntry::Doc(DocPage::Shadows),
    DesignEntry::Doc(DocPage::Spacing),
    DesignEntry::Doc(DocPage::Motion),
    DesignEntry::Story("icon", "Iconography"),
    DesignEntry::Doc(DocPage::Focus),
    DesignEntry::Doc(DocPage::Layers),
];

/// A row of the sidebar's first groups: its icon, its label and what comes
/// after it.
fn nav_row(
    id: impl Into<ElementId>,
    glyph: Glyph,
    title: &'static str,
    selected: bool,
    chrome: &Chrome,
) -> Stateful<Div> {
    let chrome = *chrome;
    div()
        .id(id)
        .h(ROW_HEIGHT)
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(8.))
        .pr(px(6.))
        .rounded(px(6.))
        .cursor_pointer()
        .when(selected, |this| this.bg(chrome.selected))
        .hover(move |this| {
            this.bg(if selected {
                chrome.selected
            } else {
                chrome.hover
            })
        })
        .active(move |this| this.bg(chrome.pressed))
        .child(glyph.icon(16., chrome.icon))
        .child(label(title, chrome.ink))
}

/// The row of a category of components: like [`nav_row`], led by the
/// category's own icon.
fn group_row(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    chrome: &Chrome,
) -> Stateful<Div> {
    let chrome = *chrome;
    div()
        .id(id)
        .h(ROW_HEIGHT)
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(8.))
        .pr(px(6.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |this| this.bg(chrome.hover))
        .active(move |this| this.bg(chrome.pressed))
        .child(
            Icon::new(icon)
                .size(px(16.))
                .flex_none()
                .text_color(chrome.icon),
        )
        .child(
            label(title, chrome.ink)
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis(),
        )
}

/// A row under a group: its label alone, softer until it is chosen.
pub(super) fn child_row(
    id: impl Into<ElementId>,
    title: SharedString,
    selected: bool,
    chrome: &Chrome,
) -> Stateful<Div> {
    let chrome = *chrome;
    div()
        .id(id)
        .h(ROW_HEIGHT)
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .pl(CHILD_INDENT)
        .pr(px(6.))
        .rounded(px(6.))
        .cursor_pointer()
        .when(selected, |this| this.bg(chrome.selected))
        .hover(move |this| {
            this.bg(if selected {
                chrome.selected
            } else {
                chrome.hover
            })
        })
        .active(move |this| this.bg(chrome.pressed))
        .child(
            text(
                13.,
                20.,
                FontWeight::NORMAL,
                if selected { chrome.ink } else { chrome.muted },
            )
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .child(title),
        )
}

/// A little more room under the last row of a group folded open.
fn group_end() -> AnyElement {
    div().h(px(3.)).flex_none().into_any_element()
}

fn chevron(open: bool, chrome: &Chrome) -> impl IntoElement {
    if open {
        Glyph::ChevronDown
    } else {
        Glyph::ChevronRight
    }
    .icon(14., chrome.chevron)
}

impl Gallery {
    pub(super) fn render_sidebar(
        &self,
        chrome: &Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let page = self.page;
        let docs_open = self.open.contains(&Fold::Docs);
        let design_open = self.open.contains(&Fold::DesignSystem);

        let library_open = self.open.contains(&Fold::Library);
        let ch = *chrome;
        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(
            nav_row(
                "nav-library",
                Glyph::Library,
                "Library",
                page == Page::Library && self.library_tab() == LibraryTab::All,
                chrome,
            )
            .child(
                div()
                    .id("nav-library-fold")
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(move |this| this.bg(ch.hover))
                    .active(move |this| this.bg(ch.pressed))
                    .child(chevron(library_open, chrome))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_fold(Fold::Library, cx)
                    })),
            )
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_library_tab(LibraryTab::All, cx);
                this.open.insert(Fold::Library);
            }))
            .into_any_element(),
        );
        if library_open {
            for tab in LibraryTab::ALL.into_iter().skip(1) {
                let count = self.library_tab_count(tab, cx);
                rows.push(
                    child_row(
                        SharedString::from(format!("nav-library-{}", tab.label())),
                        tab.label().into(),
                        page == Page::Library && self.library_tab() == tab,
                        chrome,
                    )
                    .child(
                        text(12., 16., FontWeight::NORMAL, chrome.chevron)
                            .ml(px(6.))
                            .child(count.to_string()),
                    )
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.set_library_tab(tab, cx)))
                    .into_any_element(),
                );
            }
            rows.push(group_end());
        }
        rows.push(
            nav_row("nav-docs", Glyph::BookOpen, "Docs", false, chrome)
                .child(chevron(docs_open, chrome))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.toggle_fold(Fold::Docs, cx)))
                .into_any_element(),
        );
        if docs_open {
            for doc in DocPage::DOCS {
                rows.push(self.doc_row(doc, chrome, cx));
            }
            rows.push(group_end());
        }
        rows.push(
            nav_row("nav-design", Glyph::Palette, "Design System", false, chrome)
                .child(chevron(design_open, chrome))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.toggle_fold(Fold::DesignSystem, cx)))
                .into_any_element(),
        );
        if design_open {
            for entry in DESIGN_ENTRIES {
                match entry {
                    DesignEntry::Doc(doc) => rows.push(self.doc_row(doc, chrome, cx)),
                    DesignEntry::Story(key, title) => {
                        if let Some(ix) = self.story_of_key(key, cx) {
                            rows.push(self.story_row_titled(ix, title.into(), chrome, cx));
                        }
                    }
                }
            }
            rows.push(group_end());
        }

        // Each category of components is a group of its own, beside the
        // library, the documentation and the design system.
        let components = self.shelf_stories(Shelf::Components, cx);
        let groups = Category::ALL
            .into_iter()
            .map(Some)
            .chain([None])
            .map(|category| {
                let members: Vec<usize> = components
                    .iter()
                    .copied()
                    .filter(|ix| self.category_of(&self.stories[*ix]) == category)
                    .collect();
                (category, members)
            })
            .filter(|(_, members)| !members.is_empty());
        for (category, members) in groups {
            let fold = Fold::Category(category);
            let open = self.open.contains(&fold);
            let title = category.map_or("Other", Category::label);
            let icon = category.map_or(IconName::Folder, Category::icon);
            rows.push(
                group_row(
                    SharedString::from(format!("nav-category-{title}")),
                    icon,
                    title,
                    chrome,
                )
                .child(
                    text(12., 16., FontWeight::NORMAL, chrome.chevron)
                        .ml(px(-2.))
                        .child(members.len().to_string()),
                )
                .child(chevron(open, chrome))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_fold(fold, cx)))
                .into_any_element(),
            );
            if open {
                rows.extend(members.into_iter().map(|ix| self.story_row(ix, chrome, cx)));
                rows.push(group_end());
            }
        }

        v_flex()
            .id("gallery-sidebar")
            .w(SIDEBAR_WIDTH)
            .flex_none()
            .h_full()
            .child(
                div()
                    .flex_none()
                    .pt(px(10.))
                    .px(SIDEBAR_PADDING)
                    .child(self.render_search(chrome, window, cx)),
            )
            .child(
                v_flex()
                    .id("sidebar-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(SIDEBAR_PADDING)
                    .pt(px(11.))
                    .pb(px(16.))
                    .gap(ROW_GAP)
                    .children(rows),
            )
    }

    /// The row of a page of the documentation.
    fn doc_row(&self, doc: DocPage, chrome: &Chrome, cx: &mut Context<Self>) -> AnyElement {
        child_row(
            SharedString::from(format!("nav-doc-{}", doc.title())),
            doc.title().into(),
            self.page == Page::Doc(doc),
            chrome,
        )
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.show_doc(doc, cx)))
        .into_any_element()
    }

    /// The row of the story at `ix`.
    fn story_row(&self, ix: usize, chrome: &Chrome, cx: &mut Context<Self>) -> AnyElement {
        let name = self.stories[ix].read(cx).name.clone();
        self.story_row_titled(ix, name, chrome, cx)
    }

    /// The row of the story at `ix`, under the title `name`.
    fn story_row_titled(
        &self,
        ix: usize,
        name: SharedString,
        chrome: &Chrome,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        child_row(
            ElementId::NamedInteger("nav-story".into(), ix as u64),
            name,
            self.page == Page::Story(ix),
            chrome,
        )
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.show_story(ix, cx)))
        .into_any_element()
    }

    /// The Style menu, under the control `menu` belongs to.
    pub(super) fn style_menu(
        &self,
        menu: Menu,
        chrome: &Chrome,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current = self.style;
        deferred(
            anchored().snap_to_window().child(
                menu_panel(230., chrome)
                    .id(SharedString::from(format!("{menu:?}-menu")))
                    .mt(px(7.))
                    .occlude()
                    .on_mouse_down_out(cx.listener(move |this, _, _, cx| this.close_menu(menu, cx)))
                    .child(menu_title("Style", chrome))
                    .child(
                        v_flex()
                            .gap(px(1.))
                            .children(Style::ALL.into_iter().map(|style| {
                                let on = style == current;
                                menu_item(
                                    SharedString::from(format!("style-{}", style.label())),
                                    style.label(),
                                    on,
                                    chrome,
                                )
                                .when(cfg!(test), |this| {
                                    this.debug_selector(|| style.label().to_string())
                                })
                                .h(px(48.))
                                .child(
                                    text(12., 16., FontWeight::NORMAL, chrome.faint)
                                        .absolute()
                                        .left(px(10.))
                                        .bottom(px(6.))
                                        .whitespace_nowrap()
                                        .child(style.description()),
                                )
                                .relative()
                                .pb(px(16.))
                                .cursor_pointer()
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.set_style(style, cx)),
                                )
                            })),
                    ),
            ),
        )
        .with_priority(1)
    }
}
