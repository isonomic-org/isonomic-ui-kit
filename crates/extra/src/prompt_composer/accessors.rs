use super::*;

impl ComposerAttachment {
    /// Create a finished attachment.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: None,
            loading: false,
        }
    }

    /// Add a short line after the name.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Mark it as still loading.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
}

impl ComposerChoice {
    /// Create an entry.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            note: None,
        }
    }

    /// Add a quiet line under the name.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub(super) fn menu_label(&self) -> SharedString {
        match &self.note {
            Some(note) => format!("{}  \u{b7}  {note}", self.label).into(),
            None => self.label.clone(),
        }
    }
}

impl SuggestTrigger {
    pub(super) fn mark(self) -> char {
        match self {
            Self::Slash => '/',
            Self::Mention => '@',
        }
    }
}

impl PromptComposer {
    /// Create a composer with a placeholder in the empty field.
    pub fn new(
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = placeholder.into();
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .placeholder(placeholder);
            field.set_submit_on_enter(true, cx);
            field
        });
        let field_events =
            cx.subscribe_in(
                &field,
                window,
                |this, field, event, window, cx| match event {
                    InputEvent::PressEnter { shift: false, .. } => {
                        // Enter ends a composition: a half-written message stays.
                        if !this.end_composition(window, cx) {
                            this.submit(window, cx);
                        }
                    }
                    InputEvent::Change => {
                        let text = field.read(cx).value();
                        this.track_query(&text, cx);
                        cx.emit(PromptComposerEvent::Changed(text));
                        cx.notify();
                    }
                    _ => {}
                },
            );
        Self {
            field,
            attachments: Vec::new(),
            models: Vec::new(),
            model: None,
            folders: Vec::new(),
            folder: None,
            apps: Vec::new(),
            busy: false,
            listening: false,
            disabled: false,
            dictation: true,
            attach: AttachKinds {
                files: true,
                images: true,
            },
            comfortable: false,
            min_height: None,
            apps_below: false,
            quiet_focus: false,
            max_chars: None,
            readonly: false,
            query: None,
            suggestions: Vec::new(),
            highlight: 0,
            leading: None,
            trailing: None,
            above: None,
            modes: Vec::new(),
            mode: None,
            context: Vec::new(),
            token_budget: None,
            tray_open: false,
            tray_hovered: false,
            queue: Vec::new(),
            queue_while_busy: false,
            _field_events: field_events,
        }
    }

    /// Offer these suggestions in the open menu, best first. An empty list
    /// hides the menu until the word changes.
    pub fn set_suggestions(&mut self, suggestions: Vec<ComposerChoice>, cx: &mut Context<Self>) {
        self.suggestions = if self.query.is_some() {
            suggestions
        } else {
            Vec::new()
        };
        self.highlight = 0;
        cx.notify();
    }

    /// Change the placeholder in the empty field.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = placeholder.into();
        self.field.update(cx, |field, cx| {
            field.set_placeholder(placeholder, window, cx)
        });
    }

    /// Empty the field and close any suggestion menu.
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.close_query(cx);
        cx.notify();
    }

    /// Keep the text but stop it being changed or sent.
    pub fn set_readonly(&mut self, readonly: bool, cx: &mut Context<Self>) {
        self.readonly = readonly;
        cx.notify();
    }

    /// Put the owner's controls after the plus menu, such as a voice button.
    pub fn set_leading_slot(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.leading = view;
        cx.notify();
    }

    /// Put the owner's controls just before send, such as a model picker.
    pub fn set_trailing_slot(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.trailing = view;
        cx.notify();
    }

    /// Put the owner's content above the field, such as file cards.
    pub fn set_above_slot(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.above = view;
        cx.notify();
    }

    /// Offer these modes on a switch at the start of the toolbar, with
    /// `selected` on. Shift+Tab in the field turns to the next one.
    pub fn set_modes(
        &mut self,
        modes: Vec<ComposerMode>,
        selected: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.modes = modes;
        self.mode = selected;
        cx.notify();
    }

    /// Show these items in the context tray over the field, and measure
    /// them against `budget` tokens when there is one. An empty list hides
    /// the tray.
    pub fn set_context(
        &mut self,
        items: Vec<ContextItem>,
        budget: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        self.context = items;
        self.token_budget = budget;
        cx.notify();
    }

    /// Open or close the context tray's list of items. Closed by default,
    /// where only its summary line shows.
    pub fn set_context_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.tray_open = open;
        cx.notify();
    }

    /// Let messages be written while the assistant is busy: Enter then sends
    /// [`PromptComposerEvent::Queue`] instead of nothing. Off by default.
    pub fn set_queue_while_busy(&mut self, queue: bool, cx: &mut Context<Self>) {
        self.queue_while_busy = queue;
        cx.notify();
    }

    /// Show these messages, in order, as waiting to be sent.
    pub fn set_queue(&mut self, queue: Vec<QueuedMessage>, cx: &mut Context<Self>) {
        self.queue = queue;
        cx.notify();
    }

    pub(super) fn current_mode(&self) -> Option<usize> {
        self.mode
            .as_ref()
            .and_then(|id| self.modes.iter().position(|mode| &mode.id == id))
    }

    pub(super) fn track_query(&mut self, text: &str, cx: &mut Context<Self>) {
        match open_token(text) {
            Some((trigger, start, query)) => {
                if self.query != Some((trigger, start)) {
                    self.suggestions.clear();
                }
                self.query = Some((trigger, start));
                self.highlight = 0;
                cx.emit(PromptComposerEvent::Query {
                    trigger,
                    query: query.into(),
                });
            }
            None => self.close_query(cx),
        }
    }

    pub(super) fn close_query(&mut self, cx: &mut Context<Self>) {
        if self.query.take().is_some() {
            self.suggestions.clear();
            cx.emit(PromptComposerEvent::QueryClosed);
        }
    }

    pub(super) fn accept(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some((trigger, start)), Some(choice)) =
            (self.query, self.suggestions.get(ix).cloned())
        else {
            return;
        };
        let text = self.field.read(cx).value();
        let head = text.get(..start).unwrap_or(&text);
        let next = format!("{head}{}{} ", trigger.mark(), choice.label);
        self.query = None;
        self.suggestions.clear();
        self.field
            .update(cx, |field, cx| field.set_value(next, window, cx));
        cx.emit(PromptComposerEvent::AcceptSuggestion {
            trigger,
            id: choice.id,
        });
        cx.notify();
    }

    /// Show these attachments as chips over the field.
    pub fn set_attachments(
        &mut self,
        attachments: Vec<ComposerAttachment>,
        cx: &mut Context<Self>,
    ) {
        self.attachments = attachments;
        cx.notify();
    }

    /// Offer these models, with `selected` shown on the model button.
    pub fn set_models(
        &mut self,
        models: Vec<ComposerChoice>,
        selected: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.models = models;
        self.model = selected;
        cx.notify();
    }

    /// Offer these working folders, with `selected` shown on the folder button.
    pub fn set_folders(
        &mut self,
        folders: Vec<ComposerChoice>,
        selected: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.folders = folders;
        self.folder = selected;
        cx.notify();
    }

    /// List these apps, each on or off.
    pub fn set_apps(&mut self, apps: Vec<(ComposerChoice, bool)>, cx: &mut Context<Self>) {
        self.apps = apps;
        cx.notify();
    }

    /// Say whether the assistant is answering: send turns into stop.
    pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        cx.notify();
    }

    /// Say whether dictation is listening: the microphone pulses.
    pub fn set_listening(&mut self, listening: bool, cx: &mut Context<Self>) {
        self.listening = listening;
        cx.notify();
    }

    /// Turn the whole composer off, such as while offline.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    /// Say whether things can be attached. On by default.
    ///
    /// Off hides the attach button, the plus that adds files and photos, and
    /// the composer no longer takes dropped files or pasted images, so
    /// [`PromptComposerEvent::Attach`], [`PromptComposerEvent::DropFiles`]
    /// and [`PromptComposerEvent::PasteImages`] are never sent. Use it where
    /// nothing can be attached.
    pub fn set_attach(&mut self, attach: bool, cx: &mut Context<Self>) {
        self.set_attach_kinds(attach, attach, cx);
    }

    /// Choose which entries to offer and accept on paste and drop.
    /// Picture paths are identified by extension. Both kinds default to on.
    pub fn set_attach_kinds(&mut self, files: bool, images: bool, cx: &mut Context<Self>) {
        self.attach = AttachKinds { files, images };
        cx.notify();
    }

    /// Use the roomier size. Off by default, where the composer is compact.
    ///
    /// The comfortable composer has more padding (14 px above, 12 at the end,
    /// 10 below, 16 at the start), a 14 px gap between the field and the
    /// controls, a row of controls 32 px high, text at 15 px, a 32 px Send
    /// with 9 px corners and a round 32 px Stop, filled.
    pub fn set_comfortable(&mut self, comfortable: bool, cx: &mut Context<Self>) {
        self.comfortable = comfortable;
        cx.notify();
    }

    /// Hold the composer at least this tall, as on a home screen where it
    /// stands taller than in a chat. The room goes under the text; the
    /// controls stay at the bottom. `None`, the default, fits the content.
    pub fn set_min_height(&mut self, height: Option<Pixels>, cx: &mut Context<Self>) {
        self.min_height = height;
        cx.notify();
    }

    /// Move the folder and apps pickers out of the toolbar into a quiet tray
    /// under the composer. Off by default.
    pub fn set_apps_below(&mut self, below: bool, cx: &mut Context<Self>) {
        self.apps_below = below;
        cx.notify();
    }

    /// Show or hide the microphone. Shown by default.
    pub fn set_dictation(&mut self, dictation: bool, cx: &mut Context<Self>) {
        self.dictation = dictation;
        cx.notify();
    }

    /// Count characters down near this limit, and hold send past it.
    pub fn set_max_chars(&mut self, max: Option<usize>, cx: &mut Context<Self>) {
        self.max_chars = max;
        cx.notify();
    }

    /// Replace the text in the field.
    pub fn set_text(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.into();
        self.field
            .update(cx, |field, cx| field.set_value(text, window, cx));
    }

    /// Add text at the end of the field, such as words heard by dictation.
    pub fn insert_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.field.read(cx).value();
        let joined = if current.is_empty() || current.ends_with(' ') {
            format!("{current}{text}")
        } else {
            format!("{current} {text}")
        };
        self.field
            .update(cx, |field, cx| field.set_value(joined, window, cx));
    }

    /// The text in the field.
    pub fn text(&self, cx: &App) -> SharedString {
        self.field.read(cx).value()
    }

    /// Whether the field holds text that is still being composed.
    #[cfg(feature = "test-support")]
    pub fn is_composing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.field.update(cx, |field, cx| {
            field.marked_text_range(window, cx).is_some()
        })
    }

    pub(super) fn over_limit(&self, text: &str) -> bool {
        self.max_chars.is_some_and(|max| text.chars().count() > max)
    }

    pub(super) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let queueing = self.busy && self.queue_while_busy;
        if (self.busy && !queueing) || self.disabled || self.readonly {
            return;
        }
        let text = self.field.read(cx).value();
        if !can_send(&text, &self.attachments, self.over_limit(&text)) {
            return;
        }
        let attachments = self.attachments.iter().map(|a| a.id.clone()).collect();
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
        let text: SharedString = text.trim().to_string().into();
        cx.emit(if queueing {
            PromptComposerEvent::Queue { text, attachments }
        } else {
            PromptComposerEvent::Submit { text, attachments }
        });
    }

    pub(super) fn chip(
        &self,
        attachment: &ComposerAttachment,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let id = attachment.id.clone();
        h_flex()
            .flex_none()
            .max_w(px(220.))
            .gap_1p5()
            .h(px(30.))
            .pl_2()
            .pr_0p5()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted.opacity(0.5))
            .text_caption()
            .child(if attachment.loading {
                Spinner::new().xsmall().color(quiet).into_any_element()
            } else {
                Icon::new(IconName::File)
                    .xsmall()
                    .text_color(quiet)
                    .into_any_element()
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_medium()
                    .child(attachment.name.clone()),
            )
            .children(
                attachment
                    .detail
                    .clone()
                    .map(|detail| div().flex_none().text_color(quiet).child(detail)),
            )
            .child(
                Button::new(SharedString::from(format!("remove-{}", attachment.id)))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .disabled(self.disabled)
                    .accessibility_label(format!("Remove {}", attachment.name))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(PromptComposerEvent::RemoveAttachment(id.clone()))
                    })),
            )
    }
}
