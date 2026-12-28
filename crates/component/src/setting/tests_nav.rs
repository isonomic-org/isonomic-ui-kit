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

/// Settings with one long group, a second tab and named rows.
fn long_pages() -> Vec<SettingPage> {
    let tall = (0..30).map(|_| tagged("filler"));
    vec![
        SettingPage::new("General").group(SettingGroup::new().item(tagged("general"))),
        SettingPage::new("Appearance")
            .tabs(["Look", "Motion"])
            .group(SettingGroup::new().title("Colors").item(tagged("theme")))
            .group(
                SettingGroup::new()
                    .title("Motion")
                    .tab(1)
                    .items(tall)
                    .item(tagged("reduce motion").id("reduce-motion")),
            ),
    ]
}

fn in_view(name: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(name)
        .is_some_and(|row| row.top() >= px(0.) && row.bottom() <= px(700.))
}

#[gpui::test]
fn code_opens_a_page_at_one_row(cx: &mut TestAppContext) {
    let (host, cx) = setup(long_pages(), cx);

    // By id: the page, the tab, and a row far below the top of its group.
    update(&host, cx, |s, cx| s.select_item_id("reduce-motion", cx));
    draw(cx);
    assert_eq!(page_ix(&host, cx), 1);
    assert!(in_view("reduce motion", cx));
    let index = cx.update(|_, cx| host.read(cx).selection.read(cx).index());
    assert_eq!(index.group_ix, Some(1));

    // The page stays where people scroll it afterwards.
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(px(600.), px(400.)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(600.))),
        ..Default::default()
    });
    draw(cx);
    draw(cx);
    assert!(!in_view("reduce motion", cx));

    // An id no row has changes nothing.
    update(&host, cx, |s, cx| s.select_item_id("missing", cx));
    assert_eq!(page_ix(&host, cx), 1);

    // By position, onto the other tab.
    update(&host, cx, |s, cx| s.select_item(1, 0, 0, cx));
    assert!(in_view("theme", cx) && !shown("reduce motion", cx));

    // A later choice wins over a row asked for before it.
    update(&host, cx, |s, cx| {
        s.select_item_id("reduce-motion", cx);
        s.select_page(0, cx);
    });
    assert_eq!(page_ix(&host, cx), 0);
}

#[gpui::test]
fn opening_a_row_clears_a_search_that_hides_it(cx: &mut TestAppContext) {
    let (host, cx) = setup(long_pages(), cx);
    let query = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let state = host.read(cx).state.clone().unwrap();
            state.read(cx).search_input.read(cx).value()
        })
    };

    search(&host, "general", cx);
    update(&host, cx, |s, cx| s.select_item_id("reduce-motion", cx));
    draw(cx);
    assert_eq!(query(cx), "");
    assert_eq!(page_ix(&host, cx), 1);
    assert!(in_view("reduce motion", cx));

    // A search the row matches stays.
    search(&host, "motion", cx);
    update(&host, cx, |s, cx| s.select_item_id("reduce-motion", cx));
    assert_eq!(query(cx), "motion");
    assert!(shown("reduce motion", cx));
}

#[gpui::test]
fn a_page_lists_its_rows(cx: &mut TestAppContext) {
    let page = SettingPage::new("Appearance")
        .group(
            SettingGroup::new().item(
                SettingItem::link("Theme", |_, _| {})
                    .description("Light or dark")
                    .keywords(["night"])
                    .id("theme"),
            ),
        )
        .group(
            SettingGroup::new()
                .title("Motion")
                .item(tagged("custom"))
                .item(SettingItem::link("Reduce motion", |_, _| {})),
        )
        .sub_page(SettingPage::new("Fonts").group(SettingGroup::new().item(tagged("font"))));
    let rows = page.rows().collect::<Vec<_>>();
    assert_eq!(rows.len(), 3);

    let theme = &rows[0];
    assert_eq!(theme.page_title, "Appearance");
    assert_eq!(theme.group_title, None);
    assert_eq!(theme.item.title(), Some(&"Theme".into()));
    assert_eq!(theme.item.search_keywords(), ["night"]);
    assert_eq!(theme.item.element_id(), Some(&"theme".into()));
    cx.update(|cx| {
        assert_eq!(
            theme.item.description_text(cx),
            Some("Light or dark".into())
        );
    });

    // A row of the app's own has words to search but no title.
    assert_eq!(rows[1].item.title(), None);
    assert_eq!(rows[1].item.search_keywords(), ["custom"]);

    let motion = &rows[2];
    assert_eq!((motion.group_ix, motion.item_ix), (1, 1));
    assert_eq!(motion.group_title, Some(&"Motion".into()));
    assert_eq!(motion.item.element_id(), None);
}

#[gpui::test]
fn the_page_list_is_reached_with_tab_and_opened_with_enter(cx: &mut TestAppContext) {
    let pages = vec![
        SettingPage::new("Profile").group(SettingGroup::new().item(tagged("profile"))),
        SettingPage::new("Billing").group(SettingGroup::new().item(tagged("billing"))),
    ];
    let (host, cx) = setup(pages, cx);
    // Walk the Tab order, pressing Enter at each stop, until a page opens.
    for _ in 0..12 {
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        // Down, then up: a keyboard click fires on the release.
        let keystroke = gpui::Keystroke::parse("enter").unwrap();
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        draw(cx);
        if page_ix(&host, cx) == 1 {
            assert!(shown("billing", cx));
            return;
        }
    }
    panic!("no Tab stop opened the Billing page");
}

/// A row with a control of its own in the Tab order, and the handles of all
/// such rows by name.
type Handles = Rc<std::cell::RefCell<Vec<(String, gpui::FocusHandle)>>>;

