use super::*;

impl QuestionnaireState {
    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    pub fn item_focus_handle(&self, name: &str) -> Option<&FocusHandle> {
        self.item_ix_opt(name)
            .map(|ix| &self.runtime[ix].focus_handle)
    }

    pub fn choice_focus_handle(&self, item: &str, value: &str) -> Option<&FocusHandle> {
        let item_ix = self.item_ix_opt(item)?;
        let choice_ix = self.choice_ix_opt(item_ix, value)?;
        Some(&self.runtime[item_ix].choice_focus_handles[choice_ix])
    }

    pub fn is_current_input_focused(&self, window: &Window) -> bool {
        let Some(ix) = self.current else { return false };
        self.runtime[ix]
            .input_focus_handle
            .as_ref()
            .is_some_and(|handle| handle.is_focused(window))
    }

    pub fn focused_current_choice(&self, window: &Window) -> Option<&SharedString> {
        let ix = self.current?;
        self.runtime[ix]
            .choice_focus_handles
            .iter()
            .position(|handle| handle.is_focused(window))
            .map(|choice_ix| self.items[ix].choices()[choice_ix].value())
    }

    pub fn focus_current_item(&self, window: &mut Window, cx: &mut App) -> bool {
        let Some(ix) = self.current else { return false };
        self.runtime[ix].focus_handle.focus(window, cx);
        true
    }

    pub fn focus_invalid_item(&self, item: &str, window: &mut Window, cx: &mut App) -> bool {
        let Some(item_ix) = self.item_ix_opt(item) else {
            return false;
        };
        if self.runtime[item_ix].answer.freeform().is_some()
            && !self.runtime[item_ix].input_disabled
            && let Some(focus_handle) = &self.runtime[item_ix].input_focus_handle
        {
            focus_handle.focus(window, cx);
            return true;
        }
        for (choice_ix, choice) in self.items[item_ix].choices().iter().enumerate() {
            if self.runtime[item_ix]
                .answer
                .choices
                .contains(choice.value())
                && !self.runtime[item_ix].choice_disabled[choice_ix]
            {
                self.runtime[item_ix].choice_focus_handles[choice_ix].focus(window, cx);
                return true;
            }
        }
        if let Some(choice_ix) = self.runtime[item_ix]
            .choice_disabled
            .iter()
            .position(|disabled| !disabled)
        {
            self.runtime[item_ix].choice_focus_handles[choice_ix].focus(window, cx);
            return true;
        }
        if !self.runtime[item_ix].input_disabled
            && let Some(focus_handle) = &self.runtime[item_ix].input_focus_handle
        {
            focus_handle.focus(window, cx);
            return true;
        }
        self.runtime[item_ix].focus_handle.focus(window, cx);
        true
    }

    pub fn focus_choice(&self, item: &str, value: &str, window: &mut Window, cx: &mut App) -> bool {
        let Some(item_ix) = self.item_ix_opt(item) else {
            return false;
        };
        let Some(choice_ix) = self.choice_ix_opt(item_ix, value) else {
            return false;
        };
        self.runtime[item_ix].choice_focus_handles[choice_ix].focus(window, cx);
        true
    }

    pub fn focus_input(&self, item: &str, window: &mut Window, cx: &mut App) -> bool {
        let Some(item_ix) = self.item_ix_opt(item) else {
            return false;
        };
        let Some(focus_handle) = &self.runtime[item_ix].input_focus_handle else {
            return false;
        };
        focus_handle.focus(window, cx);
        true
    }

