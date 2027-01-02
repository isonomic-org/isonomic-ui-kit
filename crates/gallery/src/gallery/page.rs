// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The panel's header, and the page of one component: where it sits, its
//! name and what it is, the line that installs it, and its demo or its code
//! over its documentation.

use super::chrome::{Chrome, Glyph, body, icon_button, label, logo_mark, picker, pill, text};
use super::library::LibraryTab;
use super::page_controls::{copy_button, install_line, mode_tray, tab_item};
use super::*;

/// The width of a page's column: centred in the panel.
pub(super) const COLUMN_WIDTH: Pixels = px(894.);

/// The room between the panel's sides and its header.
const HEADER_INSET: Pixels = px(29.);

/// The demo's stage and the code's panel: their height and corners.
const STAGE_HEIGHT: Pixels = px(520.);
const STAGE_RADIUS: Pixels = px(18.);

/// The source of the story struct `klass`, the file it is in, and whether it
/// shows a component of `isonomic-ui-extra`.
pub(super) fn story_source(klass: &str) -> Option<(&'static str, bool, &'static str)> {
    crate::STORY_SOURCES
        .iter()
        .find(|(name, ..)| *name == klass)
        .map(|(_, file, extra, source)| (*file, *extra, *source))
}

/// The command that adds the crate a component is in to an app.
pub(super) fn install_command(extra: bool) -> String {
    let krate = if extra {
        "isonomic-ui-extra"
    } else {
        "isonomic-ui"
    };
    format!(
        "cargo add {krate} --git {}",
        crate::doc_sections::REPOSITORY
    )
}

/// A page's path, its last part the page itself. Each earlier part may be
/// pressed.
pub(super) fn breadcrumb(
    parts: Vec<(SharedString, Option<Box<dyn Fn(&mut Window, &mut App)>>)>,
    chrome: &Chrome,
) -> impl IntoElement {
    let chrome = *chrome;
    let last = parts.len().saturating_sub(1);
    h_flex()
        .h(px(20.))
        .children(
            parts
                .into_iter()
                .enumerate()
                .map(move |(ix, (title, on_click))| {
                    let current = ix == last;
                    let group: SharedString = format!("crumb-{ix}").into();
                    let pressable = on_click.is_some();
                    let part = div()
                        .id(ElementId::NamedInteger("crumb".into(), ix as u64))
                        .rounded(px(4.))
                        .child(
                            text(
                                13.,
                                20.,
                                if current {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                },
                                if current { chrome.strong } else { chrome.faint },
                            )
                            .whitespace_nowrap()
                            // The words carry their own colour, so the
                            // crumb's hover reaches them through its group.
                            .when(pressable, |this| {
                                this.group_hover(group.clone(), move |this| {
                                    this.text_color(chrome.ink)
                                })
                            })
                            .child(title),
                        )
                        .when_some(on_click, |this, on_click| {
                            this.group(group)
                                .px(px(3.))
                                .mx(px(-3.))
                                .cursor_pointer()
                                .hover(move |this| this.bg(chrome.hover))
                                .active(move |this| this.bg(chrome.pressed))
                                .on_click(move |_, window, cx| on_click(window, cx))
                        });
                    h_flex().child(part).when(!current, |this| {
                        this.child(
                            div()
                                .w(px(20.))
                                .flex()
                                .justify_center()
                                .child(Glyph::CaretRight.icon(12., chrome.muted)),
                        )
                    })
                }),
        )
}

/// A page's name, over what it is.
pub(super) fn page_title(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    chrome: &Chrome,
) -> impl IntoElement {
    v_flex()
        .child(
            text(32., 42., FontWeight::SEMIBOLD, chrome.strong)
                .mt(px(16.))
                .child(title.into()),
        )
        .child(
            body(16., 24., chrome.muted)
                .mt(px(10.))
                .child(description.into()),
        )
}

