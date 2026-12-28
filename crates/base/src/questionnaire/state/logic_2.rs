use super::*;

impl QuestionnaireState {
    /// One-based position of a choice among its item's enabled choices, with
    /// the enabled total. Assistive technology announces the pair.
    pub fn choice_position(&self, item: &str, value: &str) -> Option<(usize, usize)> {
        let definition = self.item_definition(item)?;
        let enabled: Vec<_> = definition
            .choices()
            .iter()
            .filter(|choice| {
                self.choice_state(item, choice.value())
                    .is_some_and(|choice| !choice.is_disabled())
            })
            .collect();
        enabled
            .iter()
            .position(|choice| choice.value().as_ref() == value)
            .map(|position| (position + 1, enabled.len()))
    }

    pub fn is_complete(&self) -> bool {
        self.complete
    }

    pub fn input_state(&self, name: &str) -> Option<Entity<InputState>> {
        self.item_definition(name)?
            .input()
            .map(|input| input.state().clone())
    }

    /// Whether the active item's freeform input currently holds text. The skin
    /// needs it to decide whether an arrow key moves focus or edits the draft.
    pub fn current_input_has_text(&self, cx: &App) -> bool {
        let Some(item_ix) = self.current else {
            return false;
        };
        self.items[item_ix]
            .input()
            .is_some_and(|input| !input.state().read(cx).value().trim().is_empty())
    }

    pub fn set_input_value(
        &mut self,
        item: &str,
        value: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let item_ix = self.item_ix(item)?;
        let Some(input) = self.items[item_ix]
            .input()
            .map(|input| input.state().clone())
        else {
            return Err(QuestionnaireSchemaError::AnswerDoesNotMatchItem(
                self.items[item_ix].name().clone(),
            ));
        };
        let value: SharedString = value.into();
        input.update(cx, |input, cx| input.set_value(value, window, cx));
        self.sync_input_answer(item_ix, false, cx);
        Ok(())
    }

    pub fn move_current_radio(
        &mut self,
        direction: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(item_ix) = self.current else {
            return false;
        };
        if self.items[item_ix].is_multiple() || self.is_current_input_focused(window) {
            return false;
        }
        let enabled: Vec<_> = self.runtime[item_ix]
            .choice_disabled
            .iter()
            .enumerate()
            .filter_map(|(ix, disabled)| (!disabled).then_some(ix))
            .collect();
        if enabled.is_empty() {
            return false;
        }
        let current = enabled
            .iter()
            .position(|ix| self.runtime[item_ix].choice_focus_handles[*ix].is_focused(window))
            .or_else(|| {
                enabled.iter().position(|ix| {
                    self.runtime[item_ix]
                        .answer
                        .choices
                        .contains(self.items[item_ix].choices()[*ix].value())
                })
            });
        let target = match (current, direction.is_negative()) {
            (Some(ix), true) => ix.checked_sub(1).unwrap_or(enabled.len() - 1),
            (Some(ix), false) => (ix + 1) % enabled.len(),
            (None, true) => enabled.len() - 1,
            (None, false) => 0,
        };
        let choice_ix = enabled[target];
        let item = self.items[item_ix].name().clone();
        let choice = self.items[item_ix].choices()[choice_ix].value().clone();
        let _ = self.activate_choice(&item, &choice, cx);
        self.runtime[item_ix].choice_focus_handles[choice_ix].focus(window, cx);
        true
    }

    pub(super) fn sync_input_answer(&mut self, item_ix: usize, emit: bool, cx: &mut Context<Self>) {
        if self.runtime[item_ix].disabled || self.runtime[item_ix].input_disabled {
            return;
        }
        let before = self.effective_answer(item_ix);
        let before_status = self.status(item_ix);
        let Some(input) = self.items[item_ix].input() else {
            return;
        };
        let value = input.state().read(cx).value();
        if value.trim().is_empty() {
            self.runtime[item_ix].answer.freeform = None;
        } else {
            if !self.items[item_ix].is_multiple() {
                self.runtime[item_ix].answer.choices.clear();
            }
            self.runtime[item_ix].answer.freeform = Some(value);
            self.runtime[item_ix].skipped = false;
        }
        if before != self.effective_answer(item_ix) || before_status != self.status(item_ix) {
            self.answer_did_change(item_ix, emit, cx);
        }
    }

    pub(super) fn submission(&self) -> QuestionnaireSubmission {
        QuestionnaireSubmission::new(
            self.enabled_indices()
                .map(|ix| {
                    QuestionnaireSubmissionItem::new(
                        self.items[ix].name().clone(),
                        self.status(ix),
                        self.effective_answer(ix),
                    )
                })
                .collect(),
        )
    }

