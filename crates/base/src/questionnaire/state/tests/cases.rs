use super::*;

#[test]
fn schema_rejects_duplicate_names_and_invalid_single_defaults() {
    let duplicate_items = vec![
        QuestionnaireItemDefinition::new("same", "One"),
        QuestionnaireItemDefinition::new("same", "Two"),
    ];
    assert_eq!(
        QuestionnaireState::validate_schema(&duplicate_items),
        Err(QuestionnaireSchemaError::DuplicateItem("same".into()))
    );

    let invalid_default = vec![
        QuestionnaireItemDefinition::new("single", "Single").with_choices([
            QuestionnaireChoiceDefinition::new("a", "A").with_default_selected(true),
            QuestionnaireChoiceDefinition::new("b", "B").with_default_selected(true),
        ]),
    ];
    assert_eq!(
        QuestionnaireState::validate_schema(&invalid_default),
        Err(QuestionnaireSchemaError::MultipleDefaultsForSingleItem(
            "single".into()
        ))
    );

    let duplicate_choice = vec![
        QuestionnaireItemDefinition::new("item", "Item").with_choices([
            QuestionnaireChoiceDefinition::new("same", "One"),
            QuestionnaireChoiceDefinition::new("same", "Two"),
        ]),
    ];
    assert_eq!(
        QuestionnaireState::validate_schema(&duplicate_choice),
        Err(QuestionnaireSchemaError::DuplicateChoice {
            item: "item".into(),
            choice: "same".into(),
        })
    );
}

#[gpui::test]
fn validates_navigates_skips_and_emits_completion_before_submit(cx: &mut TestAppContext) {
    let (harness, state, _, _, cx) = harness(cx);

    assert_eq!(cx.read(|cx| state.read(cx).progress().current()), 1);
    assert_eq!(cx.read(|cx| state.read(cx).progress().total()), 2);
    assert_eq!(
        cx.read(|cx| state.read(cx).item_state("first").unwrap().status()),
        QuestionnaireItemStatus::Unanswered
    );
    assert!(!cx.update(|window, cx| state.update(cx, |state, cx| state.submit(window, cx))));
    assert!(cx.read(|cx| state.read(cx).error("first").is_some()));
    assert_eq!(
        cx.read(|cx| state.read(cx).error("second").unwrap().clone()),
        QuestionnaireValidationError::Message("Use the valid answer".into())
    );

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_input_value("first", "draft", window, cx).unwrap();
        });
    });
    assert!(cx.read(|cx| state.read(cx).error("first").is_none()));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_input_value("first", "", window, cx).unwrap();
        });
    });
    assert!(
        cx.read(|cx| state.read(cx).error("first").is_some()),
        "once validation has been attempted, clearing an answer updates the error live"
    );

    state.update(cx, |state, cx| {
        state.activate_choice("first", "a", cx).unwrap()
    });
    assert!(cx.update(|window, cx| { state.update(cx, |state, cx| state.go_next(window, cx)) }));
    assert_eq!(
        cx.read(|cx| state.read(cx).current_item().unwrap().clone()),
        "second"
    );
    assert!(
        cx.update(|window, cx| { state.update(cx, |state, cx| state.skip_current(window, cx)) })
    );

    assert!(cx.read(|cx| state.read(cx).is_complete()));
    assert_eq!(
        cx.read(|cx| state.read(cx).item_state("second").unwrap().status()),
        QuestionnaireItemStatus::Skipped
    );
    assert_eq!(
        cx.read(|cx| harness.read(cx).events.clone()),
        vec!["answer", "current", "answer", "completed", "submit"]
    );
}

#[gpui::test]
fn keeps_input_draft_separate_and_synchronizes_silent_setters_and_reset(cx: &mut TestAppContext) {
    let (harness, state, first_input, second_input, cx) = harness(cx);
    let initial_events = cx.read(|cx| harness.read(cx).events.len());

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state
                .set_answer(
                    "first",
                    QuestionnaireAnswer::new().with_freeform("  custom  "),
                    window,
                    cx,
                )
                .unwrap();
        });
    });
    assert_eq!(
        cx.read(|cx| harness.read(cx).events.len()),
        initial_events,
        "programmatic setters are silent"
    );
    assert_eq!(cx.read(|cx| first_input.read(cx).value()), "  custom  ");
    assert_eq!(
        cx.read(|cx| {
            state
                .read(cx)
                .answer("first")
                .unwrap()
                .freeform()
                .unwrap()
                .clone()
        }),
        "  custom  "
    );

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state
                .set_answer(
                    "first",
                    QuestionnaireAnswer::new().with_choices(["a"]),
                    window,
                    cx,
                )
                .unwrap();
        });
    });
    assert_eq!(cx.read(|cx| first_input.read(cx).value()), "  custom  ");
    assert!(cx.read(|cx| { state.read(cx).answer("first").unwrap().freeform().is_none() }));
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("first").unwrap().choices()[0].clone()),
        "a"
    );

    cx.update(|window, cx| {
        first_input.update(cx, |input, cx| input.replace_all("", window, cx));
    });
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| harness.read(cx).events.len()),
        initial_events,
        "editing an unselected draft does not change the semantic answer"
    );
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("first").unwrap().choices()[0].clone()),
        "a"
    );

    state.update(cx, |state, cx| {
        state.activate_choice("first", "b", cx).unwrap()
    });

    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.reset(window, cx));
    });
    assert_eq!(cx.read(|cx| first_input.read(cx).value()), "");
    assert_eq!(cx.read(|cx| second_input.read(cx).value()), "initial draft");
    assert!(cx.read(|cx| state.read(cx).answer("first").unwrap().is_empty()));
    assert_eq!(
        cx.read(|cx| {
            state
                .read(cx)
                .answer("second")
                .unwrap()
                .freeform()
                .unwrap()
                .clone()
        }),
        "initial draft"
    );
    assert_eq!(
        cx.read(|cx| harness.read(cx).events.len()),
        initial_events + 1
    );
}

