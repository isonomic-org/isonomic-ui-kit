use super::*;

impl WorkbenchUser {
    /// A person and what they asked for.
    pub fn new(name: impl Into<SharedString>, message: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
        }
    }
}

impl WorkbenchAgent {
    /// An agent; its pixel mark comes from its id.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            subtitle: None,
            details: Vec::new(),
        }
    }

    /// The line under its name.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// A line in its info card.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }
}

impl WorkbenchTool {
    /// A tool with its id, name and icon.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        icon: AssetIcon,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon,
            color: None,
            scope: None,
            last: None,
            when: None,
            details: Vec::new(),
        }
    }

    /// The icon's color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// What it may do and where, like "Read & send · work mail".
    pub fn scope(mut self, scope: impl Into<SharedString>) -> Self {
        self.scope = Some(scope.into());
        self
    }

    /// What it did last, and when.
    pub fn last(mut self, last: impl Into<SharedString>, when: impl Into<SharedString>) -> Self {
        self.last = Some(last.into());
        self.when = Some(when.into());
        self
    }

    /// A line in its info card.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }

    /// The tool's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

impl WorkbenchFile {
    /// A file with its id and name; without an icon it shows a plain page.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon: None,
            color: None,
            meta: None,
            details: Vec::new(),
        }
    }

    /// A short note at the end of its row, like "48 KB".
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// A line in its info card.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }
}

impl WorkbenchStep {
    /// A finished step.
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            at: None,
            running: false,
        }
    }

    /// Where it reaches.
    pub fn at(mut self, at: StepAt) -> Self {
        self.at = Some(at);
        self
    }

    /// It reaches the tool with this id.
    pub fn tool(self, id: impl Into<SharedString>) -> Self {
        self.at(StepAt::Tool(id.into()))
    }

    /// Whether it still runs.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }
}

impl ToolState {
    /// The state in words.
    pub fn word(self) -> &'static str {
        match self {
            ToolState::Ready => "Ready",
            ToolState::Calling => "Calling",
            ToolState::Used => "Used",
        }
    }
}

impl EventEmitter<WorkbenchEvent> for AgentWorkbench {}

impl Focusable for AgentWorkbench {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AgentWorkbench {
    /// A workbench for this person and agent.
    pub fn new(user: WorkbenchUser, agent: WorkbenchAgent, cx: &mut Context<Self>) -> Self {
        Self {
            user,
            agent,
            tools: Vec::new(),
            files: Vec::new(),
            steps: Vec::new(),
            reading: None,
            done: false,
            title: "Agent at work".into(),
            open: None,
            shown: None,
            laps: 0,
            focus: cx.focus_handle(),
            handles: Vec::new(),
            width: Rc::new(Cell::new(0.)),
            spots: Rc::default(),
        }
    }

    /// The section's accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The tools it may call.
    pub fn tools(mut self, tools: Vec<WorkbenchTool>) -> Self {
        self.tools = tools;
        self
    }

    /// The files it was given.
    pub fn files(mut self, files: Vec<WorkbenchFile>) -> Self {
        self.files = files;
        self
    }

    /// What it did and does, oldest first.
    pub fn steps(mut self, steps: Vec<WorkbenchStep>) -> Self {
        self.steps = steps;
        self
    }

    /// Mark the run finished.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    /// Replace the steps.
    pub fn set_steps(&mut self, steps: Vec<WorkbenchStep>, cx: &mut Context<Self>) {
        self.steps = steps;
        cx.notify();
    }

    /// Replace the tools.
    pub fn set_tools(&mut self, tools: Vec<WorkbenchTool>, cx: &mut Context<Self>) {
        self.tools = tools;
        cx.notify();
    }

    /// Light up the file it reads now.
    pub fn set_reading(&mut self, reading: Option<SharedString>, cx: &mut Context<Self>) {
        self.reading = reading;
        cx.notify();
    }

    /// Mark the run finished, or not.
    pub fn set_done(&mut self, done: bool, cx: &mut Context<Self>) {
        self.done = done;
        cx.notify();
    }

    /// The info card that is open.
    pub fn opened(&self) -> Option<&WorkbenchTarget> {
        self.open.as_ref()
    }

    /// The focus handle of the button that opens this target's card.
    pub fn handle_for(&mut self, target: &WorkbenchTarget, cx: &mut App) -> FocusHandle {
        if let Some((_, handle)) = self.handles.iter().find(|(t, _)| t == target) {
            return handle.clone();
        }
        let handle = cx.focus_handle().tab_stop(true);
        self.handles.push((target.clone(), handle.clone()));
        handle
    }

    pub(super) fn toggle(&mut self, target: WorkbenchTarget, cx: &mut Context<Self>) {
        if self.open.as_ref() == Some(&target) {
            self.open = None;
        } else {
            self.open = Some(target.clone());
            self.shown = Some(target);
            self.laps += 1;
        }
        cx.emit(WorkbenchEvent::Open(self.open.clone()));
        cx.notify();
    }

    pub(super) fn close(&mut self, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            cx.emit(WorkbenchEvent::Open(None));
            cx.notify();
        }
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key != "escape" {
            return;
        }
        let Some(target) = self.open.clone() else {
            return;
        };
        self.close(cx);
        let handle = self.handle_for(&target, cx);
        handle.focus(window, cx);
        cx.stop_propagation();
    }

    /// Where the card for this target opens from, at the last paint.
    pub(super) fn opener(&self, target: &WorkbenchTarget) -> Option<Bounds<Pixels>> {
        let spots = self.spots.borrow();
        match target {
            WorkbenchTarget::Agent => spots.agent,
            WorkbenchTarget::Tool(id) => {
                let ix = self.tools.iter().position(|t| &t.id == id)?;
                spots.tools.get(ix).copied().flatten()
            }
            WorkbenchTarget::File(id) => {
                let ix = self.files.iter().position(|f| &f.id == id)?;
                spots.rows.get(ix).copied().flatten()
            }
        }
    }

    pub(super) fn key(&self, part: impl std::fmt::Display, cx: &App) -> ElementId {
        let _ = cx;
        ElementId::Name(format!("awb-{}-{part}", self.agent.id).into())
    }
}

impl AgentWorkbench {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn opener_button(
        &mut self,
        base: isonomic_ui::Div,
        id: ElementId,
        target: WorkbenchTarget,
        name: &SharedString,
        pop: Option<AnyElement>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.handle_for(&target, cx);
        let focused = handle.is_focused(window);
        let expanded = self.open.as_ref() == Some(&target);
        let entity = cx.entity().downgrade();
        let (_, held) = isonomic_ui::component::press_fills(cx.theme().background, cx);
        base.id(id)
            .test_support()
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(format!("{name} details"))
            .aria_expanded(expanded)
            .cursor_pointer()
            .active(move |this| this.bg(held))
            .when(focused && window.last_input_was_keyboard(), |this| {
                this.focus_ring_style(window, cx)
            })
            .on_click(move |_: &ClickEvent, _, cx| {
                let target = target.clone();
                _ = entity.update(cx, |this, cx| this.toggle(target, cx));
            })
            .children(pop)
            .into_any_element()
    }
}
