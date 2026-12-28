use super::*;

#[test]
fn compound_parts_support_builder_customization() {
    let _ = QuestionnaireChoiceDescription::new()
        .opacity(0.8)
        .child("Description");
}

#[gpui::test]
fn progress_projects_numeric_accessibility(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_empty_window();
    window.update(|window, cx| {
        let state = cx.new(|cx| {
            QuestionnaireState::new(
                vec![
                    QuestionnaireItemDefinition::new("first", "First"),
                    QuestionnaireItemDefinition::new("second", "Second"),
                ],
                cx,
            )
            .unwrap()
        });
        let mut node = accesskit::Node::new(Role::ProgressIndicator);
        QuestionnaireProgress::new(&state)
            .render(window, cx)
            .into_element()
            .write_a11y_info(&mut node);

        assert_eq!(node.numeric_value(), Some(1.));
        assert_eq!(node.min_numeric_value(), Some(0.));
        assert_eq!(node.max_numeric_value(), Some(2.));

        let root = Questionnaire::new(&state).render(window, cx).into_element();
        assert_eq!(root.a11y_role(), Some(Role::Form));
    });
}

#[gpui::test]
fn actions_stay_inside_questionnaire_width(cx: &mut TestAppContext) {
    let (cx, state) = actions_visual_harness(cx, false);
    let entity_id = state.entity_id();
    let root_id = Box::leak(format!("questionnaire-{entity_id}-root").into_boxed_str());
    let actions_id = Box::leak(format!("questionnaire-{entity_id}-actions").into_boxed_str());
    let previous_id = Box::leak(format!("questionnaire-{entity_id}-Previous").into_boxed_str());
    let skip_id = Box::leak(format!("questionnaire-{entity_id}-Skip").into_boxed_str());
    let next_id = Box::leak(format!("questionnaire-{entity_id}-Next").into_boxed_str());
    let submit_id = Box::leak(format!("questionnaire-{entity_id}-Submit").into_boxed_str());
    let root = cx.debug_bounds(root_id).expect("questionnaire rendered");
    let actions = cx.debug_bounds(actions_id).expect("actions rendered");
    let previous = cx.debug_bounds(previous_id).expect("previous rendered");
    let skip = cx.debug_bounds(skip_id).expect("skip rendered");
    let next = cx.debug_bounds(next_id).expect("next rendered");

    assert!(actions.left() >= root.left());
    assert!(actions.right() <= root.right());
    assert_eq!(previous.left(), actions.left());
    assert!(previous.right() <= skip.left());
    assert!(skip.right() <= next.left());
    assert_eq!(next.right(), actions.right());

    cx.update(|window, cx| {
        state
            .update(cx, |state, cx| state.set_current_item("first", window, cx))
            .unwrap();
        window.draw(cx).clear(cx);
    });
    let first_actions = cx.debug_bounds(actions_id).expect("first actions rendered");
    let first_next = cx.debug_bounds(next_id).expect("first next rendered");
    assert!(first_next.left() >= first_actions.left());
    assert_eq!(first_next.right(), first_actions.right());

    cx.update(|window, cx| {
        state
            .update(cx, |state, cx| state.set_current_item("third", window, cx))
            .unwrap();
        window.draw(cx).clear(cx);
    });
    let last_actions = cx.debug_bounds(actions_id).expect("last actions rendered");
    let last_previous = cx
        .debug_bounds(previous_id)
        .expect("last previous rendered");
    let submit = cx.debug_bounds(submit_id).expect("submit rendered");
    assert_eq!(last_previous.left(), last_actions.left());
    assert!(last_previous.right() <= submit.left());
    assert_eq!(submit.right(), last_actions.right());
}

#[gpui::test]
fn action_instance_style_overrides_default_trailing_anchor(cx: &mut TestAppContext) {
    let (cx, state) = actions_visual_harness(cx, true);
    let entity_id = state.entity_id();
    let actions_id = Box::leak(format!("questionnaire-{entity_id}-actions").into_boxed_str());
    let previous_id = Box::leak(format!("questionnaire-{entity_id}-Previous").into_boxed_str());
    let skip_id = Box::leak(format!("questionnaire-{entity_id}-Skip").into_boxed_str());
    let next_id = Box::leak(format!("questionnaire-{entity_id}-Next").into_boxed_str());
    let actions = cx.debug_bounds(actions_id).expect("actions rendered");
    let previous = cx.debug_bounds(previous_id).expect("previous rendered");
    let skip = cx.debug_bounds(skip_id).expect("skip rendered");
    let next = cx.debug_bounds(next_id).expect("next rendered");

    assert_eq!(previous.left(), actions.left());
    assert!(previous.right() <= skip.left());
    assert!(skip.right() <= next.left());
    assert!(next.right() < actions.right());
}

