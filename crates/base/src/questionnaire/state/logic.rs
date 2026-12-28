use super::*;

impl QuestionnaireState {
    pub(super) fn validate_schema(
        items: &[QuestionnaireItemDefinition],
    ) -> Result<(), QuestionnaireSchemaError> {
        let mut item_names = HashSet::new();
        for item in items {
            if !item_names.insert(item.name().to_string()) {
                return Err(QuestionnaireSchemaError::DuplicateItem(item.name().clone()));
            }

            let mut choices = HashSet::new();
            let mut defaults = 0;
            for choice in item.choices() {
                if !choices.insert(choice.value().to_string()) {
                    return Err(QuestionnaireSchemaError::DuplicateChoice {
                        item: item.name().clone(),
                        choice: choice.value().clone(),
                    });
                }
                defaults += usize::from(choice.is_default_selected());
            }
            if !item.is_multiple() && defaults > 1 {
                return Err(QuestionnaireSchemaError::MultipleDefaultsForSingleItem(
                    item.name().clone(),
                ));
            }
        }
        Ok(())
    }

    pub fn current_item(&self) -> Option<&SharedString> {
        self.current.map(|ix| self.items[ix].name())
    }

    pub fn current_ix(&self) -> Option<usize> {
        let current = self.current?;
        self.enabled_indices().position(|ix| ix == current)
    }

    pub fn total(&self) -> usize {
        self.enabled_indices().count()
    }

    pub fn progress(&self) -> QuestionnaireProgressState {
        QuestionnaireProgressState::new(self.current_ix().map_or(0, |ix| ix + 1), self.total())
    }

    pub fn item_definition(&self, name: &str) -> Option<&QuestionnaireItemDefinition> {
        self.items.iter().find(|item| item.name().as_ref() == name)
    }

    pub fn choice_definition(
        &self,
        item: &str,
        value: &str,
    ) -> Option<&QuestionnaireChoiceDefinition> {
        self.item_definition(item)?
            .choices()
            .iter()
            .find(|choice| choice.value().as_ref() == value)
    }

    pub fn item_state(&self, name: &str) -> Option<QuestionnaireItemState> {
        let ix = self.item_ix_opt(name)?;
        let definition = &self.items[ix];
        Some(QuestionnaireItemState::new(
            definition.name().clone(),
            self.status(ix),
            definition.is_required(),
            definition.is_multiple(),
            self.runtime[ix].disabled,
            self.error_at(ix).is_some(),
            definition.input().is_some(),
        ))
    }

    pub fn choice_state(&self, item: &str, value: &str) -> Option<QuestionnaireChoiceState> {
        let item_ix = self.item_ix_opt(item)?;
        let choice_ix = self.choice_ix_opt(item_ix, value)?;
        let runtime = &self.runtime[item_ix];
        let definition = &self.items[item_ix].choices()[choice_ix];
        Some(QuestionnaireChoiceState::new(
            definition.value().clone(),
            runtime.answer.choices.contains(definition.value()),
            runtime.disabled || runtime.choice_disabled[choice_ix],
            self.error_at(item_ix).is_some(),
            self.shortcut_for_choice(item, value),
        ))
    }

    pub fn navigation_state(&self) -> QuestionnaireNavigationState {
        let (Some(ix), Some(item_ix)) = (self.current_ix(), self.current) else {
            return QuestionnaireNavigationState::default();
        };
        let total = self.total();
        QuestionnaireNavigationState::new(
            ix > 0,
            ix + 1 < total,
            !self.items[item_ix].is_required(),
            ix + 1 == total,
            self.status(item_ix) != QuestionnaireItemStatus::Unanswered,
        )
    }

    pub fn answer(&self, name: &str) -> Option<QuestionnaireAnswer> {
        let ix = self.item_ix_opt(name)?;
        Some(self.effective_answer(ix))
    }

    pub fn answers(&self) -> QuestionnaireAnswers {
        QuestionnaireAnswers::from_entries(
            self.enabled_indices()
                .map(|ix| (self.items[ix].name().clone(), self.effective_answer(ix)))
                .collect(),
        )
    }

    /// The active validation failure for an item, if any. Base reports the
    /// reason; the presentation layer turns a built-in reason into text.
    pub fn error(&self, name: &str) -> Option<&QuestionnaireValidationError> {
        self.item_ix_opt(name).and_then(|ix| self.error_at(ix))
    }

    pub fn shortcut_mode(&self) -> Option<QuestionnaireShortcutMode> {
        self.shortcut_mode
    }

