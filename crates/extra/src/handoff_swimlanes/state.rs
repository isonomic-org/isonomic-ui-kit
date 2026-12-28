use super::*;

impl SwimLane {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: LaneKind::Agent,
            role: None,
            color: None,
            description: None,
        }
    }

    pub fn kind(mut self, kind: LaneKind) -> Self {
        self.kind = kind;
        self
    }

    /// What it does, under its name.
    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        self.role = Some(role.into());
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// More about it, in its card.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl TaskStatus {
    pub(super) fn words(self) -> &'static str {
        match self {
            TaskStatus::Queued => "Queued",
            TaskStatus::Active => "Running",
            TaskStatus::Waiting => "Waiting",
            TaskStatus::Done => "Done",
            TaskStatus::Failed => "Failed",
            TaskStatus::Skipped => "Skipped",
        }
    }
}

impl SwimTask {
    pub fn new(
        id: impl Into<SharedString>,
        lane: impl Into<SharedString>,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            lane: lane.into(),
            title: title.into(),
            status: TaskStatus::Queued,
            kind: TaskKind::Task,
            after: None,
            duration: None,
            detail: None,
        }
    }

    pub fn status(mut self, status: TaskStatus) -> Self {
        self.status = status;
        self
    }

    pub fn kind(mut self, kind: TaskKind) -> Self {
        self.kind = kind;
        self
    }

    /// The tasks that hand over to this one. By default the one before it
    /// in the list; an empty list starts a new branch.
    pub fn after(mut self, after: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.after = Some(after.into_iter().map(Into::into).collect());
        self
    }

    pub fn duration(mut self, duration: impl Into<SharedString>) -> Self {
        self.duration = Some(duration.into());
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

impl RunState {
    pub fn words(self) -> &'static str {
        match self {
            RunState::NotStarted => "Not started",
            RunState::Running => "Running",
            RunState::Waiting => "Waiting for you",
            RunState::Done => "Done",
            RunState::Failed => "Failed",
        }
    }
}

impl HandoffSwimlanes {
    pub fn new(
        id: impl Into<ElementId>,
        lanes: impl IntoIterator<Item = SwimLane>,
        tasks: impl IntoIterator<Item = SwimTask>,
    ) -> Self {
        Self {
            id: id.into(),
            lanes: lanes.into_iter().collect(),
            tasks: tasks.into_iter().collect(),
            title: None,
            lane_height: 60.,
            on_select: None,
            on_approve: None,
            on_reject: None,
            style: StyleRefinement::default(),
        }
    }

    /// The heading, "Handoffs" by default, and the accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Height of a lane, 48 at least.
    pub fn lane_height(mut self, height: f32) -> Self {
        self.lane_height = height.max(48.);
        self
    }

    /// A task's card opened, or `None` when it closed.
    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Shows Approve in the card of a waiting gate.
    pub fn on_approve(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    /// Shows Reject next to Approve.
    pub fn on_reject(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reject = Some(Rc::new(handler));
        self
    }
}

impl Styled for HandoffSwimlanes {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<T: Styled> LineThrough for T {
    fn line_through_when(self, on: bool) -> Self {
        if on { self.line_through() } else { self }
    }
}
