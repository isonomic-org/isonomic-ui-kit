use super::*;

impl ClientContext {
    pub(super) fn render_context(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let query = self.search.read(cx).value();
        let shown: Vec<ContextEntry> = self
            .entries
            .iter()
            .filter(|e| keeps(e, &query, self.kind))
            .cloned()
            .collect();
        let can_add = !self.composer.read(cx).value().trim().is_empty();
        let submit = submit_keys();
        let count = shown.len();
        let items: Vec<AnyElement> = shown
            .iter()
            .enumerate()
            .map(|(i, e)| self.render_entry(e, i + 1 == count, window, cx))
            .collect();
        v_flex()
            .gap(px(16.))
            .child(
                h_flex()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        div()
                            .mt(px(8.))
                            .child(Avatar::new().name(self.me.clone()).with_size(px(28.))),
                    )
                    .child(
                        v_flex()
                            .id(self.key("composer"))
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                // The shortcut the hint shows adds the note.
                                if event.keystroke.key == "enter"
                                    && event.keystroke.modifiers.secondary(cx)
                                {
                                    cx.stop_propagation();
                                    this.add_note(window, cx);
                                }
                            }))
                            .rounded(corner::container(cx))
                            .bg(Self::card_fill(cx))
                            .shadow(look::surface::resting(cx))
                            .child(
                                Textarea::new(&self.composer)
                                    .appearance(false)
                                    .aria_label("New context"),
                            )
                            .child(
                                h_flex()
                                    .p(px(6.))
                                    .child(
                                        Button::new(self.key("attach"))
                                            .ghost()
                                            .small()
                                            .icon(Icon::new(AssetIcon::Attachment))
                                            .accessibility_label("Attach a file"),
                                    )
                                    .child(div().flex_1())
                                    .child(div().mr(px(8.)).child(KeyHint::new(submit)))
                                    .child(
                                        Button::new(self.key("add"))
                                            .small()
                                            .primary()
                                            .label("Add context")
                                            .disabled(!can_add)
                                            // A disabled button keeps its fill, only faded.
                                            .when(!can_add, |b| {
                                                b.bg(look::ink::strong(cx))
                                                    .text_color(cx.theme().background)
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.add_note(window, cx)
                                            })),
                                    ),
                            ),
                    ),
            )
            .child(if items.is_empty() {
                div()
                    .py(px(32.))
                    .text_center()
                    .text_size(px(13.))
                    .text_color(look::ink::subtle(cx))
                    .child("Nothing matches")
                    .into_any_element()
            } else {
                v_flex()
                    .id(self.key("timeline"))
                    .role(Role::List)
                    .aria_label("Context timeline")
                    .pt(px(8.))
                    .children(items)
                    .into_any_element()
            })
            .into_any_element()
    }

    pub(super) fn render_reports(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap(px(2.))
            .children(self.reports.iter().map(|report| {
                let open = self.open_report.as_ref() == Some(&report.id);
                let focused = self
                    .stop(&format!("report-{}", report.id))
                    .is_some_and(|h| h.is_focused(window))
                    && window.last_input_was_keyboard();
                let id = report.id.clone();
                v_flex()
                    .rounded(corner::lg(cx))
                    .when(open, |d| d.bg(look::ink::wash(cx)))
                    .child(
                        h_flex()
                            .id(self.key(format!("report-{}", report.id)))
                            .test_support()
                            .when_some(self.stop(&format!("report-{}", report.id)), |d, h| {
                                d.track_focus(&h)
                            })
                            .when(focused, |d| d.focus_ring_style(window, cx))
                            .role(Role::Button)
                            .aria_label(format!(
                                "{}, {}",
                                report.name,
                                if open { "open" } else { "closed" }
                            ))
                            .aria_expanded(open)
                            .min_h(px(56.))
                            .p(px(8.))
                            .gap(px(12.))
                            .rounded(corner::lg(cx))
                            .cursor_pointer()
                            .press_tint(cx)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_report = if this.open_report.as_ref() == Some(&id) {
                                    None
                                } else {
                                    Some(id.clone())
                                };
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_none()
                                    .size(px(32.))
                                    .rounded(corner::lg(cx))
                                    .bg(Self::card_fill(cx))
                                    .shadow(look::surface::resting(cx))
                                    .child(
                                        Icon::new(AssetIcon::Report)
                                            .size(px(16.))
                                            .text_color(look::ink::icon(cx)),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_body()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look::ink::strong(cx))
                                            .child(report.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_caption()
                                            .text_color(look::ink::subtle(cx))
                                            .child(report.meta.clone()),
                                    ),
                            )
                            .child(
                                Icon::new(if open {
                                    AssetIcon::ChevronUp
                                } else {
                                    AssetIcon::ChevronDown
                                })
                                .size(px(16.))
                                .text_color(look::ink::icon(cx)),
                            ),
                    )
                    .when(open, |d| {
                        d.child(
                            div()
                                .px(px(52.))
                                .pb(px(14.))
                                .text_body()
                                .text_color(look::ink::muted(cx))
                                .child(report.summary.clone()),
                        )
                    })
            }))
            .into_any_element()
    }

    pub(super) fn render_financials(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        v_flex()
            .gap(px(2.))
            .children(self.figures.iter().map(|figure| {
                let good = (figure.change >= 0.) == figure.up_is_good;
                let tone = if good { theme.success } else { theme.danger };
                let picked = self.picked.as_ref() == Some(&figure.id);
                let id = figure.id.clone();
                h_flex()
                    .id(self.key(format!("fin-{}", figure.id)))
                    .test_support()
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {}, previous month {}, {}",
                        figure.label,
                        figure.value,
                        figure.previous,
                        signed(figure.change)
                    ))
                    .min_h(px(56.))
                    .p(px(8.))
                    .gap(px(16.))
                    .rounded(corner::lg(cx))
                    .cursor_pointer()
                    .when(picked, |d| d.bg(look::ink::wash(cx)))
                    .press_tint_on(
                        if picked {
                            look::ink::wash(cx)
                        } else {
                            cx.theme().transparent
                        },
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.picked = if this.picked.as_ref() == Some(&id) {
                            None
                        } else {
                            Some(id.clone())
                        };
                        cx.notify();
                    }))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(figure.label.clone()),
                            )
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(look::ink::subtle(cx))
                                    .child(format!("Previous month {}", figure.previous)),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(figure.value.clone()),
                            )
                            .child(
                                div()
                                    .px(px(5.))
                                    .rounded(corner::sm(cx))
                                    .bg(tone.opacity(0.14))
                                    .text_size(px(11.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(tone)
                                    .child(signed(figure.change)),
                            ),
                    )
            }))
            .into_any_element()
    }

    pub(super) fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let row = |label: SharedString, hint: SharedString, end: AnyElement| {
            h_flex()
                .min_h(px(56.))
                .p(px(8.))
                .gap(px(16.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(label),
                        )
                        .child(
                            div()
                                .text_caption()
                                .text_color(look::ink::subtle(cx))
                                .child(hint),
                        ),
                )
                .child(end)
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some((name, hint)) = &self.source {
            rows.push(
                row(
                    name.clone(),
                    hint.clone(),
                    Button::new(self.key("disconnect"))
                        .small()
                        .ghost()
                        .label("Disconnect")
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.emit(ClientContextEvent::Disconnect)),
                        )
                        .into_any_element(),
                )
                .into_any_element(),
            );
        }
        for (ix, setting) in self.settings.iter().enumerate() {
            let id = setting.id.clone();
            rows.push(
                row(
                    setting.label.clone(),
                    setting.hint.clone(),
                    Switch::new(self.key(format!("set-{}", setting.id)))
                        .checked(setting.on)
                        .accessibility_label(setting.label.clone())
                        .on_click(cx.listener(move |this, on: &bool, _, cx| {
                            if let Some(s) = this.settings.get_mut(ix) {
                                s.on = *on;
                            }
                            cx.emit(ClientContextEvent::Setting(id.clone(), *on));
                            cx.notify();
                        }))
                        .into_any_element(),
                )
                .into_any_element(),
            );
        }
        v_flex().gap(px(2.)).children(rows).into_any_element()
    }
}
