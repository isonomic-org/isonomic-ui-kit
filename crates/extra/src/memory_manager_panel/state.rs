use super::*;

impl MemoryItem {
    /// Create an item in use.
    pub fn new(
        id: impl Into<SharedString>,
        text: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            source: source.into(),
            updated: SharedString::default(),
            paused: false,
            scope: SharedString::default(),
            pinned: false,
            fresh: false,
        }
    }

    /// Pin it.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Mark it as added during this session.
    pub fn fresh(mut self, fresh: bool) -> Self {
        self.fresh = fresh;
        self
    }

    /// Say when it last changed.
    pub fn updated(mut self, when: impl Into<SharedString>) -> Self {
        self.updated = when.into();
        self
    }

    /// Pause it.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// Say who or what it applies to.
    pub fn scope(mut self, scope: impl Into<SharedString>) -> Self {
        self.scope = scope.into();
        self
    }
}

impl EventEmitter<MemoryEvent> for MemoryManagerPanel {}

impl MemoryManagerPanel {
    /// Create a panel for these items.
    pub fn new(items: Vec<MemoryItem>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let search_events = cx.subscribe(&search, |this, state, event: &InputEvent, cx| {
            match event {
                InputEvent::Change => cx.notify(),
                // An empty search folds back into its icon when left.
                InputEvent::Blur if state.read(cx).value().is_empty() => {
                    this.search_open = false;
                    cx.notify();
                }
                _ => {}
            }
        });
        Self {
            items,
            search,
            editing: None,
            removed: None,
            scope: None,
            edit_scope: None,
            confirm_forget: false,
            in_use: true,
            show_in_use: true,
            show_add: true,
            bare: false,
            show_toolbar: true,
            search_open: false,
            show_footer: true,
            adding: None,
            add_focus: cx.focus_handle().tab_stop(true),
            focus: cx.focus_handle(),
            _search_events: search_events,
            _edit_events: None,
            _undo_timer: None,
            edit_focus: None,
            _edit_blur: None,
            action_focus: HashMap::new(),
            drawn: Vec::new(),
            row_heights: Rc::default(),
            cascade: None,
            list_scroll: ScrollHandle::new(),
            revealed: None,
        }
    }

    /// Dismiss a refused removal before refreshing the list with [`Self::set_items`].
    /// Only the pending ID matches. This leaves the items and editor intact
    /// and does not emit [`MemoryEvent::Undo`].
    pub fn dismiss_removal(&mut self, id: &str, cx: &mut Context<Self>) {
        if self
            .removed
            .as_ref()
            .is_some_and(|item| item.id.as_ref() == id)
        {
            self.removed = None;
            self._undo_timer = None;
            cx.notify();
        }
    }

    /// Show these items.
    pub fn set_items(&mut self, items: Vec<MemoryItem>, cx: &mut Context<Self>) {
        self.items = items;
        cx.notify();
    }

    /// Say whether the assistant reads any of this. It does until told not
    /// to.
    pub fn set_in_use(&mut self, in_use: bool, cx: &mut Context<Self>) {
        self.in_use = in_use;
        cx.notify();
    }

    /// Show or hide the "Use memory" switch. Shown by default. Hide it when
    /// the owner has no way to turn memory off; when shown, each flip sends
    /// [`MemoryEvent::Used`].
    pub fn in_use_switch(mut self, shown: bool) -> Self {
        self.show_in_use = shown;
        self
    }

    /// Show or hide the "Use memory" switch after the panel is made.
    pub fn set_in_use_switch(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_in_use = shown;
        cx.notify();
    }

    /// Show or hide the "New memory" row. Shown by default. Hide it when the
    /// owner keeps nothing typed in; when shown, each memory typed sends
    /// [`MemoryEvent::Added`].
    pub fn add_row(mut self, shown: bool) -> Self {
        self.show_add = shown;
        self
    }

    /// Show or hide the "New memory" row after the panel is made.
    pub fn set_add_row(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_add = shown;
        if !shown {
            self.adding = None;
        }
        cx.notify();
    }

