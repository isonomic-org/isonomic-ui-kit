// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{
    ActiveTheme as _,
    button::Button,
    input::{Input, InputState},
    page_heading::PageHeading,
    v_flex,
};
use isonomic_ui::*;

pub struct PageHeadingStory {
    search: Entity<InputState>,
    descending: bool,
    next: usize,
}

impl super::Story for PageHeadingStory {
    fn title() -> &'static str {
        "Page Heading"
    }

    fn description() -> &'static str {
        "A page title, an action and a row of search and sort controls."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|cx| {
            let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search projects"));
            cx.observe(&search, |_, _, cx| cx.notify()).detach();
            Self {
                search,
                descending: false,
                next: 3,
            }
        })
    }
}

impl Render for PageHeadingStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().to_lowercase();
        let mut names = (1..=self.next)
            .map(|i| format!("Project {i}"))
            .filter(|name| name.to_lowercase().contains(&query))
            .collect::<Vec<_>>();
        if self.descending {
            names.reverse();
        }

        v_flex()
            .gap_4()
            .child(
                PageHeading::new("projects-heading", "Projects")
                    .trailing(
                        Button::new("new")
                            .label("New project")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.next += 1;
                                cx.notify();
                            })),
                    )
                    .child(Input::new(&self.search).w(cx.theme().layout.search_width))
                    .child(
                        Button::new("sort")
                            .label(if self.descending {
                                "Newest first"
                            } else {
                                "Oldest first"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.descending = !this.descending;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                v_flex()
                    .px(cx.theme().spacing_tokens().xl)
                    .gap_2()
                    .children(names),
            )
            .child(PageHeading::new("simple", "Archived"))
    }
}
