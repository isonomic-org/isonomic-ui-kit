use super::*;

#[isonomic_ui::test]
fn manual_opens_completion_for_the_word_before_the_caret(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    fixture.input("ri", cx);
    fixture.press("escape", cx);
    fixture.assert_editor("pri", cx);
    let typed = fixture.provider.requests.borrow().len();

    fixture.show_completions(cx);
    assert_eq!(
        fixture.provider.requests.borrow().get(typed),
        Some(&CompletionRequest {
            text: "pri".into(),
            offset: 3,
            trigger: CompletionContext {
                trigger_kind: CompletionTriggerKind::INVOKED,
                trigger_character: None,
            },
        })
    );
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
}

#[isonomic_ui::test]
fn manual_with_no_word_before_the_caret_asks_with_an_empty_query(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.show_completions(cx);
    assert_eq!(
        *fixture.provider.requests.borrow(),
        vec![CompletionRequest {
            text: "".into(),
            offset: 0,
            trigger: CompletionContext {
                trigger_kind: CompletionTriggerKind::INVOKED,
                trigger_character: None,
            },
        }]
    );
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
}

#[isonomic_ui::test]
fn manual_completion_keeps_an_open_menu_and_its_selected_item(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.show_completions(cx);
    fixture.press("down", cx);
    fixture.show_completions(cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
    fixture.press("enter", cx);
    fixture.assert_editor("println", cx);
}

#[isonomic_ui::test]
fn manual_completion_cancels_an_older_pending_request(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.show_completions(cx);
    fixture.show_completions(cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 2);
    fixture.provider.respond(0, Some("private"));
    fixture.settle(cx);
    fixture.provider.respond(1, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
}

#[isonomic_ui::test]
fn manual_completion_is_cancelled_by_escape_or_a_caret_round_trip(cx: &mut TestAppContext) {
    for escape in [true, false] {
        let fixture = Fixture::deferred(cx);
        fixture.set_value("pri", cx);
        fixture.select(3..3, cx);
        fixture.show_completions(cx);
        if escape {
            fixture.press("escape", cx);
        } else {
            fixture.press("left", cx);
            fixture.press("right", cx);
        }
        fixture.provider.respond(0, Some("print"));
        fixture.settle(cx);
        fixture.press("enter", cx);
        fixture.assert_editor("pri\n", cx);
    }
}

#[isonomic_ui::test]
fn manual_completion_clears_inline_suggestions_before_a_pending_request(cx: &mut TestAppContext) {
    let (fixture, inline) = inline_fixture(cx, false);
    let provider = Rc::new(Suggestions {
        deferred: true,
        ..Default::default()
    });
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().completion_provider = Some(provider.clone())
    });
    fixture.show_completions(cx);
    fixture.press("tab", cx);
    fixture.assert_editor("p  ", cx);
    assert_eq!(inline.requests.borrow().len(), 1);
    provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p  \n", cx);
}

#[isonomic_ui::test]
fn manual_completion_cancels_pending_inline_debounce(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    let inline = Rc::new(InlineSuggestions::default());
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().completion_provider = Some(inline.clone())
    });
    fixture.input("p", cx);
    assert!(inline.requests.borrow().is_empty());
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().completion_provider = Some(fixture.provider.clone())
    });
    fixture.show_completions(cx);
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(1));
    fixture.settle(cx);
    assert!(inline.requests.borrow().is_empty());
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
}

#[isonomic_ui::test]
fn arrow_navigation_accepts_the_selected_completion(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    fixture.press("down", cx);
    fixture.press("down", cx);
    fixture.press("up", cx);
    fixture.assert_editor("p", cx);
    fixture.press("enter", cx);
    fixture.assert_editor("println", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
}

#[isonomic_ui::test]
fn completion_popup_follows_caret_on_first_frame(cx: &mut TestAppContext) {
    // The popup anchors to the caret from the input's current-frame prepaint
    // geometry, so it must sit at the new caret position on the very frame
    // the caret moves — not one frame later.
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);

    let before = cx
        .update_window(fixture.handle.into(), |_, window, _| {
            window.find("completion-menu").bounds()
        })
        .unwrap();

    let after = fixture.completion_after_first_frame("r", cx);

    assert!(
        after.origin.x > before.origin.x,
        "popup must follow the caret right on the first frame (before {before:?}, after {after:?})"
    );
    // Same line, so y must not move.
    assert_eq!(after.origin.y, before.origin.y);

    // And it must sit at the freshly laid-out caret, not just have moved.
    let expected_x = cx.update(|cx| {
        let geometry = fixture
            .state
            .read(cx)
            .prepaint_caret_geometry()
            .expect("prepaint stashes caret geometry");
        geometry.cursor_bounds().origin.x - px(4.)
    });
    assert!(
        (after.origin.x - expected_x).abs() < px(2.),
        "popup at {after:?} must match fresh caret x {expected_x:?}"
    );
}

#[isonomic_ui::test]
fn completion_popup_opens_above_the_caret_when_it_does_not_fit_below(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.dock_to_bottom(cx);
    fixture.start_completion(cx);

    let (popup, caret_top, _) = fixture.completion_and_caret(cx);
    let viewport = cx
        .update_window(fixture.handle.into(), |_, window, _| window.viewport_size())
        .unwrap();
    assert!(
        popup.bottom() <= viewport.height,
        "popup {popup:?} must stay inside the {viewport:?} viewport"
    );
    assert!(
        (popup.bottom() - (caret_top - px(4.))).abs() < px(2.),
        "popup {popup:?} must sit just above the caret top {caret_top:?}"
    );
}