    pub fn shortcut_for_choice(&self, item: &str, value: &str) -> Option<SharedString> {
        let mode = self.shortcut_mode?;
        let item_ix = self.item_ix_opt(item)?;
        let choice_ix = self.choice_ix_opt(item_ix, value)?;
        if self.runtime[item_ix].disabled || self.runtime[item_ix].choice_disabled[choice_ix] {
            return None;
        }
        let enabled_position = (0..=choice_ix)
            .filter(|ix| !self.runtime[item_ix].choice_disabled[*ix])
            .count()
            .checked_sub(1)?;
        match mode {
            QuestionnaireShortcutMode::Letters if enabled_position < 26 => {
                Some(char::from(b'A' + enabled_position as u8).to_string().into())
            }
            QuestionnaireShortcutMode::Numbers if enabled_position < 9 => {
                Some((enabled_position + 1).to_string().into())
            }
            _ => None,
        }
    }

    pub fn choice_for_shortcut(&self, item: &str, key: &str) -> Option<&SharedString> {
        let item_ix = self.item_ix_opt(item)?;
        self.items[item_ix].choices().iter().find_map(|choice| {
            self.shortcut_for_choice(item, choice.value())
                .is_some_and(|shortcut| shortcut.as_ref().eq_ignore_ascii_case(key))
                .then_some(choice.value())
        })
    }

    pub fn activate_shortcut(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(item_ix) = self.current else {
            return false;
        };
        let item = self.items[item_ix].name().clone();
        let Some(choice) = self.choice_for_shortcut(&item, key).cloned() else {
            return false;
        };
        self.choose(&item, &choice, window, cx).is_ok()
    }

