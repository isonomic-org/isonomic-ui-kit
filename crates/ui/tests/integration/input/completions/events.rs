use super::*;

#[isonomic_ui::test]
fn escape_cancels_completion_and_preserves_editor_text_and_focus(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    fixture.press("escape", cx);
    fixture.assert_editor("p", cx);
    // Enter now edits the document, proving the dismissed menu cannot accept.
    fixture.press("enter", cx);
    fixture.assert_editor("p\n", cx);
    fixture.input("!", cx);
    fixture.assert_editor("p\n!", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
}

#[isonomic_ui::test]
fn manual_completion_replaces_the_code_action_menu(cx: &mut TestAppContext) {
    let actions = Actions::new("Action", false);
    let fixture = Fixture::new(cx);
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().code_action_providers = vec![actions.clone()]
    });
    fixture.press(CODE_ACTIONS, cx);
    fixture
        .state
        .read_with(cx, |state, _| assert!(state.code_action_menu_state().open));
    fixture.show_completions(cx);
    fixture
        .state
        .read_with(cx, |state, _| assert!(!state.code_action_menu_state().open));
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
    assert!(actions.performed.borrow().is_empty());
}

#[isonomic_ui::test]
fn manual_completion_api_focuses_the_editor_from_an_application_command(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.click("other", cx);
        assert_eq!(window.find("other").focused(), Some(true));
        fixture
            .state
            .update(cx, |state, cx| state.show_completions(window, cx));
    })
    .unwrap();
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
}

#[isonomic_ui::test]
fn completion_response_after_focus_loss_cannot_reopen_on_refocus(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.click("other", cx);
        window.input("other field", cx);
        assert_eq!(
            window.find(("input", fixture.state.entity_id())).focused(),
            Some(false)
        );
    })
    .unwrap();
    fixture.settle(cx);
    assert_eq!(fixture.blurs.get(), 1);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        assert_eq!(window.find("other").value(), Some("other field"));
        assert_eq!(window.find("other").focused(), Some(true));
        window.press("tab", cx);
    })
    .unwrap();
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p\n", cx);
}

#[isonomic_ui::test]
fn focus_round_trip_invalidates_completion_requested_before_blur(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.click("other", cx);
        assert_eq!(window.find("other").focused(), Some(true));
    })
    .unwrap();
    fixture.settle(cx);
    assert_eq!(fixture.blurs.get(), 1);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.press("tab", cx);
    })
    .unwrap();
    fixture.settle(cx);
    fixture.assert_editor("p", cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p\n", cx);
}

#[isonomic_ui::test]
fn clicking_beside_code_action_menu_dismisses_it(cx: &mut TestAppContext) {
    let provider = Actions::new("First action", false);
    let fixture = code_action_fixture(cx, vec![provider.clone()]);
    fixture.press(CODE_ACTIONS, cx);

    cx.update_window(fixture.handle.into(), |_, window, cx| {
        let popup = window.find("code-action-menu").bounds();
        let outside = point(popup.right() + px(24.), popup.center().y);
        assert!(
            outside.x < window.viewport_size().width,
            "popup {popup:?}, viewport {:?}",
            window.viewport_size()
        );
        window.pointer_down(outside, MouseButton::Left, cx);
        window.pointer_up(outside, MouseButton::Left, cx);
        assert!(window.try_find("code-action-menu").is_none());
    })
    .unwrap();
    fixture.settle(cx);
    fixture.state.read_with(cx, |state, _| {
        assert!(!state.code_action_menu_state().open);
    });
    assert!(provider.performed.borrow().is_empty());
}

#[isonomic_ui::test]
fn code_action_selection_routes_to_its_provider_with_selected_range(cx: &mut TestAppContext) {
    let first = Actions::new("First action", false);
    let second = Actions::new("Second action", false);
    let fixture = code_action_fixture(cx, vec![first.clone(), second.clone()]);
    fixture.press(CODE_ACTIONS, cx);
    for provider in [&first, &second] {
        assert_eq!(*provider.requests.borrow(), vec![("value".into(), 3..5)]);
    }
    fixture.press("down", cx);
    fixture.press("enter", cx);
    assert!(first.performed.borrow().is_empty());
    assert_eq!(
        *second.performed.borrow(),
        vec![("Second action".into(), true)]
    );
    fixture.assert_editor("value", cx);
    fixture.press("right", cx);
    fixture.press("enter", cx);
    fixture.assert_editor("value\n", cx);
    assert_eq!(second.performed.borrow().len(), 1);
}

#[isonomic_ui::test]
fn requesting_code_actions_again_replaces_the_open_menu(cx: &mut TestAppContext) {
    let provider = Rc::new(RangeActions::default());
    let fixture = Fixture::new(cx);
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().completion_provider = None;
        state.lsp_mut().code_action_providers = vec![provider.clone()];
    });
    fixture.input("value", cx);
    fixture.press("shift-left", cx);
    fixture.press(CODE_ACTIONS, cx);
    // Widen the selection with the menu still open and ask again.
    fixture.press("shift-left", cx);
    fixture.press(CODE_ACTIONS, cx);
    fixture.press("enter", cx);
    assert_eq!(*provider.performed.borrow(), vec!["3..5".to_string()]);
}