    /// Draw the panel bare: no title of its own, no card around it, full
    /// width, the list filling the height it is given. For a page that
    /// already has its own head with the title, count and actions.
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }

    /// Draw the panel bare, or as a card, after it is made.
    pub fn set_bare(&mut self, bare: bool, cx: &mut Context<Self>) {
        self.bare = bare;
        cx.notify();
    }

    /// Show or hide the panel's own search field and scope tabs. Shown by
    /// default. A page with its own search and tabs hides them and drives
    /// the list with [`Self::set_query`] and [`Self::set_scope`].
    pub fn toolbar(mut self, shown: bool) -> Self {
        self.show_toolbar = shown;
        self
    }

    /// Show or hide the search field and scope tabs after the panel is made.
    pub fn set_toolbar(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_toolbar = shown;
        cx.notify();
    }

    /// Show or hide the footer line under the list. Shown by default. Undo
    /// still shows there for a few seconds after something is forgotten.
    pub fn footer(mut self, shown: bool) -> Self {
        self.show_footer = shown;
        self
    }

    /// Show or hide the footer line after the panel is made.
    pub fn set_footer(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.show_footer = shown;
        cx.notify();
    }

    /// Narrow the list to items matching this text, as the panel's own
    /// search field does.
    pub fn set_query(
        &mut self,
        query: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = query.into();
        self.search
            .update(cx, |search, cx| search.set_value(query, window, cx));
        cx.notify();
    }

    /// Open the field for a new memory, as the "New memory" row does, for a
    /// page whose own button ("Remember") adds one. Works with the row
    /// hidden too.
    pub fn open_new_memory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.adding.is_none() {
            self.start_adding(window, cx);
        }
    }

    /// Turn memory on or off, as the switch does, and say so.
    pub(super) fn turn_in_use(&mut self, on: bool, cx: &mut Context<Self>) {
        self.in_use = on;
        cx.emit(MemoryEvent::Used(on));
        cx.notify();
    }

    /// Open a field for a new memory. Enter adds it and leaves the field
    /// open for the next one; Escape closes it.
    pub(super) fn start_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field =
            cx.new(|cx| InputState::new(window, cx).placeholder("Something worth remembering"));
        let events = cx.subscribe_in(&field, window, |this, field, event, window, cx| {
            if !matches!(event, InputEvent::PressEnter { .. }) {
                return;
            }
            let text = field.read(cx).value().trim().to_string();
            if text.is_empty() {
                return;
            }
            field.update(cx, |field, cx| field.set_value("", window, cx));
            cx.emit(MemoryEvent::Added {
                text: text.into(),
                scope: this.scope.clone(),
            });
        });
        field.focus_handle(cx).focus(window, cx);
        self.adding = Some((field, events));
        cx.notify();
    }

    pub(super) fn start_edit(
        &mut self,
        id: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.items.iter().find(|i| &i.id == id) else {
            return;
        };
        let text = item.text.clone();
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .submit_on_enter(true);
            field.set_value(text, window, cx);
            field
        });
        field.focus_handle(cx).focus(window, cx);
        // Enter saves; Shift with Enter is a new line inside the field.
        self._edit_events = Some(cx.subscribe(&field, |this, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { shift, secondary } = event
                && edit_key_with_shift("enter", *shift, *secondary) == Some(EditKey::Save)
            {
                this.save_edit(cx);
            }
        }));
        self.edit_scope = Some(item.scope.clone()).filter(|scope| !scope.is_empty());
        self.editing = Some((id.clone(), field));
        // Leaving the edit box, by keyboard or by pointer, cancels the edit.
        let row = cx.focus_handle();
        self._edit_blur = Some(cx.on_focus_out(&row, window, |this, _, _, cx| {
            this.cancel_edit(cx);
        }));
        self.edit_focus = Some(row);
        cx.notify();
    }

    pub(super) fn save_edit(&mut self, cx: &mut Context<Self>) {
        self._edit_events = None;
        self._edit_blur = None;
        self.edit_focus = None;
        if let Some((id, field)) = self.editing.take() {
            let text = field.read(cx).value();
            let text = text.trim().to_string();
            let before = self.items.iter().find(|i| i.id == id);
            let scope = self.edit_scope.take();
            if let (Some(scope), Some(before)) = (scope, before)
                && scope != before.scope
            {
                cx.emit(MemoryEvent::Rescoped {
                    id: id.clone(),
                    scope,
                });
            }
            if !text.is_empty() {
                cx.emit(MemoryEvent::Edited {
                    id,
                    text: text.into(),
                });
            }
        }
        cx.notify();
    }

    pub(super) fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        if self.editing.is_none() {
            return;
        }
        self._edit_events = None;
        self._edit_blur = None;
        self.edit_focus = None;
        self.editing = None;
        self.edit_scope = None;
        cx.notify();
    }

    /// Show only the items in this scope, or every item.
    pub fn set_scope(&mut self, scope: Option<SharedString>, cx: &mut Context<Self>) {
        self.scope = scope;
        self.confirm_forget = false;
        cx.notify();
    }

    pub(super) fn forget_scope(&mut self, cx: &mut Context<Self>) {
        let Some(scope) = self.scope.clone() else {
            return;
        };
        if !self.confirm_forget {
            self.confirm_forget = true;
            cx.notify();
            return;
        }
        let ids = self
            .items
            .iter()
            .filter(|i| i.scope == scope)
            .map(|i| i.id.clone())
            .collect();
        self.confirm_forget = false;
        self.scope = None;
        cx.emit(MemoryEvent::ForgotScope { scope, ids });
        cx.notify();
    }

    pub(super) fn remove(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.removed = self.items.iter().find(|i| &i.id == id).cloned();
        cx.emit(MemoryEvent::Removed(id.clone()));
        // Undo stays for a few seconds, then the footer settles.
        self._undo_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO_WINDOW).await;
            this.update(cx, |this, cx| {
                this.removed = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }
}

impl MemoryManagerPanel {
    /// Where the focus goes when the new-memory field closes: back to the
    /// New memory row, or to the panel while that row is hidden.
    pub(super) fn focus_after_adding(&self) -> &FocusHandle {
        if self.show_add {
            &self.add_focus
        } else {
            &self.focus
        }
    }
}
