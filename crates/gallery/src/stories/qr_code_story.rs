// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{
    ActiveTheme as _, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    copy_button::CopyButton,
    h_flex,
    qr_code::{QrCode, QrErrorCorrection},
    v_flex,
};
use isonomic_ui::*;

use crate::section;

const LINK: &str = "pair:3f9a61c2e07d@2?key=b84d10e5a2c7f9336e01&expires=600";

pub struct QrCodeStory;

impl super::Story for QrCodeStory {
    fn title() -> &'static str {
        "QR Code"
    }

    fn description() -> &'static str {
        "A code another device scans, always dark on a white tile."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self)
    }
}

impl Render for QrCodeStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_3()
            .child(
                section("Pairing").child(
                    h_flex()
                        .gap_4()
                        .items_center()
                        .child(QrCode::new("pairing", LINK))
                        .child(
                            v_flex()
                                .gap_1()
                                .items_start()
                                .child(div().font_semibold().child("Scan with your phone"))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(muted)
                                        .child("This computer: Studio Mac"),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_family("IBM Plex Mono")
                                        .text_color(muted)
                                        .child("Key 4C1E · 9A07 · D2B3"),
                                )
                                .child(
                                    CopyButton::new("copy-link")
                                        .value(LINK)
                                        .label("Copy link")
                                        .small(),
                                ),
                        ),
                ),
            )
            .child(
                section("Expired")
                    .description("A cover fades the code so it can't be scanned by mistake.")
                    .child(
                        QrCode::new("expired", LINK).cover(
                            v_flex()
                                .items_center()
                                .gap_2()
                                .child(div().font_semibold().child("Code expired"))
                                .child(
                                    Button::new("again")
                                        .small()
                                        .primary()
                                        .icon(IconName::RefreshCw)
                                        .label("New code"),
                                ),
                        ),
                    ),
            )
            .child(
                section("Sizes and levels")
                    .description("More correction makes a denser code for the same text.")
                    .child(
                        h_flex()
                            .gap_4()
                            .items_end()
                            .child(QrCode::new("small", "isonomic").size(px(96.)))
                            .child(
                                QrCode::new("high", LINK)
                                    .size(px(144.))
                                    .error_correction(QrErrorCorrection::High),
                            ),
                    ),
            )
    }
}
