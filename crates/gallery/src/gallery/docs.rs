// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The documentation's pages, under Docs and under Design System: each page
//! a list of [`Block`]s, drawn in one column under its path and its title,
//! and closed by cards that lead on to the next pages.

use super::chrome::{Chrome, Glyph, body, label, text};
use super::doc_blocks::{
    code_box, corner_samples, file_head, heading, paragraph, swatch_grid, table,
};
use super::page::{COLUMN_WIDTH, breadcrumb, page_title};
use super::*;

/// The group of the sidebar a page of the documentation is listed under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocGroup {
    Docs,
    DesignSystem,
}

/// A page of the documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocPage {
    Introduction,
    Installation,
    Theming,
    Accessibility,
    UsingWithAi,
    AgentComponents,
    Changelog,
    Overview,
    Radius,
    Shadows,
    Spacing,
    Motion,
    Focus,
    Layers,
}

impl DocPage {
    /// The pages under Docs, in the sidebar's order.
    pub const DOCS: [DocPage; 7] = [
        DocPage::Introduction,
        DocPage::Installation,
        DocPage::Theming,
        DocPage::Accessibility,
        DocPage::UsingWithAi,
        DocPage::AgentComponents,
        DocPage::Changelog,
    ];

    /// The pages of the design system the documentation writes; the
    /// colours, the type and the icons are stories of their own.
    pub const DESIGN: [DocPage; 7] = [
        DocPage::Overview,
        DocPage::Radius,
        DocPage::Shadows,
        DocPage::Spacing,
        DocPage::Motion,
        DocPage::Focus,
        DocPage::Layers,
    ];

    pub fn title(self) -> &'static str {
        match self {
            DocPage::Introduction => "Introduction",
            DocPage::Installation => "Installation",
            DocPage::Theming => "Theming",
            DocPage::Accessibility => "Accessibility",
            DocPage::UsingWithAi => "Using components",
            DocPage::AgentComponents => "Agent components",
            DocPage::Changelog => "Changelog",
            DocPage::Overview => "Overview",
            DocPage::Radius => "Radius",
            DocPage::Shadows => "Shadows",
            DocPage::Spacing => "Spacing",
            DocPage::Motion => "Motion",
            DocPage::Focus => "Focus",
            DocPage::Layers => "Layers",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            DocPage::Introduction => {
                "What Isonomic UI is, how it is organized and how to read a component page."
            }
            DocPage::Installation => {
                "Add the library to an app with Cargo, from its repository or a local copy."
            }
            DocPage::Theming => {
                "Change the colours, type, corners and motion of every component with one theme, in light and dark."
            }
            DocPage::Accessibility => "Keyboard support, focus handling and reduced motion.",
            DocPage::UsingWithAi => {
                "Find component guides, working examples, and source files."
            }
            DocPage::AgentComponents => {
                "The components for agent and assistant apps – which part fits where, how to wire it to a run, and a review checklist."
            }
            DocPage::Changelog => "Where to read what changed in the library.",
            DocPage::Overview => "The tokens and primitives behind every Isonomic UI component.",
            DocPage::Radius => {
                "The two radius tokens of Isonomic UI: controls, and the containers they sit in."
            }
            DocPage::Shadows => {
                "The levels of elevation: cards and fields on the page, menus and dialogs above it."
            }
            DocPage::Spacing => {
                "The steps Isonomic UI spaces with – gaps and padding on a 2px grid – and the heights of its controls."
            }
            DocPage::Motion => {
                "How Isonomic UI moves: the easing curves, the durations, and the few patterns every component reuses."
            }
            DocPage::Focus => {
                "The one keyboard focus ring of Isonomic UI – colour, width and gap – and where it sits inside or outside."
            }
            DocPage::Layers => {
                "How Isonomic UI stacks things: deferred overlays above the page, and nothing else that competes."
            }
        }
    }

    pub fn group(self) -> DocGroup {
        if Self::DESIGN.contains(&self) {
            DocGroup::DesignSystem
        } else {
            DocGroup::Docs
        }
    }
}