#[gpui::test]
fn parts_take_their_scale_from_the_root_and_a_part_may_override_it(cx: &mut TestAppContext) {
    // A part left alone must land exactly where the same part told to use
    // the root's size lands: the root publishes the scale for all of them.
    let inherited = scale_harness(cx, Size::Small, None);
    let explicit = scale_harness(cx, Size::Small, Some(Size::Small));
    assert_eq!(inherited.size, explicit.size);

    // A different root scale has to move the part, or nothing was inherited.
    let large_root = scale_harness(cx, Size::Large, None);
    assert!(large_root.size.height > inherited.size.height);

    // A part that names its own size keeps it whatever the root says.
    let overridden = scale_harness(cx, Size::Large, Some(Size::Small));
    assert_eq!(overridden.size, inherited.size);
}

#[gpui::test]
fn shortcut_guards_held_keys_before_activation(cx: &mut TestAppContext) {
    let (cx, state) = visual_harness(
        cx,
        vec![
            QuestionnaireItemDefinition::new("choice", "Choice")
                .with_choice(QuestionnaireChoiceDefinition::new("alpha", "Alpha")),
            QuestionnaireItemDefinition::new("second", "Second"),
        ],
        Some(QuestionnaireShortcutMode::Letters),
    );

    simulate_key(cx, "a", true, true);
    simulate_key(cx, "a", false, false);
    simulate_key(cx, "shift-a", false, true);
    cx.update(|_, cx| assert!(state.read(cx).answer("choice").unwrap().is_empty()));

    simulate_key(cx, "a", false, true);
    cx.update(|window, cx| {
        assert_eq!(
            state.read(cx).answer("choice").unwrap().choices(),
            &[SharedString::from("alpha")]
        );
        assert_eq!(
            state
                .read(cx)
                .focused_current_choice(window)
                .map(SharedString::as_ref),
            Some("alpha")
        );
    });
    simulate_key(cx, "enter", false, false);
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "second");
    });
}

#[gpui::test]
fn root_keyboard_preserves_navigation_and_radio_semantics(cx: &mut TestAppContext) {
    let (cx, state) = visual_harness(
        cx,
        vec![
            QuestionnaireItemDefinition::new("first", "First")
                .with_required(true)
                .with_choices([
                    QuestionnaireChoiceDefinition::new("alpha", "Alpha"),
                    QuestionnaireChoiceDefinition::new("beta", "Beta"),
                ]),
            QuestionnaireItemDefinition::new("second", "Second"),
        ],
        None,
    );

    simulate_key(cx, "right", false, false);
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "first");
        assert!(state.read(cx).answer("first").unwrap().is_empty());
    });

    cx.update(|window, cx| {
        let focus_handle = state
            .read(cx)
            .choice_focus_handle("first", "alpha")
            .unwrap()
            .clone();
        focus_handle.focus(window, cx);
    });
    simulate_key(cx, "enter", false, false);
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "first");
        assert!(state.read(cx).answer("first").unwrap().is_empty());
    });

    simulate_key(cx, "right", false, false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|_, cx| {
        assert_eq!(
            state.read(cx).answer("first").unwrap().choices(),
            &[SharedString::from("beta")]
        );
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "first");
    });

    simulate_key(cx, "enter", false, false);
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "second");
    });
}

#[gpui::test]
fn empty_input_enter_stays_put_and_arrows_move_to_answers(cx: &mut TestAppContext) {
    let (cx, state) = input_visual_harness(cx, false);
    focus_input(cx, &state, "first");

    simulate_key(cx, "enter", false, false);
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "first");
        assert!(state.read(cx).answer("first").unwrap().is_empty());
        assert!(state.read(cx).error("first").is_none());
    });

    simulate_key(cx, "secondary-enter", false, false);
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "first");
        assert!(state.read(cx).error("first").is_some());
    });

    focus_input(cx, &state, "first");
    simulate_key(cx, "up", false, false);
    cx.update(|window, cx| {
        assert_eq!(
            state
                .read(cx)
                .focused_current_choice(window)
                .map(SharedString::as_ref),
            Some("beta")
        );
    });

    simulate_key(cx, "down", false, false);
    cx.update(|window, cx| {
        assert!(state.read(cx).is_current_input_focused(window));
        assert_eq!(
            state.read(cx).answer("first").unwrap().choices(),
            &[SharedString::from("beta")]
        );
    });

    simulate_key(cx, "down", false, false);
    cx.update(|window, cx| {
        assert_eq!(
            state
                .read(cx)
                .focused_current_choice(window)
                .map(SharedString::as_ref),
            Some("alpha")
        );
        assert_eq!(
            state.read(cx).answer("first").unwrap().choices(),
            &[SharedString::from("alpha")]
        );
    });

    simulate_key(cx, "down", false, false);
    cx.update(|window, cx| {
        assert_eq!(
            state
                .read(cx)
                .focused_current_choice(window)
                .map(SharedString::as_ref),
            Some("beta")
        );
        assert_eq!(
            state.read(cx).answer("first").unwrap().choices(),
            &[SharedString::from("beta")]
        );
    });

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state
                .set_input_value("first", "Preserved draft", window, cx)
                .unwrap();
            state.activate_choice("first", "alpha", cx).unwrap();
        });
    });
    focus_input(cx, &state, "first");
    simulate_key(cx, "enter", false, false);
    cx.update(|_, cx| {
        let answer = state.read(cx).answer("first").unwrap();
        assert_eq!(state.read(cx).current_item().unwrap().as_ref(), "first");
        assert_eq!(answer.choices(), &[SharedString::from("alpha")]);
        assert!(answer.freeform().is_none());
    });
}

