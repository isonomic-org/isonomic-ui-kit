use super::*;

impl BoardStatus {
    /// A status with its name and the icon drawn beside it.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        icon: AssetIcon,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon,
        }
    }

    /// The status id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

impl TaskPriority {
    /// Every priority, most pressing first, as the panel lists them.
    pub const ALL: [TaskPriority; 5] = [
        TaskPriority::Urgent,
        TaskPriority::High,
        TaskPriority::Medium,
        TaskPriority::Low,
        TaskPriority::None,
    ];

    /// The priority in words.
    pub fn word(self) -> &'static str {
        match self {
            TaskPriority::None => "No priority",
            TaskPriority::Low => "Low",
            TaskPriority::Medium => "Medium",
            TaskPriority::High => "High",
            TaskPriority::Urgent => "Urgent",
        }
    }

    /// How many of the three bars are lit.
    pub(super) fn bars(self) -> usize {
        match self {
            TaskPriority::None => 0,
            TaskPriority::Low => 1,
            TaskPriority::Medium => 2,
            TaskPriority::High | TaskPriority::Urgent => 3,
        }
    }
}

impl BoardLabel {
    /// A label with its swatch color.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>, color: Hsla) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color,
        }
    }
}

impl BoardPerson {
    /// A person, drawn as an avatar with their initials.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

impl BoardTask {
    /// A task with its id, its short key ("NW-214"), title and status.
    pub fn new(
        id: impl Into<SharedString>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        status: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            title: title.into(),
            status: status.into(),
            priority: TaskPriority::None,
            labels: Vec::new(),
            assignee: None,
            estimate: None,
            created: None,
            due: None,
            subtasks: None,
            change: None,
        }
    }

    /// How much it matters.
    pub fn priority(mut self, priority: TaskPriority) -> Self {
        self.priority = priority;
        self
    }

    /// Who has it, by person id.
    pub fn assignee(mut self, person: impl Into<SharedString>) -> Self {
        self.assignee = Some(person.into());
        self
    }

    /// Its size, such as "M".
    pub fn estimate(mut self, estimate: impl Into<SharedString>) -> Self {
        self.estimate = Some(estimate.into());
        self
    }

    /// When it was made, such as "Oct 2".
    pub fn created(mut self, created: impl Into<SharedString>) -> Self {
        self.created = Some(created.into());
        self
    }

    /// When it is due, such as "2d", and how pressing that is.
    pub fn due(mut self, due: impl Into<SharedString>, tone: DueTone) -> Self {
        self.due = Some((due.into(), tone));
        self
    }

    /// Subtasks done out of all of them.
    pub fn subtasks(mut self, done: u32, total: u32) -> Self {
        self.subtasks = Some((done.min(total), total));
        self
    }

    /// A linked change, such as "#412".
    pub fn change(mut self, change: impl Into<SharedString>) -> Self {
        self.change = Some(change.into());
        self
    }

    /// The task id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// The title; empty when it has none yet.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// The status id it sits in.
    pub fn status(&self) -> &SharedString {
        &self.status
    }

    /// Its priority.
    pub fn current_priority(&self) -> TaskPriority {
        self.priority
    }

    /// Who has it, if anyone.
    pub fn assigned(&self) -> Option<&SharedString> {
        self.assignee.as_ref()
    }
}

impl BoardFilter {
    /// How many choices are on.
    pub fn count(&self) -> usize {
        self.labels.len() + self.priorities.len() + self.people.len()
    }
}

