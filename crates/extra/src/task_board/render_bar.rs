use super::*;

impl BoardTask {
    /// The labels it carries, by label id.
    pub fn labels(mut self, labels: &[&str]) -> Self {
        self.labels = labels
            .iter()
            .map(|l| SharedString::from(l.to_string()))
            .collect();
        self
    }

    /// The short key.
    pub fn key(&self) -> &SharedString {
        &self.key
    }

    /// Its label ids.
    pub fn label_ids(&self) -> &[SharedString] {
        &self.labels
    }
}

impl Render for DraggedTask {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w(px(256.))
            .px(px(14.))
            .py(px(10.))
            .gap(px(2.))
            .rounded(corner::container(cx))
            .bg(self.fill)
            .shadow(self.shadow.clone())
            .text_body()
            .text_color(self.ink)
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .opacity(0.6)
                    .child(self.key.clone()),
            )
    }
}

impl EventEmitter<TaskBoardEvent> for TaskBoard {}

impl Focusable for TaskBoard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TaskBoard {
    /// The labels tasks can carry.
    pub fn labels(mut self, labels: Vec<BoardLabel>) -> Self {
        self.labels = labels;
        self
    }

    pub(super) fn card_focus(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.cards
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    pub(super) fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("tb-{}-{part}", self.id).into())
    }

    pub(super) fn render_bar(&self, shown: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let path = visible_path(&self.path, self.width.get());
        let last = path.len().saturating_sub(1);
        let entity = cx.entity().downgrade();
        let labels = self.labels.clone();
        let people = self.people.clone();
        let count = self.filter.count();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let mut crumbs = h_flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .gap(px(6.))
            .text_size(px(10.5))
            .line_height(px(16.));
        for (ix, part) in path.iter().enumerate() {
            if ix > 0 {
                crumbs = crumbs.child(
                    div()
                        .flex_none()
                        .text_color(look::ink::faint(cx))
                        .child("/"),
                );
            }
            crumbs = crumbs.child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(ix == last, |d| {
                        d.min_w(px(48.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                    })
                    .when(ix != last, |d| {
                        d.min_w(px(36.)).text_color(look::ink::muted(cx))
                    })
                    .child(part.clone()),
            );
        }
        h_flex()
            .h(px(40.))
            .flex_none()
            .px(px(12.))
            .gap(px(8.))
            .child(
                crumbs.child(
                    Button::new(self.key("star"))
                        .ghost()
                        .small()
                        .icon(Icon::new(if self.starred {
                            AssetIcon::StarFilled
                        } else {
                            AssetIcon::Star
                        }))
                        .when(self.starred, |b| b.text_color(theme.warning))
                        .toggled(self.starred)
                        .accessibility_label(if self.starred {
                            "Starred"
                        } else {
                            "Star board"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.starred = !this.starred;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div()
                    .id(self.key("count"))
                    .when(narrow, |d| d.hidden())
                    .role(Role::Status)
                    .aria_label(format!("{shown} tasks shown"))
                    .flex_none()
                    .text_size(px(9.5))
                    .line_height(px(20.))
                    .text_color(look::ink::faint(cx))
                    .child(format!("{shown} task{}", if shown == 1 { "" } else { "s" })),
            )
            .child(
                div()
                    .w(px(if narrow { 110. } else { 128. }))
                    .flex_shrink_1()
                    .min_w(px(96.))
                    .child(
                        Input::new(&self.search)
                            .xsmall()
                            .text_eyebrow()
                            .font_weight(FontWeight::NORMAL)
                            .prefix(
                                Icon::new(AssetIcon::Search)
                                    .size(px(12.))
                                    .text_color(look::ink::icon(cx)),
                            )
                            .cleanable(true),
                    ),
            )
            .child(
                Button::new(self.key("filter"))
                    .ghost()
                    .small()
                    .icon(Icon::new(AssetIcon::Filter))
                    .when(!narrow, |b| {
                        b.label(if count > 0 {
                            format!("Filter · {count}")
                        } else {
                            "Filter".into()
                        })
                    })
                    .accessibility_label(if count > 0 {
                        format!("Filter, {count} on")
                    } else {
                        "Filter".into()
                    })
                    .dropdown_menu(move |mut menu, _, cx| {
                        let Some(board) = entity.upgrade() else {
                            return menu;
                        };
                        let filter = board.read(cx).filter.clone();
                        menu = menu.label("Labels");
                        for label in &labels {
                            let id = label.id.clone();
                            let board = board.downgrade();
                            menu = menu.item(
                                PopupMenuItem::new(label.name.clone())
                                    .checked(filter.labels.contains(&label.id))
                                    .on_click(move |_, _, cx| {
                                        _ = board.update(cx, |this, cx| {
                                            if !this.filter.labels.remove(&id) {
                                                this.filter.labels.insert(id.clone());
                                            }
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu = menu.separator().label("Priority");
                        for priority in TaskPriority::ALL {
                            let board = board.downgrade();
                            menu = menu.item(
                                PopupMenuItem::new(priority.word())
                                    .checked(filter.priorities.contains(&priority))
                                    .on_click(move |_, _, cx| {
                                        _ = board.update(cx, |this, cx| {
                                            if !this.filter.priorities.remove(&priority) {
                                                this.filter.priorities.insert(priority);
                                            }
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu = menu.separator().label("Assignee");
                        for person in &people {
                            let id = person.id.clone();
                            let board = board.downgrade();
                            menu = menu.item(
                                PopupMenuItem::new(person.name.clone())
                                    .checked(filter.people.contains(&person.id))
                                    .on_click(move |_, _, cx| {
                                        _ = board.update(cx, |this, cx| {
                                            if !this.filter.people.remove(&id) {
                                                this.filter.people.insert(id.clone());
                                            }
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        if filter.count() > 0 {
                            let board = board.downgrade();
                            menu = menu.separator().item(
                                PopupMenuItem::new("Clear filters").on_click(move |_, _, cx| {
                                    _ = board.update(cx, |this, cx| {
                                        this.filter = BoardFilter::default();
                                        cx.notify();
                                    });
                                }),
                            );
                        }
                        menu
                    }),
            )
            .child(
                Button::new(self.key("compact"))
                    .ghost()
                    .small()
                    .icon(Icon::new(AssetIcon::RowCollapse))
                    .when(!narrow, |b| b.label("Compact"))
                    .accessibility_label("Compact")
                    .toggled(self.compact)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.compact = !this.compact;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    pub(super) fn render_priority(&self, priority: TaskPriority, cx: &App) -> AnyElement {
        let theme = cx.theme();
        if priority == TaskPriority::Urgent {
            return Icon::new(AssetIcon::WarningSquareFilled)
                .size(px(11.))
                .text_color(theme.danger)
                .into_any_element();
        }
        let on = match priority {
            // Bright signal hues: amber, red and a light blue.
            TaskPriority::High => theme.red,
            TaskPriority::Medium => theme.yellow,
            _ => theme.blue.opacity(0.6),
        };
        let lit = priority.bars();
        h_flex()
            .size(px(11.))
            .items_end()
            .justify_center()
            .gap(px(1.))
            .pb(px(1.))
            .children((0..3).map(|i| {
                div()
                    .w(px(2.))
                    .h(px(3. + 2.5 * i as f32))
                    .rounded(corner::hair(cx))
                    .bg(if i < lit { on } else { look::ink::hairline(cx) })
            }))
            .into_any_element()
    }
}
