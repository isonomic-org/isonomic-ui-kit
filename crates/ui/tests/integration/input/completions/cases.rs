use super::*;

impl Render for CompletionEditor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .when(self.docked_to_bottom, |this| this.justify_end())
            .child(Input::new(&self.other).id("other"))
            .child(
                Editor::new(&self.state)
                    .readonly(self.readonly)
                    .disabled(self.disabled)
                    .map(|this| {
                        if self.docked_to_bottom {
                            this.h(px(60.))
                        } else {
                            this.flex_1()
                        }
                    }),
            )
    }
}

impl Fixture {
    pub(super) fn press(&self, key: &str, cx: &mut TestAppContext) {
        cx.update_window(self.handle.into(), |_, window, cx| window.press(key, cx))
            .unwrap();
        self.settle(cx);
    }
}

#[isonomic_ui::test]
fn continued_typing_refreshes_provider_filtered_suggestions(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    fixture.press("down", cx);
    fixture.input("riv", cx);
    fixture.assert_editor("priv", cx);
    {
        let requests = fixture.provider.requests.borrow();
        let request = requests.last().expect("completion requested after typing");
        assert_eq!(request.text, "priv");
        assert_eq!(request.offset, 4);
        assert_eq!(request.trigger.trigger_character.as_deref(), Some("priv"));
    }
    // Only "private" matches now; acceptance also checks that the previous
    // selection does not leave the refreshed one-item list out of bounds.
    fixture.press("enter", cx);
    fixture.assert_editor("private", cx);
}

#[isonomic_ui::test]
fn completion_popup_anchors_to_wrapped_and_scrolled_caret_on_first_frame(cx: &mut TestAppContext) {
    for (text, scrolled) in [
        ("p".repeat(240), false),
        (format!("{}p", "p\n".repeat(40)), true),
    ] {
        let fixture = Fixture::new(cx);
        fixture.state.update(cx, |state, _| {
            state.lsp_mut().completion_provider = Some(Rc::new(CaretSuggestions));
        });
        fixture.set_value(&text, cx);
        fixture.select(text.len()..text.len(), cx);
        fixture.show_completions(cx);

        let popup = fixture.completion_after_first_frame("r", cx);
        fixture.state.read_with(cx, |state, _| {
            // Compare with the geometry published by the completed input paint,
            // independently of the popup's prepaint snapshot.
            let (caret, line_height) = state.cursor_layout().expect("painted caret");
            let scroll = state.scroll_offset();
            assert!(caret.origin.y > state.input_bounds().origin.y + line_height);
            if scrolled {
                assert!(
                    scroll.y < px(0.),
                    "fixture must exercise vertical scrolling"
                );
            }
            assert!((popup.origin.x - (caret.origin.x - px(4.))).abs() < px(2.));
            let caret_top = caret.origin.y + scroll.y;
            // Scrolled to the end, the caret is on the window's last line, so
            // the popup opens above it.
            if scrolled {
                assert!((popup.bottom() - (caret_top - px(4.))).abs() < px(2.));
            } else {
                assert!((popup.origin.y - (caret_top + line_height + px(4.))).abs() < px(2.));
            }
        });
    }
}

#[isonomic_ui::test]
fn deleting_back_into_the_word_keeps_refining_the_same_query(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    fixture.input("ri", cx);
    fixture.press("backspace", cx);
    fixture.input("v", cx);
    fixture.assert_editor("prv", cx);
    let requests = fixture.provider.requests.borrow();
    let request = requests
        .last()
        .expect("completion requested after retyping");
    assert_eq!(request.text, "prv");
    assert_eq!(request.trigger.trigger_character.as_deref(), Some("prv"));
}

#[isonomic_ui::test]
fn typing_elsewhere_does_not_reuse_a_stale_trigger_offset(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.start_completion(cx);
    // Delete the word the menu opened for, then type non-trigger text and a
    // newline. The earlier trigger offset still points at the start of the
    // document, but nothing typed since continues that word.
    fixture.press("backspace", cx);
    fixture.input("!", cx);
    fixture.press("enter", cx);
    fixture.input("a", cx);
    fixture.assert_editor("!\na", cx);
    let requests = fixture.provider.requests.borrow();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].text, "!\na");
    assert_eq!(requests[1].offset, 3);
    assert_eq!(requests[1].trigger.trigger_character.as_deref(), Some("a"));
}

#[isonomic_ui::test]
fn empty_newer_response_cannot_be_reopened_by_older_suggestions(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.input("z", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 2);
    fixture.provider.respond(1, None);
    fixture.settle(cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("pz\n", cx);
}

#[isonomic_ui::test]
fn escape_while_request_is_pending_rejects_its_late_response(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.press("escape", cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p\n", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
}

#[isonomic_ui::test]
fn failed_refresh_dismisses_previous_items_and_rejects_older_response(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.input("r", cx);
    fixture.input("i", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 3);
    fixture.provider.fail(2);
    fixture.settle(cx);
    fixture.provider.respond(1, Some("private"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("pri\n", cx);
}

#[isonomic_ui::test]
fn late_error_from_older_request_cannot_dismiss_newer_items(cx: &mut TestAppContext) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.input("r", cx);
    fixture.provider.respond(1, Some("private"));
    fixture.settle(cx);
    fixture.provider.fail(0);
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("private", cx);
}

#[isonomic_ui::test]
fn readonly_round_trip_invalidates_response_released_after_reenable(cx: &mut TestAppContext) {
    protection_round_trip_invalidates_completion(cx, false);
}

#[isonomic_ui::test]
fn disabled_round_trip_invalidates_response_released_after_reenable(cx: &mut TestAppContext) {
    protection_round_trip_invalidates_completion(cx, true);
}

#[isonomic_ui::test]
fn typing_clears_inline_suggestion_before_next_debounce(cx: &mut TestAppContext) {
    let (fixture, _) = inline_fixture(cx, false);
    fixture.input("!", cx);
    fixture.press("tab", cx);
    fixture.assert_editor("p!  ", cx);
}
