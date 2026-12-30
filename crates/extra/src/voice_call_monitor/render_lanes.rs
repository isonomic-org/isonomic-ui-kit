use super::*;
use isonomic_ui::base::PressableExt as _;

impl VoiceSetting {
    /// Its icon.
    pub fn icon(mut self, icon: AssetIcon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl VoiceCallMonitor {
    pub(super) fn render_words(&self, still: bool, cx: &App) -> AnyElement {
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let lines = exchange(&self.turns);
        // Only the latest completed line announces. Word highlights never change its label.
        let announce = lines.iter().rposition(|turn| {
            turn.interrupted || turn.spoken.is_none_or(|n| unsaid(&turn.text, n).is_none())
        });
        let faint = look::ink::faint(cx);
        v_flex()
            .id(self.key("words"))
            .role(Role::Log)
            .aria_label("Transcript")
            .mt(px(12.))
            .gap(px(4.))
            .min_h(px(64.))
            .when(lines.is_empty(), |this| {
                this.child(
                    div()
                        .text_color(look::ink::muted(cx))
                        .child(match self.status {
                            VoiceStatus::Connecting => "Connecting the call…",
                            _ => "Say something to start",
                        }),
                )
            })
            .children(lines.iter().enumerate().map(|(ix, turn)| {
                let name = match turn.speaker {
                    Speaker::Agent => self.agent_name.clone(),
                    Speaker::Person => self.person.clone(),
                };
                let mut label = format!("{name}: {}", turn.text);
                if turn.interrupted {
                    label.push_str(" (Interrupted)");
                }
                let mut text = StyledText::new(turn.text.clone());
                if let Some(range) = turn.spoken.and_then(|n| unsaid(&turn.text, n)) {
                    text = text.with_highlights(vec![(
                        range,
                        HighlightStyle {
                            color: Some(faint),
                            ..Default::default()
                        },
                    )]);
                }
                let speaker = h_flex()
                    .flex_none()
                    .gap(px(6.))
                    .h(px(if narrow { 16. } else { 20. }))
                    .pr(px(6.))
                    .text_size(px(if narrow { 11. } else { 12. }))
                    .text_color(look::ink::muted(cx))
                    .child(self.speaker_lead(turn.speaker, still, cx))
                    .child(div().min_w_0().truncate().child(name));
                let said = h_flex()
                    .flex_wrap()
                    .items_end()
                    .min_w_0()
                    .w_full()
                    .child(
                        div()
                            .min_w_0()
                            .max_w_full()
                            .whitespace_normal()
                            .text_color(cx.theme().foreground)
                            .child(text),
                    )
                    .when(turn.interrupted, |this| {
                        this.child(
                            div()
                                .ml(px(4.))
                                .h(px(18.))
                                .px(px(6.))
                                .rounded(corner::sm(cx))
                                .bg(look::ink::wash_strong(cx))
                                .text_size(px(11.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::muted(cx))
                                .child("Interrupted"),
                        )
                    });
                let row = if narrow {
                    v_flex().child(speaker).child(said)
                } else {
                    h_flex()
                        .items_start()
                        .child(div().w(px(72.)).flex_none().child(speaker))
                        .child(div().flex_1().min_w_0().child(said))
                };
                row.id(self.key(format!("turn-{}", turn.id())))
                    .role(if announce == Some(ix) {
                        Role::Status
                    } else {
                        Role::Label
                    })
                    .aria_label(label)
                    .test_support()
            }))
            .into_any_element()
    }

    pub(super) fn render_lanes(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let narrow = self.width.get() > 0. && self.width.get() < NARROW;
        let name_w = if narrow { 22. } else { 72. };
        let track_w = (self.width.get() - 40. - name_w).max(0.);
        let person_ink = look::ink::muted(cx);
        let agent_ink = self.agent_color(cx);
        // The idle line: small light squares, two pixels across.
        let dot = {
            let mark = look::ink::faint_mark(cx);
            mark.alpha(mark.a * 0.3)
        };
        let bars: Vec<(f32, f32)> = self.bars.iter().copied().collect();
        let moving = !self.paused && self.status != VoiceStatus::Ended && !still;
        let last_tick = self.last_tick;
        let thinking = self.status == VoiceStatus::Thinking && !still;
        let started = Instant::now();
        let lanes = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let w = f32::from(bounds.size.width);
                let x0 = f32::from(bounds.origin.x);
                let y0 = f32::from(bounds.origin.y);
                // The lanes glide left between bars.
                let glide = if moving {
                    (last_tick.elapsed().as_secs_f32() / TICK.as_secs_f32()).min(1.) * BAR
                } else {
                    0.
                };
                let fade = |x: f32| (x / (w * 0.18)).clamp(0., 1.);
                let shine = if thinking {
                    Some((started.elapsed().as_secs_f32() / 1.2).fract() * w)
                } else {
                    None
                };
                for (lane_y, ink) in [(PERSON_Y, person_ink), (AGENT_Y, agent_ink)] {
                    let mut x = 0.;
                    while x < w {
                        let glow = shine
                            .filter(|_| lane_y == AGENT_Y)
                            .map_or(0., |s| (1. - (x - s).abs() / 40.).max(0.));
                        let color = if glow > 0. {
                            agent_ink.opacity(glow)
                        } else {
                            dot
                        };
                        let mut p = PathBuilder::fill();
                        p.add_polygon(
                            &[
                                point(px(x0 + x), px(y0 + lane_y - 1.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y - 1.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y + 1.)),
                                point(px(x0 + x), px(y0 + lane_y + 1.)),
                            ],
                            true,
                        );
                        if let Ok(p) = p.build() {
                            window.paint_path(p, color.opacity(fade(x)));
                        }
                        x += BAR;
                    }
                    let n = bars.len();
                    for (i, pair) in bars.iter().enumerate() {
                        let level = if lane_y == PERSON_Y { pair.0 } else { pair.1 };
                        if level < 0.04 {
                            continue;
                        }
                        let from_right = (n - 1 - i) as f32;
                        let x = w - BAR - from_right * BAR - glide + BAR;
                        if x < 0. || x > w {
                            continue;
                        }
                        // The newest bar grows in from the line.
                        let grow = if i == n - 1 && moving {
                            (last_tick.elapsed().as_secs_f32() / 0.25).min(1.)
                        } else {
                            1.
                        };
                        let h = (2. + level * 18.) * grow;
                        let mut p = PathBuilder::fill();
                        p.add_polygon(
                            &[
                                point(px(x0 + x), px(y0 + lane_y - h / 2.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y - h / 2.)),
                                point(px(x0 + x + 2.), px(y0 + lane_y + h / 2.)),
                                point(px(x0 + x), px(y0 + lane_y + h / 2.)),
                            ],
                            true,
                        );
                        if let Ok(p) = p.build() {
                            window.paint_path(p, ink.opacity(fade(x)));
                        }
                    }
                }
            },
        )
        .size_full();
        let lanes = div().absolute().top_0().left_0().size_full().child(lanes);
        let lanes = if moving || thinking {
            lanes
                .with_animation(
                    self.key("glide"),
                    Animation::new(Duration::from_secs(1)).repeat(),
                    |this, _| this,
                )
                .into_any_element()
        } else {
            lanes.into_any_element()
        };

        // The pause labels: done ones where the gap was, the live one at the
        // front while the agent thinks.
        let x_of = |tick: u64, ticks: u64| track_w - (ticks.saturating_sub(tick)) as f32 * BAR;
        let mut labels: Vec<AnyElement> = Vec::new();
        let ticks = self.ticks;
        for (ix, pause) in self.pauses.clone().into_iter().enumerate() {
            let Some(turn) = self.turns.iter().find(|t| t.id == pause.turn) else {
                continue;
            };
            let (Some(total), Some(latency)) = (turn.response_ms, turn.latency) else {
                continue;
            };
            let mid = (x_of(pause.from, ticks) + x_of(pause.to, ticks)) / 2.;
            if mid < 30. || mid > track_w {
                continue;
            }
            self.rendered_details.push(pause.focus.clone());
            let slow = total > self.budget;
            labels.push(self.render_pause_label(
                ix,
                mid,
                total,
                Some((latency, pause.focus)),
                slow,
                window,
                cx,
            ));
        }
        if let (Some(live), Some((_, from))) = (self.live_ms(), self.thinking_since)
            && let Some(x) = live_label_x(
                (x_of(self.last_voice.min(from), ticks) + track_w) / 2.,
                track_w,
            )
        {
            labels.push(self.render_pause_label(
                usize::MAX,
                x,
                live,
                None,
                live > self.budget,
                window,
                cx,
            ));
        }

        let name = |speaker: Speaker, y: f32| {
            let label = match speaker {
                Speaker::Agent => self.agent_name.clone(),
                Speaker::Person => self.person.clone(),
            };
            h_flex()
                .absolute()
                .left_0()
                .top(px(y - 8.))
                .max_w(px(66.))
                .gap(px(6.))
                .text_body()
                .text_color(look::ink::muted(cx))
                .child(self.speaker_lead(speaker, still, cx))
                .when(!narrow, |this| {
                    this.child(div().min_w_0().truncate().child(label))
                })
        };
        let _ = theme;
        h_flex()
            .relative()
            .mt(px(16.))
            .h(px(LANES_H))
            .child(name(Speaker::Person, PERSON_Y))
            .child(name(Speaker::Agent, AGENT_Y))
            .child(
                div()
                    .relative()
                    .ml(px(name_w))
                    .flex_1()
                    .h_full()
                    .child(lanes)
                    .children(labels),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_pause_label(
        &mut self,
        ix: usize,
        x: f32,
        total: u32,
        breakdown: Option<(VoiceLatency, FocusHandle)>,
        slow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let red = theme.danger;
        let blue = self.agent_color(cx);
        let open = breakdown
            .as_ref()
            .is_some_and(|(_, focus)| self.open_pause.as_ref() == Some(focus));
        let (fg, bg) = if slow {
            (red, red.opacity(0.14))
        } else if breakdown.is_none() {
            (blue, theme.transparent)
        } else {
            (look::ink::muted(cx), theme.transparent)
        };
        let colors = self.part_colors(cx);
        let budget = self.budget;
        let tag = breakdown.as_ref().filter(|_| open).map(|(latency, _)| {
            let total = latency.total();
            let (verdict, _) = against(total, budget);
            deferred(
                v_flex()
                    .absolute()
                    .bottom(px(26.))
                    .left(px(-92. + 20.))
                    .w(px(184.))
                    .pt(px(7.))
                    .px(px(10.))
                    .pb(px(8.))
                    .rounded(corner::lg(cx))
                    .bg(theme.foreground)
                    .text_color(theme.background)
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .shadow(look::surface::floating(cx))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(div().font_weight(FontWeight::MEDIUM).child(ms(total)))
                            .child(div().opacity(0.66).child(verdict)),
                    )
                    .child(
                        v_flex()
                            .mt(px(6.))
                            .pt(px(6.))
                            .gap(px(3.))
                            .border_t(px(0.5))
                            .border_color(theme.background.opacity(0.2))
                            .children(latency.parts().into_iter().enumerate().map(
                                |(i, (name, value))| {
                                    h_flex()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .size(px(6.))
                                                .rounded(corner::hair(cx))
                                                .bg(colors[i]),
                                        )
                                        .child(div().flex_1().opacity(0.72).child(name))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(share(value, total)),
                                        )
                                },
                            )),
                    ),
            )
            .with_priority(1)
        });
        div()
            .absolute()
            .top(px((PERSON_Y + AGENT_Y) / 2. - 9.))
            .left(px(x - 34.))
            .w(px(68.))
            .flex()
            .justify_center()
            .child(
                div()
                    .id(self.key(format!("pause-{ix}")))
                    .test_support()
                    .relative()
                    .h(px(18.))
                    .px(px(5.))
                    .rounded(corner::sm(cx))
                    .bg(bg)
                    .text_color(fg)
                    .text_size(px(11.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .when_some(breakdown, |this, (latency, focus)| {
                        let hover_focus = focus.clone();
                        this.track_focus(&focus)
                            .role(Role::Button)
                            .aria_label(spoken_pause(&latency, budget))
                            .aria_expanded(open)
                            .pressable(true)
                            .when(focus.is_focused(window), |this| {
                                this.focus_ring_style(window, cx)
                            })
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.open_pause = Some(hover_focus.clone());
                                } else if this.open_pause.as_ref() == Some(&hover_focus) {
                                    this.open_pause = None;
                                }
                                cx.notify();
                            }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_pause = (this.open_pause.as_ref() != Some(&focus))
                                    .then(|| focus.clone());
                                cx.notify();
                            }))
                    })
                    .child(ms(total))
                    .children(tag),
            )
            .into_any_element()
    }
}
