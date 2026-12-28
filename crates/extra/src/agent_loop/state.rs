use super::*;

impl StepStatus {
    pub(super) fn word(self) -> &'static str {
        match self {
            StepStatus::Queued => "queued",
            StepStatus::Running => "running",
            StepStatus::Done => "done",
            StepStatus::Failed => "failed",
        }
    }
}

impl LoopStep {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            status: StepStatus::default(),
            agent: None,
            color: None,
            model: None,
            summary: None,
            time: None,
            tokens: None,
            progress: None,
            tools: Vec::new(),
        }
    }

    pub fn status(mut self, status: StepStatus) -> Self {
        self.status = status;
        self
    }

    /// The agent doing the step: its mark is drawn from this name.
    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// The agent's colour, for its mark and its running wash.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// What the step did, in one short line.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// How long it took, in ms.
    pub fn time(mut self, ms: f64) -> Self {
        self.time = Some(ms);
        self
    }

    pub fn tokens(mut self, tokens: f64) -> Self {
        self.tokens = Some(tokens);
        self
    }

    /// 0 to 1 on the running step; without it the bar sweeps.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = Some(progress.clamp(0., 1.));
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tools = tools.into_iter().map(Into::into).collect();
        self
    }
}

impl LoopBack {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, count: usize) -> Self {
        Self {
            id: None,
            from: from.into(),
            to: to.into(),
            count,
            label: None,
            reasons: Vec::new(),
        }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// What sends the run back, e.g. "checks failed".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Why it went back, once per time.
    pub fn reasons(mut self, reasons: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.reasons = reasons.into_iter().map(Into::into).collect();
        self
    }
}

impl LoopArtifact {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        kind: ArtifactKind,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            kind,
            step: None,
            status: None,
            lines: Vec::new(),
            meta: None,
        }
    }

    /// The step that made it.
    pub fn step(mut self, step: impl Into<SharedString>) -> Self {
        self.step = Some(step.into());
        self
    }

    pub fn status(mut self, status: ArtifactStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// A log's lines.
    pub fn lines(mut self, lines: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.lines = lines.into_iter().map(Into::into).collect();
        self
    }

    /// A short note under the title, e.g. "375 × 812".
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }
}

impl AgentLoop {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = LoopStep>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Agent loop".into(),
            subtitle: None,
            steps: steps.into_iter().collect(),
            loops: Vec::new(),
            artifacts: Vec::new(),
            iteration: None,
            on_select: None,
            format_time: Rc::new(format_time),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn loops(mut self, loops: impl IntoIterator<Item = LoopBack>) -> Self {
        self.loops = loops.into_iter().collect();
        self
    }

    pub fn artifacts(mut self, artifacts: impl IntoIterator<Item = LoopArtifact>) -> Self {
        self.artifacts = artifacts.into_iter().collect();
        self
    }

    /// The iteration in the head; by default one plus every time the run
    /// went back.
    pub fn iteration(mut self, iteration: usize) -> Self {
        self.iteration = Some(iteration);
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&LoopSelection>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn format_time(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format_time = Rc::new(format);
        self
    }
}

impl Styled for AgentLoop {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
