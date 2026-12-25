// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _,
};
use isonomic_ui_base::TestSupportExt as _;
use rust_i18n::t;

use crate::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    spinner::Spinner,
};

/// Where a fingerprint or face check stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BiometricState {
    /// Waiting for the person to touch the sensor. The default.
    #[default]
    Waiting,
    /// The system is checking.
    Checking,
    /// It matched.
    Approved,
    /// It did not match, or the person cancelled the system's prompt.
    Failed,
    /// This computer can't check, such as with no sensor or with it off.
    Unavailable,
}

/// The row of a signing sheet that asks for a fingerprint or face before
/// money moves or keys change, such as "Use Touch ID to approve".
///
/// The row only shows the state: the owner asks the system and sets
/// [`state`](Self::state) as it answers. It is a status, so a screen reader
/// says each new state as it comes.
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use isonomic_ui::component::wallet::{BiometricPrompt, BiometricState};
///
/// let _ = BiometricPrompt::new("touch").method("Touch ID").state(BiometricState::Waiting);
/// ```
#[derive(IntoElement)]
pub struct BiometricPrompt {
    id: ElementId,
    state: BiometricState,
    method: Option<SharedString>,
    label: Option<SharedString>,
    on_retry: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    fallback: Option<(SharedString, Rc<dyn Fn(&mut Window, &mut App)>)>,
    style: StyleRefinement,
}

impl BiometricPrompt {
    /// A row that waits for the person.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: BiometricState::default(),
            method: None,
            label: None,
            on_retry: None,
            fallback: None,
            style: StyleRefinement::default(),
        }
    }

    /// Where the check stands.
    pub fn state(mut self, state: BiometricState) -> Self {
        self.state = state;
        self
    }

    /// What the system calls its check, such as "Touch ID" or "Windows
    /// Hello". Defaults to the localized "your fingerprint".
    pub fn method(mut self, method: impl Into<SharedString>) -> Self {
        self.method = Some(method.into());
        self
    }

    /// Text in place of the one for the present state.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show "Try again" when the check failed, which calls `handler`.
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    /// Offer another way when the check failed or can't be made, such as
    /// "Use password".
    pub fn fallback(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.fallback = Some((label.into(), Rc::new(handler)));
        self
    }
}

impl Styled for BiometricPrompt {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for BiometricPrompt {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let method = self
            .method
            .map(|method| method.to_string())
            .unwrap_or_else(|| t!("BiometricPrompt.method").to_string());
        let state = self.state;
        let text = self
            .label
            .map(|label| label.to_string())
            .unwrap_or_else(|| {
                match state {
                    BiometricState::Waiting => t!("BiometricPrompt.waiting", method = method),
                    BiometricState::Checking => t!("BiometricPrompt.checking"),
                    BiometricState::Approved => t!("BiometricPrompt.approved"),
                    BiometricState::Failed => t!("BiometricPrompt.failed"),
                    BiometricState::Unavailable => {
                        t!("BiometricPrompt.unavailable", method = method)
                    }
                }
                .to_string()
            });
        let (ink, fill) = match state {
            BiometricState::Approved => (theme.success, theme.success.opacity(0.08)),
            BiometricState::Failed => (theme.danger, theme.danger.opacity(0.08)),
            _ => (theme.foreground, theme.muted),
        };
        let mark: AnyElement = match state {
            BiometricState::Checking => Spinner::new().into_any_element(),
            BiometricState::Approved => Icon::new(isonomic_ui_assets::IconName::CheckmarkFilled)
                .text_color(ink)
                .into_any_element(),
            BiometricState::Failed | BiometricState::Unavailable => Icon::new(IconName::WarningAlt)
                .text_color(ink)
                .into_any_element(),
            BiometricState::Waiting => {
                Icon::new(isonomic_ui_assets::IconName::FingerprintRecognition)
                    .text_color(ink)
                    .into_any_element()
            }
        };
        let can_retry = state == BiometricState::Failed;
        let can_fall_back = matches!(state, BiometricState::Failed | BiometricState::Unavailable);
        h_flex()
            .id(self.id)
            .test_support()
            .gap_3()
            .px_3()
            .py_2()
            .rounded(theme.radius_lg)
            .bg(fill)
            .refine_style(&self.style)
            .child(
                div()
                    .flex_none()
                    .size_5()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(mark),
            )
            .child(
                div()
                    .id("biometric-status")
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(ink)
                    .child(text),
            )
            .when_some(self.on_retry.filter(|_| can_retry), |this, handler| {
                this.child(
                    Button::new("biometric-retry")
                        .small()
                        .outline()
                        .label(t!("BiometricPrompt.retry").to_string())
                        .on_click(move |_, window, cx| handler(window, cx)),
                )
            })
            .when_some(
                self.fallback.filter(|_| can_fall_back),
                |this, (label, handler)| {
                    this.child(
                        Button::new("biometric-fallback")
                            .small()
                            .ghost()
                            .label(label)
                            .on_click(move |_, window, cx| handler(window, cx)),
                    )
                },
            )
    }
}