#[isonomic_ui::test]
fn escape_dismisses_code_actions_without_performing_them(cx: &mut TestAppContext) {
    let provider = Actions::new("Action", false);
    let fixture = code_action_fixture(cx, vec![provider.clone()]);
    fixture.press(CODE_ACTIONS, cx);
    assert_eq!(provider.requests.borrow().len(), 1);
    fixture.press("escape", cx);
    fixture.press("right", cx);
    fixture.press("enter", cx);
    fixture.assert_editor("value\n", cx);
    assert!(provider.performed.borrow().is_empty());
}

#[isonomic_ui::test]
fn failed_code_action_provider_does_not_hide_successful_provider(cx: &mut TestAppContext) {
    let failed = Actions::new("Failed action", true);
    let successful = Actions::new("Successful action", false);
    let fixture = code_action_fixture(cx, vec![failed.clone(), successful.clone()]);
    fixture.press(CODE_ACTIONS, cx);
    fixture.press("enter", cx);
    assert_eq!(failed.requests.borrow().len(), 1);
    assert!(failed.performed.borrow().is_empty());
    assert_eq!(
        *successful.performed.borrow(),
        vec![("Successful action".into(), true)]
    );
    fixture.assert_editor("value", cx);
}

#[isonomic_ui::test]
fn all_code_action_providers_failing_preserves_normal_enter(cx: &mut TestAppContext) {
    let provider = Actions::new("Failed action", true);
    let fixture = code_action_fixture(cx, vec![provider.clone()]);
    fixture.press("right", cx);
    fixture.press(CODE_ACTIONS, cx);
    assert_eq!(provider.requests.borrow().len(), 1);
    fixture.press("enter", cx);
    fixture.assert_editor("value\n", cx);
    assert!(provider.performed.borrow().is_empty());
}

#[isonomic_ui::test]
fn go_to_definition_requests_current_symbol_without_hover_and_selects_target(
    cx: &mut TestAppContext,
) {
    let (fixture, provider) = definition_fixture(cx, DefinitionResponse::Location);
    fixture.press("f12", cx);
    assert_eq!(
        *provider.requests.borrow(),
        vec![("source target".into(), 6)]
    );
    fixture.assert_editor("source target", cx);
    cx.update(|cx| {
        assert_eq!(fixture.state.read(cx).selected_range(), 7..13);
        assert_eq!(fixture.state.read(cx).selected_value(), "target");
    });
}

#[isonomic_ui::test]
fn go_to_definition_dispatches_show_document_and_respects_host_handling(cx: &mut TestAppContext) {
    let (fixture, provider) = definition_fixture(cx, DefinitionResponse::Location);
    let shown = Rc::new(RefCell::new(Vec::new()));
    fixture.state.update(cx, |state, _| {
        let shown = shown.clone();
        state.lsp_mut().show_document = Some(Rc::new(move |params, _, _| {
            shown.borrow_mut().push(params.clone());
            true
        }));
    });
    fixture.press("f12", cx);
    assert_eq!(
        *provider.requests.borrow(),
        vec![("source target".into(), 6)]
    );
    let shown = shown.borrow();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].uri.as_str(), "fixture:///definition");
    assert_eq!(shown[0].external, Some(false));
    assert_eq!(shown[0].take_focus, Some(true));
    assert_eq!(
        shown[0].selection,
        Some(Range::new(Position::new(0, 7), Position::new(0, 13)))
    );
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 6..6));
    fixture.assert_editor("source target", cx);
}

#[isonomic_ui::test]
fn late_definition_response_cannot_navigate_after_blur_and_keyboard_refocus(
    cx: &mut TestAppContext,
) {
    let (fixture, provider) = pending_definition_fixture(cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.click("other", cx);
        assert_eq!(window.find("other").focused(), Some(true));
    })
    .unwrap();
    fixture.settle(cx);
    assert_eq!(fixture.blurs.get(), 1);
    fixture.press("tab", cx);
    fixture.assert_editor("source target", cx);
    provider.release(0);
    fixture.settle(cx);
    fixture.assert_editor("source target", cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 6..6));
}

#[isonomic_ui::test]
fn pending_keyboard_definition_survives_pointer_leaving_editor(cx: &mut TestAppContext) {
    let (fixture, provider) = pending_definition_fixture(cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        // Hover the other field without clicking: the pointer leaves the editor
        // while the keyboard action's focus, document, and caret stay valid.
        window.hover("other", cx);
        assert_eq!(window.find("other").focused(), Some(false));
        assert_eq!(
            window.find(("input", fixture.state.entity_id())).focused(),
            Some(true)
        );
    })
    .unwrap();
    fixture.settle(cx);
    assert_eq!(fixture.blurs.get(), 0);
    provider.release(0);
    fixture.settle(cx);
    fixture.assert_editor("source target", cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 7..13));
    assert_eq!(provider.requests.borrow().len(), 1);
}

#[isonomic_ui::test]
fn second_keyboard_definition_cancels_older_request_at_same_caret(cx: &mut TestAppContext) {
    let (fixture, provider) = pending_definition_fixture(cx);
    // Keep the document and cursor identical, so only request ownership can
    // reject the older location after the latest lookup reports no definition.
    provider.response.set(DefinitionResponse::Empty);
    fixture.press("f12", cx);
    assert_eq!(
        *provider.requests.borrow(),
        vec![("source target".into(), 6), ("source target".into(), 6)]
    );
    provider.release(1);
    fixture.settle(cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 6..6));
    provider.release(0);
    fixture.settle(cx);
    fixture.assert_editor("source target", cx);
    cx.update(|cx| assert_eq!(fixture.state.read(cx).selected_range(), 6..6));
}
