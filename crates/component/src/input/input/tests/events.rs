use super::*;

#[test]
fn presentational_role_emits_no_accessibility_node() {
    assert_eq!(
        accessibility_role(
            false,
            Some(InputContentType::Password),
            RoleOverride::Presentational
        ),
        None
    );
    assert_eq!(
        accessibility_role(true, None, RoleOverride::Presentational),
        None
    );
}

#[gpui::test]
fn default_text_align_follows_layout_direction(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        assert_eq!(start_text_align(cx), TextAlign::Left);
        LayoutDirection::Rtl.set_global(cx);
        assert_eq!(start_text_align(cx), TextAlign::Right);
    });
}

#[gpui::test]
fn test_on_token_hover_builder(cx: &mut gpui::TestAppContext) {
    use gpui::{AppContext as _, Render};

    struct Probe;
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div()
        }
    }

    cx.update(crate::init);
    let _ = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| InputState::new(window, cx));

        assert!(Input::new(&state).token_hover_listener.is_none());
        let input = Input::new(&state).on_token_hover(|_, _, _| {});
        assert!(input.token_hover_listener.is_some());
        Probe
    });
}

#[gpui::test]
fn placeholder_color_is_local_to_the_input(cx: &mut gpui::TestAppContext) {
    use gpui::{AppContext as _, Render};

    struct Probe;
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div()
        }
    }

    cx.update(crate::init);
    let _ = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| InputState::new(window, cx));
        let color = gpui::hsla(0., 0., 0.35, 1.);
        assert_eq!(
            Input::new(&state)
                .placeholder_color(color)
                .placeholder_color
                .as_deref()
                .copied(),
            Some(color)
        );
        assert!(Input::new(&state).placeholder_color.is_none());
        Probe
    });
}

#[gpui::test]
fn editable_input_offers_accessibility_write_action(cx: &mut gpui::TestAppContext) {
    use gpui::{AccessibleAction, AppContext as _, Element as _, IntoElement as _, Render};
    use std::cell::RefCell;

    type EmittedState = Option<(Option<String>, bool)>;

    struct InputA11yProbe {
        state: Entity<InputState>,
        emitted: Rc<RefCell<EmittedState>>,
        disabled: bool,
        readonly: bool,
    }

    impl Render for InputA11yProbe {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let state = self.state.clone();
            let emitted = self.emitted.clone();
            div()
                .child(
                    Input::new(&state)
                        .disabled(self.disabled)
                        .readonly(self.readonly),
                )
                .on_prepaint(move |_, window, cx| {
                    state.update(cx, |state, cx| {
                        let input = state.render(window, cx).into_element();
                        let mut node = gpui::accesskit::Node::new(Role::Unknown);
                        input.write_a11y_info(&mut node);
                        *emitted.borrow_mut() = Some((
                            node.value().map(ToOwned::to_owned),
                            node.supports_action(AccessibleAction::SetValue),
                        ));
                    });
                })
        }
    }

    cx.update(crate::init);
    let emitted = Rc::new(RefCell::new(None));
    let captured = emitted.clone();
    let (probe, cx) = cx.add_window_view(move |window, cx| InputA11yProbe {
        state: cx.new(|cx| InputState::new(window, cx).default_value("initial")),
        emitted,
        disabled: false,
        readonly: false,
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    // Normal builds leave the value lazy without an accessibility client;
    // test-support reads that same production value path eagerly.
    let expected_value = cfg!(feature = "test-support").then(|| "initial".to_owned());
    assert_eq!(*captured.borrow(), Some((expected_value.clone(), true)));

    let state = probe.read_with(cx, |probe, _| probe.state.clone());
    for disabled in [false, true] {
        probe.update(cx, |probe, cx| {
            probe.disabled = disabled;
            probe.readonly = !disabled;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(*captured.borrow(), Some((expected_value.clone(), false)));
    }
    probe.update(cx, |probe, cx| {
        probe.disabled = false;
        probe.readonly = false;
        cx.notify();
    });
    cx.update(|window, cx| {
        state.update(cx, |state, cx| state.set_masked(true, window, cx));
        window.draw(cx).clear(cx);
    });
    assert_eq!(state.read_with(cx, |state, _| state.value()), "initial");
    assert_eq!(*captured.borrow(), Some((None, true)));
}

#[gpui::test]
fn input_emits_accessibility_id(cx: &mut gpui::TestAppContext) {
    use gpui::{AppContext as _, Element as _, IntoElement as _, Render};
    use std::cell::RefCell;

    type EmittedIds = Vec<Option<String>>;

    struct InputA11yProbe {
        states: [Entity<InputState>; 2],
        emitted: Rc<RefCell<EmittedIds>>,
    }

    impl Render for InputA11yProbe {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let states = self.states.clone();
            let emitted = self.emitted.clone();
            div()
                .child(Input::new(&states[0]))
                .child(Input::new(&states[1]).accessibility_id("search.query"))
                .on_prepaint(move |_, window, cx| {
                    *emitted.borrow_mut() = states
                        .iter()
                        .map(|state| {
                            state.update(cx, |state, cx| {
                                let input = state.render(window, cx).into_element();
                                let mut node = gpui::accesskit::Node::new(Role::Unknown);
                                input.write_a11y_info(&mut node);
                                node.author_id().map(ToOwned::to_owned)
                            })
                        })
                        .collect();
                })
        }
    }

    cx.update(crate::init);
    let emitted = Rc::new(RefCell::new(Vec::new()));
    let captured = emitted.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| InputA11yProbe {
        states: std::array::from_fn(|_| cx.new(|cx| InputState::new(window, cx))),
        emitted,
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    assert_eq!(*captured.borrow(), vec![None, Some("search.query".into())]);
}

#[gpui::test]
fn focused_input_registry_tracks_focus_and_blur(cx: &mut gpui::TestAppContext) {
    use crate::{Root, WindowExt as _};
    use gpui::{AppContext as _, Render};

    struct Probe {
        input: Entity<InputState>,
        textarea: Entity<crate::input::TextareaState>,
        editor: Entity<crate::input::EditorState>,
        otp: Entity<isonomic_ui_base::OtpState>,
        other: gpui::FocusHandle,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div()
                .child(div().track_focus(&self.other))
                .child(Input::new(&self.input))
                .child(crate::input::Textarea::new(&self.textarea))
                .child(crate::input::Editor::new(&self.editor))
                .child(crate::input::OtpInput::new(&self.otp))
        }
    }

    cx.update(crate::init);
    let mut input = None;
    let mut textarea = None;
    let mut editor = None;
    let mut other_focus = None;
    let mut otp = None;
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            let state = cx.new(|cx| InputState::new(window, cx));
            let textarea_state = cx.new(|cx| crate::input::TextareaState::new(window, cx));
            let editor_state =
                cx.new(|cx| crate::input::EditorState::new(window, cx).language("rust"));
            let otp_state = cx.new(|cx| isonomic_ui_base::OtpState::new(6, window, cx));
            input = Some(state.clone());
            textarea = Some(textarea_state.clone());
            editor = Some(editor_state.clone());
            otp = Some(otp_state.clone());
            let other = cx.focus_handle();
            other_focus = Some(other.clone());
            let probe = cx.new(|_| Probe {
                input: state,
                textarea: textarea_state,
                editor: editor_state,
                otp: otp_state,
                other,
            });
            cx.new(|cx| Root::new(probe, window, cx))
        })
        .unwrap()
    });
    let input = input.unwrap();
    let textarea = textarea.unwrap();
    let editor = editor.unwrap();
    let otp = otp.unwrap();
    let other_focus = other_focus.unwrap();
    let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);

    // Focusing each kind of input registers it, and blurring clears it.
    let cases: Vec<AnyInputState> = vec![input.into(), textarea.into(), editor.into(), otp.into()];
    for expected in cases {
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.update(|window, cx| expected.focus_handle(cx).focus(window, cx));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert_eq!(
            cx.update(|window, cx| window.focused_input(cx)),
            Some(expected)
        );

        cx.update(|window, cx| other_focus.clone().focus(window, cx));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert_eq!(cx.update(|window, cx| window.focused_input(cx)), None);
    }
}

