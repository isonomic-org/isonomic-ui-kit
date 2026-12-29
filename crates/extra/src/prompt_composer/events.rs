use super::*;

impl EventEmitter<PromptComposerEvent> for PromptComposer {}

impl Focusable for PromptComposer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl PromptComposer {
    pub(super) fn active_kinds(&self) -> AttachKinds {
        if self.disabled || self.readonly {
            AttachKinds::default()
        } else {
            self.attach
        }
    }

    pub(super) fn paste_attachments(
        &self,
        entries: &[ClipboardEntry],
        cx: &mut Context<Self>,
    ) -> bool {
        let kinds = self.active_kinds();
        if self.disabled || self.readonly {
            return false;
        }
        let mut images = Vec::new();
        let mut files = Vec::new();
        let mut has_paths = false;
        let mut has_text = false;
        for entry in entries {
            match entry {
                ClipboardEntry::Image(image) if kinds.images => images.push(image.clone()),
                ClipboardEntry::ExternalPaths(paths) => {
                    has_paths |= !paths.paths().is_empty();
                    files.extend(paths.paths().iter().filter(|p| kinds.accepts(p)).cloned());
                }
                ClipboardEntry::String(text) => has_text |= !text.text.is_empty(),
                _ => {}
            }
        }
        if images.is_empty() && files.is_empty() {
            // The field would otherwise turn rejected paths into literal text.
            return has_paths && !has_text;
        }
        if !images.is_empty() {
            cx.emit(PromptComposerEvent::PasteImages(images));
        }
        if !files.is_empty() {
            cx.emit(PromptComposerEvent::DropFiles(files));
        }
        true
    }

    pub(super) fn capture_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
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