#[gpui::test]
fn validates_all_items_and_returns_to_the_first_invalid_item(cx: &mut TestAppContext) {
    let (_, state, _, _, cx) = harness(cx);
    state.update(cx, |state, cx| {
        state.activate_choice("first", "a", cx).unwrap()
    });

    assert!(!cx.update(|window, cx| { state.update(cx, |state, cx| state.submit(window, cx)) }));
    assert_eq!(
        cx.read(|cx| state.read(cx).current_item().unwrap().clone()),
        "second"
    );
    assert_eq!(
        cx.read(|cx| state.read(cx).error("second").unwrap().clone()),
        QuestionnaireValidationError::Message("Use the valid answer".into())
    );

    state.update(cx, |state, cx| {
        state
            .set_external_error("first", "Server rejected it", cx)
            .unwrap()
    });
    assert!(!cx.update(|window, cx| { state.update(cx, |state, cx| state.submit(window, cx)) }));
    assert_eq!(
        cx.read(|cx| state.read(cx).current_item().unwrap().clone()),
        "first"
    );

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.clear_external_error("first", cx).unwrap();
            state
                .set_input_value("second", "valid", window, cx)
                .unwrap();
        });
    });
    assert!(cx.update(|window, cx| { state.update(cx, |state, cx| state.submit(window, cx)) }));
}

#[gpui::test]
fn preserves_schema_order_and_temporarily_excludes_disabled_answers(cx: &mut TestAppContext) {
    let (_, state, _, _, cx) = harness(cx);

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state
                .set_answer(
                    "second",
                    QuestionnaireAnswer::new()
                        .with_choices(["y", "x", "y"])
                        .with_freeform("valid"),
                    window,
                    cx,
                )
                .unwrap();
        });
    });
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("second").unwrap().choices().to_vec()),
        vec![SharedString::from("x"), SharedString::from("y")]
    );
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_current_item("second", window, cx).unwrap();
            state.focus_current_item(window, cx);
            assert!(state.focus_next_answer(window, cx));
        });
    });
    assert_eq!(
        cx.update(|window, cx| state.read(cx).focused_current_choice(window).cloned()),
        Some("x".into()),
        "filled multiple choices are focused in schema order"
    );
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("second").unwrap().choices().to_vec()),
        vec![SharedString::from("x"), SharedString::from("y")],
        "focusing a filled choice does not toggle it"
    );

    state.update(cx, |state, cx| {
        state.set_choice_disabled("second", "x", true, cx).unwrap()
    });
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("second").unwrap().choices().to_vec()),
        vec![SharedString::from("y")]
    );
    state.update(cx, |state, cx| {
        state.set_choice_disabled("second", "x", false, cx).unwrap()
    });
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("second").unwrap().choices().to_vec()),
        vec![SharedString::from("x"), SharedString::from("y")]
    );

    let error = cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_answer(
                "second",
                QuestionnaireAnswer::new().with_choices(["unknown"]),
                window,
                cx,
            )
        })
    });
    assert_eq!(
        error,
        Err(QuestionnaireSchemaError::UnknownChoice {
            item: "second".into(),
            choice: "unknown".into(),
        })
    );
}

