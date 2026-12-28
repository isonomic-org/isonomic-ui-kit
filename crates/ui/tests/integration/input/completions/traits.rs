use super::*;

impl CompletionProvider for Suggestions {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        trigger: CompletionContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let text = text.to_string();
        // This fixture uses single-line ASCII identifiers; LSP character
        // positions and byte offsets therefore coincide.
        let prefix = &text[..offset];
        let items = ["print", "println", "private"]
            .into_iter()
            .filter(|label| label.starts_with(prefix))
            .map(|label| CompletionItem {
                label: label.into(),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range: Range::new(Position::new(0, 0), Position::new(0, offset as u32)),
                    new_text: label.into(),
                })),
                ..Default::default()
            })
            .collect();
        self.requests.borrow_mut().push(CompletionRequest {
            text,
            offset,
            trigger,
        });
        if self.deferred {
            let pending = Rc::new(RefCell::new(PendingResponse::default()));
            self.pending.borrow_mut().push(pending.clone());
            cx.spawn(async move |_| {
                poll_fn(move |cx| {
                    let mut pending = pending.borrow_mut();
                    match pending.response.take() {
                        Some(response) => Poll::Ready(response),
                        None => {
                            pending.waker = Some(cx.waker().clone());
                            Poll::Pending
                        }
                    }
                })
                .await
            })
        } else {
            Task::ready(Ok(CompletionResponse::Array(items)))
        }
    }

    fn is_completion_trigger(&self, _: usize, new_text: &str, _: &mut App) -> bool {
        !new_text.is_empty() && new_text.chars().all(|ch| ch.is_ascii_alphabetic())
    }
}

impl CompletionProvider for CaretSuggestions {
    fn completions(
        &self,
        _: &Rope,
        _: usize,
        _: CompletionContext,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        Task::ready(Ok(CompletionResponse::Array(vec![CompletionItem {
            label: "print".into(),
            ..Default::default()
        }])))
    }

    fn is_completion_trigger(&self, _: usize, _: &str, _: &mut App) -> bool {
        true
    }
}

impl CodeActionProvider for Actions {
    fn id(&self) -> SharedString {
        self.id.into()
    }

    fn code_actions(
        &self,
        state: Entity<EditorState>,
        range: std::ops::Range<usize>,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<CodeAction>>> {
        self.requests
            .borrow_mut()
            .push((state.read(cx).value().to_string(), range));
        if self.fail {
            return Task::ready(Err(
                std::io::Error::other("synthetic code action failure").into()
            ));
        }
        Task::ready(Ok(vec![CodeAction {
            title: self.id.into(),
            ..Default::default()
        }]))
    }

    fn perform_code_action(
        &self,
        _: Entity<EditorState>,
        action: CodeAction,
        push_to_history: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<()>> {
        self.performed
            .borrow_mut()
            .push((action.title, push_to_history));
        Task::ready(Ok(()))
    }
}

impl CodeActionProvider for RangeActions {
    fn id(&self) -> SharedString {
        "range".into()
    }

    fn code_actions(
        &self,
        _: Entity<EditorState>,
        range: std::ops::Range<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<Vec<CodeAction>>> {
        Task::ready(Ok(vec![CodeAction {
            title: format!("{range:?}"),
            ..Default::default()
        }]))
    }

    fn perform_code_action(
        &self,
        _: Entity<EditorState>,
        action: CodeAction,
        _: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<()>> {
        self.performed.borrow_mut().push(action.title);
        Task::ready(Ok(()))
    }
}

impl CompletionProvider for InlineSuggestions {
    fn completions(
        &self,
        _: &Rope,
        _: usize,
        _: CompletionContext,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        panic!("inline-only provider must not receive popup requests")
    }

    fn is_completion_trigger(&self, _: usize, _: &str, _: &mut App) -> bool {
        false
    }

    fn inline_completion_debounce(&self) -> std::time::Duration {
        std::time::Duration::from_millis(1)
    }

    fn inline_completion(
        &self,
        text: &Rope,
        offset: usize,
        trigger: lsp_types::InlineCompletionContext,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<lsp_types::InlineCompletionResponse>> {
        assert_eq!(
            trigger.trigger_kind,
            lsp_types::InlineCompletionTriggerKind::Automatic
        );
        self.requests.borrow_mut().push((text.to_string(), offset));
        if self.fail {
            return Task::ready(Err(std::io::Error::other("synthetic inline failure").into()));
        }
        Task::ready(Ok(lsp_types::InlineCompletionResponse::Array(vec![
            lsp_types::InlineCompletionItem {
                insert_text: "rint".into(),
                filter_text: None,
                range: None,
                command: None,
                insert_text_format: None,
            },
        ])))
    }
}

impl isonomic_ui::component::input::DefinitionProvider for Definitions {
    fn definitions(
        &self,
        text: &Rope,
        offset: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<lsp_types::LocationLink>>> {
        self.requests.borrow_mut().push((text.to_string(), offset));
        let response = match self.response.get() {
            DefinitionResponse::Location => Ok(vec![lsp_types::LocationLink {
                origin_selection_range: Some(Range::new(Position::new(0, 0), Position::new(0, 6))),
                target_uri: "fixture:///definition".parse().unwrap(),
                target_range: Range::new(Position::new(0, 0), Position::new(0, 13)),
                target_selection_range: Range::new(Position::new(0, 7), Position::new(0, 13)),
            }]),
            DefinitionResponse::Empty => Ok(Vec::new()),
            DefinitionResponse::Error => {
                Err(std::io::Error::other("synthetic definition failure").into())
            }
        };
        if !self.deferred.get() {
            return Task::ready(response);
        }
        let gate = Rc::new(RefCell::new(DefinitionGate::default()));
        self.pending.borrow_mut().push(gate.clone());
        cx.spawn(async move |_| {
            poll_fn(move |cx| {
                let mut gate = gate.borrow_mut();
                if gate.released {
                    Poll::Ready(())
                } else {
                    gate.waker = Some(cx.waker().clone());
                    Poll::Pending
                }
            })
            .await;
            response
        })
    }
}
