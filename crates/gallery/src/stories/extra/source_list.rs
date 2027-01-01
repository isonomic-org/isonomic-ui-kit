// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source lists of one, three and eight cards.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, TextRole as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};
use isonomic_ui_extra::source_list::{Source, SourceList};

/// A reading list that reports which source was chosen.
pub struct SourceListStory {
    last: SharedString,
}

impl Story for SourceListStory {
    fn title() -> &'static str {
        "Source list"
    }

    fn description() -> &'static str {
        "Sources cited in an answer. Choose a card to report its index."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl SourceListStory {
    /// Create a fresh reading list.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            last: "No source opened".into(),
        })
    }
}

impl Render for SourceListStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let titles = [
            "How the new coastal path links seven fishing towns and restores access to the headland for the first time in a generation",
            "Coastal footpaths",
            "The harbour in winter",
            "Restoring the dunes",
            "Trail maps",
            "Cliff nesting sites",
            "Flood forecasts",
            "Local bus timetables",
        ];
        v_flex().gap_3()
            .child(div().text_caption().text_color(cx.theme().muted_foreground).child(self.last.clone()))
            .children([1, 3, 8].map(|count| {
                let mut list = SourceList::new(format!("reading-{count}"));
                for (ix, title) in titles.iter().take(count).enumerate() {
                    let mut source = Source::new(*title, "Town archives");
                    if ix == 0 {
                        source = source.date("8 May 2026").url("https://example.org/coast")
                            .snippet("From the old ferry dock the path follows the beach to the ridge. At the lighthouse the trail splits in two. Turn inland to the market square or carry on along the ridge to the next village.");
                    }
                    list = list.source(source);
                }
                let view = cx.entity();
                v_flex().gap_2()
                    .child(div().text_label().child(if count == 1 { "One source".to_owned() } else { format!("{count} sources") }))
                    .child(list.on_open(move |ix, _, cx| {
                        view.update(cx, |story, cx| {
                            story.last = format!("Opened source {} of {count}", ix + 1).into();
                            cx.notify();
                        })
                    }))
            }))
    }
}
