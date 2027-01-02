// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the loading placeholder.

use crate::Story;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, TextRole as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use isonomic_ui_extra::loading_placeholder::{LoadingPlaceholder, PlaceholderShape};
use isonomic_ui_extra::segmented_switcher::{Segment, SegmentedSwitcher};

/// The runs the card lists once they have loaded.
const RUNS: [(&str, &str, &str); 5] = [
    ("Match March receipts", "212 matched, 4 left", "2m"),
    ("Close the books", "Ledger balanced", "14m"),
    ("Chase overdue invoices", "6 reminders sent", "1h"),
    ("Import the bank feed", "318 lines", "3h"),
    ("Check VAT codes", "No changes", "1d"),
];

/// A card that switches between its rows and the placeholder standing in
/// for them, then each shape the placeholder takes while a bookkeeping
/// dashboard loads.
pub struct LoadingPlaceholderStory {
    /// Whether the card shows the placeholder instead of its rows.
    loading: bool,
}

impl LoadingPlaceholderStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { loading: true })
    }
}

impl Story for LoadingPlaceholderStory {
    fn title() -> &'static str {
        "Loading placeholder"
    }

    fn description() -> &'static str {
        "Grey shapes that stand in for content while it loads, shaped like the lines, rows, cards or table it will become."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for LoadingPlaceholderStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (quiet, line, ground) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.border, theme.background)
        };
        let shadow = look::surface::resting(cx);
        let view = cx.entity();
        let caption = |text: &'static str| {
            div()
                .id(text)
                .role(Role::Heading)
                .aria_level(2)
                .aria_label(text)
                .text_caption()
                .text_color(quiet)
                .child(text)
        };
        let rows = RUNS.iter().enumerate().map(|(ix, (title, detail, age))| {
            h_flex()
                .id(("run-row", ix))
                .role(Role::Label)
                .aria_label(format!("{title}. {detail}. {age}"))
                .h(px(56.))
                .items_start()
                .pt(px(10.))
                .px_4()
                .gap_3()
                .when(ix > 0, |this| this.border_t_1().border_color(line))
                .child(
                    Icon::new(IconName::CircleCheck)
                        .size(px(16.))
                        .mt(px(2.))
                        .text_color(quiet),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_body().child(*title))
                        .child(div().text_caption().text_color(quiet).child(*detail)),
                )
                .child(div().text_caption().text_color(quiet).child(*age))
        });
        let card = v_flex()
            .w(px(424.))
            .max_w_full()
            .rounded(px(12.))
            .bg(ground)
            .shadow(shadow)
            .child(
                h_flex()
                    .justify_between()
                    .pl_4()
                    .pr(px(12.))
                    .h(px(48.))
                    .border_b_1()
                    .border_color(line)
                    .child(
                        div()
                            .id("runs-title")
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label("Recent runs")
                            .text_title()
                            .child("Recent runs"),
                    )
                    .child(
                        // The switcher gives both segments a hover and a press
                        // look, the chosen one included.
                        SegmentedSwitcher::new(
                            "runs-view",
                            vec![Segment::new("Data"), Segment::new("Loading")],
                            usize::from(self.loading),
                        )
                        .label("Runs view")
                        .spaced_tray()
                        .select_on_press()
                        .on_select(move |ix, _, cx| {
                            view.update(cx, |this, cx| {
                                this.loading = ix == 1;
                                cx.notify();
                            });
                        }),
                    ),
            )
            .child(
                div()
                    .id("runs-panel")
                    .role(Role::TabPanel)
                    .aria_label(if self.loading { "Loading" } else { "Data" })
                    .map(|this| {
                        if self.loading {
                            this.child(
                                LoadingPlaceholder::new("runs", PlaceholderShape::List(5))
                                    .row_inset(px(16.))
                                    .label("Loading recent runs"),
                            )
                        } else {
                            this.children(rows)
                        }
                    }),
            );
        v_flex()
            .gap_6()
            .child(card)
            .child(
                h_flex()
                    .items_start()
                    .gap_8()
                    .child(
                        v_flex().w(px(300.)).gap_2().child(caption("Notes")).child(
                            LoadingPlaceholder::new("notes", PlaceholderShape::Lines(4))
                                .label("Loading notes"),
                        ),
                    )
                    .child(
                        v_flex()
                            .w(px(300.))
                            .gap_2()
                            .child(caption("Clients"))
                            .child(
                                LoadingPlaceholder::new("clients", PlaceholderShape::MediaRow)
                                    .repeat(3)
                                    .label("Loading clients"),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap_8()
                    .child(
                        v_flex()
                            .w(px(240.))
                            .gap_2()
                            .child(caption("Report card"))
                            .child(
                                LoadingPlaceholder::new("report", PlaceholderShape::Card)
                                    .label("Loading report"),
                            ),
                    )
                    .child(
                        v_flex()
                            .w(px(420.))
                            .gap_2()
                            .child(caption("Invoices table"))
                            .child(
                                LoadingPlaceholder::new(
                                    "invoices",
                                    PlaceholderShape::Table {
                                        rows: 4,
                                        columns: 4,
                                    },
                                )
                                .label("Loading invoices"),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap_8()
                    .child(
                        v_flex()
                            .w(px(420.))
                            .gap_2()
                            .child(caption("Assistant answer"))
                            .child(
                                LoadingPlaceholder::new("answer", PlaceholderShape::Answer(3))
                                    .label("Writing an answer"),
                            ),
                    )
                    .child(
                        v_flex()
                            .w(px(300.))
                            .gap_2()
                            .child(caption("Recent files"))
                            .child(
                                LoadingPlaceholder::new("files", PlaceholderShape::List(5))
                                    .label("Loading recent files"),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w(px(560.))
                    .max_w_full()
                    .gap_2()
                    .child(caption("Monthly summaries"))
                    .child(
                        LoadingPlaceholder::new("summaries", PlaceholderShape::Cards(3))
                            .label("Loading monthly summaries"),
                    ),
            )
    }
}