impl Gallery {
    /// The panel's header with the app's mark, display controls and repository link.
    pub(super) fn render_header(
        &self,
        chrome: &Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let dark = chrome.dark;
        let width = self.panel_width(window);
        // Keep the controls together even with the sidebar open at minimum width.
        let compact = width < px(380.);
        let style_open = self.menu == Some(Menu::HeaderStyle);
        let style = if compact {
            icon_button("header-style", Glyph::Palette, 28., 16., style_open, chrome)
        } else {
            picker(
                "header-style",
                Glyph::Palette,
                "Style",
                self.style.label(),
                28.,
                style_open,
                chrome,
            )
            .gap(px(8.))
        }
        .role(Role::Button)
        .aria_label(format!("Style, {}", self.style.label()))
        .aria_expanded(style_open)
        .when(cfg!(test), |this| {
            this.debug_selector(|| "header-style".into())
        })
        .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::HeaderStyle, cx)));
        h_flex()
            .id("panel-header")
            .flex_none()
            .h(px(28.))
            .mt(px(17.))
            .px(if width < px(432.) {
                px(8.)
            } else {
                HEADER_INSET
            })
            .justify_between()
            .child(h_flex().gap(px(8.)).child(logo_mark(20., chrome)).when(
                width >= px(520.),
                |this| {
                    this.child(
                        text(15., 20., FontWeight::NORMAL, chrome.strong).child("Isonomic UI"),
                    )
                },
            ))
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(3.))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .child(style)
                            .when(style_open, |this| {
                                this.child(self.style_menu(Menu::HeaderStyle, chrome, cx))
                            }),
                    )
                    .when_some(
                        self.title_menus
                            .as_ref()
                            .map(|(_, settings)| settings.clone()),
                        |this, settings| this.child(settings),
                    )
                    .child(mode_tray("header-mode", dark, chrome))
                    .child(
                        pill("repository", chrome)
                            .role(Role::Link)
                            .aria_label("GitHub")
                            .when(cfg!(test), |this| {
                                this.debug_selector(|| "header-repository".into())
                            })
                            .gap(px(4.))
                            .pl(if compact { px(7.) } else { px(8.) })
                            .pr(if compact { px(7.) } else { px(10.) })
                            .child(
                                isonomic_ui::component::Icon::new(
                                    isonomic_ui::component::IconName::Github,
                                )
                                .size(px(15.))
                                .text_color(chrome.ink),
                            )
                            .when(!compact, |this| this.child(label("GitHub", chrome.ink)))
                            .cursor_pointer()
                            .on_click(|_, _, cx| cx.open_url(crate::doc_sections::REPOSITORY)),
                    ),
            )
    }

    /// The page of the story at `ix`.
    pub(super) fn render_story(
        &self,
        ix: usize,
        chrome: &Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let container = self.stories[ix].clone();
        let story = container.read(cx);
        let name = story.name.clone();
        let description = story.description.clone();
        let klass = story.story_klass.clone().unwrap_or_default();
        let scroll = story.scroll_handle.clone();
        let docs = story.docs.clone();
        let view = story.story.clone();
        let paddings = story.paddings;
        let source = story_source(&klass);
        let command = install_command(source.is_some_and(|(_, extra, _)| extra));
        let category = self.categories.get(&container.entity_id()).copied();
        let saved = self.saved.contains(&name);
        let entity = cx.entity();

        let mut crumbs: Vec<(SharedString, Option<Box<dyn Fn(&mut Window, &mut App)>>)> =
            Vec::new();
        let to_library = entity.clone();
        crumbs.push((
            "Components".into(),
            Some(Box::new(move |_, cx| {
                to_library.update(cx, |this, cx| this.set_library_tab(LibraryTab::All, cx))
            })),
        ));
        if let Some(category) = category {
            let to_section = entity;
            crumbs.push((
                category.label().into(),
                Some(Box::new(move |_, cx| {
                    to_section.update(cx, |this, cx| {
                        // The section on its own, without the filters of
                        // the tab the library last showed.
                        this.kind_filter = None;
                        this.saved_only = false;
                        this.section = Some(category);
                        this.show_library(cx)
                    })
                })),
            ));
        }
        crumbs.push((name.clone(), None));

        let stage = match self.tab {
            Tab::Preview => self.render_stage(view, paddings, chrome).into_any_element(),
            Tab::Code => super::code::code_panel(source, chrome, window, cx).into_any_element(),
        };

        div()
            .id("story-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(
                v_flex()
                    .w(COLUMN_WIDTH)
                    .max_w_full()
                    .mx_auto()
                    .pt(px(38.))
                    .pb(px(48.))
                    .px(px(0.))
                    .child(breadcrumb(crumbs, chrome))
                    .child(page_title(name.clone(), description, chrome))
                    .child(
                        h_flex()
                            .mt(px(16.))
                            .gap(px(10.))
                            .child(install_line(command, chrome))
                            .child(self.save_button(name, saved, chrome, cx)),
                    )
                    .child(self.render_toolbar(ix, source, chrome, cx))
                    .child(div().mt(px(12.)).child(stage))
                    .when_some(docs.filter(|_| self.tab == Tab::Preview), |this, docs| {
                        this.child(div().mt(px(40.)).child(docs))
                    })
                    .child(self.render_related(ix, chrome, window, cx)),
            )
    }

    /// The bookmark that saves a component to the library's saved ones.
    fn save_button(
        &self,
        name: SharedString,
        saved: bool,
        chrome: &Chrome,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let chrome = *chrome;
        h_flex()
            .id("save")
            .h(px(34.))
            .pl(px(10.))
            .pr(px(12.))
            .gap(px(6.))
            .rounded(px(17.))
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
                if saved {
                    Glyph::BookmarkFilled
                } else {
                    Glyph::Bookmark
                }
                .icon(14., if saved { chrome.ink } else { chrome.muted }),
            )
            .child(label(
                if saved { "Saved" } else { "Save" },
                if saved { chrome.ink } else { chrome.muted },
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.saved.remove(&name) {
                    this.saved.insert(name.clone());
                }
                cx.notify();
            }))
    }

    /// The row over the stage: the Preview and Code tabs, then the tools.
    fn render_toolbar(
        &self,
        ix: usize,
        source: Option<(&'static str, bool, &'static str)>,
        chrome: &Chrome,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tab = self.tab;
        let style_open = self.menu == Some(Menu::PreviewStyle);
        let dark = chrome.dark;
        let chrome_copy = *chrome;

        h_flex()
            .mt(px(30.))
            .justify_between()
            .child(
                h_flex()
                    .id("tabs")
                    .h(px(36.))
                    .p(px(3.))
                    .pr(px(8.))
                    .gap(px(2.))
                    .rounded(px(18.))
                    .bg(chrome.tray)
                    .child(
                        tab_item(
                            "tab-preview",
                            Glyph::Eye,
                            "Preview",
                            tab == Tab::Preview,
                            chrome,
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.show_code(false, cx))),
                    )
                    .child(
                        tab_item("tab-code", Glyph::Code, "Code", tab == Tab::Code, chrome)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.show_code(true, cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(12.))
                    .when(tab == Tab::Preview, |this| {
                        this.child(
                            div()
                                .relative()
                                .child(
                                    picker(
                                        "preview-style",
                                        Glyph::Palette,
                                        "Style",
                                        self.style.label(),
                                        28.,
                                        style_open,
                                        chrome,
                                    )
                                    .cursor_pointer()
                                    .on_click(cx.listener(
                                        |this, _, _, cx| this.toggle_menu(Menu::PreviewStyle, cx),
                                    )),
                                )
                                .when(style_open, |this| {
                                    this.child(self.style_menu(Menu::PreviewStyle, chrome, cx))
                                }),
                        )
                        .child(
                            h_flex()
                                .gap(px(2.))
                                .child(
                                    icon_button(
                                        "preview-light",
                                        Glyph::Sun,
                                        28.,
                                        14.,
                                        !dark,
                                        chrome,
                                    )
                                    .cursor_pointer()
                                    .on_click(
                                        |_, window, cx| {
                                            Gallery::set_mode(ThemeMode::Light, window, cx)
                                        },
                                    ),
                                )
                                .child(
                                    icon_button(
                                        "preview-dark",
                                        Glyph::Moon,
                                        28.,
                                        14.,
                                        dark,
                                        chrome,
                                    )
                                    .cursor_pointer()
                                    .on_click(
                                        |_, window, cx| {
                                            Gallery::set_mode(ThemeMode::Dark, window, cx)
                                        },
                                    ),
                                ),
                        )
                        .child(div().w(px(1.)).h(px(14.)).bg(chrome_copy.rule))
                        .child(
                            icon_button("preview-reset", Glyph::RotateCcw, 28., 14., false, chrome)
                                .tooltip(|window, cx| {
                                    isonomic_ui::component::tooltip::Tooltip::new("Reset the demo")
                                        .build(window, cx)
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.reset_story(ix, window, cx)
                                })),
                        )
                    })
                    .child(copy_button("copy-code", source, chrome)),
            )
    }

    /// Builds the demo of the story at `ix` again, as it was when the app
    /// opened.
    fn reset_story(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.stories[ix].update(cx, |story, cx| {
            if let Some(make) = story.make_story {
                story.story = Some(make(window, cx));
                cx.notify();
            }
        });
        cx.notify();
    }

    /// The stage the demo stands on, centred on it.
    fn render_stage(
        &self,
        view: Option<AnyView>,
        paddings: Pixels,
        chrome: &Chrome,
    ) -> impl IntoElement {
        div()
            .id("stage")
            .h(STAGE_HEIGHT)
            .w_full()
            .rounded(STAGE_RADIUS)
            .bg(chrome.stage)
            .border_1()
            .border_color(chrome.stage_border)
            .overflow_hidden()
            .child(
                v_flex()
                    .id("stage-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .items_center()
                    .p(paddings.max(px(24.)))
                    .when_some(view, |this, view| {
                        this.child(
                            div()
                                .my_auto()
                                .w_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .child(view),
                        )
                    }),
            )
    }
}
