// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every ask and gate card can be drawn frozen: answered, with the answer
//! marked, or not answered, with the cause. A frozen card offers nothing to
//! press and reports nothing, in a headless window.

use std::{cell::RefCell, rc::Rc, time::Instant};

use isonomic_ui::{
    AnyElement, AppContext as _, Bounds, Context, Entity, Focusable as _, IntoElement,
    ParentElement as _, Point, Render, Styled as _, Subscription, TestAppContext, Window,
    WindowBounds, WindowHandle, WindowOptions,
    base::Root,
    div, px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use isonomic_ui_extra::{
    amount_stepper::{AmountEvent, AmountStepper},
    approval_card::{ApprovalCard, ApprovalStatus},
    common::Unanswered,
    confirmation_card::{ConfirmationCard, ConfirmationItem, ConfirmationStatus},
    draft_review_card::{DraftContact, DraftOutcome, DraftReviewCard, DraftTone},
    form_card::{FieldKind, FormCard, FormCardEvent, FormField, FormValue},
    period_picker::PeriodPicker,
    permission_prompt::{PermissionDecision, PermissionPrompt, PermissionScope},
    question_card::{AnsweredQuestion, Question, QuestionAnswer, QuestionOption, QuestionOutcome},
    quick_decision_list::{DecisionAnswer, QuickDecision, QuickDecisionList},
};

type Log = Rc<RefCell<Vec<String>>>;

/// Draws whatever `draw` builds, every frame.
struct Show(Box<dyn Fn() -> AnyElement>);

impl Render for Show {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child((self.0)())
    }
}

/// Draws one entity card, keeping what listens to it.
struct Holder<T: 'static>(Entity<T>, #[allow(dead_code)] Option<Subscription>);

impl<T: Render> Render for Holder<T> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.0.clone())
    }
}

fn open<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) -> (WindowHandle<Root>, Entity<V>) {
    cx.update(isonomic_ui::init);
    let slot: Rc<RefCell<Option<Entity<V>>>> = Default::default();
    let kept = slot.clone();
    let window = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(900.), px(900.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let view = cx.new(|cx| build(window, cx));
                *kept.borrow_mut() = Some(view.clone());
                view
            },
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    });
    let view = slot.borrow().clone().expect("the view");
    act(window, cx, |_, _| {});
    (window, view)
}

