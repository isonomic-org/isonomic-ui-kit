use super::*;

impl FinderStatus {
    pub(super) fn word(self) -> &'static str {
        match self {
            FinderStatus::Running => "Running",
            FinderStatus::Waiting => "Waiting",
            FinderStatus::Failed => "Failed",
            FinderStatus::Done => "Done",
            FinderStatus::Idle => "Idle",
        }
    }

    pub(super) fn color(self, cx: &App) -> Option<Hsla> {
        let theme = cx.theme();
        match self {
            FinderStatus::Running => Some(theme.info),
            FinderStatus::Waiting => Some(theme.warning),
            FinderStatus::Failed => Some(theme.danger),
            FinderStatus::Done => Some(theme.success),
            FinderStatus::Idle => None,
        }
    }
}

impl FinderFile {
    /// A document with only a name.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Set the tool that was called.
    pub fn tool(mut self, tool: impl Into<SharedString>) -> Self {
        self.tool = Some(tool.into());
        self
    }

    /// Set how big the result is.
    pub fn size(mut self, size: impl Into<SharedString>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// Set how long the call took.
    pub fn duration(mut self, duration: impl Into<SharedString>) -> Self {
        self.duration = Some(duration.into());
        self
    }

    /// Set what the tool was sent and what came back.
    pub fn exchange(
        mut self,
        request: impl Into<SharedString>,
        response: impl Into<SharedString>,
    ) -> Self {
        self.request = Some(request.into());
        self.response = Some(response.into());
        self
    }

    /// Mark the call as failed.
    pub fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }

    /// Name the kind of document instead of reading it off the extension.
    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    pub(super) fn extension(&self) -> SharedString {
        self.name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_uppercase().into())
            .unwrap_or_default()
    }

    pub(super) fn kind_word(&self) -> SharedString {
        self.kind.clone().unwrap_or_else(|| kind_for(&self.name))
    }
}

impl FinderAgent {
    /// An idle agent with nothing inside.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Set where it stands.
    pub fn status(mut self, status: FinderStatus) -> Self {
        self.status = status;
        self
    }

    /// Set the model it runs on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Set what it was asked to do.
    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    /// Set the tokens it used.
    pub fn tokens(mut self, tokens: u64) -> Self {
        self.tokens = Some(tokens);
        self
    }

    /// Set how far along it is, 0 to 1.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = Some(progress.clamp(0., 1.));
        self
    }

    /// Add a subagent.
    pub fn child(mut self, child: FinderAgent) -> Self {
        self.children.push(child);
        self
    }

    /// Add a tool call.
    pub fn file(mut self, file: FinderFile) -> Self {
        self.files.push(file);
        self
    }
}

