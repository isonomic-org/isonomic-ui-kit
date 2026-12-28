// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the model row.

use crate::Story;
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::{IconName, Sizable as _, TextRole as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::model_row::ModelRow;

/// Installed and available models: a state pill and a "…" button, a fit pill
/// with its reason and Download, a download under way with Cancel, a
/// download of unknown size, a failure, and a row with a switch.
pub struct ModelRowStory {
    /// How far the story's own download is, in tenths, when one runs.
    downloading: Option<u64>,
    chosen: bool,
    last: SharedString,
}

impl ModelRowStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            downloading: None,
            chosen: true,
            last: "Nothing pressed yet".into(),
        })
    }
}

impl Story for ModelRowStory {
    fn title() -> &'static str {
        "Model row"
    }

    fn description() -> &'static str {
        "One model in a list: its maker's mark, name, details, fit and state pills, and its actions or download."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

const GB: u64 = 1_000_000_000;

impl Render for ModelRowStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let available = ModelRow::new("row-quill", "Quill 3B")
            .mark(MakerMark::new("northwind").name("Northwind Labs"))
            .details("Writing · 2.1 GB")
            .fit(
                true,
                Some("It fits in this computer's 16 GB of memory with room to spare.".into()),
            );
        let available = match self.downloading {
            Some(tenths) => available
                .download(tenths * 210_000_000, Some(21 * 100_000_000))
                .on_cancel(cx.listener(|this, _, _, cx| {
                    this.downloading = None;
                    this.last = "Download cancelled".into();
                    cx.notify();
                })),
            None => available.action(
                Button::new("row-quill-download")
                    .label("Download")
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.downloading = Some(4);
                        this.last = "Download started".into();
                        cx.notify();
                    })),
            ),
        };
        v_flex()
            .w(px(640.))
            .gap_3()
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        ModelRow::new("row-tidewater", "Tidewater 8B")
                            .mark(MakerMark::new("harbor").name("Harbor Audio"))
                            .details("Chat · 4.9 GB")
                            .state("Ready", Tone::Success)
                            .action(
                                Button::new("row-tidewater-more")
                                    .icon(IconName::Ellipsis)
                                    .ghost()
                                    .small()
                                    .accessibility_label("More for Tidewater 8B")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.last = "More for Tidewater 8B".into();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(available)
                    .child(
                        ModelRow::new("row-ledger", "Ledger 14B")
                            .mark(MakerMark::new("fernhill").name("Fernhill"))
                            .details("Code · 9.0 GB")
                            .fit(
                                false,
                                Some("It needs 24 GB of memory; this computer has 16 GB.".into()),
                            )
                            .download(3 * GB, None)
                            .cancelling(true)
                            // Cancel was pressed; it stays busy until the
                            // download stops.
                            .on_cancel(|_, _, _| {}),
                    )
                    .child(
                        ModelRow::new("row-atlas", "Atlas 70B")
                            .mark(MakerMark::new("atlas").name("Atlas"))
                            .details("Chat · 40 GB")
                            .failure("The download stopped: the disk is full.")
                            .state("Not installed", Tone::Neutral)
                            .action(Button::new("row-atlas-retry").label("Retry").small()),
                    )
                    .child(
                        ModelRow::new("row-brook", "Brook 1B")
                            .details("Speech · 600 MB")
                            .fit(true, None)
                            .action(
                                Switch::new("row-brook-switch")
                                    .checked(self.chosen)
                                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                                        this.chosen = *on;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(div().text_caption().child(self.last.clone()))
    }
}
