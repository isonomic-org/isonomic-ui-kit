// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page layout options: panel, column, breadcrumb and header slots.

use super::*;
use crate::{
    Root,
    setting::{SettingGroup, SettingItem, SettingsSelection},
};
use gpui::{Context, Render, TestAppContext, VisualTestContext, size};

struct LayoutHost {
    pages: Vec<SettingPage>,
    selection: Entity<SettingsSelection>,
}

impl Render for LayoutHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Settings::new("layout-test")
                .pages(self.pages.clone())
                .selection(&self.selection)
                .panel(true)
                .column_width(SETTINGS_COLUMN_WIDTH)
                .breadcrumb(true)
                .breadcrumb_root("Settings")
                .large_title(true)
                .flat_sidebar(true)
                .search_hint(|_, _| div().child("⌘F").debug_selector(|| "search-hint".into())),
        )
    }
}

fn tagged(name: &'static str) -> SettingItem {
    SettingItem::render(move |_, _, _| {
        div()
            .h(px(40.))
            .child(name)
            .debug_selector(move || name.to_string())
    })
    .keywords([name])
}

fn setup(cx: &mut TestAppContext) -> (Entity<LayoutHost>, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::init(cx);
        crate::Theme::global_mut(cx).font_size = px(16.);
    });
    let pages = vec![
        SettingPage::new("Workspace")
            .header_end(|_, _| div().child("Save").debug_selector(|| "header-end".into()))
            .group(
                SettingGroup::new()
                    .title("General")
                    .item(tagged("workspace")),
            )
            .group(SettingGroup::new().title("Billing").item(tagged("billing")))
            .sub_page(
                SettingPage::new("Members")
                    .key("members")
                    .group(SettingGroup::new().item(tagged("members")))
                    .sub_page(
                        SettingPage::new("Invite")
                            .key("invite")
                            .group(SettingGroup::new().item(tagged("invite"))),
                    ),
            ),
    ];
    let mut host = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let selection = cx.new(|_| SettingsSelection::new());
        let view = cx.new(|_| LayoutHost { pages, selection });
        host = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(700.)));
    draw(cx);
    (host.unwrap(), cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn open(host: &Entity<LayoutHost>, key: &'static str, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let selection = host.read(cx).selection.clone();
        selection.update(cx, |s, cx| s.open_sub_page(key, cx));
    });
    draw(cx);
}

#[gpui::test]
fn pages_sit_on_an_inset_panel_in_a_centred_column(cx: &mut TestAppContext) {
    let (_, cx) = setup(cx);
    let panel = cx.debug_bounds("settings-panel").expect("a panel");
    assert_eq!(panel.right(), px(1200. - 8.));
    assert_eq!(panel.top(), px(8.));
    assert_eq!(panel.bottom(), px(700. - 8.));

    let row = cx.debug_bounds("workspace").unwrap();
    assert_eq!(row.size.width, SETTINGS_COLUMN_WIDTH);
    let centre = |b: gpui::Bounds<Pixels>| b.left() + b.size.width / 2.;
    assert!((centre(row) - centre(panel)).abs() <= px(1.));

    assert!(cx.debug_bounds("header-end").is_some());
    assert!(cx.debug_bounds("search-hint").is_some());
}

#[gpui::test]
fn a_breadcrumb_leads_back_to_any_page_on_the_way(cx: &mut TestAppContext) {
    let (host, cx) = setup(cx);
    open(&host, "members", cx);
    open(&host, "invite", cx);
    assert!(cx.debug_bounds("invite").is_some());
    assert!(cx.debug_bounds("settings-back").is_none());

    // The first crumb is the outermost page.
    let crumbs = cx
        .debug_bounds("settings-breadcrumb")
        .expect("a breadcrumb");
    cx.simulate_click(
        gpui::point(crumbs.left() + px(8.), crumbs.center().y),
        Default::default(),
    );
    draw(cx);
    assert!(cx.debug_bounds("workspace").is_some());
    cx.update(|_, cx| assert!(host.read(cx).selection.read(cx).sub_pages().is_empty()));
}

#[gpui::test]
fn the_sidebar_is_272_wide_with_a_30_px_search(cx: &mut TestAppContext) {
    // The width is the theme's unless one is given.
    assert_eq!(Settings::new("s").sidebar_width, None);
    assert_eq!(
        crate::LayoutTokens::DEFAULT.settings_sidebar_width,
        SETTINGS_SIDEBAR_WIDTH
    );
    let (_, cx) = setup(cx);
    let search = cx.debug_bounds("settings-search").expect("the search");
    assert_eq!(search.size.height, px(30.));
}

#[gpui::test]
fn a_page_is_headed_by_a_large_title_under_its_breadcrumb(cx: &mut TestAppContext) {
    let (host, cx) = setup(cx);
    // A top-level page has the root crumb too.
    let crumbs = cx
        .debug_bounds("settings-breadcrumb")
        .expect("a breadcrumb");
    let title = cx.debug_bounds("settings-title").expect("a title");
    assert_eq!(title.size.height, px(32.));
    assert!(title.top() >= crumbs.bottom());

    // On a sub-page the root crumb goes back to the outermost page.
    open(&host, "members", cx);
    assert!(cx.debug_bounds("settings-back").is_none());
    let crumbs = cx.debug_bounds("settings-breadcrumb").unwrap();
    cx.simulate_click(
        gpui::point(crumbs.left() + px(8.), crumbs.center().y),
        Default::default(),
    );
    draw(cx);
    cx.update(|_, cx| assert!(host.read(cx).selection.read(cx).sub_pages().is_empty()));
}

#[gpui::test]
fn the_sidebar_grows_with_larger_text(cx: &mut TestAppContext) {
    assert_eq!(super::sidebar_text_scale(px(14.)), 1.);
    assert_eq!(super::sidebar_text_scale(px(20.)), 1.25);
    let (_, cx) = setup(cx);
    let width = |cx: &mut VisualTestContext| {
        cx.debug_bounds("settings-search")
            .expect("the search")
            .size
            .width
    };
    let default = width(cx);
    // Larger text, as Desktop's Appearance page sets it: 16 px + 4.
    cx.update(|_, cx| crate::Theme::global_mut(cx).font_size = px(20.));
    draw(cx);
    draw(cx);
    // The sidebar and its padding, which follows the text size, grow alike.
    assert_eq!(width(cx), default * 1.25);
    // And back.
    cx.update(|_, cx| crate::Theme::global_mut(cx).font_size = px(16.));
    draw(cx);
    draw(cx);
    assert_eq!(width(cx), default);
}
