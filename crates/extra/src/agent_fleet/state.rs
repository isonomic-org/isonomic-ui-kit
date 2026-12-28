use super::*;

impl FleetStatus {
    /// The status in words, as the card shows it.
    pub fn word(self) -> &'static str {
        match self {
            FleetStatus::Queued => "Queued",
            FleetStatus::Running => "Running",
            FleetStatus::Waiting => "Needs you",
            FleetStatus::Done => "Done",
            FleetStatus::Failed => "Failed",
            FleetStatus::Stopped => "Stopped",
        }
    }

    pub(super) fn quiet(self) -> bool {
        matches!(self, FleetStatus::Queued | FleetStatus::Stopped)
    }

    /// Text and fill of the status chip.
    pub(super) fn colors(self, cx: &App) -> (Hsla, Hsla) {
        let theme = cx.theme();
        let tint = |color: Hsla, alpha: f32| (color, color.alpha(alpha));
        match self {
            FleetStatus::Running => tint(theme.info, 0.16),
            FleetStatus::Waiting => tint(theme.warning, 0.16),
            FleetStatus::Done => tint(theme.success, 0.13),
            FleetStatus::Failed => tint(theme.danger, 0.15),
            FleetStatus::Queued | FleetStatus::Stopped => {
                (look::ink::muted(cx), look::ink::wash_strong(cx))
            }
        }
    }
}

impl FleetStep {
    /// A task.
    pub fn new(title: impl Into<SharedString>, status: FleetStatus) -> Self {
        Self {
            title: title.into(),
            status,
            took: None,
        }
    }

    /// Set how long it took.
    pub fn took(mut self, took: impl Into<SharedString>) -> Self {
        self.took = Some(took.into());
        self
    }
}

impl FleetAgent {
    /// A queued agent with a task.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        task: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            task: task.into(),
            ..Self::default()
        }
    }

    /// Set where it stands.
    pub fn status(mut self, status: FleetStatus) -> Self {
        self.status = status;
        self
    }

    /// Set the model it runs on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Set its own cost, in dollars.
    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = cost;
        self
    }

    /// Set how long it has run.
    pub fn took(mut self, took: Duration) -> Self {
        self.took = Some(took);
        self
    }

    /// Add a tool mark.
    pub fn tool(mut self, tool: AssetIcon) -> Self {
        self.tools.push(tool);
        self
    }

    /// Add a task it worked through.
    pub fn step(mut self, step: FleetStep) -> Self {
        self.steps.push(step);
        self
    }

    /// Set what a waiting agent needs you to decide.
    pub fn ask(mut self, ask: impl Into<SharedString>) -> Self {
        self.ask = Some(ask.into());
        self
    }

    /// Set what went wrong for a failed agent.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Add a sub-agent.
    pub fn child(mut self, child: FleetAgent) -> Self {
        self.children.push(child);
        self
    }

    /// Its own cost and all its sub-agents' together.
    pub fn branch_cost(&self) -> f64 {
        self.cost
            + self
                .children
                .iter()
                .map(FleetAgent::branch_cost)
                .sum::<f64>()
    }

    pub(super) fn has_window(&self) -> bool {
        !self.steps.is_empty() || self.needs_answer()
    }

    pub(super) fn needs_answer(&self) -> bool {
        (self.status == FleetStatus::Waiting && self.ask.is_some())
            || (self.status == FleetStatus::Failed && self.error.is_some())
    }
}

impl EventEmitter<FleetEvent> for AgentFleet {}

impl Focusable for AgentFleet {
    /// The Tab stop of the main agent the arrows are on, so an app that
    /// focuses the fleet lands where Up, Down and Enter work.
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.leads
            .get(self.cursor)
            .cloned()
            .unwrap_or_else(|| self.focus.clone())
    }
}

impl AgentFleet {
    /// Create a fleet with the first agent's tree open.
    pub fn new(agents: Vec<FleetAgent>, cx: &mut Context<Self>) -> Self {
        let open = agents.first().map(|agent| agent.id.clone());
        let mut this = Self {
            title: "Agents".into(),
            agents,
            open,
            popped: None,
            cursor: 0,
            focus: cx.focus_handle(),
            leads: Vec::new(),
        };
        this.add_leads(cx);
        this
    }

    /// Make sure every main agent has its Tab stop.
    pub(super) fn add_leads(&mut self, cx: &App) {
        while self.leads.len() < self.agents.len() {
            self.leads.push(cx.focus_handle().tab_stop(true));
        }
    }

    /// Set the bar's heading. Defaults to "Agents".
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Start with this agent's tree open, or none.
    pub fn open(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.open = id.map(Into::into);
        if let Some(ix) = self
            .open
            .as_ref()
            .and_then(|id| self.agents.iter().position(|agent| &agent.id == id))
        {
            self.cursor = ix;
        }
        self
    }

    /// Replace the agents, keeping what is open if it still exists.
    pub fn set_agents(&mut self, agents: Vec<FleetAgent>, cx: &mut Context<Self>) {
        self.agents = agents;
        self.add_leads(cx);
        if let Some(open) = &self.open
            && !self.agents.iter().any(|agent| &agent.id == open)
        {
            self.open = None;
        }
        self.cursor = self.cursor.min(self.agents.len().saturating_sub(1));
        cx.notify();
    }

    /// The main agent whose tree is open.
    pub fn opened(&self) -> Option<&SharedString> {
        self.open.as_ref()
    }

    pub(super) fn toggle(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(agent) = self.agents.get(ix) else {
            return;
        };
        self.cursor = ix;
        self.popped = None;
        self.open = if self.open.as_ref() == Some(&agent.id) {
            None
        } else {
            Some(agent.id.clone())
        };
        cx.emit(FleetEvent::Open(self.open.clone()));
        cx.notify();
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let last = self.agents.len().saturating_sub(1);
        let on_lead = self.leads.iter().position(|lead| lead.is_focused(window));
        if let Some(ix) = on_lead {
            self.cursor = ix;
        }
        let to = match event.keystroke.key.as_str() {
            "escape" if self.popped.is_some() => {
                self.popped = None;
                None
            }
            "up" if on_lead.is_some() => Some(self.cursor.saturating_sub(1)),
            "down" if on_lead.is_some() => Some((self.cursor + 1).min(last)),
            "home" if on_lead.is_some() => Some(0),
            "end" if on_lead.is_some() => Some(last),
            // Enter and Space reach the lead as a click, which opens it.
            _ => return,
        };
        if let Some(to) = to {
            self.cursor = to;
            if let Some(lead) = self.leads.get(to) {
                lead.focus(window, cx);
            }
        }
        cx.notify();
        cx.stop_propagation();
    }

    /// Which of `agents` is popped, or holds the popped one somewhere under it.
    pub(super) fn popped_under(&self, agents: &[FleetAgent]) -> Option<usize> {
        fn holds(agent: &FleetAgent, id: &SharedString) -> bool {
            &agent.id == id || agent.children.iter().any(|kid| holds(kid, id))
        }
        let id = self.popped.as_ref()?;
        agents.iter().position(|agent| holds(agent, id))
    }

    pub(super) fn answer(&mut self, id: SharedString, answer: FleetAnswer, cx: &mut Context<Self>) {
        self.popped = None;
        cx.emit(FleetEvent::Answer(id, answer));
        cx.notify();
    }
}
