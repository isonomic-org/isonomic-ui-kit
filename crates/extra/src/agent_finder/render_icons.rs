use super::*;

impl AgentFinder {
    /// Start in this view.
    pub fn view(mut self, view: FinderView) -> Self {
        self.view = view;
        self
    }
}

impl AgentFinder {
    pub(super) fn render_icons(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let on = theme.info;
        let on_ink = theme.info_foreground;
        let is_focused = self.focus.is_focused(window);
        let (agents, files) = self.found().unwrap_or_else(|| {
            let (agents, files) = self.here();
            (agents.iter().collect(), files.iter().collect())
        });
        let empty = agents.is_empty() && files.is_empty();
        let folder_key: SharedString = self.path.last().cloned().unwrap_or_else(|| "top".into());

        let grid = FinderGrid::new(self.width.get());
        let mut cells: Vec<AnyElement> = Vec::new();
        let entries: Vec<(FinderItem, SharedString, String)> = agents
            .iter()
            .map(|agent| {
                (
                    FinderItem::Agent(agent.id.clone()),
                    agent.name.clone(),
                    agent_name(agent),
                )
            })
            .chain(files.iter().map(|file| {
                (
                    FinderItem::File(file.id.clone()),
                    file.name.clone(),
                    file_name(file),
                )
            }))
            .collect();
        for (ix, (item, name, label)) in entries.into_iter().enumerate() {
            let key = match &item {
                FinderItem::Agent(id) | FinderItem::File(id) => id.clone(),
            };
            let selected = self.selected.as_ref() == Some(&item);
            let press = press_state(
                ElementId::Name(format!("finder-held-{key}").into()),
                window,
                cx,
            );
            let pressed = *press.read(cx);
            let entered = Presence::new(
                ElementId::Name(format!("finder-pop-{folder_key}-{key}").into()),
                true,
            )
            .transition(over(300, ease_out()).delay(Duration::from_millis(24 * ix.min(20) as u64)))
            .sample(window, cx)
            .progress;
            let (art, status, failed): (AnyElement, FinderStatus, bool) = match &item {
                FinderItem::Agent(id) => {
                    // The list is built from `self.agents` in this same render.
                    let agent = find(&self.agents, id).expect("listed agent exists");
                    let running = agent.status == FinderStatus::Running;
                    (
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_full()
                            .child(folder_art(64., Some(&agent.name), cx))
                            .when(running, |this| {
                                this.child(div().absolute().bottom(px(3.)).left(px(12.)).child(
                                    progress_bar(
                                        ElementId::Name(format!("finder-bar-{key}").into()),
                                        agent.progress,
                                        52.,
                                        cx,
                                    ),
                                ))
                            })
                            .into_any_element(),
                        agent.status,
                        false,
                    )
                }
                FinderItem::File(id) => {
                    // The list is built from `self.agents` in this same render.
                    let (file, _) = find_file(&self.agents, id).expect("listed file exists");
                    (
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_full()
                            .child(document_art(file, 64., cx))
                            .into_any_element(),
                        FinderStatus::Idle,
                        file.failed,
                    )
                }
            };
            cells.push(
                v_flex()
                    .id(ElementId::Name(format!("finder-icon-{key}").into()))
                    .test_support()
                    .role(Role::ListBoxOption)
                    .aria_label(label)
                    .aria_selected(selected)
                    .w(px(grid.cell))
                    .items_center()
                    .gap(px(4.))
                    .pt(px(4.))
                    .px(px(2.))
                    .pb(px(6.))
                    .rounded(corner::lg(cx))
                    .opacity(entered)
                    .group("finder-icon")
                    .pressable(true)
                    .track_press(press.clone())
                    .on_click(self.item_click(item.clone(), cx))
                    .child(
                        div()
                            .id(ElementId::Name(format!("finder-art-{key}").into()))
                            .size(px(76.))
                            .rounded(corner::lg(cx))
                            .when(selected, |this| this.bg(look::ink::wash_strong(cx)))
                            // The kit's pointer and press tints, over the
                            // selected fill when it has one.
                            .map(|this| {
                                let (lit, held) = isonomic_ui::component::press_fills(
                                    if selected {
                                        look::ink::wash_strong(cx)
                                    } else {
                                        cx.theme().transparent
                                    },
                                    cx,
                                );
                                let lit = if pressed { held } else { lit };
                                this.when(pressed, |this| this.bg(held))
                                    .group_hover("finder-icon", move |this| this.bg(lit))
                            })
                            .when(selected && is_focused, |this| {
                                this.border_2().border_color(theme.ring)
                            })
                            .child(art),
                    )
                    .child(
                        h_flex()
                            .max_w_full()
                            .py(px(1.))
                            .px(px(5.))
                            .rounded(corner::sm(cx))
                            .text_size(px(12.))
                            .line_height(px(15.))
                            .text_color(if failed { theme.danger } else { ink })
                            .when(selected, |this| this.bg(on).text_color(on_ink))
                            .children(
                                tag(status, selected.then_some(on_ink), cx)
                                    .map(|dot| div().mr(px(4.)).child(dot)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .px(px(1.5))
                                    .text_center()
                                    .line_clamp(2)
                                    .child(name),
                            ),
                    )
                    .into_any_element(),
            );
        }
        div()
            .relative()
            .size_full()
            .child(
                h_flex()
                    .id("finder-icons")
                    .role(Role::ListBox)
                    .track_focus(&self.focus)
                    .aria_label(self.heading())
                    .flex_wrap()
                    .items_start()
                    .content_start()
                    .pt(px(grid.top))
                    .px(px(grid.inset))
                    .gap_y(px(11.))
                    .children(cells.into_iter().map(|cell| {
                        h_flex()
                            .w(relative(1. / grid.columns as f32))
                            .justify_center()
                            .child(cell)
                    }))
                    .when(empty, |this| {
                        this.child(
                            div()
                                .w_full()
                                .pt(px(40.))
                                .text_center()
                                .text_color(theme.muted_foreground)
                                .child(if self.query.is_empty() {
                                    "Nothing in this folder"
                                } else {
                                    "Nothing found in this run"
                                }),
                        )
                    }),
            )
            .into_any_element()
    }
}
