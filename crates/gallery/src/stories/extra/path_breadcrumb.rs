// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the path breadcrumb.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, TextRole as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};
use isonomic_ui_extra::path_breadcrumb::PathBreadcrumb;

/// A deep folder path that folds, with a button that copies it, and a short
/// one that doesn't fold. Clicking a place moves there.
pub struct PathBreadcrumbStory {
    path: Vec<SharedString>,
}

fn full() -> Vec<SharedString> {
    [
        "Bookkeeping",
        "Clients",
        "Northwind Dental",
        "2026",
        "March",
        "Receipts",
        "Fuel",
    ]
    .into_iter()
    .map(SharedString::from)
    .collect()
}

impl PathBreadcrumbStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { path: full() })
    }
}

impl Story for PathBreadcrumbStory {
    fn title() -> &'static str {
        "Path breadcrumb"
    }

    fn description() -> &'static str {
        "Where you are as a trail of places, folding the middle into a menu when it's long."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for PathBreadcrumbStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let go = cx.entity();
        let theme = cx.theme();
        v_flex()
            .gap_4()
            .child(
                // The trail heads a card, over a line about the place it ends at.
                v_flex()
                    .w_full()
                    .max_w(px(464.))
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .shadow_sm()
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(theme.border)
                            .child(
                                PathBreadcrumb::new("receipts-path", self.path.clone())
                                    .icon(IconName::LayoutDashboard)
                                    .copyable(true)
                                    .on_go(move |ix, _, cx| {
                                        go.update(cx, |this, cx| {
                                            this.path.truncate(ix + 1);
                                            cx.notify();
                                        })
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_start()
                            .gap_2()
                            .px_4()
                            .pt_3()
                            .pb_6()
                            .child(
                                div().pt(px(3.)).child(
                                    Icon::new(IconName::Folder)
                                        .size(px(15.))
                                        .text_color(theme.muted_foreground),
                                ),
                            )
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_body_large()
                                            .child(self.path.last().cloned().unwrap_or_default()),
                                    )
                                    .child(
                                        div()
                                            .text_body()
                                            .text_color(theme.muted_foreground)
                                            .child("Updated 4 min ago \u{b7} 23 receipts"),
                                    ),
                            ),
                    ),
            )
            .child(PathBreadcrumb::new(
                "short-path",
                vec!["Reports".into(), "Profit and loss".into()],
            ))
            .child(div().text_xs().text_color(theme.muted_foreground).child(
                if self.path.len() < 7 {
                    "Moved up. Reopen the story to start again."
                } else {
                    "Click a place, or the \u{2026} for the ones folded away."
                },
            ))
    }
}
