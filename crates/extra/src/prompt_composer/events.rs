use super::*;

impl EventEmitter<PromptComposerEvent> for PromptComposer {}

impl Focusable for PromptComposer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl PromptComposer {
    pub(super) fn capture_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        if (keys.modifiers.platform || keys.modifiers.control) && keys.key == "v" {
            // With attaching off, a pasted image is left alone and text pastes as usual.
            if self.disabled || self.readonly || !self.attach {
                return;
            }
            let images: Vec<Image> = cx
                .read_from_clipboard()
                .map(|item| {
                    item.entries()
                        .iter()
                        .filter_map(|entry| match entry {
                            ClipboardEntry::Image(image) => Some(image.clone()),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !images.is_empty() {
                cx.emit(PromptComposerEvent::PasteImages(images));
                cx.stop_propagation();
            }
            return;
        }
        // Enter while composing belongs to the input method, not the menu.
        if keys.key == "enter" && self.query.is_some() && self.end_composition(window, cx) {
            cx.stop_propagation();
            return;
        }
        let count = self.suggestions.len();
        if keys.key == "tab"
            && keys.modifiers.shift
            && !self.modes.is_empty()
            && !self.disabled
            && (self.query.is_none() || count == 0)
        {
            // Shift+Tab turns to the next mode while there is no menu.
            if let Some(next) = tray::next_mode(self.current_mode(), self.modes.len(), false) {
                cx.emit(PromptComposerEvent::SelectMode(self.modes[next].id.clone()));
                cx.stop_propagation();
            }
            return;
        }
        if self.query.is_none() || count == 0 {
            return;
        }
        match keys.key.as_str() {
            "down" => self.highlight = (self.highlight + 1) % count,
            "up" => self.highlight = (self.highlight + count - 1) % count,
            "enter" | "tab" => {
                let ix = self.highlight;
                self.accept(ix, window, cx);
            }
            "escape" => self.close_query(cx),
            _ => return,
        }
        cx.notify();
        cx.stop_propagation();
    }

    /// Show focus quietly: a slightly darker neutral edge and no colour. Off
    /// by default, where a focused composer takes the theme's ring colour.
    ///
    /// For a composer that holds the keyboard whenever its screen is open,
    /// where a coloured edge would never go away.
    pub fn set_quiet_focus(&mut self, quiet: bool, cx: &mut Context<Self>) {
        self.quiet_focus = quiet;
        cx.notify();
    }

    /// Put the caret in the field.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.field.focus_handle(cx).focus(window, cx);
    }

    /// Keep any text still being composed, and say whether there was some.
    pub(super) fn end_composition(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.field.update(cx, |field, cx| {
            let composing = field.marked_text_range(window, cx).is_some();
            if composing {
                field.unmark_text(window, cx);
            }
            composing
        })
    }

    /// Put `text` in the field as an input method does while it is composing,
    /// replacing what was composed before.
    #[cfg(feature = "test-support")]
    pub fn compose(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, text, None, window, cx)
        });
    }

    /// Commit the composition as `text`, as an input method does when the
    /// person picks a candidate.
    #[cfg(feature = "test-support")]
    pub fn commit_composition(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            field.replace_text_in_range(None, text, window, cx)
        });
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Escape stops an answer that is coming in.
        if event.keystroke.key == "escape" && self.busy {
            cx.emit(PromptComposerEvent::Stop);
            cx.stop_propagation();
        }
    }
}