fn act(
    window: WindowHandle<Root>,
    cx: &mut TestAppContext,
    f: impl FnOnce(&mut Window, &mut isonomic_ui::App),
) {
    cx.update_window(window.into(), |_, window, cx| {
        f(window, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Whether anything labelled `label` is on screen.
fn shows(window: WindowHandle<Root>, cx: &mut TestAppContext, label: &str) -> bool {
    let mut found = false;
    act(window, cx, |window, _| {
        found = window.try_find_by_label(label).is_some()
    });
    found
}

fn show(cx: &mut TestAppContext, draw: impl Fn() -> AnyElement + 'static) -> WindowHandle<Root> {
    open(cx, move |_, _| Show(Box::new(draw))).0
}

#[isonomic_ui::test]
fn an_answered_form_shows_its_answers_and_takes_no_input(cx: &mut TestAppContext) {
    let log = Log::default();
    let seen = log.clone();
    let (window, view) = open(cx, move |window, cx| {
        let fields = vec![FormField::new("name", "Name", FieldKind::Text).required()];
        let form = cx.new(|cx| {
            FormCard::new("Book", fields, window, cx)
                .skippable(true)
                .answered(vec![("name".into(), FormValue::Text("Ada".into()))])
        });
        let events = cx.subscribe(&form, move |_: &mut Holder<FormCard>, _, event, _| {
            seen.borrow_mut().push(match event {
                FormCardEvent::Submit(_) => "submit".into(),
                FormCardEvent::Skipped => "skipped".into(),
            })
        });
        Holder(form, Some(events))
    });
    act(window, cx, |window, _| {
        for id in ["submit", "skip", "edit-answers"] {
            assert!(window.try_find(id).is_none(), "{id}");
        }
    });
    cx.update(|cx| assert!(view.read(cx).0.read(cx).frozen()));
    act(window, cx, |window, cx| window.focus_next(cx));
    act(window, cx, |window, cx| window.press("escape", cx));
    assert!(log.borrow().is_empty());

    // Thawed, it is a form again.
    let form = cx.update(|cx| view.read(cx).0.clone());
    cx.update(|cx| form.update(cx, |form, cx| form.set_answered(None, cx)));
    act(window, cx, |window, _| {
        assert!(window.try_find("submit").is_some())
    });

    // Expired and withdrawn forms say so and take no input either.
    for why in [Unanswered::Expired, Unanswered::Withdrawn] {
        cx.update(|cx| form.update(cx, |form, cx| form.set_unanswered(Some(why), cx)));
        act(window, cx, |window, _| {
            assert!(window.try_find("submit").is_none())
        });
        cx.update(|cx| assert!(form.read(cx).frozen()));
    }
}

#[isonomic_ui::test]
fn an_answered_stepper_stands_still(cx: &mut TestAppContext) {
    let log = Log::default();
    let seen = log.clone();
    let (window, view) = open(cx, move |window, cx| {
        let stepper = cx.new(|cx| AmountStepper::new("Hours", 4.0, window, cx).skippable(true));
        let events = cx.subscribe(
            &stepper,
            move |_: &mut Holder<AmountStepper>, _, event, _| {
                seen.borrow_mut().push(match event {
                    AmountEvent::Change(value) => format!("{value}"),
                    AmountEvent::Skipped => "skipped".into(),
                })
            },
        );
        Holder(stepper, Some(events))
    });
    let stepper = cx.update(|cx| view.read(cx).0.clone());
    cx.update(|cx| stepper.update(cx, |stepper, cx| stepper.set_answered(true, cx)));
    act(window, cx, |window, cx| {
        stepper.read(cx).focus_handle(cx).focus(window, cx)
    });
    act(window, cx, |window, cx| window.press("up", cx));
    act(window, cx, |window, cx| window.press("escape", cx));
    cx.update(|cx| {
        assert_eq!(stepper.read(cx).value(), 4.0);
        assert!(stepper.read(cx).frozen());
        assert_eq!(stepper.read(cx).unanswered(), None);
    });
    assert!(log.borrow().is_empty());
}

#[isonomic_ui::test]
fn answered_decisions_stay_marked_and_the_rest_can_be_withdrawn(cx: &mut TestAppContext) {
    let withdrawn = Rc::new(RefCell::new(None::<Unanswered>));
    let state = withdrawn.clone();
    let (window, view) = open(cx, move |_, _| {
        Show(Box::new(move || {
            QuickDecisionList::new("decisions")
                .decision(
                    QuickDecision::new("a", "Send it?")
                        .answers("Send", "Hold")
                        .answered(Some(DecisionAnswer::Secondary)),
                )
                .decision(QuickDecision::new("b", "Archive it?"))
                .unanswered(*state.borrow())
                .on_skip(|_, _, _| {})
                .into_any_element()
        }))
    });
    let button = |decision: &str, button: &str| {
        let row = isonomic_ui::ElementId::NamedChild(
            std::sync::Arc::new("decisions".into()),
            decision.to_string().into(),
        );
        isonomic_ui::ElementId::NamedChild(std::sync::Arc::new(row), button.to_string().into())
    };
    act(window, cx, |window, _| {
        for name in ["primary", "secondary", "skip"] {
            assert!(window.try_find(button("a", name)).is_none(), "a {name}");
            assert!(window.try_find(button("b", name)).is_some(), "b {name}");
        }
    });
    *withdrawn.borrow_mut() = Some(Unanswered::Withdrawn);
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    act(window, cx, |window, _| {
        for name in ["primary", "secondary", "skip"] {
            assert!(window.try_find(button("b", name)).is_none(), "b {name}");
        }
    });
}

#[isonomic_ui::test]
fn an_answered_period_shows_its_span_without_months(cx: &mut TestAppContext) {
    let window = show(cx, || {
        PeriodPicker::new("period", (2026, 12, 8))
            .span(Some((2026, 11, 1)), Some((2026, 11, 30)))
            .answered(true)
            .on_skip(|_, _| {})
            .into_any_element()
    });
    act(window, cx, |window, _| {
        let skip =
            isonomic_ui::ElementId::NamedChild(std::sync::Arc::new("period".into()), "skip".into());
        assert!(window.try_find(skip).is_none());
    });
    assert!(!shows(window, cx, "Earlier months"));
}

#[isonomic_ui::test]
fn a_frozen_permission_has_nothing_to_press(cx: &mut TestAppContext) {
    let decision = PermissionDecision {
        allow: true,
        scope: PermissionScope::Chat,
        at: Instant::now(),
        until: None,
    };
    let window = show(cx, move || {
        v_stack(vec![
            PermissionPrompt::new("live", "Helper", "push to main")
                .decision(Some(decision))
                .into_any_element(),
            PermissionPrompt::new("frozen", "Helper", "push to main")
                .decision(Some(decision))
                .frozen(true)
                .into_any_element(),
            PermissionPrompt::new("expired", "Helper", "push to main")
                .unanswered(Some(Unanswered::Expired))
                .into_any_element(),
        ])
    });
    act(window, cx, |window, _| {
        assert!(window.try_find(pair("live", "again")).is_some());
        assert!(window.try_find(pair("frozen", "again")).is_none());
        assert!(window.try_find(pair("expired", "allow")).is_none());
        assert!(window.try_find(pair("expired", "deny")).is_none());
    });
}

#[isonomic_ui::test]
fn a_read_only_request_shows_the_ask_with_nothing_to_press(cx: &mut TestAppContext) {
    let denied: Log = Rc::default();
    let log = denied.clone();
    let window = show(cx, move || {
        let log = log.clone();
        v_stack(vec![
            ApprovalCard::new("card", "Send the newsletter")
                .detail("To", "2,400 readers")
                .expires_in(std::time::Duration::from_secs(1))
                .read_only(true)
                .on_deny(move |_, _, _| log.borrow_mut().push("denied".into()))
                .into_any_element(),
            PermissionPrompt::new("prompt", "Helper", "push to main")
                .read_only(true)
                .into_any_element(),
        ])
    });
    act(window, cx, |window, _| {
        assert!(window.try_find(pair("card", "approve")).is_none());
        assert!(window.try_find(pair("card", "deny")).is_none());
        assert!(window.try_find(pair("card", "always")).is_none());
        assert!(window.try_find(pair("prompt", "allow")).is_none());
        assert!(window.try_find(pair("prompt", "deny")).is_none());
        assert!(window.try_find(pair("prompt", "scopes")).is_none());
        assert_eq!(
            window
                .find_by_label("Helper wants to push to main")
                .description(),
            Some("Read only")
        );
    });
    // The shortcuts answer nothing, and the request never runs out here.
    act(window, cx, |window, cx| {
        window.press("escape", cx);
        window.press("secondary-enter", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    assert!(denied.borrow().is_empty(), "{:?}", denied.borrow());
}

#[isonomic_ui::test]
fn an_expired_or_withdrawn_approval_is_not_drawn_as_a_denial(cx: &mut TestAppContext) {
    let window = show(cx, || {
        v_stack(vec![
            ApprovalCard::new("expired", "Send the newsletter")
                .status(ApprovalStatus::Pending)
                .unanswered(Some(Unanswered::Expired))
                .into_any_element(),
            ApprovalCard::new("withdrawn", "Deploy")
                .unanswered(Some(Unanswered::Withdrawn))
                .into_any_element(),
        ])
    });
    act(window, cx, |window, _| {
        for card in ["expired", "withdrawn"] {
            assert!(window.try_find(pair(card, "approve")).is_none(), "{card}");
            assert!(window.try_find(pair(card, "deny")).is_none(), "{card}");
        }
    });
}

#[isonomic_ui::test]
fn a_decided_draft_offers_no_undo(cx: &mut TestAppContext) {
    let (window, view) = open(cx, |window, cx| {
        let card = cx.new(|cx| {
            DraftReviewCard::new(window, cx)
                .contact(DraftContact::new("Imani", "imani@example.com"))
                .tone(DraftTone::new("Plain", |to| {
                    format!("Hello {}", to.first_name())
                }))
                .answered(DraftOutcome::Sent)
        });
        Holder(card, None)
    });
    act(window, cx, |window, _| {
        assert!(window.try_find("undo").is_none());
        assert!(window.try_find("send").is_none());
    });
    let card = cx.update(|cx| view.read(cx).0.clone());
    cx.update(|cx| card.update(cx, |card, cx| card.set_answered(None, cx)));
    cx.update(|cx| assert!(!card.read(cx).frozen()));
    cx.update(|cx| {
        card.update(cx, |card, cx| {
            card.set_unanswered(Some(Unanswered::Expired), cx)
        })
    });
    cx.update(|cx| assert!(card.read(cx).frozen()));
}

#[isonomic_ui::test]
fn a_cancelled_or_expired_confirmation_folds_to_one_row(cx: &mut TestAppContext) {
    let item = || ConfirmationItem::new("room", "Room", 120.).editable();
    let window = show(cx, move || {
        v_stack(vec![
            ConfirmationCard::new("cancelled", "Book the room")
                .items(vec![item()])
                .status(ConfirmationStatus::Cancelled)
                .into_any_element(),
            ConfirmationCard::new("expired", "Book the room")
                .items(vec![item()])
                .unanswered(Some(Unanswered::Expired))
                .into_any_element(),
        ])
    });
    act(window, cx, |window, _| {
        for card in ["cancelled", "expired"] {
            let part = |name: &str| {
                isonomic_ui::ElementId::NamedChild(
                    std::sync::Arc::new(card.into()),
                    name.to_string().into(),
                )
            };
            for button in ["confirm", "cancel", "edit", "less-room", "more-room"] {
                assert!(window.try_find(part(button)).is_none(), "{card} {button}");
            }
        }
    });
}

#[isonomic_ui::test]
fn a_frozen_question_draws_for_every_outcome(cx: &mut TestAppContext) {
    let question = || {
        Question::new("plan", "Which plan?")
            .option(QuestionOption::new("a", "Basic"))
            .option(QuestionOption::new("b", "Pro"))
    };
    let window = show(cx, move || {
        v_stack(vec![
            AnsweredQuestion::new(
                "one",
                question(),
                QuestionOutcome::Answered(QuestionAnswer::Option("b".into())),
            )
            .into_any_element(),
            AnsweredQuestion::new(
                "words",
                question(),
                QuestionOutcome::Answered(QuestionAnswer::Text("Neither".into())),
            )
            .into_any_element(),
            AnsweredQuestion::new(
                "moved",
                question(),
                QuestionOutcome::Unanswered(Unanswered::MovedOn),
            )
            .into_any_element(),
        ])
    });
    assert!(shows(window, cx, "Which plan?, answered: Pro"));
    assert!(shows(window, cx, "Which plan?, answered: Neither"));
    assert!(shows(
        window,
        cx,
        "Which plan?, Not answered \u{2013} the conversation moved on"
    ));
}

/// The id of part `name` made as `(id, name)`.
fn pair(id: &str, name: &'static str) -> isonomic_ui::ElementId {
    (
        isonomic_ui::ElementId::from(isonomic_ui::SharedString::from(id.to_string())),
        name,
    )
        .into()
}

fn v_stack(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .children(children)
        .into_any_element()
}

#[isonomic_ui::test]
fn asking_again_under_a_new_id_starts_a_fresh_countdown(cx: &mut TestAppContext) {
    let round = Rc::new(std::cell::Cell::new(0_usize));
    let drawn = round.clone();
    let window = show(cx, move || {
        ApprovalCard::new(("ask", drawn.get()), "Send reminders")
            .expires_in(std::time::Duration::from_secs(45))
            .into_any_element()
    });
    assert!(shows(window, cx, "Expires in 0:45"));
    act(window, cx, |window, cx| {
        window.dispatch_keystroke(isonomic_ui::Keystroke::parse("escape").unwrap(), cx);
    });
    round.set(1);
    act(window, cx, |window, _| window.refresh());
    assert!(
        shows(window, cx, "Expires in 0:45"),
        "a new request counts down from the start"
    );
}
