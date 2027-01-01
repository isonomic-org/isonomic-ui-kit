use super::*;
use isonomic_ui::base::FocusTrapElement as _;
use isonomic_ui::{Div, ScrollHandle};

// The controls wrap at different widths. Measure the actual target in window
// coordinates, including the current scroll, and leave room for its focus ring.
fn reveal(parent: Div, scroll: &ScrollHandle) -> Div {
    let scroll = scroll.clone();
    parent.on_children_prepainted(move |children, window, _| {
        let Some(target) = children.first() else {
            return;
        };
        let target = target.dilate(px(3.));
        let view = scroll.bounds();
        let delta = if target.top() < view.top() {
            view.top() - target.top()
        } else if target.bottom() > view.bottom() {
            view.bottom() - target.bottom()
        } else {
            return;
        };
        let mut offset = scroll.offset();
        offset.y = (offset.y + delta).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(offset);
        window.request_animation_frame();
    })
}

impl TaskBoard {
    fn dismiss_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opener = self
            .open
            .as_ref()
            .filter(|id| self.layout.iter().any(|column| column.contains(id)))
            .and_then(|id| self.cards.get(id))
            .unwrap_or(&self.focus)
            .clone();
        self.open_task(None, window, cx);
        opener.focus(window, cx);
    }

    pub(super) fn render_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // A host can close or remove the open task without a dismissal event.
        // Do not leave its retained trap handle focused after the dialog goes.
        if self.open.is_none() && self.details_focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
        let shown = Presence::new(self.key("panel"), self.open.is_some())
            .transition(over(380, ease_out()))
            .sample(window, cx);
        let scrim = Presence::new(self.key("scrim"), self.open.is_some())
            .transition(over(240, ease()))
            .sample(window, cx);
        if !shown.should_render() && !scrim.should_render() {
            return None;
        }
        let task = self
            .open
            .as_ref()
            .and_then(|id| self.tasks.iter().find(|t| &t.id == id))
            .cloned();
        let theme = cx.theme().clone();
        let slide = (1. - shown.progress) * (PANEL_W + 24.);
        let scrim_el = div()
            .id(self.key("scrim-el"))
            .absolute()
            .inset_0()
            .rounded(cx.theme().radius_2xl())
            .bg(hsla(0., 0., 0., 0.35 * scrim.progress))
            // The scrim closes the panel but is not a control: it keeps the arrow.
            .cursor_default()
            .on_click(cx.listener(|this, _, window, cx| this.dismiss_details(window, cx)));
        let Some(task) = task else {
            return Some(scrim_el.into_any_element());
        };
        let id = task.id.clone();
        let muted = look::ink::muted(cx);
        let row = |label: &'static str, body: AnyElement| {
            h_flex()
                .items_start()
                .gap(px(4.))
                .child(
                    div()
                        .w(px(72.))
                        .flex_none()
                        .text_size(px(13.))
                        .line_height(px(30.))
                        .text_color(muted)
                        .child(label),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .gap(px(2.))
                        .child(body),
                )
        };
        let chip = |key: &str, label: SharedString, on: bool, lead: Option<AnyElement>| {
            Button::new(self.key(key))
                .ghost()
                .label(label)
                .toggled(on)
                .when_some(lead, |b, lead| b.child(lead))
        };

        // Reveal only on entry. Manual scrolling must still work while a
        // control retains focus.
        let state = window.use_keyed_state(self.key("panel-scroll"), cx, |_, _| {
            (ScrollHandle::new(), Cell::new(None::<FocusHandle>))
        });
        let (scroll, previous) = state.read(cx);
        let scroll = scroll.clone();
        let focused = window.focused(cx);
        let entered =
            previous.replace(focused.clone()) != focused && window.last_input_was_keyboard();
        let mut action = |key: &str, button: Button, cx: &mut App| {
            let handle = window.use_keyed_state(self.key(format!("focus-{key}")), cx, |_, cx| {
                cx.focus_handle()
            });
            let handle = handle.read(cx);
            div()
                .flex_none()
                .when(entered && focused.as_ref() == Some(handle), |this| {
                    reveal(this, &scroll)
                })
                .child(button.track_focus(handle))
        };

        let mut statuses = Vec::new();
        for status in &self.statuses {
            let sid = status.id.clone();
            let tid = id.clone();
            let key = format!("st-{}", status.id);
            statuses.push(
                chip(&key, status.name.clone(), task.status == status.id, None)
                    .icon(Icon::new(status.icon))
                    .on_click(cx.listener(move |this, _, _, cx| this.move_task(&tid, &sid, cx)))
                    .map(|button| action(&key, button, cx))
                    .into_any_element(),
            );
        }
        let mut priorities = Vec::new();
        for priority in TaskPriority::ALL {
            let tid = id.clone();
            let key = format!("pr-{priority:?}");
            priorities.push(
                chip(
                    &key,
                    priority.word().into(),
                    task.priority == priority,
                    None,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit(&tid, cx, |t| t.priority = priority);
                }))
                .map(|button| action(&key, button, cx))
                .into_any_element(),
            );
        }
        let mut labels = Vec::new();
        for label in &self.labels {
            let lid = label.id.clone();
            let tid = id.clone();
            let key = format!("lb-{}", label.id);
            labels.push(
                chip(
                    &key,
                    label.name.clone(),
                    task.labels.contains(&label.id),
                    None,
                )
                .icon(
                    Icon::new(AssetIcon::CircleFilled)
                        .size(px(8.))
                        .text_color(label.color),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let lid = lid.clone();
                    this.edit(&tid, cx, move |t| {
                        if let Some(at) = t.labels.iter().position(|l| l == &lid) {
                            t.labels.remove(at);
                        } else {
                            t.labels.push(lid);
                        }
                    });
                }))
                .map(|button| action(&key, button, cx))
                .into_any_element(),
            );
        }
        let mut people = Vec::new();
        for person in &self.people {
            let pid = person.id.clone();
            let tid = id.clone();
            let on = task.assignee.as_ref() == Some(&person.id);
            let key = format!("pp-{}", person.id);
            people.push(
                chip(&key, person.name.clone(), on, None)
                    .child(Avatar::new().name(person.name.clone()).with_size(px(18.)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let pid = pid.clone();
                        this.edit(&tid, cx, move |t| {
                            t.assignee = if t.assignee.as_ref() == Some(&pid) {
                                None
                            } else {
                                Some(pid)
                            };
                        });
                    }))
                    .map(|button| action(&key, button, cx))
                    .into_any_element(),
            );
        }
        let wrap = |items: Vec<AnyElement>| {
            h_flex()
                .flex_wrap()
                .gap(px(2.))
                .children(items)
                .into_any_element()
        };
        let delete_id = id;
        let panel = v_flex()
            .id(self.key("panel-el"))
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("{} details", task.key))
            .track_focus(&self.details_focus)
            .absolute()
            .top(px(8.))
            .bottom(px(8.))
            .right(px(8. - slide))
            .w(px(PANEL_W))
            .max_w_full()
            .pt(px(14.))
            .px(px(8.))
            .pb(px(12.))
            .rounded(cx.theme().radius_2xl())
            .bg(Self::card_fill(cx))
            .shadow(look::surface::floating(cx))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .px(px(8.))
                    .h(px(28.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(look::ink::faint(cx))
                            .child(task.key.clone()),
                    )
                    .child(
                        Button::new(self.key("close"))
                            .ghost()
                            .small()
                            .icon(Icon::new(AssetIcon::Close))
                            .accessibility_label("Close details")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.dismiss_details(window, cx)),
                            )
                            .map(|button| action("close", button, cx)),
                    ),
            )
            .children(self.title_field.as_ref().map(|field| {
                div()
                    .when(
                        entered && focused.as_ref() == Some(&field.focus_handle(cx)),
                        |this| reveal(this, &scroll),
                    )
                    .px(px(0.))
                    .py(px(4.))
                    .text_size(px(22.))
                    .line_height(px(30.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look::ink::strong(cx))
                    .child(Input::new(field).appearance(false).large())
            }))
            .child(
                div()
                    .mx(px(8.))
                    .mt(px(8.))
                    .pt(px(14.))
                    .pb(px(8.))
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .text_caption()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look::ink::muted(cx))
                    .child("Details"),
            )
            .child(
                v_flex()
                    .px(px(8.))
                    .gap(px(6.))
                    .child(row("Status", wrap(statuses)))
                    .child(row("Priority", wrap(priorities)))
                    .child(row("Labels", wrap(labels)))
                    .child(row("Assignee", wrap(people))),
            )
            .child(div().flex_1().min_h(px(16.)))
            .child(
                h_flex()
                    .mx(px(8.))
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(look::ink::faint(cx))
                            .children(task.created.map(|c| format!("Created {c}"))),
                    )
                    .child(
                        Button::new(self.key("delete"))
                            .ghost()
                            .small()
                            .label("Delete task")
                            .text_color(theme.danger)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.delete(&delete_id, cx)),
                            )
                            .map(|button| action("delete", button, cx)),
                    ),
            )
            .focus_trap(self.key("panel-el"), &self.details_focus);
        Some(
            div()
                .absolute()
                .inset_0()
                .child(scrim_el)
                .child(panel)
                .into_any_element(),
        )
    }
}

