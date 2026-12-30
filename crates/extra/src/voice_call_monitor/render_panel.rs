use super::*;

impl VoiceCallMonitor {
    pub(super) fn render_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let live = self.live_ms();
        let shown = self.shown_turn().cloned();
        let latency = shown.as_ref().and_then(|t| t.latency);
        let big = live.or(shown.as_ref().and_then(|t| t.response_ms));
        let colors = self.part_colors(cx);
        let budget = self.budget;
        let verdict = match (live, big) {
            (Some(_), _) => Some(badge("Measuring", None, cx).into_any_element()),
            (None, Some(value)) => {
                let (words, over) = against(value, budget);
                Some(
                    badge(
                        words,
                        Some(if over { theme.danger } else { theme.success }),
                        cx,
                    )
                    .into_any_element(),
                )
            }
            _ => None,
        };
        let total = latency.map_or(0, |l| l.total());
        let scale = (budget as f32 * 1.25).max(total as f32).max(1.);
        let waiting = live.is_some();
        let hot = self.hot_part(window);
        let icons = [
            AssetIcon::RadioButton,
            AssetIcon::TextAlignLeft,
            AssetIcon::Chip,
            AssetIcon::VolumeUp,
            AssetIcon::Earth,
        ];
        let bar = h_flex()
            .id(self.key("bar"))
            .role(Role::Image)
            .aria_label(match latency {
                Some(l) => l
                    .parts()
                    .iter()
                    .map(|(n, v)| format!("{n} {}", ms(*v)))
                    .collect::<Vec<_>>()
                    .join(", "),
                None => "No answer yet".into(),
            })
            .relative()
            .mt(px(14.))
            .h(px(6.))
            .gap(px(2.))
            .rounded(corner::xs(cx))
            .bg(look::ink::wash(cx))
            .when(waiting, |this| this.opacity(0.45))
            .children(latency.into_iter().flat_map(|l| l.parts()).enumerate().map(
                |(i, (_, value))| {
                    div()
                        .flex_none()
                        .h_full()
                        .w(relative_w(value as f32 / scale))
                        .rounded(corner::xs(cx))
                        .bg(colors[i])
                        .when(hot.is_some_and(|h| h != i), |this| this.opacity(0.28))
                },
            ))
            .child(
                div()
                    .absolute()
                    .top(px(-3.))
                    .bottom(px(-3.))
                    .left(relative_w(budget as f32 / scale))
                    .w(px(1.))
                    .bg(look::ink::faint_mark(cx)),
            );
        let legend = latency.map(|l| {
            let mut items = Vec::new();
            for (i, (name, value)) in l.parts().into_iter().enumerate() {
                let handle = self.part_focus[i].clone();
                self.rendered_details.push(handle.clone());
                let focused = handle.is_focused(window);
                let entity = cx.entity().downgrade();
                items.push(
                    h_flex()
                        .id(self.key(format!("part-{name}")))
                        .test_support()
                        .track_focus(&handle)
                        .role(Role::Group)
                        .aria_label(format!("{name}, {}", ms(value)))
                        .gap(px(8.))
                        .min_w_0()
                        .py(px(4.))
                        .px(px(6.))
                        .mx(px(-6.))
                        .my(px(-4.))
                        .rounded(corner::md(cx))
                        .when(hot == Some(i), |this| this.bg(look::ink::wash(cx)))
                        .when(hot.is_some_and(|h| h != i), |this| this.opacity(0.28))
                        .when(focused, |this| this.focus_ring_style(window, cx))
                        .on_hover(move |hovered, _, cx| {
                            let hovered = *hovered;
                            _ = entity.update(cx, |this, cx| {
                                if hovered {
                                    this.hot = Some(i);
                                } else if this.hot == Some(i) {
                                    this.hot = None;
                                }
                                cx.notify();
                            });
                        })
                        .child(Icon::new(icons[i]).size(px(16.)).text_color(if i == 0 {
                            look::ink::muted(cx)
                        } else {
                            colors[i]
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(look::ink::muted(cx))
                                .child(name),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(ms(value)),
                        ),
                );
            }
            let cols = if narrow { 2 } else { 3 };
            let mut rows = Vec::new();
            let mut it = items.into_iter().peekable();
            while it.peek().is_some() {
                let row: Vec<_> = it.by_ref().take(cols).collect();
                let pad = cols - row.len();
                rows.push(
                    h_flex()
                        .gap(px(if narrow { 12. } else { 20. }))
                        .children(row.into_iter().map(|item| grow_cell(item)))
                        .children((0..pad).map(|_| grow_cell(div()))),
                );
            }
            v_flex()
                .mt(px(16.))
                .gap(px(10.))
                .when(waiting, |this| this.opacity(0.45))
                .children(rows)
        });
        v_flex()
            .py(px(if narrow { 18. } else { 28. }))
            .px(px(if narrow { 14. } else { 20. }))
            .pb(px(if narrow { 18. } else { 30. }))
            .border_t(px(0.5))
            .border_color(look::ink::hairline(cx))
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .line_height(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(big.map_or("—".into(), |b| {
                                        isonomic_ui::component::rolling_number::group_thousands(
                                            u64::from(b),
                                        )
                                    })),
                            )
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(look::ink::muted(cx))
                                    .child("ms"),
                            )
                            .when(!narrow, |this| {
                                this.child(
                                    div()
                                        .ml(px(6.))
                                        .text_body()
                                        .text_color(look::ink::muted(cx))
                                        .child("voice to voice"),
                                )
                            }),
                    )
                    .children(verdict.map(|v| div().mt(px(4.)).child(v))),
            )
            .child(bar)
            .children(legend)
            .when(latency.is_none() && live.is_none(), |this| {
                this.child(
                    div()
                        .mt(px(16.))
                        .h(px(42.))
                        .text_caption()
                        .text_color(look::ink::muted(cx))
                        .child("Where the time goes shows after the agent's first answer"),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let agent_turns = self.turns.len();
        let stat = |icon: AssetIcon, text: String| {
            h_flex()
                .flex_none()
                .h(px(22.))
                .pl(px(6.))
                .pr(px(7.))
                .gap(px(5.))
                .rounded(corner::md(cx))
                .bg(look::ink::wash_strong(cx))
                .text_caption()
                .text_color(look::ink::muted(cx))
                .when(!narrow, |this| this.child(Icon::new(icon).size(px(14.))))
                .child(text)
        };
        let ended = self.status == VoiceStatus::Ended;
        h_flex()
            .flex_wrap()
            .gap(px(8.))
            .min_h(px(if narrow { 52. } else { 64. }))
            .py(px(if narrow { 12. } else { 0. }))
            .pl(px(if narrow { 14. } else { 20. }))
            .pr(px(if narrow { 10. } else { 14. }))
            .border_t(px(0.5))
            .border_color(look::ink::hairline(cx))
            .child(
                h_flex()
                    .gap(px(if narrow { 4. } else { 6. }))
                    .min_w_0()
                    .overflow_hidden()
                    .child(stat(AssetIcon::Time, call_time(self.elapsed_ms / 1000)))
                    .child(stat(
                        AssetIcon::Chat,
                        format!(
                            "{agent_turns} {}",
                            if agent_turns == 1 { "turn" } else { "turns" }
                        ),
                    ))
                    .children(
                        p50(&self.turns).map(|p| stat(AssetIcon::Meter, format!("P50 {}", ms(p)))),
                    ),
            )
            // An ended call has nothing to pause or cut into, so its
            // controls leave rather than sit there greyed out.
            .when(!ended, |this| {
                this.child(
                    h_flex()
                        .ml_auto()
                        .flex_none()
                        .gap(px(6.))
                        .child(
                            Button::new(self.key("pause"))
                                .track_focus(&self.pause_button)
                                .small()
                                .outline()
                                .toggled(self.paused)
                                .icon(Icon::new(if self.paused {
                                    AssetIcon::Play
                                } else {
                                    AssetIcon::Pause
                                }))
                                .label(if self.paused { "Resume" } else { "Pause" })
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx))),
                        )
                        .child(
                            Button::new(self.key("barge"))
                                .small()
                                .primary()
                                .icon(Icon::new(AssetIcon::Microphone))
                                .label("Barge in")
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(VoiceEvent::BargeIn))),
                        ),
                )
            })
            .into_any_element()
    }
}
