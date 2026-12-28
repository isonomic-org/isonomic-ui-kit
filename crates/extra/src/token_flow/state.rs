use super::*;

impl SourceKind {
    pub(super) fn icon(self) -> CatalogIcon {
        match self {
            SourceKind::System => CatalogIcon::SettingsAdjust,
            SourceKind::User => CatalogIcon::User,
            SourceKind::Agent => CatalogIcon::Bot,
            SourceKind::Tool => CatalogIcon::Tools,
            SourceKind::File => CatalogIcon::Document,
            SourceKind::Memory => CatalogIcon::DataBase,
        }
    }

    pub(super) fn color(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        let data = isonomic_ui::component::look::data_palette(cx);
        match self {
            SourceKind::System => theme.muted_foreground.opacity(0.55),
            SourceKind::User => data[0],
            SourceKind::Agent => data[1],
            SourceKind::Tool => data[2],
            SourceKind::File => data[3],
            SourceKind::Memory => data[4],
        }
    }
}

impl TokenSource {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: SourceKind::default(),
            color: None,
            apps: Vec::new(),
            total: None,
        }
    }

    /// What kind of input this is.
    pub fn kind(mut self, kind: SourceKind) -> Self {
        self.kind = kind;
        self
    }

    /// A colour of its own instead of the kind's.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// The apps behind it, shown as up to three overlapping initials.
    pub fn apps(mut self, apps: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.apps = apps.into_iter().map(Into::into).collect();
        self
    }

    /// How many apps there are in all, when more than were named.
    pub fn total(mut self, total: usize) -> Self {
        self.total = Some(total);
        self
    }
}

impl TokenModel {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            price: None,
            color: None,
        }
    }

    /// Blended price in dollars per million tokens; prices the bands that
    /// carry no cost of their own.
    pub fn price(mut self, price: f64) -> Self {
        self.price = Some(price);
        self
    }

    /// The colour its bands shade into. Without one it is a quiet hub.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl OutcomeTone {
    pub(super) fn icon(self) -> CatalogIcon {
        match self {
            OutcomeTone::Delivered => CatalogIcon::CheckmarkFilled,
            OutcomeTone::Retried => CatalogIcon::Renew,
            OutcomeTone::Wasted => CatalogIcon::CloseFilled,
        }
    }

    pub(super) fn color(self, cx: &App) -> Hsla {
        match self {
            OutcomeTone::Delivered => cx.theme().green,
            OutcomeTone::Retried => cx.theme().yellow,
            OutcomeTone::Wasted => cx.theme().red,
        }
    }
}

impl TokenOutcome {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tone: OutcomeTone::default(),
            color: None,
        }
    }

    pub fn tone(mut self, tone: OutcomeTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl TokenLink {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, tokens: f64) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            tokens,
            cost: None,
        }
    }

    /// What it cost in dollars, when the model's price doesn't say.
    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }
}

impl Edge {
    pub fn value(&self, unit: FlowUnit) -> f64 {
        match unit {
            FlowUnit::Tokens => self.tokens,
            FlowUnit::Cost => self.cost,
        }
    }

    pub(super) fn ends(&self) -> ((usize, usize), (usize, usize)) {
        ((self.stage, self.from), (self.stage + 1, self.to))
    }
}

impl TokenFlow {
    pub fn new(
        id: impl Into<ElementId>,
        sources: impl IntoIterator<Item = TokenSource>,
        models: impl IntoIterator<Item = TokenModel>,
        outcomes: impl IntoIterator<Item = TokenOutcome>,
        links: impl IntoIterator<Item = TokenLink>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Token flow".into(),
            sources: sources.into_iter().collect(),
            models: models.into_iter().collect(),
            outcomes: outcomes.into_iter().collect(),
            links: links.into_iter().collect(),
            previous: (None, None),
            unit: None,
            default_unit: FlowUnit::Tokens,
            on_unit_change: None,
            streaming: false,
            height: 0.,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The last run's totals, for the badge in the head.
    pub fn previous(mut self, tokens: Option<f64>, cost: Option<f64>) -> Self {
        self.previous = (tokens, cost);
        self
    }

    /// Show tokens or dollars, under the caller's control.
    pub fn unit(mut self, unit: FlowUnit) -> Self {
        self.unit = Some(unit);
        self
    }

    /// Where the switch starts when the card keeps it itself.
    pub fn default_unit(mut self, unit: FlowUnit) -> Self {
        self.default_unit = unit;
        self
    }

    pub fn on_unit_change(
        mut self,
        handler: impl Fn(FlowUnit, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_unit_change = Some(Rc::new(handler));
        self
    }

    /// The run is still going: the wave runs faster and the badge waits.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// The diagram's least height; the columns sit centred in it, and it
    /// grows when a column needs more.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(120.);
        self
    }
}

impl Styled for TokenFlow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