fn focusable(name: String, handles: &Handles, cx: &mut TestAppContext) -> SettingItem {
    let handle = cx.update(|cx| cx.focus_handle().tab_stop(true));
    handles.borrow_mut().push((name.clone(), handle.clone()));
    SettingItem::render(move |_, _, _| {
        div()
            .id(SharedString::from(name.clone()))
            .h(px(40.))
            .track_focus(&handle)
            .child(name.clone())
    })
}

fn focused_row(handles: &Handles, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        handles
            .borrow()
            .iter()
            .find(|(_, handle)| handle.is_focused(window))
            .map(|(name, _)| name.clone())
    })
}

fn tab(forward: bool, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        if forward {
            window.focus_next(cx)
        } else {
            window.focus_prev(cx)
        }
    });
    // A row below the fold comes into the Tab order a frame after the scroll.
    for _ in 0..4 {
        draw(cx);
    }
}

#[gpui::test]
fn tab_reaches_every_row_of_a_long_page_and_back(cx: &mut TestAppContext) {
    let handles: Handles = Default::default();
    let groups = (0..20)
        .map(|ix| {
            SettingGroup::new()
                .title(format!("Group {ix}"))
                .item(focusable(format!("row-{ix}"), &handles, cx))
        })
        .collect::<Vec<_>>();
    let pages = vec![SettingPage::new("Advanced").groups(groups)];
    let (_host, cx) = setup(pages, cx);
    let first = handles.borrow()[0].1.clone();
    cx.update(|window, cx| window.focus(&first, cx));
    draw(cx);

    // Tab from the first row to the last, through any other stops between.
    let walk = |forward: bool, until: &str, cx: &mut VisualTestContext| {
        let mut seen = vec![focused_row(&handles, cx).unwrap()];
        for _ in 0..80 {
            tab(forward, cx);
            if let Some(name) = focused_row(&handles, cx)
                && seen.last() != Some(&name)
            {
                seen.push(name.clone());
                if name == until {
                    break;
                }
            }
        }
        seen
    };
    let all = (0..20).map(|ix| format!("row-{ix}")).collect::<Vec<_>>();
    assert_eq!(
        walk(true, "row-19", cx),
        all,
        "Tab walks every row in order"
    );

    // Shift+Tab walks back up to the first.
    let mut reversed = all;
    reversed.reverse();
    assert_eq!(walk(false, "row-0", cx), reversed);
}

#[gpui::test]
fn tab_into_a_scrolled_page_starts_at_its_top(cx: &mut TestAppContext) {
    let handles: Handles = Default::default();
    let groups = (0..20)
        .map(|ix| SettingGroup::new().item(focusable(format!("row-{ix}"), &handles, cx)))
        .collect::<Vec<_>>();
    let pages = vec![SettingPage::new("Advanced").groups(groups)];
    let (host, cx) = setup(pages, cx);
    // Walk to the last row, so the page is scrolled to its end.
    let first = handles.borrow()[0].1.clone();
    cx.update(|window, cx| window.focus(&first, cx));
    draw(cx);
    for _ in 0..80 {
        tab(true, cx);
        if focused_row(&handles, cx).as_deref() == Some("row-19") {
            break;
        }
    }
    assert_eq!(focused_row(&handles, cx).as_deref(), Some("row-19"));

    // From the search field, Tab comes into the page at its first row.
    let search = cx.update(|_, cx| {
        let state = host.read(cx).state.clone().unwrap();
        let input = state.read(cx).search_input.clone();
        gpui::Focusable::focus_handle(input.read(cx), cx)
    });
    cx.update(|window, cx| window.focus(&search, cx));
    draw(cx);
    let mut reached = None;
    for _ in 0..60 {
        tab(true, cx);
        if let Some(name) = focused_row(&handles, cx) {
            reached = Some(name);
            break;
        }
    }
    assert_eq!(reached.as_deref(), Some("row-0"));
}

#[gpui::test]
fn a_row_focused_past_the_stop_before_the_list_keeps_focus(cx: &mut TestAppContext) {
    let handles: Handles = Default::default();
    let groups = (0..3)
        .map(|ix| SettingGroup::new().item(focusable(format!("row-{ix}"), &handles, cx)))
        .collect::<Vec<_>>();
    let pages = vec![SettingPage::new("General").groups(groups)];
    let (host, cx) = setup(pages, cx);
    let search = cx.update(|_, cx| {
        let state = host.read(cx).state.clone().unwrap();
        let input = state.read(cx).search_input.clone();
        gpui::Focusable::focus_handle(input.read(cx), cx)
    });
    cx.update(|window, cx| window.focus(&search, cx));
    draw(cx);

    // Walk the Tab order to the third row within one update, drawing a
    // frame at each stop, as the automation port's `focus` does. The walk
    // passes the stop before the list on the way.
    let target = handles.borrow()[2].1.clone();
    cx.update(|window, cx| {
        for _ in 0..20 {
            if target.is_focused(window) {
                break;
            }
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        }
        assert!(target.is_focused(window), "the walk reaches row-2");
    });
    for _ in 0..4 {
        draw(cx);
    }
    assert_eq!(focused_row(&handles, cx).as_deref(), Some("row-2"));

    // A row focused straight from the stop before the list, as a click
    // does, keeps focus too.
    let second = handles.borrow()[1].1.clone();
    cx.update(|window, cx| {
        window.focus(&search, cx);
        window.focus_next(cx);
        window.draw(cx).clear(cx);
        window.focus(&second, cx);
        window.draw(cx).clear(cx);
    });
    for _ in 0..4 {
        draw(cx);
    }
    assert_eq!(focused_row(&handles, cx).as_deref(), Some("row-1"));
}
