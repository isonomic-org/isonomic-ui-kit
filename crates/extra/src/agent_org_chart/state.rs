use super::*;

impl OrgStatus {
    /// The status in words.
    pub fn word(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Waiting => "Waiting",
            Self::Idle => "Idle",
        }
    }
}

impl OrgNode {
    pub(super) fn new(
        kind: OrgKind,
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            parent: None,
            role: None,
            model: None,
            tools: Vec::new(),
            status: OrgStatus::Idle,
            task: None,
            color: None,
        }
    }

    /// A person.
    pub fn person(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self::new(OrgKind::Person, id, name)
    }

    /// An agent.
    pub fn agent(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self::new(OrgKind::Agent, id, name)
    }

    /// Whom it reports to: a manager, an owner or the agent it runs under.
    /// Without one it sits at the top.
    pub fn parent(mut self, parent: impl Into<SharedString>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    /// A person's role.
    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// The model an agent runs on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// A tool the agent uses. The first three show as tiles, then a count.
    pub fn tool(mut self, name: impl Into<SharedString>, icon: AssetIcon) -> Self {
        self.tools.push(OrgTool {
            name: name.into(),
            icon,
        });
        self
    }

    /// How the agent stands.
    pub fn status(mut self, status: OrgStatus) -> Self {
        self.status = status;
        self
    }

    /// What the agent is doing.
    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    /// The agent's colour, for its tile and mark.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// The card's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

impl OrgEscalation {
    /// `from` asks the nearest person above it.
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: None,
            label: label.into(),
        }
    }

    /// Ask someone further up instead.
    pub fn to(mut self, to: impl Into<SharedString>) -> Self {
        self.to = Some(to.into());
        self
    }

    /// The escalation's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

impl AgentOrgChart {
    /// A chart of these cards.
    pub fn new(nodes: Vec<OrgNode>, cx: &mut Context<Self>) -> Self {
        let cursor = reading_order(&nodes).first().map_or(0, |(ix, _)| *ix);
        Self {
            nodes,
            escalations: Vec::new(),
            title: "Org chart".into(),
            list: false,
            viewport: Default::default(),
            cursor,
            open: None,
            hovered: None,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// The name in the bar. Defaults to "Org chart".
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Lay the cards out as an indented list instead of a tree.
    pub fn list(mut self, list: bool) -> Self {
        self.list = list;
        self
    }

    /// Start with these escalations open.
    pub fn escalations(mut self, escalations: Vec<OrgEscalation>) -> Self {
        self.escalations = escalations;
        self
    }

    /// Replace the open escalations. A new one travels up the lines.
    pub fn set_escalations(&mut self, escalations: Vec<OrgEscalation>, cx: &mut Context<Self>) {
        self.escalations = escalations;
        cx.notify();
    }

    /// Replace the cards.
    pub fn set_nodes(&mut self, nodes: Vec<OrgNode>, cx: &mut Context<Self>) {
        self.nodes = nodes;
        self.cursor = self.cursor.min(self.nodes.len().saturating_sub(1));
        self.open = None;
        self.hovered = None;
        cx.notify();
    }

    /// The card whose details are open.
    pub fn opened(&self) -> Option<&SharedString> {
        self.open.map(|ix| &self.nodes[ix].id)
    }

    /// The card the keyboard is on.
    pub fn cursor(&self) -> Option<&SharedString> {
        self.nodes.get(self.cursor).map(|node| &node.id)
    }

    pub(super) fn toggle(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.cursor = ix;
        self.open = if self.open == Some(ix) {
            None
        } else {
            Some(ix)
        };
        cx.emit(OrgEvent::Open(self.opened().cloned()));
        cx.notify();
    }
}
