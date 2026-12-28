use super::*;

impl isonomic_ui_base::dock::Panel for Probe {
    fn panel_name(&self) -> &'static str {
        "Probe"
    }
}

impl Panel for Probe {}

impl TabGroupRenderer for Recorder {
    fn render_tab_bar(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> AnyElement {
        let mut log = self.log.borrow_mut();
        for ix in 0..group.panels().len() {
            log.draggable.push(tab_drag(group, ix, cx).is_some());
        }
        Empty.into_any_element()
    }
}

impl DockAreaRenderer for Recorder {
    fn frame(&self, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div().id("recorder").size_full()
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(Recorder {
            log: self.log.clone(),
        })
    }
}

impl isonomic_ui_base::dock::Panel for ToolbarZoomProbe {
    fn panel_name(&self) -> &'static str {
        "ToolbarZoomProbe"
    }
}

impl Panel for ToolbarZoomProbe {
    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        Some(PanelControl::Toolbar)
    }
}

impl isonomic_ui_base::dock::Panel for NoControlProbe {
    fn panel_name(&self) -> &'static str {
        "NoControlProbe"
    }
}

impl Panel for NoControlProbe {
    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl isonomic_ui_base::dock::Panel for UnzoomableProbe {
    fn panel_name(&self) -> &'static str {
        "UnzoomableProbe"
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for UnzoomableProbe {
    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        Some(PanelControl::Toolbar)
    }
}

impl isonomic_ui_base::dock::Panel for TabProbe {
    fn panel_name(&self) -> &'static str {
        "TabProbe"
    }

    fn closable(&self, _: &App) -> bool {
        self.closable
    }

    fn set_active(&mut self, active: bool, _: &mut Window, _: &mut Context<Self>) {
        if active {
            self.activated.set(true);
        }
    }
}

impl Panel for TabProbe {}
