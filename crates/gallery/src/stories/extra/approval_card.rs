// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the approval card.

use std::time::Duration;

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, button::Button, h_flex, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};
use isonomic_ui_extra::approval_card::{ApprovalCard, ApprovalRisk, DenyReason};

/// Shows a request that expires on its own, and one that cannot be undone.
pub struct ApprovalCardStory {
    /// Changing this gives the cards new ids, which asks both again.
    round: usize,
    last: SharedString,
}

impl ApprovalCardStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            round: 0,
            last: "The first request expires after 45 seconds".into(),
        })
    }

    fn report(&mut self, line: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.last = line.into();
        cx.notify();
    }
}

impl Story for ApprovalCardStory {
    fn title() -> &'static str {
        "Approval card"
    }

    fn description() -> &'static str {
        "An assistant asks before it does something hard to undo."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ApprovalCardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let story = cx.entity();
        let approved = story.clone();
        let denied = story.clone();
        let voided = story.clone();

        let theme = cx.theme();
        // The assistant's message the request answers, as it sits in a chat.
        let asked = h_flex()
            .w_full()
            .min_w_0()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(28.))
                    .rounded_full()
                    .bg(theme.foreground)
                    .child(
                        Icon::new(AssetIcon::Sparkles)
                            .xsmall()
                            .text_color(theme.background),
                    ),
            )
            .child(
                div()
                    .min_w_0()
                    .whitespace_normal()
                    .px_3()
                    .py_1p5()
                    .rounded(theme.radius_lg)
                    .bg(theme.muted)
                    .text_size(px(14.))
                    .child("I drafted the payment reminders. Ready to send?"),
            );

        v_flex()
            .gap_4()
            .child(asked)
            .child(
                ApprovalCard::new(("reminders", self.round), "Send payment reminders")
                    .description("Overdue invoices, second reminder")
                    .icon(IconName::Inbox)
                    .risk(ApprovalRisk::Medium)
                    .preview(
                        h_flex()
                            .gap_2()
                            .mb_1()
                            .child(AvatarGroup::new().with_size(px(20.)).limit(4).children(
                                ["A", "J", "S", "R"].map(|name| Avatar::new().name(name)),
                            ))
                            .child("Ada, Jon, Sara, Rui")
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("+10 more"),
                            ),
                    )
                    .detail("To", "14 customers")
                    .detail("Total", "18,420.00 outstanding")
                    .detail("Send", "Today, 09:00")
                    .expires_in(Duration::from_secs(45))
                    .on_approve(move |always, _, cx| {
                        let line = if always {
                            "Reminders approved, and allowed from now on"
                        } else {
                            "Reminders approved"
                        };
                        approved.update(cx, |this, cx| this.report(line, cx))
                    })
                    .on_deny(move |reason, _, cx| {
                        let line = match reason {
                            DenyReason::Declined => "Reminders denied",
                            DenyReason::Expired => "Reminders expired without an answer",
                        };
                        denied.update(cx, |this, cx| this.report(line, cx))
                    }),
            )
            .child(
                ApprovalCard::new(("void", self.round), "Void invoice 2291")
                    .description("Harbour Supply, 1,240.50")
                    .icon(IconName::Delete)
                    .risk(ApprovalRisk::High)
                    .allow_always(false)
                    .approve_label("Void it")
                    .on_approve(move |_, _, cx| {
                        voided.update(cx, |this, cx| this.report("Invoice voided", cx))
                    }),
            )
            .child(
                div().child(
                    Button::new("again")
                        .outline()
                        .label("Ask both again")
                        .on_click(move |_, _, cx| {
                            story.update(cx, |this, cx| {
                                this.round += 1;
                                this.report("Asked again", cx);
                            })
                        }),
                ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}

#[cfg(test)]
#[isonomic_ui::test]
fn approval_prompt_wraps_inside_a_narrow_panel(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::{Background, component::Root, size, test::TestWindowExt as _};

    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let story = ApprovalCardStory::view(window, cx);
        Root::new(story, window, cx)
    });
    let mut prompt_height = |width| {
        cx.simulate_resize(size(px(width), px(900.)));
        cx.update(|window, cx| {
            window.render_frame(cx);
            let scale = window.scale_factor();
            let prompt = window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.bounds.origin.y.as_f32() == 0.
                        && quad.background == Background::from(cx.theme().muted)
                })
                .expect("the assistant prompt in the first row")
                .bounds;
            assert!(prompt.origin.x.as_f32() + prompt.size.width.as_f32() <= width * scale);
            prompt.size.height.as_f32() / scale
        })
    };
    let wide = prompt_height(928.);
    assert!(prompt_height(328.) > wide);
    assert_eq!(prompt_height(928.), wide);
}
