use super::*;

impl SourceStatus {
    /// The status in words.
    pub fn word(self) -> &'static str {
        match self {
            SourceStatus::Queued => "queued",
            SourceStatus::Reading => "reading",
            SourceStatus::Read => "read",
            SourceStatus::Skipped => "skipped",
        }
    }
}

impl ResearchSource {
    /// A source with its id, title and site.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        domain: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            domain: domain.into(),
            icon: None,
            color: None,
            status: SourceStatus::Queued,
            quote: None,
            mark: None,
            sections: Vec::new(),
        }
    }

    /// The tile's color: the icon's, or behind the letter.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// How far it has got.
    pub fn status(mut self, status: SourceStatus) -> Self {
        self.status = status;
        self
    }

    /// A passage from it, with the words that matter marked.
    pub fn quote(mut self, quote: impl Into<SharedString>, mark: Option<&str>) -> Self {
        self.quote = Some(quote.into());
        self.mark = mark.map(|m| SharedString::from(m.to_string()));
        self
    }

    /// The ids of the sections it feeds.
    pub fn feeds(mut self, sections: &[&str]) -> Self {
        self.sections = sections
            .iter()
            .map(|s| SharedString::from(s.to_string()))
            .collect();
        self
    }

    /// The source's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// How far it has got.
    pub fn progress(&self) -> SourceStatus {
        self.status
    }
}

impl ResearchSection {
    /// A section with its id and title.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status: SectionStatus::Queued,
            summary: None,
            words: 0,
            cites: Vec::new(),
            deeper: false,
        }
    }

    /// How far it has got.
    pub fn status(mut self, status: SectionStatus) -> Self {
        self.status = status;
        self
    }

    /// Its gist so far.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// Words written.
    pub fn words(mut self, words: u64) -> Self {
        self.words = words;
        self
    }

    /// The ids of the sources it cites.
    pub fn cites(mut self, cites: &[&str]) -> Self {
        self.cites = cites
            .iter()
            .map(|s| SharedString::from(s.to_string()))
            .collect();
        self
    }

    /// Marked to be looked into further.
    pub fn deeper(mut self, deeper: bool) -> Self {
        self.deeper = deeper;
        self
    }

    /// The section's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

impl EventEmitter<ResearchEvent> for DeepResearchProgress {}

impl Focusable for DeepResearchProgress {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DeepResearchProgress {
    /// Research on this question by this agent; its pixel mark comes from
    /// `agent_id`.
    pub fn new(
        question: impl Into<SharedString>,
        agent_id: impl Into<SharedString>,
        agent_name: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            question: question.into(),
            agent_id: agent_id.into(),
            agent_name: agent_name.into(),
            model: None,
            sources: Vec::new(),
            sections: Vec::new(),
            elapsed: 0,
            status: ResearchStatus::Running,
            stoppable: false,
            digging: false,
            openable: false,
            rows: 4,
            cursor: 0,
            card: None,
            focus: cx.focus_handle().tab_stop(true),
            deeper_focus: Vec::new(),
            picked: None,
            section_focus: Vec::new(),
            scroll: ScrollHandle::new(),
            width: Rc::new(Cell::new(0.)),
            spots: Rc::default(),
        }
    }

    /// The model it runs on, shown as a tag.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// What it found, in order.
    pub fn sources(mut self, sources: Vec<ResearchSource>) -> Self {
        self.sources = sources;
        self
    }

    /// The report, in order.
    pub fn sections(mut self, sections: Vec<ResearchSection>) -> Self {
        self.sections = sections;
        self
    }

    /// Where it stands.
    pub fn status(mut self, status: ResearchStatus) -> Self {
        self.status = status;
        self
    }

    /// Seconds since it started.
    pub fn elapsed(mut self, seconds: u64) -> Self {
        self.elapsed = seconds;
        self
    }

    /// Show Stop while it runs.
    pub fn stoppable(mut self, on: bool) -> Self {
        self.stoppable = on;
        self
    }

