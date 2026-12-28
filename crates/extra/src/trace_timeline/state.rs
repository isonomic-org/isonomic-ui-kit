use super::*;

impl TraceSpan {
    /// Create a finished span.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        start: u32,
        end: u32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            start,
            end: Some(end.max(start)),
            tokens: 0,
            cost: 0,
            failed: false,
            children: Vec::new(),
        }
    }

    /// Mark it as still running.
    pub fn running(mut self) -> Self {
        self.end = None;
        self
    }

    /// Mark it as failed.
    pub fn failed(mut self) -> Self {
        self.failed = true;
        self
    }

    /// Set its own tokens and cost in hundredths of a cent.
    pub fn usage(mut self, tokens: u32, cost: u32) -> Self {
        self.tokens = tokens;
        self.cost = cost;
        self
    }

    /// Add a span it started.
    pub fn child(mut self, span: TraceSpan) -> Self {
        self.children.push(span);
        self
    }

    /// Its tokens and cost including everything it started.
    pub fn totals(&self) -> (u64, u64) {
        self.children
            .iter()
            .fold((self.tokens as u64, self.cost as u64), |(t, c), child| {
                let (ct, cc) = child.totals();
                (t + ct, c + cc)
            })
    }
}

impl TraceView {
    /// Both views, in switch order.
    pub const EVERY: [TraceView; 2] = [TraceView::Timeline, TraceView::Flame];

    /// Its name.
    pub fn words(self) -> &'static str {
        match self {
            TraceView::Timeline => "Timeline",
            TraceView::Flame => "Flame graph",
        }
    }
}

impl TraceMetric {
    /// All three, in switch order.
    pub const EVERY: [TraceMetric; 3] = [TraceMetric::Time, TraceMetric::Tokens, TraceMetric::Cost];

    /// Its name.
    pub fn words(self) -> &'static str {
        match self {
            TraceMetric::Time => "Time",
            TraceMetric::Tokens => "Tokens",
            TraceMetric::Cost => "Cost",
        }
    }

    /// Write an amount of it.
    pub fn amount(self, value: u64) -> String {
        match self {
            TraceMetric::Time => span_time(value.min(u32::MAX as u64) as u32),
            TraceMetric::Tokens => token_words(value),
            TraceMetric::Cost => cost_words(value),
        }
    }
}

impl TraceTimeline {
    /// Create a timeline at a moment `now`, in milliseconds from the start.
    pub fn new(id: impl Into<ElementId>, spans: Vec<TraceSpan>, now: u32) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: None,
            spans,
            now: now.max(1),
            open: Vec::new(),
            selected: None,
            on_select: None,
            on_toggle: None,
            view: TraceView::default(),
            on_view: None,
            zoom: None,
            on_zoom: None,
            breakdown: None,
            on_breakdown: None,
        }
    }

    /// Name the run in the heading, such as the task it worked on.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The spans unfolded.
    pub fn open(mut self, ids: Vec<SharedString>) -> Self {
        self.open = ids;
        self
    }

    /// The selected span.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Run when a row is clicked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Run when a span is folded or unfolded.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Draw it as a timeline (the default) or a flame graph.
    pub fn view(mut self, view: TraceView) -> Self {
        self.view = view;
        self
    }

    /// Show a switch between the views, run when it is used.
    pub fn on_view(mut self, handler: impl Fn(TraceView, &mut Window, &mut App) + 'static) -> Self {
        self.on_view = Some(Rc::new(handler));
        self
    }

    /// Zoom into one span: the axis covers only its time and only it and
    /// what it started are drawn.
    pub fn zoom(mut self, id: Option<SharedString>) -> Self {
        self.zoom = id;
        self
    }

    /// Let people zoom (click a flame block, Enter, the zoom buttons) and
    /// back out (the trail, Escape); run with the span to zoom to, `None`
    /// for the whole run.
    pub fn on_zoom(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_zoom = Some(Rc::new(handler));
        self
    }

    /// Show a strip splitting this metric over the zoomed span's steps.
    pub fn breakdown(mut self, metric: TraceMetric) -> Self {
        self.breakdown = Some(metric);
        self
    }

    /// Show a switch between the breakdown's metrics, run when it is used.
    pub fn on_breakdown(
        mut self,
        handler: impl Fn(TraceMetric, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_breakdown = Some(Rc::new(handler));
        self
    }
}

impl Styled for TraceTimeline {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