#[isonomic_ui::test]
fn completion_popup_stays_below_the_caret_when_it_fits(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);

    let (popup, _, caret_bottom) = fixture.completion_and_caret(cx);
    assert!(
        (popup.origin.y - (caret_bottom + px(4.))).abs() < px(2.),
        "popup {popup:?} must sit just below the caret bottom {caret_bottom:?}"
    );
}

#[isonomic_ui::test]
fn typing_over_a_selection_measures_the_prefix_from_where_the_text_begins(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    // No menu has opened yet, so nothing but the replaced range locates the
    // typed text. Replacing a longer span used to drop the request; replacing
    // one of equal length used to hand the provider an empty prefix.
    fixture.set_value("print", cx);
    fixture.select(2..5, cx);
    fixture.input("x", cx);
    fixture.assert_editor("prx", cx);
    fixture.select(0..1, cx);
    fixture.input("q", cx);
    fixture.assert_editor("qrx", cx);
    assert_eq!(
        *fixture.provider.requests.borrow(),
        vec![
            CompletionRequest {
                text: "prx".into(),
                offset: 3,
                trigger: CompletionContext {
                    trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
                    trigger_character: Some("x".into()),
                },
            },
            CompletionRequest {
                text: "qrx".into(),
                offset: 1,
                trigger: CompletionContext {
                    trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
                    trigger_character: Some("q".into()),
                },
            },
        ]
    );
}

// Each response is released explicitly. run_until_parked drains runnable work
// without advancing timers or waiting for a response that the test still owns.
#[isonomic_ui::test]
fn typing_after_visible_completion_keeps_the_refreshed_request_alive(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);

    // Continue typing with a visible popup, then release the refreshed response
    // after drawing its temporarily closed state.
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.input("r", cx);
        assert_eq!(fixture.provider.requests.borrow().len(), 2);
        fixture.provider.respond(1, Some("private"));
    })
    .unwrap();
    fixture.settle(cx);
    fixture.assert_editor("pr", cx);

    fixture.press("enter", cx);
    fixture.assert_editor("private", cx);
}

#[isonomic_ui::test]
fn deleting_prefix_invalidates_pending_completion(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.press("backspace", cx);
    fixture.assert_editor("", cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("\n", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
}

#[isonomic_ui::test]
fn caret_round_trip_does_not_revive_pending_completion(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.press("left", cx);
    fixture.press("right", cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p\n", cx);
}

#[isonomic_ui::test]
fn tab_dismisses_visible_completion_without_accepting_it(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    fixture.press("tab", cx);
    fixture.assert_editor("p  ", cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p  \n", cx);
}

#[isonomic_ui::test]
fn readonly_transition_invalidates_inflight_completion(cx: &mut TestAppContext) {
    protection_invalidates_completion(cx, false);
}

#[isonomic_ui::test]
fn disabled_transition_invalidates_inflight_completion(cx: &mut TestAppContext) {
    protection_invalidates_completion(cx, true);
}

#[isonomic_ui::test]
fn inline_completion_tab_accepts_without_issuing_another_request(cx: &mut TestAppContext) {
    let (fixture, provider) = inline_fixture(cx, false);
    fixture.press("tab", cx);
    fixture.assert_editor("print", cx);
    assert_eq!(provider.requests.borrow().len(), 1);
    fixture.press("enter", cx);
    fixture.assert_editor("print\n", cx);
}

#[isonomic_ui::test]
fn empty_definition_response_preserves_caret_and_editing(cx: &mut TestAppContext) {
    let (fixture, provider) = definition_fixture(cx, DefinitionResponse::Empty);
    fixture.press("f12", cx);
    assert_eq!(
        *provider.requests.borrow(),
        vec![("source target".into(), 6)]
    );
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 6..6));
    fixture.input("!", cx);
    fixture.assert_editor("source! target", cx);
}

#[isonomic_ui::test]
fn definition_provider_error_preserves_caret_and_allows_retry(cx: &mut TestAppContext) {
    let (fixture, provider) = definition_fixture(cx, DefinitionResponse::Error);
    fixture.press("f12", cx);
    assert_eq!(
        *provider.requests.borrow(),
        vec![("source target".into(), 6)]
    );
    fixture.assert_editor("source target", cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 6..6));
    provider.response.set(DefinitionResponse::Location);
    fixture.press("f12", cx);
    assert_eq!(
        *provider.requests.borrow(),
        vec![("source target".into(), 6), ("source target".into(), 6)]
    );
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 7..13));
    fixture.assert_editor("source target", cx);
}

#[isonomic_ui::test]
fn late_definition_response_does_not_move_changed_caret(cx: &mut TestAppContext) {
    let (fixture, provider) = pending_definition_fixture(cx);
    fixture.press("left", cx);
    provider.release(0);
    fixture.settle(cx);
    fixture.assert_editor("source target", cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 5..5));
}

#[isonomic_ui::test]
fn late_definition_response_rejects_changed_text_even_at_original_caret(cx: &mut TestAppContext) {
    let (fixture, provider) = pending_definition_fixture(cx);
    fixture.input("!", cx);
    fixture.press("left", cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).cursor(), 6));
    provider.release(0);
    fixture.settle(cx);
    fixture.assert_editor("source! target", cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 6..6));
}
