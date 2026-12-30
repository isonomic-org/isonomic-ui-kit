use super::*;

impl ModelPicker {
    /// Run with the id of a newly chosen model.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Run with the id of a setting and what changed about it.
    pub fn on_setting_change(
        mut self,
        handler: impl Fn(&SharedString, SettingChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_setting_change = Some(Rc::new(handler));
        self
    }
}

impl Menu {
    pub(super) fn search_focused(&self, window: &Window, cx: &App) -> bool {
        self.search
            .as_ref()
            .is_some_and(|search| search.focus_handle(cx).is_focused(window))
    }

    pub(super) fn key_down(
        self: &Rc<Self>,
        popover: &mut PopoverState,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<PopoverState>,
    ) {
        // Keys pressed on a switch or a level belong to that control; in the
        // search only Up and Down move the list, the rest is typing.
        let in_search = self.search_focused(window, cx);
        if !(self.focus.is_focused(window) || in_search) || event.keystroke.modifiers.modified() {
            return;
        }
        let visible = self.steps(cx);
        let at = self
            .active
            .or(self.chosen)
            .filter(|ix| visible.contains(ix));
        match event.keystroke.key.as_str() {
            "enter" | "space" if !in_search && at.is_some() && at == self.more_at() => {
                self.open_more(popover, window, cx);
            }
            "enter" | "space" if !in_search => {
                if let Some(model) = at.and_then(|ix| self.models.get(ix)) {
                    (self.pick)(&model.id, window, cx);
                }
                popover.dismiss(window, cx);
            }
            "home" | "end" if in_search => return,
            key => match list::step_visible(at, &visible, key) {
                Some(next) => self.state.update(cx, |state, cx| {
                    state.active = Some(next);
                    state.reveal.set(true);
                    cx.notify();
                }),
                None => return,
            },
        }
        cx.stop_propagation();
    }
}
