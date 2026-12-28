use super::*;

impl ClientInfo {
    /// A client, the line under its name, and its mark's color.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        color: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: detail.into(),
            color,
        }
    }
}

impl ClientFigure {
    /// A figure, already formatted, and last month's.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        previous: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            previous: previous.into(),
            change: 0.,
            up_is_good: true,
            points: Vec::new(),
        }
    }

    /// The change against last month, in percent.
    pub fn change(mut self, percent: f32) -> Self {
        self.change = percent;
        self
    }

    /// Whether a rise is good news; false for costs and burn.
    pub fn up_is_good(mut self, good: bool) -> Self {
        self.up_is_good = good;
        self
    }

    /// The recent values, oldest first, for the trend line.
    pub fn points(mut self, points: &[f32]) -> Self {
        self.points = points.to_vec();
        self
    }
}

impl EntryKind {
    pub(super) fn plural(self) -> &'static str {
        match self {
            EntryKind::Note => "Notes",
            EntryKind::Report => "Reports",
            EntryKind::Files => "Files",
            EntryKind::Source => "Connections",
        }
    }
}

impl ContextEntry {
    /// A note someone wrote; `@[Report]` in the text names a report.
    pub fn note(
        id: impl Into<SharedString>,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, EntryKind::Note, who, when).body(body)
    }

    /// A report someone generated.
    pub fn report(
        id: impl Into<SharedString>,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
        report: impl Into<SharedString>,
    ) -> Self {
        let mut entry = Self::new(id, EntryKind::Report, who, when);
        entry.target = Some(report.into());
        entry
    }

    /// Files someone added.
    pub fn files(
        id: impl Into<SharedString>,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
        files: &[&str],
    ) -> Self {
        let mut entry = Self::new(id, EntryKind::Files, who, when);
        entry.files = files
            .iter()
            .map(|f| SharedString::from(f.to_string()))
            .collect();
        entry
    }

    /// A source that was connected.
    pub fn source(
        id: impl Into<SharedString>,
        when: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        let mut entry = Self::new(id, EntryKind::Source, "", when);
        entry.target = Some(source.into());
        entry
    }

    pub(super) fn new(
        id: impl Into<SharedString>,
        kind: EntryKind,
        who: impl Into<SharedString>,
        when: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            who: who.into(),
            when: when.into(),
            target: None,
            files: Vec::new(),
            body: None,
        }
    }

    pub(super) fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// The entry id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// What it records.
    pub fn kind(&self) -> EntryKind {
        self.kind
    }
}

impl ClientReport {
    /// A report, a line about it, and what it says.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        meta: impl Into<SharedString>,
        summary: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            meta: meta.into(),
            summary: summary.into(),
        }
    }
}

impl ClientSetting {
    /// A setting with a line on what it does.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        hint: impl Into<SharedString>,
        on: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: hint.into(),
            on,
        }
    }
}

impl ClientTab {
    pub(super) const ALL: [ClientTab; 4] = [
        ClientTab::Context,
        ClientTab::Reports,
        ClientTab::Financials,
        ClientTab::Settings,
    ];

    pub(super) fn word(self) -> &'static str {
        match self {
            ClientTab::Context => "Context",
            ClientTab::Reports => "Reports",
            ClientTab::Financials => "Financials",
            ClientTab::Settings => "Settings",
        }
    }
}

impl ClientContext {
    /// A workspace for this client; `me` is who writes new notes.
    pub fn new(
        client: ClientInfo,
        me: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .placeholder("Add a goal, request or decision")
        });
        let subs = vec![
            cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&composer, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            id: client.id.clone(),
            client,
            clients: Vec::new(),
            synced: "Synced just now".into(),
            figures: Vec::new(),
            picked: None,
            entries: Vec::new(),
            reports: Vec::new(),
            open_report: None,
            source: None,
            settings: Vec::new(),
            me: me.into(),
            tab: ClientTab::Context,
            kind: None,
            search,
            composer,
            added: 0,
            focus: cx.focus_handle(),
            stops: HashMap::new(),
            fig_focus: cx.focus_handle().tab_stop(true),
            sync_focus: cx.focus_handle().tab_stop(true),
            fig_cursor: 0,
            width: Rc::new(Cell::new(0.)),
            _subs: subs,
        }
    }

    /// The clients the switch offers.
    pub fn clients(mut self, clients: Vec<ClientInfo>) -> Self {
        self.clients = clients;
        self
    }

    /// When the numbers last synced, such as "Synced 3m ago".
    pub fn synced(mut self, synced: impl Into<SharedString>) -> Self {
        self.synced = synced.into();
        self
    }

    /// The headline figures.
    pub fn figures(mut self, figures: Vec<ClientFigure>) -> Self {
        self.figures = figures;
        self
    }

    /// The timeline, newest first.
    pub fn entries(mut self, entries: Vec<ContextEntry>) -> Self {
        self.entries = entries;
        self
    }

    /// The reports.
    pub fn reports(mut self, reports: Vec<ClientReport>) -> Self {
        self.reports = reports;
        self
    }

    /// The connected source, with a line on what it does.
    pub fn source(mut self, name: impl Into<SharedString>, hint: impl Into<SharedString>) -> Self {
        self.source = Some((name.into(), hint.into()));
        self
    }

    /// The switches on the settings tab.
    pub fn settings(mut self, settings: Vec<ClientSetting>) -> Self {
        self.settings = settings;
        self
    }

    /// The tab to open on.
    pub fn tab(mut self, tab: ClientTab) -> Self {
        self.tab = tab;
        self
    }

    /// Show another client with its own figures and timeline.
    pub fn set_client(
        &mut self,
        client: ClientInfo,
        figures: Vec<ClientFigure>,
        entries: Vec<ContextEntry>,
        cx: &mut Context<Self>,
    ) {
        self.client = client;
        self.figures = figures;
        self.entries = entries;
        self.picked = None;
        cx.notify();
    }

    /// Say when the numbers last synced.
    pub fn set_synced(&mut self, synced: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.synced = synced.into();
        cx.notify();
    }

    /// Open a tab.
    pub fn set_tab(&mut self, tab: ClientTab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    /// The timeline as it stands, newest first.
    pub fn timeline(&self) -> &[ContextEntry] {
        &self.entries
    }

    /// The tab open now.
    pub fn current_tab(&self) -> ClientTab {
        self.tab
    }

    /// The figure picked, if any.
    pub fn picked(&self) -> Option<&SharedString> {
        self.picked.as_ref()
    }

    /// Make sure every report has its own tab stop.
    pub(super) fn ensure_stops(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = self
            .reports
            .iter()
            .map(|r| SharedString::from(format!("report-{}", r.id)))
            .collect();
        for id in ids {
            self.stops
                .entry(id)
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
    }

    pub(super) fn stop(&self, part: &str) -> Option<FocusHandle> {
        self.stops.get(part).cloned()
    }

    pub(super) fn add_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.added += 1;
        let id: SharedString = format!("added-{}", self.added).into();
        self.entries.insert(
            0,
            ContextEntry::note(id, self.me.clone(), "just now", text.clone()),
        );
        self.composer
            .update(cx, |c, cx| c.set_value("", window, cx));
        cx.emit(ClientContextEvent::Added(text.into()));
        cx.notify();
    }

    pub(super) fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(theme.accent)
        } else {
            theme.background
        }
    }

    /// Show the Reports tab with the report of this name open.
    pub(super) fn open_report_named(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(report) = self.reports.iter().find(|r| r.name.as_ref() == name) {
            self.open_report = Some(report.id.clone());
        }
        self.set_tab(ClientTab::Reports, cx);
    }
}