#[gpui::test]
fn focused_input_registry_ignores_input_removed_while_focused(cx: &mut gpui::TestAppContext) {
    use crate::{Root, WindowExt as _};
    use gpui::{AppContext as _, Render};

    struct Probe {
        input: Entity<InputState>,
        show_input: bool,
        other: gpui::FocusHandle,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            let base = div().child(div().track_focus(&self.other));
            if self.show_input {
                base.child(Input::new(&self.input))
            } else {
                base
            }
        }
    }

    cx.update(crate::init);
    let mut input = None;
    let mut other_focus = None;
    let mut probe_entity = None;
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            let state = cx.new(|cx| InputState::new(window, cx));
            input = Some(state.clone());
            let other = cx.focus_handle();
            other_focus = Some(other.clone());
            let probe = cx.new(|_| Probe {
                input: state,
                show_input: true,
                other,
            });
            probe_entity = Some(probe.clone());
            cx.new(|cx| Root::new(probe, window, cx))
        })
        .unwrap()
    });
    let input: AnyInputState = input.unwrap().into();
    let other_focus = other_focus.unwrap();
    let probe = probe_entity.unwrap();
    let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);

    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.update(|window, cx| input.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    assert_eq!(
        cx.update(|window, cx| window.focused_input(cx)),
        Some(input.clone())
    );

    // Remove the input from the tree while it holds focus and move focus
    // elsewhere in the same update (e.g. closing a sidebar containing the
    // input) — the input never re-renders to unregister itself.
    cx.update(|window, cx| {
        probe.update(cx, |probe, cx| {
            probe.show_input = false;
            cx.notify();
        });
        other_focus.focus(window, cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    assert!(!cx.update(|window, cx| window.has_focused_input(cx)));
    assert_eq!(cx.update(|window, cx| window.focused_input(cx)), None);
}

#[gpui::test]
fn native_touch_selection_leaves_the_handles_and_menu_to_the_platform(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::{AppContext as _, LongPressEvent, Render, point};

    struct Probe(Entity<InputState>);
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div().w(px(300.)).child(Input::new(&self.0))
        }
    }

    cx.update(crate::init);
    let (probe, cx) = cx.add_window_view(|window, cx| {
        Probe(cx.new(|cx| InputState::new(window, cx).default_value("quick select value")))
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let position = point(px(40.), px(16.));
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        cx.simulate_event(LongPressEvent {
            phase,
            start_position: position,
            position,
        });
    }
    let state = TextInputState::from(probe.read_with(cx, |probe, _| probe.0.clone()));
    let overlay = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, cx| Input::render_touch_selection(&state, window, cx).len())
    };
    assert!(cx.update(|_, cx| state.touch_selection(cx).is_some()));
    assert!(overlay(cx) > 0);

    cx.update(|_, cx| set_native_touch_selection(true, cx));
    assert!(cx.update(|_, cx| state.touch_selection(cx).is_some()));
    assert_eq!(overlay(cx), 0);

    cx.update(|_, cx| set_native_touch_selection(false, cx));
    assert!(overlay(cx) > 0);
}