    pub fn clear_external_error(
        &mut self,
        item: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        self.runtime[ix].external_error = None;
        cx.notify();
        Ok(())
    }

    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for ix in 0..self.items.len() {
            let initial = self.runtime[ix].initial_answer.clone();
            self.runtime[ix].answer = initial;
            self.runtime[ix].skipped = false;
            self.runtime[ix].validation_attempted = false;
            self.runtime[ix].internal_error = None;
            if let Some(input) = self.items[ix].input() {
                let value = self.runtime[ix]
                    .initial_input_value
                    .as_ref()
                    .cloned()
                    .unwrap_or_default();
                input
                    .state()
                    .update(cx, |input, cx| input.set_value(value, window, cx));
            }
        }
        self.complete = false;
        self.pending_confirm = None;
        self.current = self
            .initial_current
            .as_ref()
            .and_then(|name| self.item_ix_opt(name));
        if self.current.is_some_and(|ix| self.runtime[ix].disabled) {
            let next = self.enabled_indices().next();
            self.current = next;
        }
        self.focus_current_item(window, cx);
        cx.notify();
    }

    /// Selects a choice, or toggles it on a multiple-answer item, without
    /// confirming the item. Arrow-key movement inside a radio group uses this;
    /// a person's click, Space, Enter or shortcut goes through [`Self::choose`].
    pub fn activate_choice(
        &mut self,
        item: &str,
        value: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let item_ix = self.item_ix(item)?;
        let choice_ix = self.choice_ix(item_ix, value)?;
        if self.runtime[item_ix].disabled || self.runtime[item_ix].choice_disabled[choice_ix] {
            return Ok(());
        }
        let before = self.effective_answer(item_ix);
        let before_status = self.status(item_ix);

        if self.items[item_ix].is_multiple() {
            let selected = self.runtime[item_ix]
                .answer
                .choices
                .iter()
                .position(|choice| choice.as_ref() == value);
            if let Some(ix) = selected {
                self.runtime[item_ix].answer.choices.remove(ix);
            } else {
                self.runtime[item_ix].answer.choices.push(value.into());
            }
        } else {
            self.runtime[item_ix].answer.choices.clear();
            self.runtime[item_ix].answer.choices.push(value.into());
            self.runtime[item_ix].answer.freeform = None;
        }
        self.runtime[item_ix].skipped = false;
        if before != self.effective_answer(item_ix) || before_status != self.status(item_ix) {
            self.answer_did_change(item_ix, true, cx);
        }
        Ok(())
    }

    /// Applies a person's activation of a choice: a click, Space or Enter on the
    /// focused choice, or its shortcut.
    ///
    /// A multiple-answer item only toggles the choice. A single-answer item
    /// selects it and then confirms the current item as [`Self::confirm_current`]
    /// does: it moves to the next enabled item, or submits on the last one,
    /// unless validation fails. A choice that changes the answer stays selected
    /// on screen for a moment before the confirm runs, so the person sees what
    /// they picked; with reduced motion the confirm runs as soon as the answer
    /// change has been delivered. Choosing the selected answer again confirms
    /// at once. Disabled items and choices ignore activation.
    ///
    /// Arrow-key movement inside a radio group uses [`Self::activate_choice`]
    /// and never confirms.
    pub fn choose(
        &mut self,
        item: &str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let item_ix = self.item_ix(item)?;
        let choice_ix = self.choice_ix(item_ix, value)?;
        if self.runtime[item_ix].disabled || self.runtime[item_ix].choice_disabled[choice_ix] {
            return Ok(());
        }
        let before = self.effective_answer(item_ix);
        self.activate_choice(item, value, cx)?;
        self.focus_choice(item, value, window, cx);
        if self.items[item_ix].is_multiple() || self.current != Some(item_ix) {
            return Ok(());
        }
        if before == self.effective_answer(item_ix) {
            self.confirm_current(window, cx);
        } else {
            self.schedule_confirm(item_ix, window, cx);
        }
        Ok(())
    }

    /// Confirms `item_ix` after the selection has had time to show. The task
    /// runs on the next turn of the event loop at the earliest, after
    /// `AnswerChanged` subscribers have reacted (a host enabling a follow-up
    /// item, say), and does nothing if another item became current meanwhile.
    pub(super) fn schedule_confirm(
        &mut self,
        item_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delay = (!cx.reduce_motion()).then_some(CHOICE_CONFIRM_DELAY);
        self.pending_confirm = Some(cx.spawn_in(window, async move |this, cx| {
            if let Some(delay) = delay {
                cx.background_executor().timer(delay).await;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.pending_confirm = None;
                if this.current == Some(item_ix) {
                    this.confirm_current(window, cx);
                }
            });
        }));
    }

    pub fn confirm_current(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(current_ix) = self.current_ix() else {
            return false;
        };
        if current_ix + 1 == self.total() {
            self.submit(window, cx)
        } else {
            self.go_next(window, cx)
        }
    }

    pub fn go_previous(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.pending_confirm = None;
        let Some(ix) = self.current_ix() else {
            return false;
        };
        let enabled: Vec<_> = self.enabled_indices().collect();
        if ix == 0 {
            return false;
        }
        self.change_current(Some(enabled[ix - 1]), true, window, cx);
        true
    }

    pub fn go_next(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.pending_confirm = None;
        let Some(current) = self.current else {
            return false;
        };
        if !self.validate_item(current) {
            self.focus_invalid_item(self.items[current].name(), window, cx);
            cx.notify();
            return false;
        }
        let Some(ix) = self.current_ix() else {
            return false;
        };
        let enabled: Vec<_> = self.enabled_indices().collect();
        if ix + 1 >= enabled.len() {
            return false;
        }
        self.change_current(Some(enabled[ix + 1]), true, window, cx);
        true
    }

    pub fn skip_current(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.current else { return false };
        if self.items[ix].is_required() {
            return false;
        }
        self.runtime[ix].answer = QuestionnaireAnswer::new();
        self.runtime[ix].skipped = true;
        self.complete = false;
        self.emit_answer_changed(ix, cx);
        if self
            .current_ix()
            .is_some_and(|current| current + 1 == self.total())
        {
            self.submit(window, cx)
        } else {
            self.go_next(window, cx)
        }
    }

    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.pending_confirm = None;
        let enabled: Vec<_> = self.enabled_indices().collect();
        let mut first_invalid = None;
        for ix in enabled {
            if !self.validate_item(ix) && first_invalid.is_none() {
                first_invalid = Some(ix);
            }
        }
        if let Some(ix) = first_invalid {
            self.change_current(Some(ix), true, window, cx);
            self.focus_invalid_item(self.items[ix].name(), window, cx);
            cx.notify();
            return false;
        }

        let submission = self.submission();
        if !self.complete {
            self.complete = true;
            cx.emit(QuestionnaireEvent::Completed(submission.clone()));
        }
        cx.emit(QuestionnaireEvent::Submit(submission));
        cx.notify();
        true
    }

    pub(super) fn answer_did_change(&mut self, item_ix: usize, emit: bool, cx: &mut Context<Self>) {
        self.pending_confirm = None;
        if self.runtime[item_ix].validation_attempted {
            self.validate_item(item_ix);
        } else {
            self.runtime[item_ix].internal_error = None;
        }
        self.complete = false;
        if emit {
            self.emit_answer_changed(item_ix, cx);
        }
        cx.notify();
    }

    pub(super) fn validate_item(&mut self, item_ix: usize) -> bool {
        if self.runtime[item_ix].disabled || self.runtime[item_ix].skipped {
            return true;
        }
        self.runtime[item_ix].validation_attempted = true;
        let answer = self.effective_answer(item_ix);
        let error = if answer.is_empty() {
            Some(if self.items[item_ix].is_required() {
                QuestionnaireValidationError::Required
            } else {
                QuestionnaireValidationError::Unanswered
            })
        } else if let Some(validator) = self.items[item_ix].validator().cloned() {
            validator(&QuestionnaireValidationContext::new(
                self.items[item_ix].name().clone(),
                answer,
                self.answers(),
            ))
            .err()
            .map(QuestionnaireValidationError::Message)
        } else {
            None
        };
        self.runtime[item_ix].internal_error = error;
        self.error_at(item_ix).is_none()
    }
}
