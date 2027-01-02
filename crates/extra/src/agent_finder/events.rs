use super::*;

impl EventEmitter<FinderEvent> for AgentFinder {}

impl Focusable for AgentFinder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AgentFinder {
    /// Give the focus back to the items after a press on the toolbar, so
    /// their keys keep working. The keyboard keeps its place on the button.
    pub(super) fn refocus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !window.last_input_was_keyboard() {
            self.focus.focus(window, cx);
        }
    }

    pub(super) fn view_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = match event.keystroke.key.as_str() {
            "left" | "right" | "up" | "down" => match self.view {
                FinderView::Icons => FinderView::List,
                FinderView::List => FinderView::Icons,
            },
            "home" => FinderView::Icons,
            "end" => FinderView::List,
            _ => return,
        };
        self.set_view(next, cx);
        cx.stop_propagation();
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Keys typed into the search field, or on a button, are not ours.
        if !self.focus.is_focused(window) {
            return;
        }
        let key = event.keystroke.key.as_str();
        let command = event.keystroke.modifiers.platform || event.keystroke.modifiers.control;
        if self.quick_look.is_some() && key == "escape" {
            self.quick_look = None;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        match key {
            "[" if command => self.go_back(cx),
            "]" if command => self.go_forward(cx),
            "up" if command => self.go_up(cx),
            "backspace" => self.go_up(cx),
            "space" => self.toggle_quick_look(cx),
            "enter" => {
                if let Some(item) = self.selected.clone() {
                    self.clear_search(window, cx);
                    self.open(&item, cx);
                }
            }
            "left" | "right" if self.view == FinderView::List && self.query.is_empty() => {
                let rows = self.rows();
                let at = rows
                    .iter()
                    .position(|row| Some(&row.item) == self.selected.as_ref());
                let Some(row) = at.map(|ix| rows[ix].clone()) else {
                    self.select(rows.first().map(|row| row.item.clone()), cx);
                    cx.stop_propagation();
                    return;
                };
                match (&row.item, key) {
                    (FinderItem::Agent(id), "right") => {
                        self.open_rows.insert(id.clone());
                    }
                    (FinderItem::Agent(id), "left") if self.open_rows.contains(id) => {
                        self.open_rows.remove(id);
                    }
                    (_, "left") => {
                        if let Some(parent) = row.parent {
                            self.select(Some(FinderItem::Agent(parent)), cx);
                        }
                    }
                    _ => {}
                }
                cx.notify();
            }
            "left" | "right" | "up" | "down" | "home" | "end" => {
                let items = self.items();
                let view = if self.query.is_empty() {
                    self.view
                } else {
                    FinderView::Icons
                };
                let columns = match view {
                    FinderView::Icons => FinderGrid::new(self.width.get()).columns,
                    FinderView::List => 1,
                };
                let key = match (view, key) {
                    (FinderView::List, "left" | "right") => return,
                    (_, key) => key,
                };
                let at = items
                    .iter()
                    .position(|item| Some(item) == self.selected.as_ref());
                if let Some(next) = grid_step(at, items.len(), columns, key) {
                    self.select(Some(items[next].clone()), cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl AgentFinder {
    pub(super) fn item_click(
        &self,
        item: FinderItem,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let this = cx.entity().downgrade();
        let focus = self.focus.clone();
        move |event, window, cx| {
            // Only clicks on empty space should reach the pane's deselect handler.
            cx.stop_propagation();
            focus.focus(window, cx);
            let item = item.clone();
            let twice = event.click_count() >= 2;
            _ = this.update(cx, |this, cx| {
                this.select(Some(item.clone()), cx);
                if twice {
                    this.clear_search(window, cx);
                    this.open(&item, cx);
                }
            });
        }
    }
}