#[gpui::test]
fn filled_group_input_keeps_text_editing_directions(cx: &mut TestAppContext) {
    let (cx, state) = input_visual_harness(cx, true);
    cx.update(|window, cx| {
        state
            .update(cx, |state, cx| {
                state.set_input_value("first", "Freeform answer", window, cx)
            })
            .unwrap();
    });
    focus_input(cx, &state, "first");

    simulate_key(cx, "down", false, false);
    cx.update(|window, cx| {
        let state = state.read(cx);
        assert!(state.is_current_input_focused(window));
        assert_eq!(
            state
                .answer("first")
                .unwrap()
                .freeform()
                .map(SharedString::as_ref),
            Some("Freeform answer")
        );
        assert!(state.answer("first").unwrap().choices().is_empty());
    });

    simulate_key(cx, "up", false, false);
    cx.update(|window, cx| {
        let state = state.read(cx);
        assert!(state.is_current_input_focused(window));
        assert_eq!(
            state
                .answer("first")
                .unwrap()
                .freeform()
                .map(SharedString::as_ref),
            Some("Freeform answer")
        );
        assert!(state.answer("first").unwrap().choices().is_empty());
    });
}

#[gpui::test]
fn clicking_a_single_choice_shows_it_then_advances(cx: &mut TestAppContext) {
    let (cx, view, state) = choose_harness(cx);

    click_choice(cx, "first", "alpha");
    cx.run_until_parked();
    assert_eq!(
        choices(cx, &state, "first"),
        vec![SharedString::from("alpha")]
    );
    assert_eq!(current(cx, &state), "first", "the selection paints first");
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "second");

    click_choice(cx, "second", "x");
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "second", "a checkbox only toggles");
    assert_eq!(choices(cx, &state, "second"), vec![SharedString::from("x")]);

    cx.update(|window, cx| state.update(cx, |state, cx| state.go_next(window, cx)));
    focus_input(cx, &state, "third");
    cx.simulate_input("draft");
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "third", "typing never advances");

    click_choice(cx, "third", "omega");
    click_choice(cx, "third", "omega");
    wait_out_hold(cx);
    assert_eq!(
        cx.update(|_, cx| view.read(cx).submits),
        1,
        "a double click on the last item submits once"
    );

    // Choosing the selected answer again after going back confirms it.
    cx.update(|window, cx| {
        state
            .update(cx, |state, cx| state.set_current_item("first", window, cx))
            .unwrap();
    });
    click_choice(cx, "first", "alpha");
    assert_eq!(current(cx, &state), "second");
}

#[gpui::test]
fn shortcuts_and_space_advance_while_arrows_only_move(cx: &mut TestAppContext) {
    let (cx, _, state) = choose_harness(cx);

    focus_choice(cx, &state, "first", "alpha");
    press(cx, "down");
    wait_out_hold(cx);
    assert_eq!(
        choices(cx, &state, "first"),
        vec![SharedString::from("beta")]
    );
    assert_eq!(
        current(cx, &state),
        "first",
        "an arrow moves the selection only"
    );

    simulate_key(cx, "1", false, true);
    cx.run_until_parked();
    assert_eq!(
        choices(cx, &state, "first"),
        vec![SharedString::from("alpha")]
    );
    assert_eq!(current(cx, &state), "first");
    wait_out_hold(cx);
    assert_eq!(current(cx, &state), "second");

    simulate_key(cx, "2", false, true);
    wait_out_hold(cx);
    assert_eq!(
        current(cx, &state),
        "second",
        "a multiple-answer shortcut toggles"
    );
    assert_eq!(choices(cx, &state, "second"), vec![SharedString::from("y")]);

    cx.update(|window, cx| state.update(cx, |state, cx| state.go_previous(window, cx)));
    focus_choice(cx, &state, "first", "beta");
    press(cx, "space");
    wait_out_hold(cx);
    assert_eq!(
        choices(cx, &state, "first"),
        vec![SharedString::from("beta")]
    );
    assert_eq!(current(cx, &state), "second", "Space chooses and advances");
}

#[test]
fn invalid_error_projects_alert_role() {
    let error = questionnaire_error_root("questionnaire-error-test".into()).into_element();
    assert_eq!(error.a11y_role(), Some(Role::Alert));
}
