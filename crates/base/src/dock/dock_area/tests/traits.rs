use super::*;

impl MeasuredPanel {
    pub(super) fn new(name: &'static str, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            name,
            focus_handle: cx.focus_handle(),
        })
    }
}

impl Panel for MeasuredPanel {
    fn panel_name(&self) -> &'static str {
        self.name
    }
}

impl EventEmitter<PanelEvent> for MeasuredPanel {}

impl Focusable for MeasuredPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MeasuredPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.name;
        div().size_full().debug_selector(move || name.into())
    }
}

impl Panel for SkinPlaceholder {
    fn panel_name(&self) -> &'static str {
        "SkinPlaceholder"
    }

    fn dump(&self, _: &App) -> PanelState {
        self.state.clone()
    }
}

impl EventEmitter<PanelEvent> for SkinPlaceholder {}

impl Focusable for SkinPlaceholder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SkinPlaceholder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl DockAreaRenderer for PlaceholderSkin {
    fn build_placeholder(
        &self,
        state: &PanelState,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<Arc<dyn PanelView>> {
        self.asked.borrow_mut().push(state.panel_name.clone());
        let state = state.clone();
        Some(Arc::new(cx.new(|cx| SkinPlaceholder {
            state,
            focus_handle: cx.focus_handle(),
        })))
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(BareTabGroup)
    }
}

impl DockAreaRenderer for RecordingSkin {
    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(RecordingTabGroup {
            drawn: self.tab_bars.clone(),
        })
    }
}

impl TabGroupRenderer for RecordingTabGroup {
    fn render_tab_bar(&self, group: &TabGroupContext, _: &mut Window, _: &mut App) -> AnyElement {
        self.drawn.borrow_mut().push(group.node());
        Empty.into_any_element()
    }
}
