use super::*;

impl Suggestions {
    pub(super) fn fail(&self, index: usize) {
        let pending = self.pending.borrow()[index].clone();
        let mut pending = pending.borrow_mut();
        pending.response = Some(Err(
            std::io::Error::other("synthetic provider failure").into()
        ));
        if let Some(waker) = pending.waker.take() {
            waker.wake();
        }
    }

    pub(super) fn respond(&self, index: usize, label: Option<&str>) {
        let pending = self.pending.borrow()[index].clone();
        let mut pending = pending.borrow_mut();
        pending.response = Some(Ok(CompletionResponse::Array(
            label
                .into_iter()
                .map(|label| CompletionItem {
                    label: label.into(),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                        range: Range::new(
                            Position::new(0, 0),
                            Position::new(0, self.requests.borrow()[index].offset as u32),
                        ),
                        new_text: label.into(),
                    })),
                    ..Default::default()
                })
                .collect(),
        )));
        if let Some(waker) = pending.waker.take() {
            waker.wake();
        }
    }
}

impl Fixture {
    pub(super) fn new(cx: &mut TestAppContext) -> Self {
        Self::with_provider(cx, Suggestions::default())
    }

    pub(super) fn deferred(cx: &mut TestAppContext) -> Self {
        Self::with_provider(
            cx,
            Suggestions {
                deferred: true,
                ..Default::default()
            },
        )
    }

    pub(super) fn with_provider(cx: &mut TestAppContext, provider: Suggestions) -> Self {
        Self::with_activation(cx, provider, true)
    }

    pub(super) fn with_activation(
        cx: &mut TestAppContext,
        provider: Suggestions,
        activate: bool,
    ) -> Self {
        cx.update(isonomic_ui::init);
        let provider = Rc::new(provider);
        let (handle, view) =
            common::open_window(cx, Some(size(px(800.), px(480.))), |window, cx| {
                cx.new(|cx| CompletionEditor {
                    readonly: false,
                    disabled: false,
                    docked_to_bottom: false,
                    other: cx.new(|cx| InputState::new(window, cx)),
                    state: cx.new(|cx| {
                        let mut state = EditorState::new(window, cx).language("plaintext");
                        state.lsp_mut().completion_provider = Some(provider.clone());
                        state
                    }),
                })
            });
        let state = cx.update(|cx| view.read(cx).state.clone());
        let blurs = Rc::new(Cell::new(0));
        let subscription = cx.update(|cx| {
            let blurs = blurs.clone();
            cx.subscribe(&state, move |_, event, _| {
                if matches!(event, InputEvent::Blur) {
                    blurs.set(blurs.get() + 1);
                }
            })
        });
        if activate {
            cx.update_window(handle.into(), |_, window, _| window.activate_window())
                .unwrap();
            cx.run_until_parked();
        }
        let fixture = Self {
            handle,
            state,
            provider,
            view,
            blurs,
            _subscription: subscription,
        };
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(("input", fixture.state.entity_id()), cx);
        })
        .unwrap();
        fixture.settle(cx);
        fixture.assert_editor("", cx);
        fixture
    }

    pub(super) fn protect(&self, readonly: bool, disabled: bool, cx: &mut TestAppContext) {
        self.view.update(cx, |view, cx| {
            view.readonly = readonly;
            view.disabled = disabled;
            cx.notify();
        });
        self.settle(cx);
    }

    pub(super) fn dock_to_bottom(&self, cx: &mut TestAppContext) {
        self.view.update(cx, |view, cx| {
            view.docked_to_bottom = true;
            cx.notify();
        });
        self.settle(cx);
    }

    /// The completion popup and the painted caret's top and bottom edges.
    pub(super) fn completion_and_caret(
        &self,
        cx: &mut TestAppContext,
    ) -> (Bounds<Pixels>, Pixels, Pixels) {
        let popup = cx
            .update_window(self.handle.into(), |_, window, _| {
                window.find("completion-menu").bounds()
            })
            .unwrap();
        self.state.read_with(cx, |state, _| {
            let (caret, line_height) = state.cursor_layout().expect("painted caret");
            let top = caret.origin.y + state.scroll_offset().y;
            (popup, top, top + line_height)
        })
    }

    pub(super) fn settle(&self, cx: &mut TestAppContext) {
        // Provider responses and popup acceptance update entities asynchronously.
        // Drain them outside a borrowed window, then refresh native observations.
        cx.run_until_parked();
        cx.update_window(self.handle.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
    }

    pub(super) fn input(&self, text: &str, cx: &mut TestAppContext) {
        cx.update_window(self.handle.into(), |_, window, cx| window.input(text, cx))
            .unwrap();
        self.settle(cx);
    }

    pub(super) fn completion_after_first_frame(
        &self,
        text: &str,
        cx: &mut TestAppContext,
    ) -> Bounds<Pixels> {
        // Dispatch native input without the test helper's automatic draw. The
        // provider must finish before rendering the updated completion menu.
        cx.update_window(self.handle.into(), |_, window, cx| {
            let mut key = Keystroke::parse_with_os(text, cx.platform_info().os)
                .expect("valid test keystroke");
            key.key_char = Some(text.into());
            window.dispatch_keystroke(key, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(self.handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.find("completion-menu").bounds()
        })
        .unwrap()
    }

    pub(super) fn set_value(&self, value: &str, cx: &mut TestAppContext) {
        cx.update_window(self.handle.into(), |_, window, cx| {
            self.state
                .update(cx, |state, cx| state.set_value(value, window, cx));
        })
        .unwrap();
        self.settle(cx);
    }

    pub(super) fn select(&self, range: std::ops::Range<usize>, cx: &mut TestAppContext) {
        self.state
            .update(cx, |state, cx| state.set_selected_range(range, cx));
        self.settle(cx);
    }

    pub(super) fn show_completions(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle.into(), |_, window, cx| {
            window.dispatch_action(Box::new(ShowCompletions), cx);
        })
        .unwrap();
        self.settle(cx);
    }

    pub(super) fn assert_editor(&self, value: &str, cx: &mut TestAppContext) {
        cx.update_window(self.handle.into(), |_, window, cx| {
            window.render_frame(cx);
            let input = window.find(("input", self.state.entity_id()));
            assert_eq!(input.value(), Some(value));
            assert_eq!(input.focused(), Some(true));
            assert_eq!(self.state.read(cx).value(), value);
        })
        .unwrap();
    }

    pub(super) fn start_completion(&self, cx: &mut TestAppContext) {
        self.input("p", cx);
        self.assert_editor("p", cx);
        assert_eq!(
            *self.provider.requests.borrow(),
            vec![CompletionRequest {
                text: "p".into(),
                offset: 1,
                trigger: CompletionContext {
                    trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
                    trigger_character: Some("p".into()),
                },
            }]
        );
    }
}

impl Actions {
    pub(super) fn new(id: &'static str, fail: bool) -> Rc<Self> {
        Rc::new(Self {
            id,
            fail,
            requests: RefCell::new(Vec::new()),
            performed: RefCell::new(Vec::new()),
        })
    }
}

impl Definitions {
    pub(super) fn release(&self, index: usize) {
        let gate = self.pending.borrow()[index].clone();
        let mut gate = gate.borrow_mut();
        gate.released = true;
        if let Some(waker) = gate.waker.take() {
            waker.wake();
        }
    }
}