#[gpui::test]
fn shortcuts_disabled_current_fallback_and_recompletion_are_deterministic(cx: &mut TestAppContext) {
    let (harness, state, first_input, _, cx) = harness(cx);
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state
                .set_answer(
                    "first",
                    QuestionnaireAnswer::new().with_choices(["b"]),
                    window,
                    cx,
                )
                .unwrap();
            state.focus_current_item(window, cx);
            assert!(state.focus_next_answer(window, cx));
        });
    });
    assert_eq!(
        cx.update(|window, cx| state.read(cx).focused_current_choice(window).cloned()),
        Some("b".into()),
        "the first move from the item group focuses the existing answer"
    );
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("first").unwrap().choices()[0].clone()),
        "b",
        "focusing the filled radio does not replace the answer"
    );
    cx.update(|window, cx| state.update(cx, |state, cx| state.reset(window, cx)));

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.focus_input("first", window, cx);
            assert!(!state.current_input_has_text(cx));
            assert!(state.focus_next_answer(window, cx));
        });
    });
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("first").unwrap().choices()[0].clone()),
        "a",
        "an empty focused input may move to and activate a radio"
    );
    cx.update(|window, cx| state.update(cx, |state, cx| state.reset(window, cx)));

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_input_value("first", "draft", window, cx).unwrap();
            state.focus_input("first", window, cx);
            assert!(state.current_input_has_text(cx));
            assert!(!state.focus_next_answer(window, cx));
        });
    });
    assert!(cx.update(|window, cx| first_input.focus_handle(cx).is_focused(window)));
    cx.update(|window, cx| state.update(cx, |state, cx| state.reset(window, cx)));

    assert!(cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.focus_current_item(window, cx);
            state.focus_next_answer(window, cx)
        })
    }));
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("first").unwrap().choices()[0].clone()),
        "a",
        "moving from the item group to a radio activates it"
    );
    cx.update(|window, cx| state.update(cx, |state, cx| state.reset(window, cx)));

    assert_eq!(
        cx.read(|cx| state.read(cx).shortcut_for_choice("first", "a")),
        Some("A".into())
    );
    state.update(cx, |state, cx| {
        state.set_choice_disabled("first", "a", true, cx).unwrap()
    });
    assert_eq!(
        cx.read(|cx| state.read(cx).shortcut_for_choice("first", "b")),
        Some("A".into())
    );
    state.update(cx, |state, cx| {
        state.set_choice_disabled("first", "a", false, cx).unwrap()
    });
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            assert!(state.activate_shortcut("a", window, cx));
            state.focus_choice("first", "a", window, cx);
            assert!(state.move_current_radio(1, window, cx));
            assert!(state.go_next(window, cx));
            assert!(state.skip_current(window, cx));
        });
    });
    assert!(cx.read(|cx| state.read(cx).is_complete()));

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state
                .set_input_value("second", "valid", window, cx)
                .unwrap();
            state.activate_choice("second", "x", cx).unwrap();
        });
    });
    assert!(!cx.read(|cx| state.read(cx).is_complete()));
    assert!(cx.update(|window, cx| { state.update(cx, |state, cx| state.submit(window, cx)) }));
    let events = cx.read(|cx| harness.read(cx).events.clone());
    assert_eq!(
        events.iter().filter(|event| **event == "completed").count(),
        2
    );

    let before_disable = events.len();
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_item_disabled("second", true, window, cx).unwrap();
        });
    });
    assert_eq!(
        cx.read(|cx| state.read(cx).current_item().unwrap().clone()),
        "first"
    );
    assert_eq!(
        cx.read(|cx| harness.read(cx).events.len()),
        before_disable,
        "programmatic disable and fallback are silent"
    );
}

#[gpui::test]
fn choosing_a_single_answer_holds_it_then_confirms(cx: &mut TestAppContext) {
    let (harness, state, cx) = choose_harness(cx);

    choose(cx, &state, "first", "a");
    cx.run_until_parked();
    assert_eq!(
        current(cx, &state),
        "first",
        "the choice is shown before moving"
    );
    assert_eq!(
        cx.read(|cx| state.read(cx).answer("first").unwrap().choices().to_vec()),
        vec![SharedString::from("a")]
    );
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "second");

    // Going back and choosing the selected answer again confirms at once.
    cx.update(|window, cx| state.update(cx, |state, cx| state.go_previous(window, cx)));
    choose(cx, &state, "first", "a");
    assert_eq!(current(cx, &state), "second");

    // The last item submits once, even when activated twice in a row.
    choose(cx, &state, "second", "x");
    cx.update(|window, cx| state.update(cx, |state, cx| state.go_next(window, cx)));
    assert_eq!(current(cx, &state), "third");
    choose(cx, &state, "third", "c");
    choose(cx, &state, "third", "c");
    wait_out_hold(cx);
    assert_eq!(count(cx, &harness, "submit"), 1);
    assert_eq!(count(cx, &harness, "completed"), 1);

    // A second answer replaces the pending confirm instead of adding one.
    choose(cx, &state, "third", "d");
    choose(cx, &state, "third", "c");
    wait_out_hold(cx);
    assert_eq!(count(cx, &harness, "submit"), 2);
}

#[gpui::test]
fn a_rejected_choice_stays_on_its_item(cx: &mut TestAppContext) {
    let (harness, state, cx) = choose_harness(cx);

    choose(cx, &state, "first", "rejected");
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "first");
    assert_eq!(
        cx.read(|cx| state.read(cx).error("first").cloned()),
        Some(QuestionnaireValidationError::Message(
            "Pick another answer".into()
        ))
    );
    assert_eq!(
        cx.update(|window, cx| state.read(cx).focused_current_choice(window).cloned()),
        Some("rejected".into()),
        "the invalid answer keeps focus"
    );
    assert_eq!(count(cx, &harness, "current"), 0);
}
