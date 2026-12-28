use super::*;

impl DecidedRequest {
    /// Create a decided request.
    pub fn new(
        action: impl Into<SharedString>,
        from: impl Into<SharedString>,
        decision: StackDecision,
        when: impl Into<SharedString>,
    ) -> Self {
        Self {
            action: action.into(),
            from: from.into(),
            decision,
            when: when.into(),
        }
    }
}

impl PendingRequest {
    /// Create a request.
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        action: impl Into<SharedString>,
        risk: RequestRisk,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            action: action.into(),
            details: Vec::new(),
            risk,
            asked: SharedString::default(),
            kind: None,
            summary: None,
            diff: None,
            holds: Vec::new(),
        }
    }

    /// Say what kind of step it is, such as "File change".
    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// One line on what it changes.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// The change it would make, shown as a diff on the front card.
    pub fn diff(mut self, file: impl Into<SharedString>, lines: Vec<DiffLine>) -> Self {
        self.diff = Some((file.into(), lines));
        self
    }

    /// The later steps that wait on it, which make it blocking.
    pub fn holds(mut self, steps: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.holds = steps.into_iter().map(Into::into).collect();
        self
    }

    /// Add a detail.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }

    /// Say when it was asked.
    pub fn asked(mut self, when: impl Into<SharedString>) -> Self {
        self.asked = when.into();
        self
    }
}

impl GrantScope {
    /// Every scope, shortest first.
    pub const ALL: [GrantScope; 3] = [Self::Once, Self::Session, Self::Always];

    /// The button's words.
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Allow once",
            Self::Session => "This session",
            Self::Always => "Always",
        }
    }

    /// The words after "Allowed", as in "Allowed for this session".
    pub fn words(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Session => "for this session",
            Self::Always => "always",
        }
    }

    /// The key that grants with this scope.
    pub fn key(self) -> &'static str {
        match self {
            Self::Once => "a",
            Self::Session => "s",
            Self::Always => "w",
        }
    }

    pub(super) fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.key() == key)
    }
}

impl ApprovalStack {
    /// Create a stack. The first request is the front card.
    pub fn new(id: impl Into<ElementId>, requests: Vec<PendingRequest>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            requests,
            decided: 0,
            last: None,
            on_decide: None,
            on_undo: None,
            grant_scopes: false,
            queue: false,
            note: None,
            on_grant: None,
            on_reject_many: None,
            goal: None,
            run: None,
            history: Vec::new(),
        }
    }

    /// The goal the requests serve, beside the heading, such as the run's task.
    pub fn goal(mut self, goal: impl Into<SharedString>) -> Self {
        self.goal = Some(goal.into());
        self
    }

    /// Where the run stands, for the header's last figure, such as
    /// "Paused – 3 steps wait on 2 gates".
    pub fn run_status(mut self, run: impl Into<SharedString>) -> Self {
        self.run = Some(run.into());
        self
    }

    /// The requests decided so far, newest first, listed under the deck.
    pub fn history(mut self, history: Vec<DecidedRequest>) -> Self {
        self.history = history;
        self
    }

    /// Approve with a scope: once, for this session or always. The front
    /// card's Approve becomes three buttons, and A, S and W grant.
    pub fn grant_scopes(mut self, grant_scopes: bool) -> Self {
        self.grant_scopes = grant_scopes;
        self
    }

    /// Show every request as a triage queue instead of a deck: riskiest
    /// first, filtered by risk, with a box on each row to act on many.
    /// The queue always grants with a scope.
    pub fn queue(mut self, queue: bool) -> Self {
        self.queue = queue;
        self
    }

    /// Words for the undo line in place of the last decision, such as
    /// [`grant_note`] gives.
    pub fn note(mut self, note: Option<SharedString>) -> Self {
        self.note = note;
        self
    }

    /// Run with the requests granted and for how long. Without it a grant
    /// counts as approving each request in turn.
    pub fn on_grant(
        mut self,
        handler: impl Fn(&[SharedString], GrantScope, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_grant = Some(Rc::new(handler));
        self
    }

    /// Run with the requests rejected together. Without it each is rejected
    /// in turn.
    pub fn on_reject_many(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reject_many = Some(Rc::new(handler));
        self
    }

    /// How many were decided already this session, for the counter.
    pub fn decided(mut self, count: usize) -> Self {
        self.decided = count;
        self
    }

    /// The last decision, as the request's action and what was decided, for the undo line.
    pub fn last(mut self, last: Option<(SharedString, StackDecision)>) -> Self {
        self.last = last;
        self
    }

    /// Run with the front request and what was decided.
    pub fn on_decide(
        mut self,
        handler: impl Fn(&SharedString, StackDecision, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(handler));
        self
    }

    /// Run when the last decision is undone.
    pub fn on_undo(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_undo = Some(Rc::new(handler));
        self
    }
}

impl Styled for ApprovalStack {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
