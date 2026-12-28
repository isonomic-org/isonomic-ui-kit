// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the model picker.

use crate::Story;
use isonomic_ui::component::{
    ActiveTheme as _, IconName,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Edges, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use isonomic_ui_extra::model_picker::{
    MeterStyle, ModelOption, ModelPicker, PickerSetting, SettingChange,
};

/// Shows the picker in the toolbar of a composer and reports every change.
pub struct ModelPickerStory {
    last: SharedString,
}

impl ModelPickerStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            last: "Nothing changed yet".into(),
        })
    }
}

impl Story for ModelPickerStory {
    fn title() -> &'static str {
        "Model picker"
    }

    fn description() -> &'static str {
        "Choose which model answers, and the settings that go with it."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ModelPickerStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let line = theme.border;
        let radius = theme.radius_lg;
        let page = theme.background;
        let models = cx.entity();
        let settings = models.clone();
        let sent = models.clone();

        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(420.))
                    .gap_3()
                    .p_3()
                    .rounded(radius)
                    .border_1()
                    .border_color(line)
                    .bg(page)
                    .shadow_sm()
                    .child(
                        div()
                            .text_size(px(15.))
                            .text_color(quiet)
                            .child("Ask about the books"),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                ModelPicker::new("composer-model")
                                    .columns(["Speed", "Depth", "Price"])
                                    .model(
                                        ModelOption::new("atlas", "Atlas")
                                            .tagline("Month-end and audits")
                                            .ratings([2, 5, 5])
                                            .note("Starts in about 3 s, 18.00 per million words"),
                                    )
                                    .model(
                                        ModelOption::new("tally", "Tally")
                                            .tagline("Daily bookkeeping")
                                            .ratings([4, 4, 3])
                                            .note("Starts in about 1 s, 4.50 per million words"),
                                    )
                                    .model(
                                        ModelOption::new("dash", "Dash")
                                            .tagline("Quick lookups")
                                            .ratings([5, 2, 1])
                                            .note("Starts at once, 0.60 per million words"),
                                    )
                                    .model(
                                        ModelOption::new("switchboard", "Switchboard")
                                            .tagline("Chooses per request")
                                            .icon(IconName::Network)
                                            .note("Billed as whichever model answers"),
                                    )
                                    .default_value("tally")
                                    .setting(
                                        PickerSetting::new("reasoning", "Reason it through")
                                            .icon(IconName::Cpu)
                                            .default_on(false)
                                            .levels(["Brief", "Standard", "Thorough"])
                                            .levels_label("How far")
                                            .default_level(1),
                                    )
                                    .setting(
                                        PickerSetting::new("rates", "Check live rates")
                                            .icon(IconName::Globe),
                                    )
                                    .on_change(move |id, _, cx| {
                                        let line = format!("Model: {id}");
                                        models.update(cx, |this, cx| {
                                            this.last = line.into();
                                            cx.notify();
                                        })
                                    })
                                    .on_setting_change(move |id, change, _, cx| {
                                        let line = match change {
                                            SettingChange::Switched(true) => format!("{id}: on"),
                                            SettingChange::Switched(false) => format!("{id}: off"),
                                            SettingChange::Level(level) => {
                                                format!("{id}: level {}", level + 1)
                                            }
                                        };
                                        settings.update(cx, |this, cx| {
                                            this.last = line.into();
                                            cx.notify();
                                        })
                                    }),
                            )
                            .child(
                                Button::new("composer-send")
                                    .primary()
                                    .icon(IconName::ArrowUp)
                                    .accessibility_label("Send")
                                    .on_click(move |_, _, cx| {
                                        sent.update(cx, |this, cx| {
                                            this.last = "Sent".into();
                                            cx.notify();
                                        })
                                    }),
                            ),
                    ),
            )
            .child(div().text_xs().text_color(quiet).child(self.last.clone()))
            .child(
                div()
                    .pt_4()
                    .text_xs()
                    .text_color(quiet)
                    .child("Plain: a header, no tiles, no caret, a check at the end, no footer"),
            )
            .child(
                h_flex().child(
                    ModelPicker::new("plain-model")
                        .header("Local models")
                        .tile(false)
                        .caret(false)
                        .trailing_check(true)
                        .chosen_fill(true)
                        .row_padding(Edges {
                            top: px(6.),
                            right: px(10.),
                            bottom: px(6.),
                            left: px(10.),
                        })
                        .row_gap(px(2.))
                        .footer(false)
                        .model(ModelOption::new("small", "Small").tagline("4 GB, fastest"))
                        .model(ModelOption::new("medium", "Medium").tagline("8 GB, balanced"))
                        .model(ModelOption::new("large", "Large").tagline("16 GB, most careful"))
                        .default_value("medium"),
                ),
            )
            .child(div().pt_4().text_xs().text_color(quiet).child(
                "At its defaults: marks per model, an Effort choice and a way to more models",
            ))
            .child(
                h_flex().child(
                    ModelPicker::new("default-model")
                        .model(
                            ModelOption::new("pocket", "Pocket")
                                .provider("On this Mac")
                                .icon(IconName::Cpu)
                                .tagline("Fast, stays on this Mac"),
                        )
                        .model(
                            ModelOption::new("relay", "Relay")
                                .provider("Hosted")
                                .icon(IconName::Globe)
                                .tagline("Careful, sends your words"),
                        )
                        .setting(
                            PickerSetting::new("effort", "Effort")
                                .switchable(false)
                                .levels(["Low", "Medium", "High"])
                                .default_level(1),
                        )
                        .more_models("Get more models", |_, _| {})
                        .default_value("pocket"),
                ),
            )
            .child(div().pt_4().text_xs().text_color(quiet).child(
                "Search, grouped by provider, bar meters and a context column. Type to narrow it",
            ))
            .child(
                h_flex().child(
                    ModelPicker::new("search-model")
                        .searchable("Search models")
                        .columns(["Speed", "Price"])
                        .meter_style(MeterStyle::Bar)
                        .context_column("Context")
                        .model(
                            ModelOption::new("ledger-quick", "Ledger Quick")
                                .provider("Harbor Labs")
                                .tagline("Fast lookups")
                                .ratings([5, 1])
                                .context_window(32_000)
                                .note("Starts at once, 0.40 per million words"),
                        )
                        .model(
                            ModelOption::new("ledger-deep", "Ledger Deep")
                                .provider("Harbor Labs")
                                .tagline("Careful reviews")
                                .ratings([2, 4])
                                .context_window(200_000)
                                .note("Starts in about 2 s, 12.00 per million words"),
                        )
                        .model(
                            ModelOption::new("audit-long", "Audit Long")
                                .provider("Quarry Works")
                                .tagline("Whole-year files")
                                .ratings([1, 5])
                                .context_window(1_000_000)
                                .note("Starts in about 4 s, 20.00 per million words"),
                        )
                        .model(
                            ModelOption::new("audit-lite", "Audit Lite")
                                .provider("Quarry Works")
                                .tagline("Receipts and small books")
                                .ratings([4, 2])
                                .context_window(128_000)
                                .note("Starts in about 1 s, 2.10 per million words"),
                        )
                        .model(
                            ModelOption::new("on-device", "On device")
                                .provider("This computer")
                                .tagline("Stays offline")
                                .ratings([3, 0])
                                .context_window(8_000)
                                .note("Free, runs on this computer"),
                        )
                        .default_value("ledger-deep"),
                ),
            )
    }
}