impl AgentFinder {
    /// Create a finder at the top of a run.
    pub fn new(
        title: impl Into<SharedString>,
        agents: Vec<FinderAgent>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            agents,
            view: FinderView::Icons,
            path: Vec::new(),
            back: Vec::new(),
            forward: Vec::new(),
            selected: None,
            open_rows: HashSet::new(),
            quick_look: None,
            focus: cx.focus_handle().tab_stop(true),
            search: None,
            refill: None,
            query: SharedString::default(),
            width: Rc::new(Cell::new(px(CELL * 5.))),
        }
    }

    /// Set the line under the title at the top, such as when the run started.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Replace the run's agents, keeping where the finder is if it still exists.
    pub fn set_agents(&mut self, agents: Vec<FinderAgent>, cx: &mut Context<Self>) {
        self.agents = agents;
        let depth = self
            .path
            .iter()
            .take_while(|id| find(&self.agents, id).is_some())
            .count();
        self.path.truncate(depth);
        cx.notify();
    }

    /// The current selection.
    pub fn selected(&self) -> Option<&FinderItem> {
        self.selected.as_ref()
    }

    /// The folder showing: its agents and documents.
    pub(super) fn here(&self) -> (&[FinderAgent], &[FinderFile]) {
        match self.path.last().and_then(|id| find(&self.agents, id)) {
            Some(agent) => (&agent.children, &agent.files),
            None => (&self.agents, &[]),
        }
    }

    /// What the search found, anywhere in the run.
    pub(super) fn found(&self) -> Option<(Vec<&FinderAgent>, Vec<&FinderFile>)> {
        (!self.query.is_empty()).then(|| search_run(&self.agents, &self.query))
    }

    pub(super) fn items(&self) -> Vec<FinderItem> {
        if let Some((agents, files)) = self.found() {
            return agents
                .iter()
                .map(|agent| FinderItem::Agent(agent.id.clone()))
                .chain(files.iter().map(|file| FinderItem::File(file.id.clone())))
                .collect();
        }
        match self.view {
            FinderView::Icons => {
                let (agents, files) = self.here();
                agents
                    .iter()
                    .map(|agent| FinderItem::Agent(agent.id.clone()))
                    .chain(files.iter().map(|file| FinderItem::File(file.id.clone())))
                    .collect()
            }
            FinderView::List => self.rows().into_iter().map(|row| row.item).collect(),
        }
    }

    pub(super) fn rows(&self) -> Vec<ListRow> {
        let (agents, files) = self.here();
        let mut rows = Vec::new();
        list_rows(agents, files, &self.open_rows, 0, None, &mut rows);
        rows
    }

    /// Set what to search the run for; empty shows the folder again.
    pub fn set_query(&mut self, query: impl Into<SharedString>, cx: &mut Context<Self>) {
        let query = query.into();
        self.refill = Some(query.clone());
        self.search_for(query, cx);
    }

    pub(super) fn search_for(&mut self, query: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.query = query.into().trim().to_lowercase().into();
        self.quick_look = None;
        self.selected = None;
        cx.emit(FinderEvent::Select(None));
        cx.notify();
    }

    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query = SharedString::default();
        if let Some((field, _)) = &self.search {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
    }

    pub(super) fn select(&mut self, item: Option<FinderItem>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.selected = item.clone();
            if self.quick_look.is_some() {
                self.quick_look = match &item {
                    Some(FinderItem::File(id)) => Some(id.clone()),
                    _ => None,
                };
            }
            cx.emit(FinderEvent::Select(item));
        }
        cx.notify();
    }

    pub(super) fn go(&mut self, path: Vec<SharedString>, cx: &mut Context<Self>) {
        if path == self.path {
            return;
        }
        let from = std::mem::replace(&mut self.path, path);
        self.back.push(from);
        self.forward.clear();
        self.arrive(cx);
    }

    pub(super) fn arrive(&mut self, cx: &mut Context<Self>) {
        self.quick_look = None;
        self.open_rows.clear();
        self.selected = None;
        cx.emit(FinderEvent::Select(None));
        cx.notify();
    }

    pub(super) fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.back.pop() {
            let from = std::mem::replace(&mut self.path, path);
            self.forward.push(from);
            self.arrive(cx);
        }
    }

    pub(super) fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.forward.pop() {
            let from = std::mem::replace(&mut self.path, path);
            self.back.push(from);
            self.arrive(cx);
        }
    }

    pub(super) fn go_up(&mut self, cx: &mut Context<Self>) {
        if self.path.is_empty() {
            return;
        }
        let left = self.path.last().cloned();
        let mut path = self.path.clone();
        path.pop();
        self.go(path, cx);
        if let Some(left) = left {
            self.select(Some(FinderItem::Agent(left)), cx);
        }
    }

    /// The path down to an agent, found from the top of the run.
    pub(super) fn path_to(&self, id: &SharedString) -> Vec<SharedString> {
        fn walk(agents: &[FinderAgent], id: &str, out: &mut Vec<SharedString>) -> bool {
            for agent in agents {
                out.push(agent.id.clone());
                if agent.id == id || walk(&agent.children, id, out) {
                    return true;
                }
                out.pop();
            }
            false
        }
        let mut out = Vec::new();
        walk(&self.agents, id, &mut out);
        out
    }

    pub(super) fn open(&mut self, item: &FinderItem, cx: &mut Context<Self>) {
        match item {
            FinderItem::Agent(id) => {
                let path = self.path_to(id);
                self.go(path, cx);
                cx.emit(FinderEvent::Open(id.clone()));
                // Like a file window, the first item inside starts selected.
                let first = self.items().into_iter().next();
                self.select(first, cx);
            }
            FinderItem::File(id) => {
                if let Some((_, agent)) = find_file(&self.agents, id) {
                    cx.emit(FinderEvent::OpenFile(id.clone(), agent.id.clone()));
                }
                self.quick_look = Some(id.clone());
                cx.notify();
            }
        }
    }

    pub(super) fn toggle_quick_look(&mut self, cx: &mut Context<Self>) {
        self.quick_look = match (&self.quick_look, &self.selected) {
            (Some(_), _) => None,
            (None, Some(FinderItem::File(id))) => Some(id.clone()),
            _ => None,
        };
        cx.notify();
    }

    pub(super) fn set_view(&mut self, view: FinderView, cx: &mut Context<Self>) {
        self.view = view;
        cx.notify();
    }
}

impl AgentFinder {
    pub(super) fn heading(&self) -> SharedString {
        match self.path.last().and_then(|id| find(&self.agents, id)) {
            Some(agent) => agent.name.clone(),
            None => self.title.clone(),
        }
    }
}
