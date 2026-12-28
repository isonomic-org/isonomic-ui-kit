// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The kit's sidebar takes its width from the theme's layout, so an app that
//! sets another width once sees every sidebar follow; the older constant is
//! the same default.

use isonomic_ui::component::sidebar::{SIDEBAR_DEFAULT_WIDTH, Sidebar, SidebarGroup, SidebarMenu};
use isonomic_ui::component::{LayoutTokens, Theme};
use isonomic_ui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px,
};

struct Shell;

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(Sidebar::<SidebarGroup<SidebarMenu>>::new("app-sidebar").collapsible(false))
            .child(div().flex_1().h_full().debug_selector(|| "main".into()))
    }
}

#[isonomic_ui::test]
fn the_sidebar_is_as_wide_as_the_theme_says(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    assert_eq!(LayoutTokens::DEFAULT.sidebar_width, SIDEBAR_DEFAULT_WIDTH);
    cx.update(|cx| Theme::update(cx, |theme| theme.layout.sidebar_width = px(236.)));
    let (_, cx) = cx.add_window_view(|_, _| Shell);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let main = cx.debug_bounds("main").expect("the main column");
    assert_eq!(main.origin.x, px(236.));
}
