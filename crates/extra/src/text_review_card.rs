// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review a draft in place. The host applies the decision and supplies
//! the text and outcome when it draws a recorded answer.

use std::rc::Rc;

use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Textarea, TextareaState},
};
use isonomic_ui::{
    App, AppContext as _, ElementId, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, px,
};

use crate::common::{
    Unanswered, answered_note, panel, pending_line, shell, shell_header, unanswered_note,
};

/// A decision for the host to apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextReviewEvent {
    /// Use the original text.
    Approve,
    /// Use the edited text.
    Edit(SharedString),
    /// Decline the draft.
    Reject,
    /// Leave the question unanswered.
    Skip,
}

/// A recorded decision. Pass the final text as the card's draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextReviewAnswer {
    /// The original text was approved.
    Approved,
    /// The edited text was accepted.
    Edited,
    /// The draft was declined.
    Rejected,
}

impl TextReviewAnswer {
    fn label(self) -> &'static str {
        match self {
            Self::Approved => "Approved",
            Self::Edited => "Edited",
            Self::Rejected => "Rejected",
        }
    }
}

type ReviewHandler = Rc<dyn Fn(TextReviewEvent, &mut Window, &mut App)>;

/// An approval prompt for text without a recipient.
#[derive(IntoElement)]
pub struct TextReviewCard {
    id: ElementId,
    title: SharedString,
    purpose: Option<SharedString>,
    draft: SharedString,
    writing: bool,
    outcome: Option<Result<TextReviewAnswer, Unanswered>>,
    on_event: Option<ReviewHandler>,
    style: StyleRefinement,
}

impl TextReviewCard {
    /// Use a stable id for this draft, and a new id for each new request.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        draft: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            purpose: None,
            draft: draft.into(),
            writing: false,
            outcome: None,
            on_event: None,
            style: StyleRefinement::default(),
        }
    }

    /// A line explaining how the text will be used.
    pub fn purpose(mut self, purpose: impl Into<SharedString>) -> Self {
        self.purpose = Some(purpose.into());
        self
    }

    /// Keep the final layout with the buttons disabled as text arrives.
    pub fn writing(mut self, writing: bool) -> Self {
        self.writing = writing;
        self
    }

    /// Show an answer in place of the controls.
    pub fn answered(mut self, answer: TextReviewAnswer) -> Self {
        self.outcome = Some(Ok(answer));
        self
    }

    /// Show why the review ended without an answer.
    pub fn unanswered(mut self, why: Unanswered) -> Self {
        self.outcome = Some(Err(why));
        self
    }

    /// Enable the review and report one event per decision. Editing and
    /// cancelling stay local until the user chooses Save changes.
    pub fn on_event(
        mut self,
        report: impl Fn(TextReviewEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_event = Some(Rc::new(report));
        self
    }
}

impl Styled for TextReviewCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

// Five lines of body text. Long drafts scroll without moving the controls.
const DRAFT_HEIGHT: f32 = 100.;

