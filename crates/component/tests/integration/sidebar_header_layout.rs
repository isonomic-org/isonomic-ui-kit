// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    Bounds, Context, IntoElement, Modifiers, Pixels, Render, Styled, TestAppContext, Window, div,
    point, prelude::*, px,
};
use isonomic_ui_base::{LayoutDirection, TestSupportExt as _, test_support::find};
use isonomic_ui_component::{
    Collapsible, IconName,
    sidebar::{Sidebar, SidebarGroup, SidebarHeader, SidebarItem, SidebarMenu, SidebarMenuItem},
};

#[derive(Default)]
struct HeaderMenu {
    mixed: bool,
    collapsed: bool,
    row_clicks: usize,
    control_clicks: usize,
}

impl Render for HeaderMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = SidebarMenu::new()
            .child(
                SidebarMenuItem::new("Search")
                    .id("search")
                    .icon(IconName::Search),
            )
            .child(
                SidebarMenuItem::new("New chat")
                    .id("new-chat")
                    .icon(IconName::Inbox)
                    .focusable(true)
                    .on_click(cx.listener(|this, _, _, _| this.row_clicks += 1)),
            )
            .collapsed(self.collapsed)
            .render("nav", window, cx);
        let header = if self.mixed {
            SidebarHeader::new()
                .child(menu)
                .child(
                    div()
                        .id("header-control")
                        .flex_none()
                        .test_support()
                        .size(px(32.))
                        .on_click(cx.listener(|this, _, _, _| this.control_clicks += 1)),
                )
                .into_any_element()
        } else {
            menu.into_any_element()
        };

        div().size_full().child(
            Sidebar::new("sidebar")
                .w(px(240.))
                .collapsed(self.collapsed)
                .header(header)
                .child(
                    SidebarGroup::new("").child(
                        SidebarMenu::new().child(
                            SidebarMenuItem::new("Recent")
                                .id("recent")
                                .icon(IconName::Inbox),
                        ),
                    ),
                ),
        )
    }
}

fn bounds(window: &Window, id: &'static str) -> Bounds<Pixels> {
    find(window, &[], &id.into())
        .unwrap_or_else(|| panic!("{id} is painted"))
        .bounds()
}

#[gpui::test]
fn header_menu_rows_span_the_available_width(cx: &mut TestAppContext) {
    cx.update(|cx| {
        isonomic_ui_component::init(cx);
        LayoutDirection::Ltr.set_global(cx);
    });
    for collapsed in [false, true] {
        let (owner, visual) = cx.add_window_view(|_, _| HeaderMenu {
            collapsed,
            ..HeaderMenu::default()
        });
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let row = visual.update(|window, _| {
            let row = bounds(window, "new-chat");
            let recent = bounds(window, "recent");
            // The sidebar has a 1 px divider and 12 px header insets (8 when collapsed).
            let expected = if collapsed {
                48. - 1. - 16.
            } else {
                240. - 1. - 24.
            };
            assert_eq!(row.size.width, px(expected));
            assert_eq!(bounds(window, "search").size.width, row.size.width);
            assert!(row.bottom() <= recent.top());
            if !collapsed {
                assert_eq!(recent.size.width, px(240. - 1. - 12.));
            }
            row
        });
        visual.simulate_click(
            point(row.right() - px(2.), row.center().y),
            Modifiers::default(),
        );
        visual.run_until_parked();
        owner.read_with(visual, |owner, _| assert_eq!(owner.row_clicks, 1));
    }
}

#[gpui::test]
fn header_menu_fills_the_space_beside_a_fixed_control(cx: &mut TestAppContext) {
    cx.update(isonomic_ui_component::init);
    let (owner, visual) = cx.add_window_view(|_, _| HeaderMenu {
        mixed: true,
        ..HeaderMenu::default()
    });
    for (ix, direction) in [LayoutDirection::Ltr, LayoutDirection::Rtl]
        .into_iter()
        .enumerate()
    {
        let (trailing, control) = visual.update(|window, cx| {
            direction.set_global(cx);
            window.draw(cx).clear(cx);
            let row = bounds(window, "new-chat");
            let control = bounds(window, "header-control");
            // Sidebar divider and insets, then the header's padding, gap and control.
            assert_eq!(row.size.width, px(240. - 1. - 24. - 16. - 8. - 32.));
            assert_eq!(control.size.width, px(32.));
            let trailing_x = if direction.is_rtl() {
                assert_eq!(row.left() - control.right(), px(8.));
                row.left() + px(2.)
            } else {
                assert_eq!(control.left() - row.right(), px(8.));
                row.right() - px(2.)
            };
            (point(trailing_x, row.center().y), control.center())
        });
        visual.simulate_click(trailing, Modifiers::default());
        visual.simulate_click(control, Modifiers::default());
        visual.run_until_parked();
        owner.read_with(visual, |owner, _| {
            assert_eq!(owner.row_clicks, ix + 1);
            assert_eq!(owner.control_clicks, ix + 1);
        });
    }
}

struct VerticalMenu;

impl Render for VerticalMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        isonomic_ui_component::v_flex()
            .w(px(240.))
            .h(px(180.))
            .items_start()
            .child(
                SidebarMenu::new()
                    .h(px(30.))
                    .child(SidebarMenuItem::new("Recent").id("vertical-row"))
                    .render("vertical-nav", window, cx),
            )
            .child(
                div()
                    .id("following-control")
                    .test_support()
                    .flex_none()
                    .h(px(20.))
                    .w_full(),
            )
    }
}

#[gpui::test]
fn content_menu_does_not_push_down_a_following_control(cx: &mut TestAppContext) {
    cx.update(isonomic_ui_component::init);
    let (_, visual) = cx.add_window_view(|_, _| VerticalMenu);
    visual.update(|window, cx| {
        window.draw(cx).clear(cx);
        let row = bounds(window, "vertical-row");
        let following = bounds(window, "following-control");
        assert_eq!(row.size.width, px(240.));
        assert_eq!(following.top() - row.top(), px(30.));
    });
}
