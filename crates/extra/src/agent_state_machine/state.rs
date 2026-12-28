use super::*;

impl MachineState {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: StateKind::default(),
            description: None,
            color: None,
            tools: Vec::new(),
            apps: Vec::new(),
            time: None,
            visits: None,
            col: None,
            row: None,
        }
    }

    pub fn kind(mut self, kind: StateKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The colour of the state's dot.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tools = tools.into_iter().map(Into::into).collect();
        self
    }

    /// Icons for the apps its tools reach, drawn in the card in place of
    /// the tools' initials.
    pub fn apps(mut self, apps: impl IntoIterator<Item = CatalogIcon>) -> Self {
        self.apps = apps.into_iter().collect();
        self
    }

    /// Time spent in the state so far, in ms.
    pub fn time(mut self, ms: f64) -> Self {
        self.time = Some(ms);
        self
    }

    /// How often the run entered it.
    pub fn visits(mut self, visits: usize) -> Self {
        self.visits = Some(visits);
        self
    }

    /// Pins the state to a column and row of the grid.
    pub fn at(mut self, col: usize, row: usize) -> Self {
        self.col = Some(col);
        self.row = Some(row);
        self
    }
}

impl MachineTransition {
    pub fn new(
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: None,
            from: from.into(),
            to: to.into(),
            label: label.into(),
            count: None,
            detail: None,
        }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// How often the run took it.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

impl AgentStateMachine {
    pub fn new(
        id: impl Into<ElementId>,
        agent: impl Into<SharedString>,
        states: impl IntoIterator<Item = MachineState>,
        transitions: impl IntoIterator<Item = MachineTransition>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: None,
            agent: agent.into(),
            model: None,
            states: states.into_iter().collect(),
            transitions: transitions.into_iter().collect(),
            current: None,
            on_approve: None,
            on_reject: None,
            on_select: None,
            format_time: Rc::new(format_time),
        }
    }

    /// The heading instead of the agent's name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// The state the agent is in now.
    pub fn current(mut self, current: impl Into<SharedString>) -> Self {
        self.current = Some(current.into());
        self
    }

    /// Shows Approve in the card of a waiting state the agent is in.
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

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&MachineSelection>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn format_time(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format_time = Rc::new(format);
        self
    }
}

impl Styled for AgentStateMachine {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