    pub(super) fn status(&self, item_ix: usize) -> QuestionnaireItemStatus {
        if self.runtime[item_ix].skipped {
            QuestionnaireItemStatus::Skipped
        } else if self.effective_answer(item_ix).is_empty() {
            QuestionnaireItemStatus::Unanswered
        } else {
            QuestionnaireItemStatus::Answered
        }
    }

    pub(super) fn effective_answer(&self, item_ix: usize) -> QuestionnaireAnswer {
        if self.runtime[item_ix].disabled {
            return QuestionnaireAnswer::new();
        }
        let runtime = &self.runtime[item_ix];
        QuestionnaireAnswer {
            choices: self.items[item_ix]
                .choices()
                .iter()
                .filter(|choice| {
                    runtime.answer.choices.contains(choice.value())
                        && self
                            .choice_ix_opt(item_ix, choice.value())
                            .is_some_and(|ix| !runtime.choice_disabled[ix])
                })
                .map(|choice| choice.value().clone())
                .collect(),
            freeform: (!runtime.input_disabled)
                .then(|| runtime.answer.freeform.clone())
                .flatten(),
        }
    }

    pub(super) fn error_at(&self, item_ix: usize) -> Option<&QuestionnaireValidationError> {
        if self.runtime[item_ix].skipped || self.runtime[item_ix].disabled {
            return None;
        }
        self.runtime[item_ix].external_error.as_ref().or_else(|| {
            self.runtime[item_ix]
                .validation_attempted
                .then_some(self.runtime[item_ix].internal_error.as_ref())
                .flatten()
        })
    }

    pub(super) fn check_answer(
        &self,
        item_ix: usize,
        answer: &QuestionnaireAnswer,
    ) -> Result<(), QuestionnaireSchemaError> {
        let item = &self.items[item_ix];
        let sources = answer.choices.len() + usize::from(answer.freeform.is_some());
        if (!item.is_multiple() && sources > 1)
            || (answer.freeform.is_some() && item.input().is_none())
        {
            return Err(QuestionnaireSchemaError::AnswerDoesNotMatchItem(
                item.name().clone(),
            ));
        }
        for choice in &answer.choices {
            let choice_ix = self.choice_ix(item_ix, choice)?;
            if self.runtime[item_ix].choice_disabled[choice_ix] {
                return Err(QuestionnaireSchemaError::AnswerDoesNotMatchItem(
                    item.name().clone(),
                ));
            }
        }
        Ok(())
    }

    pub(super) fn change_current(
        &mut self,
        next: Option<usize>,
        emit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current == next {
            return;
        }
        self.pending_confirm = None;
        let previous = self.current.map(|ix| self.items[ix].name().clone());
        self.current = next;
        self.focus_current_item(window, cx);
        if emit {
            cx.emit(QuestionnaireEvent::CurrentItemChanged {
                previous,
                current: next.map(|ix| self.items[ix].name().clone()),
            });
        }
        cx.notify();
    }

    pub(super) fn enabled_indices(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.runtime
            .iter()
            .enumerate()
            .filter_map(|(ix, runtime)| (!runtime.disabled).then_some(ix))
    }

    pub(super) fn item_ix(&self, name: &str) -> Result<usize, QuestionnaireSchemaError> {
        self.item_ix_opt(name)
            .ok_or_else(|| QuestionnaireSchemaError::UnknownItem(name.into()))
    }

    pub(super) fn item_ix_opt(&self, name: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.name().as_ref() == name)
    }

    pub(super) fn choice_ix(
        &self,
        item_ix: usize,
        value: &str,
    ) -> Result<usize, QuestionnaireSchemaError> {
        self.choice_ix_opt(item_ix, value)
            .ok_or_else(|| QuestionnaireSchemaError::UnknownChoice {
                item: self.items[item_ix].name().clone(),
                choice: value.into(),
            })
    }

    pub(super) fn choice_ix_opt(&self, item_ix: usize, value: &str) -> Option<usize> {
        self.items[item_ix]
            .choices()
            .iter()
            .position(|choice| choice.value().as_ref() == value)
    }

    pub(super) fn input_item_ix(&self, input: &Entity<InputState>) -> Option<usize> {
        self.items.iter().position(|item| {
            item.input()
                .is_some_and(|definition| definition.state().entity_id() == input.entity_id())
        })
    }
}
