// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the page navigator.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, TextRole as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div, px,
};
use isonomic_ui_extra::page_navigator::PageNavigator;

/// A ledger of 312 entries paged twenty at a time, and a short list on one page.
pub struct PageNavigatorStory {
    page: usize,
    per_page: usize,
}

impl PageNavigatorStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            page: 5,
            per_page: 20,
        })
    }
}

impl Story for PageNavigatorStory {
    fn title() -> &'static str {
        "Page navigator"
    }

    fn description() -> &'static str {
        "Moves through a long list a page at a time, showing which rows are on screen and the pages around the current one."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

/// Made-up ledger lines, picked by their place in the list.
const ENTRIES: [(&str, &str); 6] = [
    ("Fuel card, north depot", "Fleet"),
    ("Tyres for truck 14", "Repairs"),
    ("Toll charges, March", "Fleet"),
    ("Warehouse rent", "Premises"),
    ("Driver overtime", "Payroll"),
    ("Insurance, quarterly", "Cover"),
];

impl Render for PageNavigatorStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let line = theme.border;
        let on_page = cx.entity();
        let on_size = cx.entity();
        let first = (self.page - 1) * self.per_page;
        // The rows on screen: the start of the current page.
        let rows = (0..6).filter(|ix| first + ix < 312).map(|ix| {
            let number = 312 - (first + ix);
            let (what, account) = ENTRIES[(first + ix) % ENTRIES.len()];
            h_flex()
                .gap_4()
                .px_4()
                .py_2()
                .text_body_large()
                .child(
                    div()
                        .w(px(48.))
                        .flex_none()
                        .text_color(quiet)
                        .child(format!("#{number}")),
                )
                .child(div().flex_1().min_w_0().truncate().child(what))
                .child(
                    div()
                        .w(px(96.))
                        .flex_none()
                        .text_body()
                        .text_color(quiet)
                        .child(account),
                )
                .child(
                    div()
                        .w(px(64.))
                        .flex_none()
                        .text_right()
                        .text_body()
                        .text_color(quiet)
                        .child(format!("{}.00", 120 + (number * 37) % 900)),
                )
        });
        v_flex()
            .gap_6()
            .max_w_full()
            .child(
                // The pager sits at the foot of the list it pages.
                v_flex()
                    .w_full()
                    .max_w(px(640.))
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(line)
                    .bg(theme.background)
                    .shadow_sm()
                    .child(
                        h_flex()
                            .gap_2()
                            .px_4()
                            .py_2p5()
                            .border_b_1()
                            .border_color(line)
                            .child(div().text_eyebrow().child("ENTRIES"))
                            .child(div().text_eyebrow().text_color(quiet).child("312")),
                    )
                    .child(v_flex().py_1().children(rows))
                    .child(
                        div().px_4().py_2().border_t_1().border_color(line).child(
                            PageNavigator::new("ledger-pages", self.page, 312)
                                .per_page(self.per_page)
                                .sizes([10, 20, 50, 100])
                                .on_page(move |page, _, cx| {
                                    on_page.update(cx, |this, cx| {
                                        this.page = page;
                                        cx.notify();
                                    })
                                })
                                .on_per_page(move |size, _, cx| {
                                    on_size.update(cx, |this, cx| {
                                        this.per_page = size;
                                        this.page = 1;
                                        cx.notify();
                                    })
                                }),
                        ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(quiet)
                    .child("A short list keeps both arrows off."),
            )
            .child(PageNavigator::new("receipts-pages", 1, 7))
    }
}