/// A run of a paragraph.
pub(super) enum Run {
    Plain(&'static str),
    /// A name, in full ink.
    Strong(&'static str),
    /// A name from the code, on a soft fill.
    Code(&'static str),
    /// Text worked out when the page is drawn, such as a value of the theme.
    Owned(String),
}

/// A part of a page.
pub(super) enum Block {
    Heading(&'static str),
    /// A line under a heading that says what the part is about.
    Lead(&'static str),
    Paragraph(Vec<Run>),
    Bullets(Vec<Vec<Run>>),
    /// A code box with the file's name, if it has one, over the code.
    Code(Option<&'static str>, String),
    /// A table: its heads, then its rows, each cell plain text.
    Table(Vec<&'static str>, Vec<Vec<String>>),
    /// The box with the two ways to add the crate, one tab each.
    InstallBox,
    /// Every category with its components.
    CategoryTable,
    /// Swatches: a name, its use and its colour.
    Swatches(Vec<(&'static str, &'static str, Hsla)>),
    /// Samples of the corners: a name, its value and its use.
    Corners(Vec<(&'static str, Pixels, &'static str)>),
    /// A button that opens a page on the web.
    Link(&'static str, String),
}

pub(super) use Run::{Code, Owned, Plain, Strong};

impl Gallery {
    pub(super) fn render_doc(
        &self,
        doc: DocPage,
        chrome: &Chrome,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let to_first = cx.entity();
        let (group, first) = match doc.group() {
            DocGroup::Docs => ("Docs", DocPage::Introduction),
            DocGroup::DesignSystem => ("Design System", DocPage::Overview),
        };
        let crumbs: Vec<(SharedString, Option<Box<dyn Fn(&mut Window, &mut App)>>)> = vec![
            (
                group.into(),
                Some(Box::new(move |_, cx| {
                    to_first.update(cx, |this, cx| this.show_doc(first, cx))
                })),
            ),
            (doc.title().into(), None),
        ];
        let blocks = doc_blocks(doc, cx);
        let chrome = *chrome;
        let mut parts: Vec<AnyElement> = Vec::new();
        let mut first_heading = true;
        let mut gap_before = 9.;
        for (ix, block) in blocks.into_iter().enumerate() {
            let element = match block {
                Block::Heading(title) => {
                    let heading = heading(title, first_heading, &chrome).into_any_element();
                    first_heading = false;
                    gap_before = 9.;
                    parts.push(heading);
                    continue;
                }
                Block::Lead(words) => body(14., 22., chrome.ink).child(words).into_any_element(),
                Block::Paragraph(runs) => paragraph(runs, &chrome).into_any_element(),
                Block::Bullets(items) => v_flex()
                    .gap(px(6.))
                    .children(items.into_iter().map(|runs| {
                        h_flex()
                            .items_start()
                            .gap(px(10.))
                            .child(
                                div()
                                    .mt(px(9.))
                                    .size(px(4.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(chrome.faint),
                            )
                            .child(paragraph(runs, &chrome).flex_1().min_w_0())
                    }))
                    .into_any_element(),
                Block::Code(file, code) => code_box(
                    ElementId::NamedInteger("doc-code".into(), ix as u64),
                    file.map(|file| file_head(file, &chrome)),
                    code,
                    &chrome,
                )
                .into_any_element(),
                Block::Table(heads, rows) => table(heads, rows, &chrome).into_any_element(),
                Block::InstallBox => self.install_box(&chrome, cx).into_any_element(),
                Block::CategoryTable => self.category_table(&chrome, cx).into_any_element(),
                Block::Swatches(swatches) => swatch_grid(swatches, &chrome).into_any_element(),
                Block::Corners(corners) => corner_samples(corners, &chrome).into_any_element(),
                Block::Link(title, url) => h_flex()
                    .child(
                        h_flex()
                            .id(ElementId::NamedInteger("doc-link".into(), ix as u64))
                            .h(px(32.))
                            .px(px(12.))
                            .gap(px(6.))
                            .rounded(px(16.))
                            .bg(chrome.raised)
                            .border_1()
                            .border_color(chrome.stage_border)
                            .cursor_pointer()
                            .hover(move |this| {
                                this.bg(chrome.stage)
                                    .border_color(chrome.raised_border_hover)
                            })
                            .active(move |this| this.bg(chrome.selected))
                            .child(
                                isonomic_ui::component::Icon::new(
                                    isonomic_ui::component::IconName::Github,
                                )
                                .size(px(14.))
                                .text_color(chrome.ink),
                            )
                            .child(label(title, chrome.ink))
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    )
                    .into_any_element(),
            };
            parts.push(div().mt(px(gap_before)).child(element).into_any_element());
            gap_before = 12.;
        }

        div()
            .id("doc-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.page_scroll)
            .child(
                v_flex()
                    .w(COLUMN_WIDTH)
                    .max_w_full()
                    .mx_auto()
                    .pt(px(38.))
                    .pb(px(64.))
                    .child(breadcrumb(crumbs, &chrome))
                    .child(page_title(doc.title(), doc.description(), &chrome))
                    .children(parts)
                    .child(self.next_steps(next_pages(doc), &chrome, cx)),
            )
    }

    /// Cards that lead on from a page, each with the page's name and what
    /// it is about.
    fn next_steps(
        &self,
        pages: Vec<DocPage>,
        chrome: &Chrome,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let chrome = *chrome;
        v_flex().child(heading("Next steps", false, &chrome)).child(
            h_flex()
                .mt(px(14.))
                .gap(px(12.))
                .items_start()
                .children(pages.into_iter().map(|page| {
                    v_flex()
                        .id(SharedString::from(format!("next-{}", page.title())))
                        .flex_1()
                        .min_w_0()
                        .min_h(px(96.))
                        .p(px(14.))
                        .gap(px(4.))
                        .rounded(px(12.))
                        .bg(chrome.raised)
                        .border(px(0.5))
                        .border_color(chrome.rule)
                        .shadow(chrome.raised_shadow())
                        .cursor_pointer()
                        .hover(move |this| this.border_color(chrome.raised_border_hover))
                        .active(move |this| this.bg(chrome.stage))
                        .child(
                            h_flex()
                                .justify_between()
                                .child(label(page.title(), chrome.strong))
                                .child(Glyph::ChevronRight.icon(14., chrome.faint)),
                        )
                        .child(body(13., 20., chrome.muted).child(page.description()))
                        .on_click(cx.listener(move |this, _, _, cx| this.show_doc(page, cx)))
                })),
        )
    }

    /// Every category with the names of its components.
    fn category_table(&self, chrome: &Chrome, cx: &App) -> impl IntoElement {
        let rows: Vec<Vec<String>> = Category::ALL
            .iter()
            .filter_map(|category| {
                let mut names: Vec<SharedString> = self
                    .stories
                    .iter()
                    .filter(|story| {
                        self.shelf(story) == Shelf::Components
                            && self.categories.get(&story.entity_id()) == Some(category)
                    })
                    .map(|story| story.read(cx).name.clone())
                    .collect();
                if names.is_empty() {
                    return None;
                }
                names.sort();
                Some(vec![category.label().to_string(), names.join(", ")])
            })
            .collect();
        table(vec!["Category", "Components"], rows, chrome)
    }

    /// The box with the two ways to add the crate: a command, or a line of
    /// Cargo.toml.
    fn install_box(&self, chrome: &Chrome, cx: &mut Context<Self>) -> impl IntoElement {
        let chrome = *chrome;
        let repository = crate::doc_sections::REPOSITORY;
        let tab = self.install_tab;
        let tabs =
            h_flex()
                .m(px(8.))
                .mb(px(0.))
                .h(px(28.))
                .p(px(2.))
                .gap(px(2.))
                .rounded(px(14.))
                .bg(chrome.tray)
                .w_auto()
                .children(["cargo add", "Cargo.toml"].into_iter().enumerate().map(
                    |(ix, title)| {
                        let on = ix == tab;
                        div()
                            .id(ElementId::NamedInteger("install-tab".into(), ix as u64))
                            .h(px(24.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .rounded(px(12.))
                            .when(on, |this| this.bg(chrome.selected))
                            .when(!on, |this| {
                                this.cursor_pointer()
                                    .hover(move |this| this.bg(chrome.hover))
                                    .active(move |this| this.bg(chrome.pressed))
                            })
                            .child(
                                text(
                                    12.,
                                    16.,
                                    FontWeight::MEDIUM,
                                    if on { chrome.ink } else { chrome.muted },
                                )
                                .child(title),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.install_tab = ix;
                                cx.notify();
                            }))
                    },
                ));
        let add = if tab == 0 {
            format!("cargo add isonomic-ui --git {repository}")
        } else {
            format!("[dependencies]\nisonomic-ui = {{ git = \"{repository}\" }}")
        };
        code_box(
            "install-box",
            Some(h_flex().child(tabs).into_any_element()),
            add,
            &chrome,
        )
    }
}

/// The pages the cards at the foot of `doc` lead to.
pub(super) fn next_pages(doc: DocPage) -> Vec<DocPage> {
    use DocPage::*;
    match doc {
        Introduction => vec![Installation, Theming, UsingWithAi],
        Installation => vec![Introduction, Theming, Accessibility],
        Theming => vec![Overview, Accessibility, Installation],
        Accessibility => vec![Focus, Motion, Theming],
        UsingWithAi => vec![AgentComponents, Installation, Introduction],
        AgentComponents => vec![UsingWithAi, Theming, Accessibility],
        Changelog => vec![Introduction, Installation, Theming],
        _ => {
            let at = DocPage::DESIGN
                .iter()
                .position(|page| *page == doc)
                .unwrap_or(0);
            (1..=3)
                .map(|step| DocPage::DESIGN[(at + step) % DocPage::DESIGN.len()])
                .collect()
        }
    }
}

/// The parts of `doc`.
fn doc_blocks(doc: DocPage, cx: &App) -> Vec<Block> {
    match doc.group() {
        DocGroup::Docs => super::doc_pages::blocks(doc, cx),
        DocGroup::DesignSystem => super::foundations::blocks(doc, cx),
    }
}