    pub fn focus_previous_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.focus_adjacent_answer(-1, window, cx)
    }

    pub fn focus_next_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.focus_adjacent_answer(1, window, cx)
    }

    pub(super) fn focus_adjacent_answer(
        &mut self,
        direction: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(item_ix) = self.current else {
            return false;
        };
        if self.is_current_input_focused(window) && self.current_input_has_text(cx) {
            return false;
        }

        #[derive(Clone, Copy)]
        enum Target {
            Choice(usize),
            Input,
        }
        let mut targets = Vec::new();
        for choice_ix in 0..self.items[item_ix].choices().len() {
            if !self.runtime[item_ix].choice_disabled[choice_ix] {
                targets.push(Target::Choice(choice_ix));
            }
        }
        if self.items[item_ix].input().is_some() && !self.runtime[item_ix].input_disabled {
            targets.push(Target::Input);
        }
        if targets.is_empty() {
            return false;
        }

        let focused = targets.iter().position(|target| match target {
            Target::Choice(ix) => {
                self.runtime[item_ix].choice_focus_handles[*ix].is_focused(window)
            }
            Target::Input => self.is_current_input_focused(window),
        });

        if focused.is_none() && self.runtime[item_ix].focus_handle.is_focused(window) {
            let filled: Vec<_> = targets
                .iter()
                .enumerate()
                .filter_map(|(ix, target)| match target {
                    Target::Choice(choice_ix)
                        if self.runtime[item_ix]
                            .answer
                            .choices
                            .contains(self.items[item_ix].choices()[*choice_ix].value()) =>
                    {
                        Some(ix)
                    }
                    Target::Input if self.runtime[item_ix].answer.freeform().is_some() => Some(ix),
                    _ => None,
                })
                .collect();
            let filled_ix = if direction.is_negative() {
                filled.last().copied()
            } else {
                filled.first().copied()
            };
            if let Some(filled_ix) = filled_ix {
                match targets[filled_ix] {
                    Target::Choice(choice_ix) => {
                        self.runtime[item_ix].choice_focus_handles[choice_ix].focus(window, cx);
                    }
                    Target::Input => {
                        if let Some(focus_handle) = &self.runtime[item_ix].input_focus_handle {
                            focus_handle.focus(window, cx);
                        }
                    }
                }
                return true;
            }
        }

        let target_ix = match (focused, direction.is_negative()) {
            (Some(ix), true) => ix.checked_sub(1).unwrap_or(targets.len() - 1),
            (Some(ix), false) => (ix + 1) % targets.len(),
            (None, true) => targets.len() - 1,
            (None, false) => 0,
        };

        // GPUI's Radio primitive intentionally leaves group arrow behavior to
        // its owner. Let the root emulate native radio movement only when both
        // adjacent answers are radios; crossing the boundary to an Input stays
        // in this schema-ordered answer sequence.
        if !self.items[item_ix].is_multiple()
            && focused.is_some_and(|focused_ix| {
                matches!(targets[focused_ix], Target::Choice(_))
                    && matches!(targets[target_ix], Target::Choice(_))
            })
        {
            return false;
        }

        match targets[target_ix] {
            Target::Choice(choice_ix) => {
                if !self.items[item_ix].is_multiple() {
                    let item = self.items[item_ix].name().clone();
                    let choice = self.items[item_ix].choices()[choice_ix].value().clone();
                    let _ = self.activate_choice(&item, &choice, cx);
                }
                self.runtime[item_ix].choice_focus_handles[choice_ix].focus(window, cx);
            }
            Target::Input => {
                if let Some(focus_handle) = &self.runtime[item_ix].input_focus_handle {
                    focus_handle.focus(window, cx);
                }
            }
        }
        true
    }

    pub(super) fn on_input_change(&mut self, input: &Entity<InputState>, cx: &mut Context<Self>) {
        if let Some(ix) = self.input_item_ix(input) {
            self.sync_input_answer(ix, true, cx);
        }
    }

    pub(super) fn emit_answer_changed(&self, item_ix: usize, cx: &mut Context<Self>) {
        cx.emit(QuestionnaireEvent::AnswerChanged(
            QuestionnaireAnswerChange::new(
                self.items[item_ix].name().clone(),
                self.effective_answer(item_ix),
                self.status(item_ix),
            ),
        ));
    }
}

impl EventEmitter<QuestionnaireEvent> for QuestionnaireState {}
