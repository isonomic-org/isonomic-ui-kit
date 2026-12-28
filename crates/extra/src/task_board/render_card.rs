use super::*;

impl TaskBoard {
    pub(super) fn render_card(
        &mut self,
        task: &BoardTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let handle = self.card_focus(&task.id, cx);
        let focused = handle.is_focused(window);
        let id = task.id.clone();
        let card_key = self.key(format!("card-{id}"));
        let (hover, on_hover) = look::tracked_hover(card_key.clone(), true, window, cx);
        let status = self.status_name(&task.status);
        let status_icon = self
            .statuses
            .iter()
            .find(|s| s.id == task.status)
            .map(|s| s.icon);
        let dragged = DraggedTask {
            id: id.clone(),
            title: if task.title.is_empty() {
                "Untitled".into()
            } else {
                task.title.clone()
            },
            key: task.key.clone(),
            fill: Self::card_fill(cx),
            ink: look::ink::strong(cx),
            shadow: look::surface::floating(cx),
        };
        let entity = cx.entity().downgrade();
        let drop_entity = entity.clone();
        let drop_status = task.status.clone();
        let tags: Vec<&BoardLabel> = task
            .labels
            .iter()
            .filter_map(|l| self.labels.iter().find(|x| &x.id == l))
            .collect();
        let person = task
            .assignee
            .as_ref()
            .and_then(|p| self.people.iter().find(|x| &x.id == p));
        let faint = look::ink::faint(cx);
        let muted = look::ink::muted(cx);

        let title_row = h_flex()
            .items_start()
            .gap(px(6.))
            .child(
                div()
                    .pt(px(2.))
                    .flex_none()
                    .child(self.render_priority(task.priority, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(10.5))
                    .line_height(px(14.))
                    .line_clamp(2)
                    .map(|d| {
                        if task.title.is_empty() {
                            d.text_color(faint).child("Untitled")
                        } else {
                            d.font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(task.title.clone())
                        }
                    }),
            );
        let text = (!self.compact).then(|| {
            v_flex()
                .pl(px(17.))
                .text_size(px(9.))
                .line_height(px(13.))
                .text_color(muted)
                .child(div().truncate().child(meta_line(task)))
                .child(if tags.is_empty() {
                    h_flex().text_color(faint).child("No labels")
                } else {
                    h_flex()
                        .gap(px(8.))
                        .min_w_0()
                        .overflow_hidden()
                        .children(tags.iter().map(|t| {
                            h_flex()
                                .flex_none()
                                .gap(px(4.))
                                .child(div().size(px(6.)).rounded_full_style(cx).bg(t.color))
                                .child(t.name.clone())
                        }))
                })
        });
        let due = task.due.as_ref().map(|(text, tone)| {
            let (ink, fill) = match tone {
                DueTone::Soon => (theme.warning, Some(theme.warning.opacity(0.14))),
                DueTone::Late => (theme.danger, Some(theme.danger.opacity(0.14))),
                DueTone::Later => (faint, None),
            };
            h_flex()
                .h(px(15.))
                .gap(px(3.))
                .text_size(px(9.5))
                .text_color(ink)
                .when_some(fill, |d, fill| {
                    d.px(px(4.))
                        .rounded(corner::sm(cx))
                        .bg(fill)
                        .font_weight(FontWeight::MEDIUM)
                })
                .child(Icon::new(AssetIcon::Time).size(px(10.)).text_color(ink))
                .child(text.clone())
        });
        let foot = h_flex()
            .h(px(16.))
            .mt(px(2.))
            .pl(px(2.))
            .gap(px(6.))
            .text_size(px(9.5))
            .line_height(px(16.))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(5.))
                    .text_color(look::ink::subtle(cx))
                    .children(
                        status_icon.map(|icon| Icon::new(icon).size(px(10.)).text_color(muted)),
                    )
                    .child(div().min_w_0().truncate().child(status.clone())),
            )
            .children(due)
            .children(task.subtasks.map(|(done, total)| {
                h_flex()
                    .gap(px(3.))
                    .text_size(px(9.5))
                    .text_color(faint)
                    .child(
                        ProgressCircle::new(self.key(format!("sub-{id}")))
                            .with_size(px(10.))
                            .color(muted)
                            .value(if total == 0 {
                                0.
                            } else {
                                done as f32 / total as f32 * 100.
                            }),
                    )
                    .child(format!("{done}/{total}"))
            }))
            .children(task.change.clone().map(|change| {
                h_flex()
                    .gap(px(3.))
                    .text_size(px(9.5))
                    .text_color(faint)
                    .child(
                        Icon::new(AssetIcon::PullRequest)
                            .size(px(10.))
                            .text_color(faint),
                    )
                    .child(change)
            }))
            .children(person.map(|p| Avatar::new().name(p.name.clone()).with_size(px(16.))));

