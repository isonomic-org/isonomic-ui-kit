use super::*;

#[isonomic_ui::test]
fn typing_opens_completion_and_enter_accepts_without_a_newline(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    // Enter is the production menu-acceptance key. Tab is used for indentation
    // and inline completion, so it is deliberately not treated as an alias.
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
    fixture.input("!", cx);
    fixture.assert_editor("print!", cx);
}

#[isonomic_ui::test]
fn manual_asks_nothing_of_a_readonly_editor(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.protect(true, false, cx);
    fixture.show_completions(cx);
    assert!(fixture.provider.requests.borrow().is_empty());
}

#[isonomic_ui::test]
fn manual_completion_has_no_default_shortcut_and_host_bindings_are_editor_scoped(
    cx: &mut TestAppContext,
) {
    let fixture = Fixture::new(cx);
    fixture.press("ctrl-space", cx);
    assert!(fixture.provider.requests.borrow().is_empty());
    cx.update(|cx| {
        cx.bind_keys([isonomic_ui::KeyBinding::new(
            "ctrl-alt-j",
            ShowCompletions,
            Some("Input && mode == editor"),
        )])
    });
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.click("other", cx);
        window.press("ctrl-alt-j", cx);
    })
    .unwrap();
    fixture.settle(cx);
    assert!(fixture.provider.requests.borrow().is_empty());
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.click(("input", fixture.state.entity_id()), cx);
        window.press("ctrl-alt-j", cx);
    })
    .unwrap();
    fixture.settle(cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
}

#[isonomic_ui::test]
fn manual_completion_does_not_request_during_ime_preedit(cx: &mut TestAppContext) {
    use isonomic_ui::{ElementInputHandler, InputHandler as _};
    let fixture = Fixture::new(cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        let bounds = window.find(("input", fixture.state.entity_id())).bounds();
        let mut handler = ElementInputHandler::new(bounds, fixture.state.clone());
        handler.replace_and_mark_text_in_range(None, "中", Some(1..1), window, cx);
        assert_eq!(handler.marked_text_range(window, cx), Some(0..1));
    })
    .unwrap();
    fixture.settle(cx);
    fixture.show_completions(cx);
    assert!(fixture.provider.requests.borrow().is_empty());
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        let bounds = window.find(("input", fixture.state.entity_id())).bounds();
        let mut handler = ElementInputHandler::new(bounds, fixture.state.clone());
        handler.replace_text_in_range(None, "中", window, cx);
        assert_eq!(handler.marked_text_range(window, cx), None);
    })
    .unwrap();
    fixture.settle(cx);
    fixture.show_completions(cx);
    let requests = fixture.provider.requests.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].offset, 3);
    assert_eq!(
        requests[0].trigger.trigger_kind,
        CompletionTriggerKind::INVOKED
    );
    assert_eq!(requests[0].trigger.trigger_character, None);
    fixture.state.read_with(cx, |state, _| {
        assert_eq!(state.completion_menu_state().query, "中")
    });
}

#[isonomic_ui::test]
fn manual_completion_ignores_disabled_editors_and_missing_providers(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.protect(false, true, cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        fixture
            .state
            .update(cx, |state, cx| state.show_completions(window, cx));
    })
    .unwrap();
    assert!(fixture.provider.requests.borrow().is_empty());
    fixture.protect(false, false, cx);
    fixture
        .state
        .update(cx, |state, _| state.lsp_mut().completion_provider = None);
    fixture.show_completions(cx);
    assert!(fixture.provider.requests.borrow().is_empty());
}

#[isonomic_ui::test]
fn ordinary_input_schedules_no_followup_frame(cx: &mut TestAppContext) {
    // The caret-anchored popup fix must not cost ordinary inputs an extra
    // frame: geometry changes notify during paint, but nothing may schedule
    // a follow-up frame.
    let fixture = Fixture::new(cx);
    // Focus the ordinary input and type.
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.click("other", cx);
    })
    .unwrap();
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        window.input("hello", cx);
    })
    .unwrap();

    // A moved caret is reported to the platform's IME on the next frame; run
    // those reports, then draw a frame in which nothing moves.
    let callbacks = cx
        .update_window(fixture.handle.into(), |_, window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
            window.simulate_next_frame(cx)
        })
        .unwrap();
    assert_eq!(
        callbacks, 0,
        "an ordinary input must not schedule a follow-up frame"
    );
}

