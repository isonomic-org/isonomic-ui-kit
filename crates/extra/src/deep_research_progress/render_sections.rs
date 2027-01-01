use super::*;

// A queued section is still interactive. Mute its title once and leave
// the number and summary at their own muted ink.
pub(super) fn section_text(status: SectionStatus, cx: &App) -> isonomic_ui::Div {
    let title = match status {
        SectionStatus::Queued => look::ink::muted(cx),
        SectionStatus::Writing | SectionStatus::Done => look::ink::strong(cx),
    };
    v_flex().flex_1().min_w_0().gap(px(1.)).text_color(title)
}

impl DeepResearchProgress {
    pub(super) fn render_sections(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let stacked = self.stacked();
        let running = self.status == ResearchStatus::Running;
        let mut cards = Vec::new();
        for ix in 0..self.sections.len() {
            let section = self.sections[ix].clone();
            let status = section.status;
            let writing = status == SectionStatus::Writing && running;
            let dig = self.digging && running && status != SectionStatus::Done;
            let dig_handle = dig.then(|| self.deeper_handle(&section.id, cx));
            let dig_focused = dig_handle.as_ref().is_some_and(|h| h.is_focused(window));
            let sec_handle = self.section_handle(&section.id, cx);
            let group: SharedString = format!("drp-sec-{}-{}", self.agent_id, section.id).into();
            let cites: Vec<&ResearchSource> = section
                .cites
                .iter()
                .filter_map(|id| self.sources.iter().find(|s| &s.id == id))
                .collect();
            let extra = cites.len().saturating_sub(CITES);
            let check = Presence::new(
                self.key(format!("check-{}", section.id)),
                status == SectionStatus::Done,
            )
            .transition(over(360, ease()))
            .sample(window, cx)
            .progress;
            let summary: SharedString = match (&section.summary, status) {
                (Some(s), _) if !s.trim().is_empty() => s.clone(),
                (_, SectionStatus::Writing) => "Writing…".into(),
                (_, SectionStatus::Queued) => "Waiting for sources".into(),
                _ => "Written".into(),
            };
            let blue = theme.info;
            let entity = cx.entity().downgrade();
            let section_id = section.id.clone();
            let sec_focused = sec_handle.is_focused(window);
            let picked = self.picked.as_ref() == Some(&section.id);
            // The card's own fill, which its hover and press tint lie over.
            let rest = if picked {
                look::mix(theme.background, blue, 0.08)
            } else {
                match status {
                    SectionStatus::Queued if !writing => isonomic_ui::transparent_black(),
                    _ if writing => look::mix(theme.background, blue, 0.04),
                    _ => theme.background,
                }
            };
            let pick = {
                let entity = entity.clone();
                let id = section.id.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    _ = entity.update(cx, |this, cx| {
                        this.picked = (this.picked.as_ref() != Some(&id)).then(|| id.clone());
                        cx.notify();
                    });
                }
            };
            let unpick = {
                let entity = entity.clone();
                let handle = sec_handle.clone();
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if event.keystroke.key != "escape"
                        || event.keystroke.modifiers.modified()
                        || !handle.is_focused(window)
                    {
                        return;
                    }
                    let changed = entity
                        .update(cx, |this, cx| {
                            let had = this.picked.take().is_some();
                            if had {
                                cx.notify();
                            }
                            had
                        })
                        .unwrap_or(false);
                    if changed {
                        cx.stop_propagation();
                    }
                }
            };
            let section_words = format!("Section {}: {}, {}", ix + 1, section.title, summary);
            cards.push(
                h_flex()
                    .id(self.key(format!("sec-{}", section.id)))
                    .group(group.clone())
                    .track_focus(&sec_handle)
                    .role(Role::Button)
                    .aria_label(section_words)
                    .aria_toggled(if picked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .cursor_pointer()
                    .on_click(pick)
                    .on_key_down(unpick)
                    .relative()
                    .items_start()
                    .gap(px(10.))
                    .min_h(px(56.))
                    .pt(px(10.))
                    .pr(px(10.))
                    .pb(px(10.))
                    .pl(px(12.))
                    .rounded(corner::container(cx))
                    .map(|this| match status {
                        SectionStatus::Queued if !writing => this.shadow(vec![BoxShadow {
                            color: look::ink::hairline(cx),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: px(1.),
                            inset: true,
                        }]),
                        _ if writing => {
                            this.bg(look::mix(theme.background, blue, 0.04))
                                .shadow(vec![
                                    BoxShadow {
                                        color: blue.opacity(0.3),
                                        offset: point(px(0.), px(0.)),
                                        blur_radius: px(0.),
                                        spread_radius: px(0.5),
                                        inset: false,
                                    },
                                    BoxShadow {
                                        color: blue.opacity(0.18),
                                        offset: point(px(0.), px(2.)),
                                        blur_radius: px(4.),
                                        spread_radius: px(-2.),
                                        inset: false,
                                    },
                                ])
                        }
                        _ => this.bg(theme.background).shadow(look::surface::resting(cx)),
                    })
                    .when(picked, |this| this.bg(rest))
                    .press_tint_on(rest, cx)
                    .when(sec_focused, |this| this.focus_ring_style(window, cx))
                    .child(note(&self.spots, Slot::Section(ix)))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .w(px(16.))
                            .h(px(20.))
                            .map(|this| match status {
                                SectionStatus::Done => this.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(16. * (0.5 + 0.5 * check)))
                                        .opacity(check)
                                        .rounded_full_style(cx)
                                        .bg(theme.success.opacity(0.18))
                                        .child(
                                            Icon::new(AssetIcon::Checkmark)
                                                .size(px(10.))
                                                .text_color(theme.success),
                                        ),
                                ),
                                SectionStatus::Writing if running => {
                                    this.child(Spinner::new().arc().with_size(px(12.)).color(blue))
                                }
                                _ => this.child(dashed(look::ink::faint_mark(cx))),
                            }),
                    )
                    .child(
                        section_text(status, cx)
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .when(dig && !stacked, |this| this.pr(px(0.)))
                                    .when(dig && stacked, |this| this.pr(px(22.)))
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_color(look::ink::muted(cx))
                                            .child(format!("{}", ix + 1)),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(if writing && !still {
                                                ShimmerText::new(section.title.clone())
                                                    .id(self
                                                        .key(format!("sec-shine-{}", section.id)))
                                                    .into_any_element()
                                            } else {
                                                section.title.clone().into_any_element()
                                            }),
                                    )
                                    .when(section.deeper, |this| {
                                        this.child(
                                            div()
                                                .flex_none()
                                                .px(px(6.))
                                                .rounded(corner::sm(cx))
                                                .bg(blue.opacity(0.14))
                                                .text_color(blue)
                                                .text_size(px(11.))
                                                .line_height(px(18.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child("Deeper"),
                                        )
                                    })
                                    .when(section.words > 0 && !stacked, |this| {
                                        this.child(
                                            h_flex()
                                                .flex_none()
                                                .ml_auto()
                                                .pl(px(6.))
                                                .gap(px(3.))
                                                .text_size(px(13.))
                                                .text_color(look::ink::muted(cx))
                                                .when(dig, |this| {
                                                    this.group_hover(group.clone(), |s| {
                                                        s.opacity(0.)
                                                    })
                                                    .when(dig_focused, |this| this.opacity(0.))
                                                })
                                                .child(
                                                    RollingNumber::grouped(
                                                        self.key(format!("words-{}", section.id)),
                                                        section.words,
                                                    )
                                                    .line_height(px(20.)),
                                                )
                                                .child("words"),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .h(px(20.))
                                    .gap(px(10.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.))
                                            .line_height(px(18.))
                                            .text_color(look::ink::muted(cx))
                                            .child(summary),
                                    )
                                    .when(!cites.is_empty(), |this| {
                                        this.child(
                                            h_flex()
                                                .flex_none()
                                                .id(self.key(format!("cites-{}", section.id)))
                                                .role(Role::Group)
                                                .aria_label(format!("{} citations", cites.len()))
                                                .children(cites.iter().take(CITES).enumerate().map(
                                                    |(i, source)| {
                                                        let came = Presence::new(
                                                            self.key(format!(
                                                                "cite-{}-{}",
                                                                section.id, source.id
                                                            )),
                                                            true,
                                                        )
                                                        .transition(over(520, ease()))
                                                        .sample(window, cx)
                                                        .progress;
                                                        let at = self
                                                            .sources
                                                            .iter()
                                                            .position(|s| s.id == source.id);
                                                        let entity = entity.clone();
                                                        let ring = |color: Hsla| {
                                                            vec![BoxShadow {
                                                                color,
                                                                offset: point(px(0.), px(0.)),
                                                                blur_radius: px(0.),
                                                                spread_radius: px(1.5),
                                                                inset: false,
                                                            }]
                                                        };
                                                        let (lit, held) =
                                                            (ring(blue.opacity(0.55)), ring(blue));
                                                        // A Tab stop of its own, so Enter and
                                                        // Space open the source too.
                                                        let cite_focus = window
                                                            .use_keyed_state(
                                                                self.key(format!(
                                                                    "cite-focus-{}-{}",
                                                                    section.id, source.id
                                                                )),
                                                                cx,
                                                                |_, cx| {
                                                                    cx.focus_handle().tab_stop(true)
                                                                },
                                                            )
                                                            .read(cx)
                                                            .clone();
                                                        let cite_ring = cite_focus
                                                            .is_focused(window)
                                                            && window.last_input_was_keyboard();
                                                        div()
                                                            .id(self.key(format!(
                                                                "cite-tile-{}-{}",
                                                                section.id, source.id
                                                            )))
                                                            .track_focus(&cite_focus)
                                                            .role(Role::Link)
                                                            .aria_label(format!(
                                                                "Show {}",
                                                                source.title
                                                            ))
                                                            .cursor_pointer()
                                                            .hover(move |s| s.shadow(lit))
                                                            .active(move |s| s.shadow(held))
                                                            .on_click(
                                                                move |_: &ClickEvent, _, cx| {
                                                                    cx.stop_propagation();
                                                                    if let Some(at) = at {
                                                                        _ = entity.update(
                                                                            cx,
                                                                            |this, cx| {
                                                                                this.show_source(
                                                                                    at, cx,
                                                                                )
                                                                            },
                                                                        );
                                                                    }
                                                                },
                                                            )
                                                            .relative()
                                                            .when(i > 0, |this| this.ml(px(-5.)))
                                                            .left(px(-14. * (1. - came)))
                                                            .top(px(-10. * (1. - came)))
                                                            .opacity(came)
                                                            .rounded(corner::md(cx))
                                                            .shadow(vec![BoxShadow {
                                                                color: theme.background,
                                                                offset: point(px(0.), px(0.)),
                                                                blur_radius: px(0.),
                                                                spread_radius: px(1.5),
                                                                inset: false,
                                                            }])
                                                            .when(cite_ring, |this| {
                                                                this.focus_ring_style(window, cx)
                                                            })
                                                            .child(tile(source, 18., cx))
                                                    },
                                                ))
                                                .when(extra > 0, |this| {
                                                    this.child(
                                                        div()
                                                            .ml(px(4.))
                                                            .text_size(px(11.5))
                                                            .text_color(look::ink::muted(cx))
                                                            .child(format!("+{extra}")),
                                                    )
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .children(dig_handle.map(|handle| {
                        div()
                            .id(self.key(format!("dig-{}", section.id)))
                            .test_support()
                            .track_focus(&handle)
                            .role(Role::Button)
                            .aria_label(format!("Dig deeper into {}", section.title))
                            .absolute()
                            .top(px(9.))
                            .right(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .rounded(corner::md(cx))
                            .cursor_pointer()
                            .text_color(look::ink::muted(cx))
                            .when(!stacked && !dig_focused, |this| {
                                this.opacity(0.)
                                    .group_hover(group.clone(), |s| s.opacity(1.))
                            })
                            .press_tint(cx)
                            .when(dig_focused, |this| this.focus_ring_style(window, cx))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                let id = section_id.clone();
                                _ = entity.update(cx, |_, cx| cx.emit(ResearchEvent::Deeper(id)));
                            })
                            .child(Icon::new(AssetIcon::ZoomIn).size(px(13.)))
                    }))
                    .into_any_element(),
            );
        }
        v_flex()
            .min_w_0()
            .child(
                h_flex()
                    .h(px(24.))
                    .px(px(6.))
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(look::ink::muted(cx))
                    .child(Icon::new(AssetIcon::Report).size(px(13.)))
                    .child("Report"),
            )
            .child(v_flex().mt(px(4.)).gap(px(6.)).children(cards))
            .into_any_element()
    }
}