        let spoken = spoken_card(task, &status, &self.labels, &self.people);
        let dragging = self.dragging.as_ref() == Some(&task.id);
        let open_id = id.clone();
        let key_id = id;
        v_flex()
            .id(card_key)
            .test_support()
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(spoken)
            .flex_none()
            .gap(px(4.))
            .pt(px(8.))
            .px(px(10.))
            .pb(px(7.))
            .rounded(corner::lg(cx))
            .bg(Self::card_fill(cx))
            .press_tint_on(Self::card_fill(cx), cx)
            .shadow(Self::card_shadow(hover, cx))
            .cursor_grab()
            .when(dragging, |d| d.opacity(0.4))
            .when(focused, |d| d.focus_ring_style(window, cx))
            .on_hover(on_hover)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_task(Some(open_id.clone()), window, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                if keys.modifiers.alt {
                    match keys.key.as_str() {
                        "left" => {
                            this.shift(&key_id, -1, cx);
                            cx.stop_propagation();
                        }
                        "right" => {
                            this.shift(&key_id, 1, cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                    return;
                }
                if keys.modifiers.modified() {
                    return;
                }
                // The arrows walk the cards: up and down a column, across to
                // the next column.
                let Some((col, row)) = this.layout.iter().enumerate().find_map(|(c, cards)| {
                    cards.iter().position(|id| id == &key_id).map(|r| (c, r))
                }) else {
                    return;
                };
                if let Some((c, r)) = step_card(&this.layout, col, row, keys.key.as_str()) {
                    if let Some(handle) = this.cards.get(&this.layout[c][r]) {
                        handle.clone().focus(window, cx);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
            }))
            .on_drag(dragged, move |dragged, _, _, cx| {
                let id = dragged.id.clone();
                _ = entity.update(cx, |this, cx| {
                    this.dragging = Some(id);
                    cx.notify();
                });
                cx.new(|_| dragged.clone())
            })
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                let id = dragged.id.clone();
                let status = drop_status.clone();
                _ = drop_entity.update(cx, |this, cx| this.move_task(&id, &status, cx));
            })
            .child(title_row)
            .children(text)
            .child(foot)
            .into_any_element()
    }

    pub(super) fn render_column(
        &mut self,
        status: &BoardStatus,
        tasks: &[BoardTask],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let col_key = self.key(format!("col-{}", status.id));
        let (hover, on_hover) = look::tracked_hover(col_key.clone(), true, window, cx);
        let cards: Vec<AnyElement> = tasks
            .iter()
            .map(|t| self.render_card(t, window, cx))
            .collect();
        let focus_inside = tasks.iter().any(|t| {
            self.cards
                .get(&t.id)
                .is_some_and(|h| h.contains_focused(window, cx))
        });
        let entity = cx.entity().downgrade();
        let drop_status = status.id.clone();
        let add_status = status.id.clone();
        let over = look::ink::wash_strong(cx);
        let mut column = v_flex()
            .id(col_key)
            .role(Role::Group)
            .aria_label(format!("{}, {} tasks", status.name, tasks.len()))
            .min_h(px(300.))
            .overflow_y_scroll()
            .max_w(px(200.))
            .p(px(4.))
            .gap(px(4.))
            .rounded(corner::container(cx))
            .bg(look::ink::wash(cx).opacity(0.5))
            .on_hover(on_hover)
            .drag_over::<DraggedTask>(move |style, _, _, _| style.bg(over))
            .on_drop(move |dragged: &DraggedTask, _, cx| {
                let id = dragged.id.clone();
                let status = drop_status.clone();
                _ = entity.update(cx, |this, cx| this.move_task(&id, &status, cx));
            })
            .child(
                h_flex()
                    .h(px(26.))
                    .flex_none()
                    .px(px(6.))
                    .gap(px(6.))
                    .child(
                        Icon::new(status.icon)
                            .size(px(11.))
                            .text_color(look::ink::icon(cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_center()
                            .text_size(px(8.5))
                            .line_height(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::muted(cx))
                            .child(status.name.to_uppercase()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(4.))
                            .h(px(14.))
                            .rounded(corner::sm(cx))
                            .bg(look::ink::wash(cx))
                            .text_size(px(8.5))
                            .line_height(px(14.))
                            .text_color(look::ink::muted(cx))
                            .child(tasks.len().to_string()),
                    ),
            )
            .children(cards)
            .child(
                Button::new(self.key(format!("add-{}", status.id)))
                    .ghost()
                    .small()
                    .w_full()
                    .icon(Icon::new(AssetIcon::Add))
                    .accessibility_label(format!("Add a task to {}", status.name))
                    .opacity(if focus_inside { 1. } else { hover.max(0.) })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_task(add_status.clone(), window, cx);
                    })),
            );
        {
            let style = column.style();
            // Four columns share a 960 px page, as in a sprint view; a
            // narrow board scrolls sideways instead of squeezing them.
            style.flex_grow = Some(1.);
            style.flex_shrink = Some(1.);
            style.flex_basis = Some(px(200.).into());
            style.min_size.width = Some(px(184.).into());
        }
        column.into_any_element()
    }
}