impl Render for TaskBoard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value();
        let shown: Vec<BoardTask> = self
            .tasks
            .iter()
            .filter(|t| shows(t, &query, &self.filter))
            .cloned()
            .collect();
        let statuses = self.statuses.clone();
        self.layout = statuses
            .iter()
            .map(|status| {
                shown
                    .iter()
                    .filter(|t| t.status == status.id)
                    .map(|t| t.id.clone())
                    .collect()
            })
            .collect();
        let columns: Vec<AnyElement> = statuses
            .iter()
            .map(|status| {
                let tasks: Vec<BoardTask> = shown
                    .iter()
                    .filter(|t| t.status == status.id)
                    .cloned()
                    .collect();
                self.render_column(status, &tasks, window, cx)
            })
            .collect();
        let panel = self.render_panel(window, cx);
        let bar = self.render_bar(shown.len(), cx);
        let measured = self.width.clone();
        let ruler_entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before - now).abs() > 0.5 {
                    _ = ruler_entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let name = self
            .path
            .last()
            .cloned()
            .unwrap_or_else(|| "Task board".into());
        v_flex()
            .id(self.key("root"))
            .track_focus(&self.focus)
            .role(Role::Group)
            .aria_label(format!("{name} board"))
            .relative()
            .w_full()
            .h(px(400.))
            .rounded(corner::xxl(cx))
            .bg(cx.theme().background)
            .shadow(look::surface::resting(cx))
            .overflow_hidden()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && this.open.is_some() {
                    this.dismiss_details(window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(ruler)
            .child(bar)
            .child(
                h_flex()
                    .id(self.key("columns"))
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .gap(px(8.))
                    .px(px(8.))
                    .pb(px(8.))
                    .overflow_x_scroll()
                    .children(columns),
            )
            .children(panel)
    }
}
