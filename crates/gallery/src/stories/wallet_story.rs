// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _,
    avatar::Avatar,
    input::InputState,
    v_flex,
    wallet::{
        AddressChip, AmountError, AmountField, BiometricPrompt, BiometricState, SigningSheet,
        format_amount, parse_amount,
    },
};
use isonomic_ui::*;

use crate::section;

const ADDRESS: &str = "0x7c41e9a2d05b38f61c7e4a90b2d3f58e16a4c2e0";
const OTHER: &str = "0x2b8f04d7a1c93e65f0b4d2a7c8e19f3b5d6a0e71";
/// 0.4182 in a unit with 18 places.
const BALANCE: u128 = 418_200_000_000_000_000;
const DECIMALS: u32 = 18;

pub struct WalletStory {
    amount: Entity<InputState>,
    too_much: Entity<InputState>,
}

impl super::Story for WalletStory {
    fn title() -> &'static str {
        "Wallet"
    }

    fn description() -> &'static str {
        "An address with copy, an amount field, a signing sheet and its fingerprint row."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|cx| {
            let amount = cx.new(|cx| InputState::new(window, cx).placeholder("0.00"));
            let too_much = cx.new(|cx| InputState::new(window, cx).default_value("2.5"));
            // The line under each field follows what is typed.
            cx.observe(&amount, |_, _, cx| cx.notify()).detach();
            cx.observe(&too_much, |_, _, cx| cx.notify()).detach();
            Self { amount, too_much }
        })
    }
}

fn amount_error(text: &str) -> Option<&'static str> {
    match parse_amount(text, DECIMALS) {
        Ok(value) if value > BALANCE => Some("More than you have"),
        Ok(_) | Err(AmountError::Empty) => None,
        Err(AmountError::TooManyDecimals { .. }) => Some("Too many places after the point"),
        Err(_) => Some("Not an amount"),
    }
}

impl Render for WalletStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let available = format!("{} ETH", format_amount(BALANCE, DECIMALS));
        let amount = self.amount.clone();
        let error = amount_error(&self.amount.read(cx).value());
        let too_much = amount_error(&self.too_much.read(cx).value());
        let border = cx.theme().border;
        let surface = cx.theme().background;
        let radius = cx.theme().radius_lg;
        v_flex()
            .gap_3()
            .child(
                section("Address").child(
                    v_flex()
                        .gap_2()
                        .items_start()
                        .child(AddressChip::new("address", ADDRESS))
                        .child(AddressChip::new("kept", ADDRESS).keep(4, 4))
                        .child(AddressChip::new("plain", OTHER).copyable(false))
                        .child(AddressChip::new("full", ADDRESS).full(true).max_w(px(280.))),
                ),
            )
            .child(
                section("Amount")
                    .description("The text is read with no rounding, in the unit's smallest part.")
                    .child(
                        v_flex()
                            .gap_3()
                            .w(px(320.))
                            .child(
                                AmountField::new("amount", &self.amount)
                                    .unit("ETH")
                                    .available(available.clone())
                                    .error(error)
                                    .on_max(move |window, cx| {
                                        let most = format_amount(BALANCE, DECIMALS);
                                        amount.update(cx, |state, cx| {
                                            state.set_value(most, window, cx)
                                        });
                                    }),
                            )
                            .child(
                                AmountField::new("too-much", &self.too_much)
                                    .unit("ETH")
                                    .available(available)
                                    .error(too_much),
                            ),
                    ),
            )
            .child(
                section("Fingerprint row").child(
                    v_flex()
                        .gap_2()
                        .w(px(360.))
                        .child(BiometricPrompt::new("waiting").method("Touch ID"))
                        .child(BiometricPrompt::new("checking").state(BiometricState::Checking))
                        .child(BiometricPrompt::new("approved").state(BiometricState::Approved))
                        .child(
                            BiometricPrompt::new("failed")
                                .state(BiometricState::Failed)
                                .on_retry(|_, _| {})
                                .fallback("Use password", |_, _| {}),
                        )
                        .child(
                            BiometricPrompt::new("unavailable")
                                .method("Touch ID")
                                .state(BiometricState::Unavailable)
                                .fallback("Use password", |_, _| {}),
                        ),
                ),
            )
            .child(
                section("Signing sheet")
                    .description("The content only: the owner puts it in a dialog or a window.")
                    .child(
                        div()
                            .rounded(radius)
                            .border_1()
                            .border_color(border)
                            .bg(surface)
                            .shadow_lg()
                            .child(
                                SigningSheet::new("sign")
                                    .requester("Ledgerly")
                                    .requester_icon(Avatar::new().name("Ledgerly").xsmall())
                                    .title("Send 0.25 ETH")
                                    .description(
                                        "To the account ending in 0E71, on the test network.",
                                    )
                                    .row("From", AddressChip::new("from", ADDRESS))
                                    .row("To", AddressChip::new("to", OTHER).full(true))
                                    .row("Amount", div().font_medium().child("0.25 ETH"))
                                    .fee("Paid by the network")
                                    .prompt(BiometricPrompt::new("touch").method("Touch ID"))
                                    .approve_label("Send")
                                    .on_cancel(|_, _| {})
                                    .on_approve(|_, _| {}),
                            ),
                    ),
            )
            .child(
                section("Signing sheet, with a warning").child(
                    div()
                        .rounded(radius)
                        .border_1()
                        .border_color(border)
                        .bg(surface)
                        .child(
                            SigningSheet::new("add-computer")
                                .requester("Isonomic")
                                .title("Add a computer")
                                .description("Let Workshop PC sign in to your account.")
                                .row("Key", div().child("4C1E · 9A07 · D2B3"))
                                .warning("Only approve a computer you are setting up yourself.")
                                .prompt(
                                    BiometricPrompt::new("touch-busy")
                                        .state(BiometricState::Checking),
                                )
                                .busy(true),
                        ),
                ),
            )
    }
}
