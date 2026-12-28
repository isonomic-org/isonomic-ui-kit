use super::*;

impl MetroStation {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        col: usize,
        row: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            col,
            row,
            side: None,
            status: None,
            detail: None,
            tools: Vec::new(),
            duration: None,
        }
    }

    /// Where its name should go. If a line leaves on that side or another
    /// name sits there, it moves to the next free spot.
    pub fn label_side(mut self, side: LabelSide) -> Self {
        self.side = Some(side);
        self
    }

    pub fn status(mut self, status: StationStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// More about the step, shown in its card.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The tools used at this step.
    pub fn tools(mut self, tools: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tools = tools.into_iter().map(Into::into).collect();
        self
    }

    /// How long the step took, e.g. "2m 10s".
    pub fn duration(mut self, duration: impl Into<SharedString>) -> Self {
        self.duration = Some(duration.into());
        self
    }
}

impl MetroLine {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        stations: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            stations: stations.into_iter().map(Into::into).collect(),
            at: None,
            status: LineStatus::Running,
            color: None,
            model: None,
        }
    }

    /// The station its train is at: the stretch behind is in full colour,
    /// the stretch ahead see-through.
    pub fn at(mut self, at: impl Into<SharedString>) -> Self {
        self.at = Some(at.into());
        self
    }

    pub fn status(mut self, status: LineStatus) -> Self {
        self.status = status;
        self
    }

    /// The line's colour; the first line is blue, then a palette.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// The model the agent runs on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }
}

impl AgentMetroMap {
    pub fn new(
        id: impl Into<ElementId>,
        stations: impl IntoIterator<Item = MetroStation>,
        lines: impl IntoIterator<Item = MetroLine>,
    ) -> Self {
        Self {
            id: id.into(),
            stations: stations.into_iter().collect(),
            lines: lines.into_iter().collect(),
            title: None,
            on_approve: None,
            on_reject: None,
            on_select: None,
            style: StyleRefinement::default(),
        }
    }

    /// The heading and the map's accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Shows Approve in the card of a waiting station.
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

    /// A station's or a line's card opened, or `None` when it closed.
    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&MetroSelection>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for AgentMetroMap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
