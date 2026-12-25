// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::TestSupportExt as _;
use rust_i18n::t;

use crate::{
    ActiveTheme as _, Disableable as _, StyledExt as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
    wallet::BiometricPrompt,
};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The layout of the sheet that asks a person to approve a signature: who
/// asks, what it does in plain words, the details, the fee, the fingerprint
/// row and the two buttons.
///
/// It is the content only. The owner puts it in a dialog or a window of its
/// own, decodes the request into words, asks the system for the fingerprint
/// and signs. An app that asks never draws this sheet itself: the one that
/// holds the keys does, so a page can't imitate it.
///
/// ```ignore
/// SigningSheet::new("sign")
///     .requester("Studio")
///     .title("Send 0.25 ETH")
///     .description("To the account ending in C2E0, on Isonomic test network.")
///     .row("To", AddressChip::new("to", to).full(true))
///     .fee("Paid by the network")
///     .prompt(BiometricPrompt::new("touch").method("Touch ID"))
///     .on_cancel(|window, cx| { /* refuse */ })
///     .on_approve(|window, cx| { /* ask for the fingerprint, then sign */ })
/// ```
#[derive(IntoElement)]
pub struct SigningSheet {
    id: ElementId,
    requester: Option<SharedString>,
    requester_icon: Option<AnyElement>,
    title: SharedString,
    description: Option<SharedString>,
    rows: Vec<(SharedString, AnyElement)>,
    fee: Option<AnyElement>,
    warning: Option<SharedString>,
    prompt: Option<BiometricPrompt>,
    approve_label: Option<SharedString>,
    on_approve: Option<Handler>,
    on_cancel: Option<Handler>,
    busy: bool,
    approve_disabled: bool,
    style: StyleRefinement,
}

impl SigningSheet {
    /// An empty sheet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            requester: None,
            requester_icon: None,
            title: SharedString::default(),
            description: None,
            rows: Vec::new(),
            fee: None,
            warning: None,
            prompt: None,
            approve_label: None,
            on_approve: None,
            on_cancel: None,
            busy: false,
            approve_disabled: false,
            style: StyleRefinement::default(),
        }
    }

    /// The app that asks, shown as "Studio asks you to approve".
    pub fn requester(mut self, name: impl Into<SharedString>) -> Self {
        self.requester = Some(name.into());
        self
    }

    /// The asking app's icon or avatar, shown before its name.
    pub fn requester_icon(mut self, icon: impl IntoElement) -> Self {
        self.requester_icon = Some(icon.into_any_element());
        self
    }

    /// What it does, in a few words, such as "Send 0.25 ETH".
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// What it does in a sentence of plain words, decoded from the request.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A detail, such as "To" with an [`AddressChip`](super::AddressChip).
    pub fn row(mut self, label: impl Into<SharedString>, value: impl IntoElement) -> Self {
        self.rows.push((label.into(), value.into_any_element()));
        self
    }

    /// The fee, on the last row of the details, after a line.
    pub fn fee(mut self, fee: impl IntoElement) -> Self {
        self.fee = Some(fee.into_any_element());
        self
    }

    /// Something the person must know before approving, shown as a warning
    /// above the buttons.
    pub fn warning(mut self, warning: impl Into<SharedString>) -> Self {
        self.warning = Some(warning.into());
        self
    }

    /// The fingerprint or face row, shown above the buttons.
    pub fn prompt(mut self, prompt: BiometricPrompt) -> Self {
        self.prompt = Some(prompt);
        self
    }

    /// The approve button's text. Defaults to the localized "Approve".
    pub fn approve_label(mut self, label: impl Into<SharedString>) -> Self {
        self.approve_label = Some(label.into());
        self
    }

    /// Called by the approve button.
    pub fn on_approve(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    /// Called by the cancel button.
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Signing or sending: the approve button spins and neither button can
    /// be pressed.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Keep the approve button off, such as while the fee is worked out.
    pub fn approve_disabled(mut self, disabled: bool) -> Self {
        self.approve_disabled = disabled;
        self
    }
}

impl Styled for SigningSheet {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn detail(label: SharedString, value: AnyElement, muted: gpui::Hsla) -> impl IntoElement {
    h_flex()
        .gap_4()
        .justify_between()
        .items_center()
        .min_h(px(28.))
        .child(div().flex_none().text_sm().text_color(muted).child(label))
        .child(h_flex().min_w_0().justify_end().text_sm().child(value))
}

impl RenderOnce for SigningSheet {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let name = t!("SigningSheet.label", title = self.title).to_string();
        let busy = self.busy;
        let has_details = !self.rows.is_empty() || self.fee.is_some();
        v_flex()
            .id(self.id)
            .role(Role::Group)
            .aria_label(name)
            .test_support()
            .w(px(400.))
            .max_w_full()
            .gap_4()
            .p_5()
            .refine_style(&self.style)
            .child(
                v_flex()
                    .gap_1()
                    .when_some(self.requester, |this, requester| {
                        this.child(
                            h_flex()
                                .gap_2()
                                .text_sm()
                                .text_color(muted)
                                .when_some(self.requester_icon, |this, icon| this.child(icon))
                                .child(t!("SigningSheet.asks", app = requester).to_string()),
                        )
                    })
                    .child(
                        div()
                            .id("signing-title")
                            .role(Role::Heading)
                            .test_support()
                            .text_lg()
                            .font_semibold()
                            .child(self.title),
                    )
                    .when_some(self.description, |this, description| {
                        this.child(div().text_sm().text_color(muted).child(description))
                    }),
            )
            .when(has_details, |this| {
                this.child(
                    v_flex()
                        .px_3()
                        .py_1()
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(border)
                        .children(
                            self.rows
                                .into_iter()
                                .map(|(label, value)| detail(label, value, muted)),
                        )
                        .when_some(self.fee, |this, fee| {
                            this.child(div().border_t_1().border_color(border).mt_1().pt_1().child(
                                detail(t!("SigningSheet.fee").to_string().into(), fee, muted),
                            ))
                        }),
                )
            })
            .when_some(self.warning, |this, warning| {
                this.child(Alert::warning("signing-warning", warning))
            })
            .when_some(self.prompt, |this, prompt| this.child(prompt))
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("signing-cancel")
                            .outline()
                            .label(t!("SigningSheet.cancel").to_string())
                            .disabled(busy)
                            .when_some(self.on_cancel, |button, handler| {
                                button.on_click(move |_, window, cx| handler(window, cx))
                            }),
                    )
                    .child(
                        Button::new("signing-approve")
                            .primary()
                            .label(
                                self.approve_label.unwrap_or_else(|| {
                                    t!("SigningSheet.approve").to_string().into()
                                }),
                            )
                            .loading(busy)
                            .disabled(busy || self.approve_disabled)
                            .when_some(self.on_approve, |button, handler| {
                                button.on_click(move |_, window, cx| handler(window, cx))
                            }),
                    ),
            )
    }
}