#[isonomic_ui::test]
fn replacing_the_document_starts_a_new_query_at_the_edit(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    // The trigger offset latched for "p" survives a programmatic replacement
    // of the whole document; the new text at that offset is not the word the
    // menu opened for, so typing measures from the edit, not from offset 0.
    fixture.set_value("hello", cx);
    fixture.select(5..5, cx);
    fixture.input("x", cx);
    fixture.assert_editor("hellox", cx);
    let requests = fixture.provider.requests.borrow();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].offset, 6);
    assert_eq!(requests[1].trigger.trigger_character.as_deref(), Some("x"));
}

#[isonomic_ui::test]
fn accepted_completion_is_one_undo_separate_from_the_typed_prefix(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("print", cx);
    fixture.press("secondary-z", cx);
    fixture.assert_editor("p", cx);
    fixture.press("secondary-z", cx);
    fixture.assert_editor("", cx);
    // History replay must not issue new completion requests.
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
}

#[isonomic_ui::test]
fn older_completion_response_cannot_replace_newer_suggestions(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.input("r", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 2);
    fixture.provider.respond(1, Some("private"));
    fixture.settle(cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("private", cx);
}

#[isonomic_ui::test]
fn closing_window_disposes_editor_with_completion_in_flight(cx: &mut TestAppContext) {
    // GPUI 0.3.6 TestPlatform retains its active TestWindow after remove_window.
    // That window's PlatformInputHandler owns an ElementInputHandler<EditorState>
    // with a strong Entity. Keep this disposal fixture inactive; the blur tests
    // above explicitly activate their windows and observe InputEvent::Blur.
    let fixture = Fixture::with_activation(
        cx,
        Suggestions {
            deferred: true,
            ..Default::default()
        },
        false,
    );
    fixture.start_completion(cx);
    let Fixture {
        handle,
        state,
        provider,
        view,
        _subscription,
        ..
    } = fixture;
    let editor = state.downgrade();
    // Release the test's owners before the window update flushes entity drops.
    // Retaining the view until after that update leaves its child state queued.
    drop((_subscription, view, state));
    cx.update_window(handle.into(), |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    assert!(editor.upgrade().is_none(), "closed editor must be released");
    provider.respond(0, Some("print"));
    cx.run_until_parked();
    assert!(editor.upgrade().is_none());
}

#[isonomic_ui::test]
fn non_trigger_edit_invalidates_pending_completion(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.input("!", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p!\n", cx);
}

#[isonomic_ui::test]
fn tab_indents_instead_of_accepting_popup_and_invalidates_its_response(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.press("tab", cx);
    fixture.assert_editor("p  ", cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p  \n", cx);
}

#[isonomic_ui::test]
fn provider_error_leaves_editor_usable_and_next_request_can_succeed(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.provider.fail(0);
    fixture.settle(cx);
    fixture.assert_editor("p", cx);
    fixture.input("r", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 2);
    fixture.provider.respond(1, Some("private"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("private", cx);
}

#[isonomic_ui::test]
fn escape_dismisses_inline_completion_and_tab_returns_to_indentation(cx: &mut TestAppContext) {
    let (fixture, _) = inline_fixture(cx, false);
    fixture.press("escape", cx);
    fixture.press("tab", cx);
    fixture.assert_editor("p  ", cx);
}

#[isonomic_ui::test]
fn inline_provider_error_preserves_tab_indentation(cx: &mut TestAppContext) {
    let (fixture, _) = inline_fixture(cx, true);
    fixture.press("tab", cx);
    fixture.assert_editor("p  ", cx);
}