impl RenderOnce for TextReviewCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: &'static str| ElementId::NamedChild(self.id.clone().into(), name.into());
        let disabled = self.writing || self.on_event.is_none();
        let editing =
            window.use_keyed_state(part("editor"), cx, |_, _| None::<Entity<TextareaState>>);
        if (self.outcome.is_some() || disabled) && editing.read(cx).is_some() {
            editing.update(cx, |field, _| *field = None);
        }
        let editor = editing.read(cx).clone();
        let edit_focus = window
            .use_keyed_state(part("edit-focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let close = {
            let editing = editing.clone();
            let edit_focus = edit_focus.clone();
            move |window: &mut Window, cx: &mut App| {
                editing.update(cx, |field, cx| {
                    *field = None;
                    cx.notify();
                });
                edit_focus.focus(window, cx);
            }
        };

        let body = match &editor {
            Some(field) => {
                let close = close.clone();
                div()
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            close(window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .child(
                        Textarea::new(field)
                            .h(px(DRAFT_HEIGHT))
                            .aria_label("Edit draft"),
                    )
                    .into_any_element()
            }
            None => div()
                .id(part("draft"))
                .h(px(DRAFT_HEIGHT))
                .overflow_y_scroll()
                .text_body()
                .text_color(cx.theme().foreground)
                .child(pending_line(self.draft.clone(), self.writing, 0.8))
                .into_any_element(),
        };
        let actions = h_flex().gap_2().flex_wrap().justify_end().p_2();
        let footer = match self.outcome {
            Some(Ok(answer)) => actions.child(answered_note(answer.label(), cx)),
            Some(Err(why)) => actions.child(unanswered_note(why, cx)),
            None => {
                if let Some(field) = editor {
                    let report = self.on_event;
                    let cancel = close.clone();
                    actions
                        .child(
                            Button::new(part("cancel"))
                                .small()
                                .ghost()
                                .label("Cancel")
                                .on_click(move |_, window, cx| cancel(window, cx)),
                        )
                        .child(
                            Button::new(part("save"))
                                .small()
                                .primary()
                                .label("Save changes")
                                .on_click(move |_, window, cx| {
                                    let text = field.read(cx).value();
                                    close(window, cx);
                                    if let Some(report) = &report {
                                        report(TextReviewEvent::Edit(text), window, cx);
                                    }
                                }),
                        )
                } else {
                    let decide = |id, label: &'static str, event: TextReviewEvent| {
                        let report = self.on_event.clone();
                        Button::new(part(id))
                            .small()
                            .label(label)
                            .disabled(disabled)
                            .on_click(move |_, window, cx| {
                                if let Some(report) = &report {
                                    report(event.clone(), window, cx);
                                }
                            })
                    };
                    let draft = self.draft;
                    actions
                        .child(
                            decide("skip", "Skip", TextReviewEvent::Skip)
                                .ghost()
                                .mr_auto(),
                        )
                        .child(decide("reject", "Reject", TextReviewEvent::Reject).outline())
                        .child(
                            Button::new(part("edit"))
                                .small()
                                .outline()
                                .label("Edit")
                                .track_focus(&edit_focus)
                                .disabled(disabled)
                                .on_click(move |_, window, cx| {
                                    let field = cx.new(|cx| TextareaState::new(window, cx));
                                    field.update(cx, |field, cx| {
                                        field.set_value(draft.clone(), window, cx);
                                        field.focus_handle(cx).focus(window, cx);
                                    });
                                    editing.update(cx, |slot, cx| {
                                        *slot = Some(field);
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(decide("approve", "Approve", TextReviewEvent::Approve).primary())
                }
            }
        };
        let label = match self.outcome {
            Some(Ok(answer)) => format!("{}, {}", self.title, answer.label()),
            Some(Err(why)) => format!("{}, {}", self.title, why.words()),
            None => self.title.to_string(),
        };
        shell(cx)
            .id(self.id)
            .test_support()
            .role(Role::Group)
            .aria_label(label)
            .child(shell_header(
                None,
                pending_line(self.title, self.writing, 0.6),
                self.purpose
                    .map(|purpose| pending_line(purpose, self.writing, 0.5)),
                None,
                cx,
            ))
            .child(panel(cx).p_3().child(body))
            .child(footer)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::{
        Context, Render, TestAppContext, component::v_flex, test::TestWindowExt as _,
    };
    use std::cell::RefCell;

    struct Review(Rc<RefCell<Vec<TextReviewEvent>>>);

    impl Render for Review {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let seen = self.0.clone();
            TextReviewCard::new("review", "Summary", "A draft")
                .purpose("For the change log")
                .on_event(move |event, _, _| seen.borrow_mut().push(event))
        }
    }

    #[isonomic_ui::test]
    fn edit_is_local_until_saved_and_reports_the_new_text(cx: &mut TestAppContext) {
        cx.update(isonomic_ui::init);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let (window, _) = cx.update(|cx| {
            isonomic_ui::open_window(Default::default(), cx, |_, cx| {
                cx.new(|_| Review(seen.clone()))
            })
            .unwrap()
        });
        cx.run_until_parked();
        let click = |action: &'static str, cx: &mut TestAppContext| {
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                window.click(
                    ElementId::NamedChild(ElementId::from("review").into(), action.into()),
                    cx,
                );
            })
            .unwrap();
            cx.run_until_parked();
        };
        click("edit", cx);
        click("cancel", cx);
        assert!(seen.borrow().is_empty());
        click("edit", cx);
        cx.simulate_input(window, "x");
        cx.run_until_parked();
        click("save", cx);
        for action in ["approve", "reject", "skip"] {
            click(action, cx);
        }
        let events = seen.borrow();
        assert!(
            matches!(&events[0], TextReviewEvent::Edit(text) if text.contains('x') && text.len() > 1)
        );
        assert_eq!(
            &events[1..],
            &[
                TextReviewEvent::Approve,
                TextReviewEvent::Reject,
                TextReviewEvent::Skip
            ]
        );
    }

    #[isonomic_ui::test]
    fn writing_holds_space_and_history_has_no_buttons(cx: &mut TestAppContext) {
        struct States;
        impl Render for States {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let card = |id: &'static str, text: &'static str| {
                    TextReviewCard::new(id, "Review", text)
                        .purpose("Release notes")
                        .on_event(|_, _, _| panic!("unexpected decision"))
                };
                v_flex()
                    .w(px(460.))
                    .child(card("writing", "").writing(true))
                    .child(card("ready", "One\nTwo\nThree\nFour\nFive\nSix"))
                    .child(card("history", "Final").answered(TextReviewAnswer::Edited))
                    .child(card("skipped", "Draft").unanswered(Unanswered::Skipped))
            }
        }
        cx.update(isonomic_ui::init);
        let (_, cx) = cx.add_window_view(|_, _| States);
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("writing").bounds().size,
                window.find("ready").bounds().size
            );
            assert_eq!(
                window.within("writing").find_by_label("Approve").disabled(),
                Some(true)
            );
            for (id, status) in [("history", "Edited"), ("skipped", "Skipped")] {
                assert!(window.within(id).find_all_by_role(Role::Button).is_empty());
                assert_eq!(
                    window.find(id).label(),
                    Some(format!("Review, {status}").as_str())
                );
            }
        });
    }
}
