// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sections, selection from code, sub-pages, tabs and link rows.

use std::{cell::Cell, rc::Rc};

use super::*;
use crate::{
    Root,
    setting::{SettingGroup, SettingItem, SettingsSelection},
};
use gpui::{Context, Render, TestAppContext, VisualTestContext, size};

struct NavHost {
    pages: Vec<SettingPage>,
    selection: Entity<SettingsSelection>,
    state: Option<Entity<SettingsState>>,
}

impl Render for NavHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = Settings::new("nav-test")
            .pages(self.pages.clone())
            .selection(&self.selection)
            .render(window, cx)
            .into_any_element();
        self.state = Some(window.use_keyed_state("nav-test", cx, |_, _| unreachable!()));
        div().size_full().child(settings)
    }
}

/// An item found by its name, wherever it is rendered.
fn tagged(name: &'static str) -> SettingItem {
    SettingItem::render(move |_, _, _| {
        div()
            .h(px(40.))
            .child(name)
            .debug_selector(move || name.to_string())
    })
    .keywords([name])
}

fn setup(
    pages: Vec<SettingPage>,
    cx: &mut TestAppContext,
) -> (Entity<NavHost>, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::init(cx);
        crate::Theme::global_mut(cx).font_size = px(16.);
    });
    let mut host = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let selection = cx.new(|_| SettingsSelection::new());
        let view = cx.new(|_| NavHost {
            pages,
            selection,
            state: None,
        });
        host = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.simulate_resize(size(px(1000.), px(700.)));
    draw(cx);
    (host.unwrap(), cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn update(
    host: &Entity<NavHost>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut SettingsSelection, &mut Context<SettingsSelection>),
) {
    cx.update(|_, cx| {
        let selection = host.read(cx).selection.clone();
        selection.update(cx, f);
    });
    draw(cx);
}

fn search(host: &Entity<NavHost>, query: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let state = host.read(cx).state.clone().unwrap();
        let input = state.read(cx).search_input.clone();
        input.update(cx, |input, cx| input.set_value(query, window, cx));
    });
    draw(cx);
}

fn shown(name: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(name).is_some()
}

fn page_ix(host: &Entity<NavHost>, cx: &mut VisualTestContext) -> usize {
    cx.update(|_, cx| host.read(cx).selection.read(cx).page_ix())
}

#[gpui::test]
fn code_opens_pages_by_position_and_by_key(cx: &mut TestAppContext) {
    let settings = Settings::new("x").section(
        "Personal",
        [
            SettingPage::new("Profile").group(SettingGroup::new().item(tagged("profile"))),
            SettingPage::new("Billing")
                .key("billing")
                .group(SettingGroup::new().item(tagged("billing"))),
        ],
    );
    let pages = settings.pages;
    assert!(
        pages
            .iter()
            .all(|p| p.section.as_deref() == Some("Personal"))
    );
    let (host, cx) = setup(pages, cx);
    assert!(shown("profile", cx));

    update(&host, cx, |s, cx| s.select_page_key("billing", cx));
    assert_eq!(page_ix(&host, cx), 1);
    assert!(shown("billing", cx) && !shown("profile", cx));

    update(&host, cx, |s, cx| s.select_page(0, cx));
    assert!(shown("profile", cx));

    // A key no page has changes nothing.
    update(&host, cx, |s, cx| s.select_page_key("missing", cx));
    assert_eq!(page_ix(&host, cx), 0);
}

#[gpui::test]
fn sub_pages_open_in_place_and_go_back(cx: &mut TestAppContext) {
    let page = SettingPage::new("Workspace")
        .group(SettingGroup::new().item(tagged("workspace")))
        .sub_page(
            SettingPage::new("Members")
                .key("members")
                .group(SettingGroup::new().item(tagged("members")))
                .sub_page(
                    SettingPage::new("Invite")
                        .key("invite")
                        .group(SettingGroup::new().item(tagged("invite"))),
                ),
        );
    let (host, cx) = setup(
        vec![
            page,
            SettingPage::new("Other").group(SettingGroup::new().item(tagged("other"))),
        ],
        cx,
    );

    update(&host, cx, |s, cx| s.open_sub_page("members", cx));
    assert!(shown("members", cx) && !shown("workspace", cx));
    update(&host, cx, |s, cx| s.open_sub_page("invite", cx));
    assert!(shown("invite", cx));

    // The Back button closes the innermost sub-page.
    let back = cx
        .debug_bounds("settings-back")
        .expect("a sub-page has a Back button");
    cx.simulate_click(back.center(), Default::default());
    draw(cx);
    assert!(shown("members", cx));
    update(&host, cx, |s, cx| assert!(s.back(cx)));
    assert!(shown("workspace", cx));
    update(&host, cx, |s, cx| assert!(!s.back(cx)));

    // A search shows the pages in the sidebar, then the sub-page returns.
    update(&host, cx, |s, cx| s.open_sub_page("members", cx));
    search(&host, "workspace", cx);
    assert!(shown("workspace", cx) && !shown("members", cx));
    search(&host, "", cx);
    assert!(shown("members", cx));

    // Going to another page closes the sub-pages; a key that leads nowhere
    // is dropped.
    update(&host, cx, |s, cx| s.select_page(1, cx));
    assert!(shown("other", cx));
    update(&host, cx, |s, cx| s.open_sub_page("members", cx));
    assert!(shown("other", cx));
    cx.update(|_, cx| assert!(host.read(cx).selection.read(cx).sub_pages().is_empty()));
}

#[gpui::test]
fn tabs_show_their_groups_and_search_shows_all(cx: &mut TestAppContext) {
    let page = SettingPage::new("Engine")
        .tabs(["Models", "Limits"])
        .groups([
            SettingGroup::new().title("Models").item(tagged("models")),
            SettingGroup::new()
                .title("Limits")
                .tab(1)
                .item(tagged("limits")),
        ]);
    let (host, cx) = setup(vec![page], cx);
    assert!(shown("models", cx) && !shown("limits", cx));

    update(&host, cx, |s, cx| s.select_tab(0, 1, cx));
    assert!(!shown("models", cx) && shown("limits", cx));

    // Matches from every tab show together while searching.
    search(&host, "l", cx);
    assert!(shown("models", cx) && shown("limits", cx));
    search(&host, "", cx);
    assert!(shown("limits", cx));
    cx.update(|_, cx| assert_eq!(host.read(cx).selection.read(cx).tab_ix(0), 1));
}

#[gpui::test]
fn link_rows_are_searched_and_call_back(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(0));
    let link = SettingItem::link("Members", {
        let pressed = pressed.clone();
        move |_, _| pressed.set(pressed.get() + 1)
    })
    .description("Who can open this workspace")
    .keywords(["people"]);
    for (query, matches) in [
        ("", true),
        ("memb", true),
        ("open this", true),
        ("people", true),
        ("billing", false),
    ] {
        cx.update(|cx| assert_eq!(link.is_match(query, cx), matches, "{query}"));
    }
    assert!(!cx.update(|cx| link.is_resettable(cx)));

    let page = SettingPage::new("Workspace").group(SettingGroup::new().item(link));
    let (_host, cx) = setup(vec![page], cx);
    let row = cx
        .debug_bounds("settings-link")
        .expect("the link row is drawn");
    cx.simulate_click(row.center(), Default::default());
    draw(cx);
    assert_eq!(pressed.get(), 1);
}
