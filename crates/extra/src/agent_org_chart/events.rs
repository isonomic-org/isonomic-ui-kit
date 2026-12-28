use super::*;

impl EventEmitter<OrgEvent> for AgentOrgChart {}

impl Focusable for AgentOrgChart {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AgentOrgChart {
    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.nodes.is_empty() {
            return;
        }
        let order = reading_order(&self.nodes);
        let lay = layout(&self.nodes, self.list);
        let here = self.cursor;
        // Cards on the same level, left to right.
        let level = |ix: usize| {
            let depth = order
                .iter()
                .find(|(seen, _)| *seen == ix)
                .map_or(0, |(_, depth)| *depth);
            let mut row: Vec<usize> = order
                .iter()
                .filter(|(_, d)| *d == depth)
                .map(|(ix, _)| *ix)
                .collect();
            row.sort_by(|a, b| lay.at[*a].0.total_cmp(&lay.at[*b].0));
            row
        };
        let up = parent_of(&self.nodes, here);
        let down = children_of(&self.nodes, Some(here)).first().copied();
        let sideways = |step: isize| {
            let row = level(here);
            let pos = row.iter().position(|ix| *ix == here)? as isize + step;
            row.get(usize::try_from(pos).ok()?).copied()
        };
        let (back, forth, left, right) = if self.list {
            let pos = order.iter().position(|(ix, _)| *ix == here).unwrap_or(0);
            (
                pos.checked_sub(1).map(|p| order[p].0),
                order.get(pos + 1).map(|(ix, _)| *ix),
                up,
                down,
            )
        } else {
            (up, down, sideways(-1), sideways(1))
        };
        let target = match event.keystroke.key.as_str() {
            "escape" if self.open.is_some() => {
                self.open = None;
                cx.emit(OrgEvent::Open(None));
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "up" => back,
            "down" => forth,
            "left" => left,
            "right" => right,
            "home" => order.first().map(|(ix, _)| *ix),
            "end" => order.last().map(|(ix, _)| *ix),
            "enter" | "space" => {
                self.toggle(here, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        if let Some(target) = target {
            self.cursor = target;
            if self.open.is_some() {
                self.open = None;
                cx.emit(OrgEvent::Open(None));
            }
        }
        cx.notify();
        cx.stop_propagation();
    }
}
