use super::*;

impl ToolCallCard {
    /// Create a card for a call, with the tool's name as the assistant calls it.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        status: ToolCallStatus,
    ) -> Self {
        Self {
            id: id.into(),
            group_state: None,
            style: StyleRefinement::default(),
            name: name.into(),
            status,
            summary: None,
            icon: IconName::SquareTerminal,
            arguments: None,
            result: None,
            error: None,
            started_at: None,
            duration: None,
            default_open: false,
            open: None,
            open_on_error: true,
            on_open_change: None,
            on_retry: None,
            result_preview: false,
            foldable_arguments: false,
            arguments_open: true,
            question: None,
            detail: None,
        }
    }

    /// Draw the call's line as a question the person answered: the question
    /// in the body face, wrapping onto as many lines as it needs, with the
    /// [`Self::summary`] under it as the answer, in the muted colour. The
    /// tool's name gives way to it; the status, the time and the fold stay.
    pub fn question(mut self, question: impl Into<SharedString>) -> Self {
        self.question = Some(question.into());
        self
    }

    /// An element shown when the card is open, above the result: the change
    /// a file edit made (a read-only [`crate::inline_diff_review::InlineDiffReview`]),
    /// or the output of a command. The arguments stay as they are.
    pub fn detail(mut self, detail: impl IntoElement) -> Self {
        self.detail = Some(detail.into_any_element());
        self
    }

    /// Show the start of the result on one line under the folded card, with
    /// how much came back, so it can be read without opening the card.
    pub fn result_preview(mut self, preview: bool) -> Self {
        self.result_preview = preview;
        self
    }

    /// Let the arguments fold on their own inside the open card. Folded,
    /// they show only the names of their fields. `open` is how they start.
    pub fn foldable_arguments(mut self, open: bool) -> Self {
        self.foldable_arguments = true;
        self.arguments_open = open;
        self
    }

    /// A short line in plain words: "Searching the ledger" while running,
    /// "Searched the ledger" when done.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// The arguments the tool was called with. JSON is laid out and coloured;
    /// other text is shown as it is.
    pub fn arguments(mut self, arguments: impl Into<SharedString>) -> Self {
        self.arguments = Some(arguments.into());
        self
    }

    /// What the tool returned, treated like the arguments.
    pub fn result(mut self, result: impl Into<SharedString>) -> Self {
        self.result = Some(result.into());
        self
    }

    /// The error message, shown when the call failed.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// When the call started. Without it the timer counts from when the card
    /// first showed the call running.
    pub fn started_at(mut self, started_at: Instant) -> Self {
        self.started_at = Some(started_at);
        self
    }

    /// How long the call took. Without it the card shows the time it measured.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Start folded open.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Control whether the card is open. Pair it with `on_open_change`.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether a failed call opens by itself and closes again on the next run,
    /// unless someone toggled it by hand. On by default.
    pub fn open_on_error(mut self, open: bool) -> Self {
        self.open_on_error = open;
        self
    }

    /// Run when the line is pressed, with the state it asks for.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Show a Retry button next to the error.
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }
}

impl ToolCallGroup {
    /// Create an empty group, folded shut.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            calls: Vec::new(),
            label: None,
            in_reply: false,
            running_label: "Using tools…".into(),
            duration: None,
            default_open: false,
        }
    }

    /// Add a call after the ones already added.
    pub fn call(mut self, call: ToolCallCard) -> Self {
        self.calls.push(call);
        self
    }

    /// Draw a full-width, 46 px summary for a message. The work of a
    /// finished turn fits on one line, with the status and time at the end.
    /// The usual compact group with overlapping icons is the default.
    pub fn in_reply(mut self, in_reply: bool) -> Self {
        self.in_reply = in_reply;
        self
    }

    /// Set the label shown while any call is running.
    pub fn running_label(mut self, label: impl Into<SharedString>) -> Self {
        self.running_label = label.into();
        self
    }

    /// Set the total time. Without it the group adds up the calls' durations,
    /// or shows the time it measured while calls were running.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Start folded open.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }
}