impl TaskBoard {
    /// An empty board; `id` keeps its parts apart from another board's.
    pub fn new(id: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let sub = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            id: id.into(),
            path: Vec::new(),
            starred: false,
            prefix: "T".into(),
            statuses: Vec::new(),
            labels: Vec::new(),
            people: Vec::new(),
            tasks: Vec::new(),
            compact: false,
            filter: BoardFilter::default(),
            search,
            open: None,
            title_field: None,
            dragging: None,
            cards: HashMap::new(),
            layout: Vec::new(),
            focus: cx.focus_handle(),
            details_focus: cx.focus_handle(),
            width: Rc::new(Cell::new(0.)),
            _search: sub,
            _title: None,
        }
    }

    /// Where the board lives, outermost first; the last part is its name.
    pub fn path(mut self, path: &[&str]) -> Self {
        self.path = path
            .iter()
            .map(|p| SharedString::from(p.to_string()))
            .collect();
        self
    }

    /// Whether the board is starred.
    pub fn starred(mut self, starred: bool) -> Self {
        self.starred = starred;
        self
    }

    /// The key prefix for new tasks, such as "NW".
    pub fn prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// The columns, in order.
    pub fn statuses(mut self, statuses: Vec<BoardStatus>) -> Self {
        self.statuses = statuses;
        self
    }

    /// The people tasks can be given to.
    pub fn people(mut self, people: Vec<BoardPerson>) -> Self {
        self.people = people;
        self
    }

    /// The tasks, in column order.
    pub fn tasks(mut self, tasks: Vec<BoardTask>) -> Self {
        self.tasks = tasks;
        self
    }

    /// Fold every card to its title.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Replace the tasks.
    pub fn set_tasks(&mut self, tasks: Vec<BoardTask>, cx: &mut Context<Self>) {
        self.tasks = tasks;
        if let Some(open) = &self.open
            && !self.tasks.iter().any(|t| &t.id == open)
        {
            self.open = None;
        }
        cx.notify();
    }

    /// Show only tasks that pass this filter.
    pub fn set_filter(&mut self, filter: BoardFilter, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }

    /// Fold or unfold the cards.
    pub fn set_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        self.compact = compact;
        cx.notify();
    }

    /// The tasks as they stand.
    pub fn all_tasks(&self) -> &[BoardTask] {
        &self.tasks
    }

    /// The task open in the panel, if any.
    pub fn opened(&self) -> Option<&SharedString> {
        self.open.as_ref()
    }

    /// Whether the cards are folded.
    pub fn is_compact(&self) -> bool {
        self.compact
    }

    /// The filter in force.
    pub fn filter(&self) -> &BoardFilter {
        &self.filter
    }

    /// The tasks that pass the search and the filter.
    pub fn shown_count(&self, cx: &App) -> usize {
        let query = self.search.read(cx).value();
        self.tasks
            .iter()
            .filter(|t| shows(t, &query, &self.filter))
            .count()
    }

    /// Open a task in the panel, or close it with `None`.
    pub fn open_task(
        &mut self,
        id: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open = id.clone();
        self.title_field = None;
        self._title = None;
        if let Some(task) = id.and_then(|id| self.tasks.iter().find(|t| t.id == id)) {
            let title = task.title.clone();
            let field = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder("Untitled");
                state.set_value(title, window, cx);
                state
            });
            self._title = Some(cx.subscribe(&field, |this, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value: SharedString = field.read(cx).value();
                    if let Some(id) = this.open.clone() {
                        this.edit(&id, cx, |t| t.title = value.clone());
                    }
                }
            }));
            self.title_field = Some(field);
            // Enter the dialog itself. Tab then reaches its first control.
            self.details_focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn edit(
        &mut self,
        id: &SharedString,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut BoardTask),
    ) {
        if let Some(task) = self.tasks.iter_mut().find(|t| &t.id == id) {
            change(task);
            cx.emit(TaskBoardEvent::Edited(id.clone()));
            cx.notify();
        }
    }

    pub(super) fn move_task(
        &mut self,
        id: &SharedString,
        status: &SharedString,
        cx: &mut Context<Self>,
    ) {
        if move_to(&mut self.tasks, id, status) {
            cx.emit(TaskBoardEvent::Moved {
                task: id.clone(),
                status: status.clone(),
            });
        }
        self.dragging = None;
        cx.notify();
    }

    /// Move a task one column over, `step` columns along.
    pub(super) fn shift(&mut self, id: &SharedString, step: isize, cx: &mut Context<Self>) {
        let Some(task) = self.tasks.iter().find(|t| &t.id == id) else {
            return;
        };
        let Some(at) = self.statuses.iter().position(|s| s.id == task.status) else {
            return;
        };
        let to = at as isize + step;
        if to < 0 || to as usize >= self.statuses.len() {
            return;
        }
        let status = self.statuses[to as usize].id.clone();
        self.move_task(id, &status, cx);
    }

    pub(super) fn add_task(
        &mut self,
        status: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = next_key(&self.tasks, &self.prefix);
        let id: SharedString = format!("new-{key}").into();
        let at = self
            .tasks
            .iter()
            .rposition(|t| t.status == status)
            .map_or(self.tasks.len(), |i| i + 1);
        self.tasks.insert(
            at,
            BoardTask::new(id.clone(), key, "", status).created("Today"),
        );
        cx.emit(TaskBoardEvent::Added(id.clone()));
        self.open_task(Some(id), window, cx);
        if let Some(field) = &self.title_field {
            field.update(cx, |f, cx| f.focus(window, cx));
        }
    }

    pub(super) fn delete(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.tasks.retain(|t| &t.id != id);
        self.cards.remove(id);
        if self.open.as_ref() == Some(id) {
            self.open = None;
            self.title_field = None;
            self._title = None;
        }
        cx.emit(TaskBoardEvent::Deleted(id.clone()));
        cx.notify();
    }

    pub(super) fn status_name(&self, id: &SharedString) -> SharedString {
        self.statuses
            .iter()
            .find(|s| &s.id == id)
            .map_or_else(|| id.clone(), |s| s.name.clone())
    }

    /// The card's fill: opaque, so the shadow under it does not show through.
    pub(super) fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(hsla(0., 0., 1., 0.045))
        } else {
            theme.background
        }
    }

    pub(super) fn card_shadow(hover: f32, cx: &App) -> Vec<BoxShadow> {
        look::mix_shadows(
            &look::surface::resting(cx),
            &look::surface::resting_hover(cx),
            hover,
        )
    }
}
