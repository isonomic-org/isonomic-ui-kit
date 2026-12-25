// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of a wallet: address, amount, fingerprint row, signing sheet.

use isonomic_ui::component::{
    input::InputState,
    wallet::{AddressChip, AmountField, BiometricPrompt, BiometricState, SigningSheet},
};
use isonomic_ui::test::TestWindowExt;
use isonomic_ui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px, size,
};
use std::{cell::RefCell, rc::Rc};

type Log = Rc<RefCell<Vec<&'static str>>>;

const ADDRESS: &str = "0x7c41e9a2d05b38f61c7e4a90b2d3f58e16a4c2e0";

struct Page(Box<dyn Fn() -> AnyElement>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_start().size_full().child((self.0)())
    }
}

fn open(
    cx: &mut TestAppContext,
    page: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|_, _| Page(Box::new(page)));
    cx.simulate_resize(size(px(800.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    cx
}

fn note(log: &Log, text: &'static str) -> impl Fn() + 'static {
    let log = log.clone();
    move || log.borrow_mut().push(text)
}

#[isonomic_ui::test]
fn an_address_is_named_by_its_ending_and_copies_whole(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        AddressChip::new("address", ADDRESS).into_any_element()
    });
    cx.update(|window, cx| {
        let chip = window.find("address");
        assert_eq!(chip.role(), Some(Role::Group));
        assert_eq!(chip.label(), Some("Address ending in C2E0"));
        assert_eq!(chip.description(), Some(ADDRESS));
        let mut chip = window.within("address");
        assert_eq!(chip.find("copy").label(), Some("Copy address"));
        chip.click("copy", cx);
    });
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(ADDRESS));
}

#[isonomic_ui::test]
fn an_address_can_go_without_its_button(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        AddressChip::new("address", ADDRESS)
            .copyable(false)
            .into_any_element()
    });
    cx.update(|window, _| {
        assert!(window.within("address").try_find("copy").is_none());
    });
}

fn amount_page(
    cx: &mut VisualTestContext,
    error: Option<&'static str>,
    log: &Log,
) -> Entity<InputState> {
    let state = cx.update(|window, cx| cx.new(|cx| InputState::new(window, cx)));
    let field = state.clone();
    let max = Rc::new(note(log, "max"));
    cx.update(|window, cx| {
        let view = window.root::<Page>().flatten().expect("the page");
        view.update(cx, |page, cx| {
            page.0 = Box::new(move || {
                let max = max.clone();
                AmountField::new("amount", &field)
                    .unit("ETH")
                    .available("0.42 ETH")
                    .error(error)
                    .on_max(move |_, _| max())
                    .into_any_element()
            });
            cx.notify();
        });
        window.render_frame(cx);
    });
    state
}

#[isonomic_ui::test]
fn an_amount_shows_what_is_available_and_fills_the_most(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, || div().into_any_element());
    amount_page(cx, None, &log);
    cx.update(|window, cx| {
        let line = window.within("amount").find("amount-available");
        assert!(line.visible());
        assert!(window.try_find("amount-error").is_none());
        assert_eq!(
            window.within("amount").find("amount-input").label(),
            Some("Amount")
        );
        window.click("amount-max", cx);
    });
    assert_eq!(*log.borrow(), ["max"]);
}

#[isonomic_ui::test]
fn a_wrong_amount_is_an_alert_in_place_of_what_is_available(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, || div().into_any_element());
    amount_page(cx, Some("More than you have"), &log);
    cx.update(|window, _| {
        let error = window.find("amount-error");
        assert_eq!(error.role(), Some(Role::Alert));
        assert!(window.try_find("amount-available").is_none());
    });
}

#[isonomic_ui::test]
fn the_fingerprint_row_says_its_state(cx: &mut TestAppContext) {
    let log = Log::default();
    let shown = log.clone();
    let cx = open(cx, move || {
        let (retry, other) = (note(&shown, "retry"), note(&shown, "password"));
        isonomic_ui::component::v_flex()
            .child(BiometricPrompt::new("waiting").method("Touch ID"))
            .child(
                BiometricPrompt::new("failed")
                    .state(BiometricState::Failed)
                    .on_retry(move |_, _| retry())
                    .fallback("Use password", move |_, _| other()),
            )
            .child(
                BiometricPrompt::new("approved")
                    .state(BiometricState::Approved)
                    .on_retry(|_, _| {}),
            )
            .into_any_element()
    });
    cx.update(|window, cx| {
        let waiting = window.within("waiting").find("biometric-status");
        assert_eq!(waiting.role(), Some(Role::Status));
        assert_eq!(waiting.label(), Some("Use Touch ID to approve"));
        assert_eq!(
            window.within("failed").find("biometric-status").label(),
            Some("Not recognized. Try again.")
        );
        // Only a failed check offers to try again.
        assert!(
            window
                .within("waiting")
                .try_find("biometric-retry")
                .is_none()
        );
        assert!(
            window
                .within("approved")
                .try_find("biometric-retry")
                .is_none()
        );
        let mut failed = window.within("failed");
        failed.click("biometric-retry", cx);
        failed.click("biometric-fallback", cx);
    });
    assert_eq!(*log.borrow(), ["retry", "password"]);
}

fn sheet(log: &Log, busy: bool) -> AnyElement {
    let (approve, cancel) = (note(log, "approve"), note(log, "cancel"));
    SigningSheet::new("sign")
        .requester("Ledgerly")
        .title("Send 0.25 ETH")
        .description("To the account ending in 0E71.")
        .row("To", AddressChip::new("to", ADDRESS).full(true))
        .fee("Paid by the network")
        .prompt(BiometricPrompt::new("touch"))
        .busy(busy)
        .on_approve(move |_, _| approve())
        .on_cancel(move |_, _| cancel())
        .into_any_element()
}

#[isonomic_ui::test]
fn the_sheet_is_named_by_what_it_does_and_answers(cx: &mut TestAppContext) {
    let log = Log::default();
    let shown = log.clone();
    let cx = open(cx, move || sheet(&shown, false));
    cx.update(|window, cx| {
        let sheet = window.find("sign");
        assert_eq!(sheet.role(), Some(Role::Group));
        assert_eq!(sheet.label(), Some("Approve: Send 0.25 ETH"));
        assert_eq!(window.find("signing-title").role(), Some(Role::Heading));
        // The buttons sit under the fingerprint row.
        let touch = window.find("touch").bounds();
        assert!(window.find("signing-approve").bounds().top() >= touch.bottom());
        window.click("signing-cancel", cx);
        window.click("signing-approve", cx);
    });
    assert_eq!(*log.borrow(), ["cancel", "approve"]);
}

#[isonomic_ui::test]
fn a_busy_sheet_takes_no_answer(cx: &mut TestAppContext) {
    let log = Log::default();
    let shown = log.clone();
    let cx = open(cx, move || sheet(&shown, true));
    cx.update(|window, cx| {
        assert_eq!(window.find("signing-approve").disabled(), Some(true));
        assert_eq!(window.find("signing-cancel").disabled(), Some(true));
        window.click("signing-cancel", cx);
        window.click("signing-approve", cx);
    });
    assert!(log.borrow().is_empty());
}
