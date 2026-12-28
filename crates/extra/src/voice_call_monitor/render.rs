use super::*;

impl EventEmitter<VoiceEvent> for VoiceCallMonitor {}

impl Focusable for VoiceCallMonitor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl VoiceCallMonitor {
    pub(super) fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("voice-{}-{part}", self.agent_id).into())
    }
}

impl Render for VoiceCallMonitor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let busy =
            matches!(self.status, VoiceStatus::Thinking | VoiceStatus::Speaking) && !self.paused;
        let tone = match self.status {
            VoiceStatus::Listening => Some(theme.success),
            VoiceStatus::Thinking | VoiceStatus::Speaking => Some(self.agent_color(cx)),
            _ => None,
        };
        let settings = self.settings.clone();
        let entity = cx.entity().downgrade();
        let words = self.render_words(still, cx);
        let lanes = self.render_lanes(still, window, cx);
        let panel = self.render_panel(window, cx);
        let foot = self.render_foot(cx);
        let measured = self.width.clone();
        let ruler_entity = entity.clone();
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
        let announce = self
            .turns
            .iter()
            .rev()
            .find(|t| t.spoken.is_none())
            .map(|t| {
                let who = match t.speaker {
                    Speaker::Agent => &self.agent_name,
                    Speaker::Person => &self.person,
                };
                format!("{who}: {}", t.text)
            });
        let turn_no = self.turns.len().max(1);
        v_flex()
            .id(self.key("root"))
            .role(Role::Region)
            .aria_label(format!("Voice call with {}", self.agent_name))
            .track_focus(&self.focus)
            .relative()
            .w_full()
            .rounded(corner::xl(cx))
            .bg(theme.background)
            .shadow(look::surface::resting(cx))
            .text_body_large()
            .text_color(theme.foreground)
            .child(ruler)
            .child(
                h_flex()
                    .h(px(28.))
                    .mt(px(if narrow { 12. } else { 16. }))
                    .ml(px(if narrow { 14. } else { 20. }))
                    .mr(px(if narrow { 8. } else { 14. }))
                    .gap(px(8.))
                    .child(pixel_mark(
                        self.key("mark"),
                        &self.agent_id,
                        self.agent_color(cx),
                        busy,
                        still,
                        3.,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.title.clone().unwrap_or(self.agent_name.clone())),
                    )
                    .when(!narrow, |this| {
                        this.children(self.subtitle.clone().map(|s| {
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(look::ink::muted(cx))
                                .child(s)
                        }))
                    })
                    .when(!settings.is_empty(), |this| {
                        this.child(
                            div().ml_auto().child(
                                Button::new(self.key("settings"))
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(AssetIcon::SettingsAdjust))
                                    .accessibility_label("Call settings")
                                    .dropdown_menu(move |mut menu, _, _| {
                                        for (si, (title, items)) in settings.iter().enumerate() {
                                            if si > 0 {
                                                menu = menu.separator();
                                            }
                                            if let Some(title) = title {
                                                menu = menu.label(title.clone());
                                            }
                                            for item in items {
                                                let id = item.id.clone();
                                                let entity = entity.clone();
                                                let mut entry =
                                                    PopupMenuItem::new(item.label.clone())
                                                        .on_click(move |_, _, cx| {
                                                            let id = id.clone();
                                                            _ = entity.update(cx, |_, cx| {
                                                                cx.emit(VoiceEvent::Setting(id))
                                                            });
                                                        });
                                                if let Some(icon) = item.icon {
                                                    entry = entry.icon(Icon::new(icon));
                                                }
                                                if let Some(on) = item.checked {
                                                    entry = entry.checked(on);
                                                }
                                                menu = menu.item(entry);
                                            }
                                        }
                                        menu
                                    }),
                            ),
                        )
                    }),
            )
            .child(
                v_flex()
                    .pt(px(if narrow { 14. } else { 18. }))
                    .px(px(if narrow { 14. } else { 20. }))
                    .pb(px(if narrow { 18. } else { 30. }))
                    .child(
                        h_flex()
                            .h(px(20.))
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(format!("Turn {turn_no}")),
                            )
                            .child(
                                div()
                                    .id(self.key("status"))
                                    .role(Role::Status)
                                    .aria_label(if self.paused {
                                        "Paused"
                                    } else {
                                        self.status.word()
                                    })
                                    .child(badge(
                                        if self.paused {
                                            "Paused"
                                        } else {
                                            self.status.word()
                                        },
                                        if self.paused { None } else { tone },
                                        cx,
                                    )),
                            ),
                    )
                    .child(words)
                    .child(lanes),
            )
            .child(panel)
            .child(foot)
            .children(announce.map(|text| {
                div()
                    .id(self.key("announce"))
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .absolute()
                    .size(px(1.))
                    .overflow_hidden()
                    .opacity(0.)
                    .child(text)
            }))
    }
}
