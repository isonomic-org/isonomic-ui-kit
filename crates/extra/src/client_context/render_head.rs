use super::*;

impl EntryKind {
    pub(super) fn icon(self) -> AssetIcon {
        match self {
            EntryKind::Note => AssetIcon::Chat,
            EntryKind::Report => AssetIcon::Report,
            EntryKind::Files => AssetIcon::Folder,
            EntryKind::Source => AssetIcon::Link,
        }
    }
}

impl ClientContext {
    pub(super) fn render_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().downgrade();
        let clients = self.clients.clone();
        let current = self.client.id.clone();
        h_flex()
            .flex_wrap()
            .gap(px(12.))
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(220.))
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_none()
                            .size(px(36.))
                            .rounded(corner::container(cx))
                            .bg(self.client.color)
                            .text_size(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(crate::common::readable(
                                isonomic_ui::hsla(0., 0., 1., 1.),
                                self.client.color,
                                cx,
                            ))
                            .child(self.client.name.chars().next().unwrap_or('?').to_string()),
                    )
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(self.client.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(look::ink::subtle(cx))
                                    .child(self.client.detail.clone()),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    // The two buttons read as a small toolbar: the arrows,
                    // Home and End move between them, and Escape steps out.
                    // Home on the first button goes on to the first figure,
                    // and End on the last button to the last figure.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let on_sync = this.sync_focus.is_focused(window);
                        let two = !this.clients.is_empty();
                        match event.keystroke.key.as_str() {
                            "right" | "down" | "left" | "up" if two => {
                                if on_sync {
                                    window.focus_next(cx);
                                } else {
                                    this.sync_focus.focus(window, cx);
                                }
                            }
                            "end" if two && on_sync => window.focus_next(cx),
                            "home" if two && !on_sync => this.sync_focus.focus(window, cx),
                            "home" | "end" if !this.figures.is_empty() => {
                                this.fig_cursor = if event.keystroke.key == "home" {
                                    0
                                } else {
                                    this.figures.len() - 1
                                };
                                this.fig_focus.focus(window, cx);
                            }
                            "escape"
                                if this.picked.is_none()
                                    && this.search.read(cx).value().is_empty() =>
                            {
                                this.focus.focus(window, cx);
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(
                        Button::new(self.key("sync"))
                            .track_focus(&self.sync_focus)
                            .small()
                            .outline()
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .size(px(6.))
                                            .rounded_full_style(cx)
                                            .bg(look::ink::faint(cx)),
                                    )
                                    .child(
                                        div()
                                            .text_color(look::ink::muted(cx))
                                            .child(self.synced.clone()),
                                    )
                                    .child(
                                        Icon::new(AssetIcon::Renew)
                                            .size(px(13.))
                                            .text_color(look::ink::icon(cx)),
                                    ),
                            )
                            .accessibility_label(format!("{}, sync now", self.synced))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ClientContextEvent::Sync))),
                    )
                    .when(!self.clients.is_empty(), |d| {
                        d.child(
                            Button::new(self.key("switch"))
                                .small()
                                .outline()
                                .child(
                                    h_flex().gap(px(6.)).child("Switch client").child(
                                        Icon::new(AssetIcon::ChevronSort)
                                            .size(px(13.))
                                            .text_color(look::ink::icon(cx)),
                                    ),
                                )
                                .accessibility_label("Switch client")
                                .dropdown_menu(move |mut menu, _, _| {
                                    for client in &clients {
                                        let id = client.id.clone();
                                        let entity = entity.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new(client.name.clone())
                                                .id(SharedString::from(format!(
                                                    "client-{}",
                                                    client.id
                                                )))
                                                .checked(client.id == current)
                                                .on_click(move |_, _, cx| {
                                                    let id = id.clone();
                                                    _ = entity.update(cx, |_, cx| {
                                                        cx.emit(ClientContextEvent::Switch(id))
                                                    });
                                                }),
                                        );
                                    }
                                    menu
                                }),
                        )
                    }),
            )
            .into_any_element()
    }

    pub(super) fn render_figures(
        &self,
        four: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let count = self.figures.len();
        let cursor = self.fig_cursor.min(count.saturating_sub(1));
        let cards: Vec<AnyElement> = self
            .figures
            .iter()
            .enumerate()
            .map(|(ix, figure)| {
                let id = figure.id.clone();
                let key = self.key(format!("fig-{id}"));
                let (hover, on_hover) = look::tracked_hover(key.clone(), true, window, cx);
                let picked = self.picked.as_ref() == Some(&figure.id);
                let dim = self.picked.is_some() && !picked;
                // Every trend draws in the same blue.
                let line = theme.info;
                let points = figure.points.clone();
                let fill = Self::card_fill(cx);
                let spark = canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let pts: Vec<(f32, f32)> = spark_points(&points, SPARK_W, SPARK_H)
                            .into_iter()
                            .map(|(x, y)| {
                                (
                                    f32::from(bounds.origin.x) + x,
                                    f32::from(bounds.origin.y) + y,
                                )
                            })
                            .collect();
                        wire_stroke(&pts, 1.5, line, window);
                        if let Some(&last) = pts.last() {
                            wire_port(last, fill, line, window);
                        }
                    },
                )
                .w(px(SPARK_W))
                .h(px(SPARK_H));
                // The strip is one Tab stop: the ring marks the figure the
                // arrows, Home and End are on.
                let focused = ix == cursor
                    && self.fig_focus.is_focused(window)
                    && window.last_input_was_keyboard();
                let (lit, held) = isonomic_ui::component::press_fills(fill, cx);
                v_flex()
                    .id(key)
                    .test_support()
                    .when(focused, |d| d.focus_ring_style(window, cx))
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {}, {} against last month{}",
                        figure.label,
                        figure.value,
                        signed(figure.change),
                        if picked { ", picked" } else { "" }
                    ))
                    .aria_selected(picked)
                    .min_w_0()
                    .flex_1()
                    .gap(px(8.))
                    .p(px(16.))
                    .rounded(corner::container(cx))
                    .bg(fill)
                    .shadow(look::mix_shadows(
                        &look::surface::resting(cx),
                        &look::surface::resting_hover(cx),
                        hover.max(if picked { 1. } else { 0. }),
                    ))
                    .opacity(if dim { 0.5 + 0.3 * hover } else { 1. })
                    .cursor_pointer()
                    .hover(move |s| s.bg(lit))
                    .active(move |s| s.bg(held))
                    .on_hover(on_hover)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.fig_cursor = ix;
                        this.fig_focus.focus(window, cx);
                        this.picked = if this.picked.as_ref() == Some(&id) {
                            None
                        } else {
                            Some(id.clone())
                        };
                        cx.notify();
                    }))
                    .child(
                        div()
                            .truncate()
                            .text_body()
                            .text_color(look::ink::muted(cx))
                            .child(figure.label.clone()),
                    )
                    .child(
                        h_flex()
                            .items_end()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(figure.value.clone()),
                            )
                            .child(div().mb(px(3.)).child(spark)),
                    )
                    .into_any_element()
            })
            .collect();
        let mut grid = v_flex()
            .id(self.key("figures"))
            .track_focus(&self.fig_focus)
            .role(Role::Group)
            .aria_label("Figures")
            .aria_description("Arrow keys move between figures, Enter picks one.")
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let last = count.saturating_sub(1);
                let at = this.fig_cursor.min(last);
                let to = match event.keystroke.key.as_str() {
                    "right" | "down" => (at + 1).min(last),
                    "left" | "up" => at.saturating_sub(1),
                    "home" => 0,
                    "end" => last,
                    "enter" | "space" => {
                        if let Some(figure) = this.figures.get(at) {
                            let id = figure.id.clone();
                            this.picked = if this.picked.as_ref() == Some(&id) {
                                None
                            } else {
                                Some(id)
                            };
                            cx.notify();
                        }
                        cx.stop_propagation();
                        return;
                    }
                    _ => return,
                };
                cx.stop_propagation();
                if to != at {
                    this.fig_cursor = to;
                    cx.notify();
                }
            }))
            .gap(px(12.));
        let per_row = if four { 4 } else { 2 };
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let mut row = h_flex().gap(px(12.));
            for _ in 0..per_row {
                row = row.children(cards.next());
            }
            grid = grid.child(row);
        }
        grid.into_any_element()
    }
}
