use super::*;

impl QuestionnaireState {
    pub fn new(
        items: Vec<QuestionnaireItemDefinition>,
        cx: &mut Context<Self>,
    ) -> Result<Self, QuestionnaireSchemaError> {
        Self::validate_schema(&items)?;

        let mut runtime = Vec::with_capacity(items.len());
        let mut subscriptions = Vec::new();

        for item in &items {
            let mut answer = QuestionnaireAnswer::new().with_choices(
                item.choices()
                    .iter()
                    .filter(|choice| choice.is_default_selected() && !choice.is_disabled())
                    .map(|choice| choice.value().clone()),
            );

            let mut initial_input_value = None;
            let mut input_focus_handle = None;
            if let Some(input) = item.input() {
                let state = input.state();
                state.update(cx, |state, cx| {
                    state.set_disabled(item.is_disabled() || input.is_disabled(), cx);
                });

                let value = state.read(cx).value();
                initial_input_value = Some(value.clone());
                input_focus_handle = Some(state.focus_handle(cx));
                if !value.trim().is_empty() && !input.is_disabled() {
                    if !item.is_multiple() {
                        answer = QuestionnaireAnswer::new();
                    }
                    answer.freeform = Some(value);
                }

                subscriptions.push(cx.subscribe(state, |this, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.on_input_change(&input, cx);
                    }
                }));
            }

            runtime.push(ItemRuntime {
                disabled: item.is_disabled(),
                choice_disabled: item
                    .choices()
                    .iter()
                    .map(QuestionnaireChoiceDefinition::is_disabled)
                    .collect(),
                input_disabled: item
                    .input()
                    .is_none_or(QuestionnaireInputDefinition::is_disabled),
                initial_answer: answer.clone(),
                initial_input_value,
                answer,
                skipped: false,
                validation_attempted: false,
                internal_error: None,
                external_error: None,
                focus_handle: cx.focus_handle(),
                choice_focus_handles: item.choices().iter().map(|_| cx.focus_handle()).collect(),
                input_focus_handle,
            });
        }

        let current = runtime.iter().position(|item| !item.disabled);
        let initial_current = current.map(|ix| items[ix].name().clone());

        Ok(Self {
            items,
            runtime,
            current,
            initial_current,
            shortcut_mode: None,
            complete: false,
            pending_confirm: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        })
    }

    pub fn with_current_item(
        mut self,
        name: impl Into<SharedString>,
    ) -> Result<Self, QuestionnaireSchemaError> {
        let name = name.into();
        let ix = self.item_ix(&name)?;
        if !self.runtime[ix].disabled {
            self.current = Some(ix);
            self.initial_current = Some(name);
        }
        Ok(self)
    }

    pub fn with_shortcuts(mut self, mode: QuestionnaireShortcutMode) -> Self {
        self.shortcut_mode = Some(mode);
        self
    }

    pub fn set_current_item(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(name)?;
        if !self.runtime[ix].disabled {
            self.pending_confirm = None;
            self.current = Some(ix);
            self.focus_current_item(window, cx);
            cx.notify();
        }
        Ok(())
    }

    pub fn set_answer(
        &mut self,
        item: &str,
        mut answer: QuestionnaireAnswer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let item_ix = self.item_ix(item)?;
        let before = self.effective_answer(item_ix);
        let before_status = self.status(item_ix);
        if answer
            .freeform
            .as_ref()
            .is_some_and(|value| value.trim().is_empty())
        {
            answer.freeform = None;
        }
        self.check_answer(item_ix, &answer)?;
        answer.choices = self.items[item_ix]
            .choices()
            .iter()
            .filter(|choice| answer.choices.contains(choice.value()))
            .map(|choice| choice.value().clone())
            .collect();
        self.runtime[item_ix].answer = answer.clone();
        self.runtime[item_ix].skipped = false;
        if let (Some(input), Some(value)) =
            (self.items[item_ix].input(), answer.freeform().cloned())
        {
            input
                .state()
                .update(cx, |input, cx| input.set_value(value, window, cx));
        }
        if before != self.effective_answer(item_ix) || before_status != self.status(item_ix) {
            self.answer_did_change(item_ix, false, cx);
        }
        Ok(())
    }

    pub fn set_item_disabled(
        &mut self,
        name: &str,
        disabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(name)?;
        if self.runtime[ix].disabled == disabled {
            return Ok(());
        }
        self.runtime[ix].disabled = disabled;
        self.pending_confirm = None;
        if let Some(input) = self.items[ix].input() {
            let input_disabled = disabled || self.runtime[ix].input_disabled;
            input
                .state()
                .update(cx, |input, cx| input.set_disabled(input_disabled, cx));
        }
        self.complete = false;
        if self.current == Some(ix) && disabled {
            let next = self
                .enabled_indices()
                .find(|candidate| *candidate > ix)
                .or_else(|| {
                    self.enabled_indices()
                        .rev()
                        .find(|candidate| *candidate < ix)
                });
            self.current = next;
            self.focus_current_item(window, cx);
        } else if self.current.is_none() && !disabled {
            self.current = Some(ix);
            self.focus_current_item(window, cx);
        }
        cx.notify();
        Ok(())
    }

    pub fn set_choice_disabled(
        &mut self,
        item: &str,
        value: &str,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let item_ix = self.item_ix(item)?;
        let choice_ix = self.choice_ix(item_ix, value)?;
        if self.runtime[item_ix].choice_disabled[choice_ix] == disabled {
            return Ok(());
        }
        self.runtime[item_ix].choice_disabled[choice_ix] = disabled;
        self.answer_did_change(item_ix, false, cx);
        Ok(())
    }

    pub fn set_external_error(
        &mut self,
        item: &str,
        error: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        self.runtime[ix].external_error = Some(QuestionnaireValidationError::Message(error.into()));
        self.complete = false;
        cx.notify();
        Ok(())
    }
}