    /// Show Dig deeper on every section that isn't written.
    pub fn digging(mut self, on: bool) -> Self {
        self.digging = on;
        self
    }

    /// Show Open report once it's done.
    pub fn openable(mut self, on: bool) -> Self {
        self.openable = on;
        self
    }

    /// The fewest source rows the list shows.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Replace the sources; the one being read scrolls into view.
    pub fn set_sources(&mut self, sources: Vec<ResearchSource>, cx: &mut Context<Self>) {
        let before = reading(&self.sources);
        self.sources = sources;
        if let Some(ix) = reading(&self.sources).filter(|ix| Some(*ix) != before) {
            self.scroll.scroll_to_item(ix);
        }
        if self.card.is_some_and(|(ix, _)| ix >= self.sources.len()) {
            self.card = None;
        }
        cx.notify();
    }

    /// Replace the sections.
    pub fn set_sections(&mut self, sections: Vec<ResearchSection>, cx: &mut Context<Self>) {
        self.sections = sections;
        cx.notify();
    }

    /// Update the clock.
    pub fn set_elapsed(&mut self, seconds: u64, cx: &mut Context<Self>) {
        self.elapsed = seconds;
        cx.notify();
    }

    /// Change where it stands.
    pub fn set_status(&mut self, status: ResearchStatus, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    /// The source the keyboard is on.
    pub fn cursor(&self) -> Option<&SharedString> {
        self.sources.get(self.cursor).map(|s| &s.id)
    }

    /// The source whose card shows.
    pub fn card(&self) -> Option<&SharedString> {
        self.card
            .and_then(|(ix, _)| self.sources.get(ix))
            .map(|s| &s.id)
    }

    pub(super) fn deeper_handle(&mut self, id: &SharedString, cx: &mut App) -> FocusHandle {
        if let Some((_, h)) = self.deeper_focus.iter().find(|(i, _)| i == id) {
            return h.clone();
        }
        let h = cx.focus_handle().tab_stop(true);
        self.deeper_focus.push((id.clone(), h.clone()));
        h
    }

    pub(super) fn section_handle(&mut self, id: &SharedString, cx: &mut App) -> FocusHandle {
        if let Some((_, h)) = self.section_focus.iter().find(|(i, _)| i == id) {
            return h.clone();
        }
        let h = cx.focus_handle().tab_stop(true);
        self.section_focus.push((id.clone(), h.clone()));
        h
    }

    /// Whether a source feeds the picked section, or `None` with no section
    /// picked.
    pub(super) fn feeds_picked(&self, source: &ResearchSource) -> Option<bool> {
        let picked = self.picked.as_ref()?;
        let section = self.sections.iter().find(|s| &s.id == picked)?;
        Some(section.cites.contains(&source.id) || source.sections.contains(picked))
    }

    /// Opens the card of the source at `ix` as a press on its row would.
    pub(super) fn show_source(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.cursor = ix;
        self.card = match self.card {
            Some((c, true)) if c == ix => None,
            _ => Some((ix, true)),
        };
        self.scroll.scroll_to_item(ix);
        cx.notify();
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = self.sources.len();
        if n == 0 {
            return;
        }
        let here = self.cursor.min(n - 1);
        let to = match event.keystroke.key.as_str() {
            "up" => here.saturating_sub(1),
            "down" => (here + 1).min(n - 1),
            "home" => 0,
            "end" => n - 1,
            "enter" | "space" => {
                self.card = match self.card {
                    Some((ix, true)) if ix == here => None,
                    _ => Some((here, true)),
                };
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "escape" if self.card.is_some() => {
                self.card = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        self.cursor = to;
        self.card = Some((to, false));
        self.scroll.scroll_to_item(to);
        cx.notify();
        cx.stop_propagation();
    }

    pub(super) fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("drp-{}-{part}", self.agent_id).into())
    }
}

impl DeepResearchProgress {
    pub(super) fn stacked(&self) -> bool {
        let w = self.width.get();
        w > 0. && w < STACK_BELOW
    }
}
