use super::*;

impl ResearchSource {
    /// An icon for its tile; without one the site's first letter shows.
    pub fn icon(mut self, icon: AssetIcon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl DeepResearchProgress {
    pub(super) fn render_head(&self, still: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let running = self.status == ResearchStatus::Running;
        let stacked = self.stacked();
        h_flex()
            .gap(px(8.))
            .pt(px(14.))
            .px(px(14.))
            .when(!stacked, |this| this.pl(px(18.)))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(pixel_mark(
                        self.key("mark"),
                        &self.agent_id,
                        theme.info,
                        running,
                        still,
                        3.,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.agent_name.clone()),
                    )
                    .when(!stacked, |this| {
                        this.children(self.model.clone().map(|model| {
                            h_flex()
                                .flex_shrink(1.)
                                .min_w_0()
                                .h(px(22.))
                                .pl(px(6.))
                                .pr(px(7.))
                                .gap(px(5.))
                                .rounded(corner::md(cx))
                                .bg(look::ink::wash_strong(cx))
                                .text_size(px(12.))
                                .text_color(look::ink::muted(cx))
                                .child(Icon::new(AssetIcon::ChatBot).size(px(12.)))
                                .child(div().min_w_0().truncate().child(model))
                        }))
                    }),
            )
            .child(match self.status {
                ResearchStatus::Running => div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(look::ink::muted(cx))
                    .child(clock(self.elapsed))
                    .into_any_element(),
                ResearchStatus::Done => div()
                    .flex_none()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded(corner::md(cx))
                    .bg(theme.success.opacity(0.16))
                    .text_color(crate::common::readable(
                        theme.success,
                        theme.success.opacity(0.16),
                        cx,
                    ))
                    .text_size(px(12.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::MEDIUM)
                    .child("Ready")
                    .into_any_element(),
                ResearchStatus::Stopped => div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(look::ink::muted(cx))
                    .child("Stopped")
                    .into_any_element(),
            })
            .when(running && self.stoppable, |this| {
                this.child(
                    Button::new(self.key("stop"))
                        .outline()
                        .icon(Icon::new(AssetIcon::StopFilledAlt))
                        .label("Stop")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ResearchEvent::Stop))),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_sources(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let focused = self.focus.is_focused(window);
        // A card the arrow keys showed goes once the list loses focus.
        if !focused && self.card.is_some_and(|(_, pinned)| !pinned) {
            self.card = None;
        }
        let now = reading(&self.sources);
        let stacked = self.stacked();
        let hover = look::ink::wash(cx);
        let held = look::ink::wash_strong(cx);
        let mut rows = Vec::new();
        for (ix, source) in self.sources.iter().enumerate() {
            let came = Presence::new(self.key(format!("src-{}", source.id)), true)
                .transition(over(380, ease()))
                .sample(window, cx)
                .progress;
            let status = source.status;
            // Highlight every source of the picked section, even if it is
            // queued or skipped. The status mark and strike remain independent.
            let subdued = match self.feeds_picked(source) {
                Some(feeds) => !feeds,
                None => matches!(status, SourceStatus::Queued | SourceStatus::Skipped),
            };
            let title_ink = if subdued {
                look::ink::muted(cx)
            } else {
                theme.foreground
            };
            let detail_ink = if subdued {
                crate::common::readable(theme.muted_foreground, held, cx)
            } else {
                look::ink::muted(cx)
            };
            let shows = self.card.is_some_and(|(c, _)| c == ix);
            let on_cursor = focused && self.cursor == ix;
            let entity = cx.entity().downgrade();
            rows.push(
                h_flex()
                    .id(self.key(format!("row-{}", source.id)))
                    .test_support()
                    .role(Role::ListBoxOption)
                    .aria_label(spoken_source(source))
                    .aria_selected(on_cursor)
                    .relative()
                    .flex_none()
                    .h(px(ROW_H))
                    .pl(px(6.))
                    .pr(px(8.))
                    .gap(px(10.))
                    .rounded(corner::lg(cx))
                    .cursor_pointer()
                    .top(px(-6. * (1. - came)))
                    .opacity(came)
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(held))
                    .when(shows, |this| this.bg(hover))
                    .when(status == SourceStatus::Reading, |this| {
                        this.bg(theme.info.opacity(0.14))
                    })
                    .when(on_cursor, |this| {
                        this.border_2()
                            .border_color(theme.ring)
                            .pl(px(4.))
                            .pr(px(6.))
                    })
                    .on_click(move |_: &ClickEvent, _, cx| {
                        _ = entity.update(cx, |this, cx| this.show_source(ix, cx));
                    })
                    .child(note(&self.spots, Slot::Row(ix)))
                    .child(tile(source, 24., cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(15.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .text_color(title_ink)
                                    .when(status == SourceStatus::Skipped, |this| {
                                        this.line_through()
                                    })
                                    .child(if status == SourceStatus::Reading && !still {
                                        ShimmerText::new(source.title.clone())
                                            .id(self.key(format!("shine-{}", source.id)))
                                            .into_any_element()
                                    } else {
                                        source.title.clone().into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(detail_ink)
                                    .child(source.domain.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .min_w(px(14.))
                            .h(px(14.))
                            .text_size(px(11.))
                            .text_color(detail_ink)
                            .map(|this| match status {
                                SourceStatus::Read => this.child(
                                    Icon::new(AssetIcon::Checkmark)
                                        .size(px(11.))
                                        .text_color(theme.success),
                                ),
                                SourceStatus::Reading => this.child(
                                    Spinner::new().arc().with_size(px(12.)).color(theme.info),
                                ),
                                SourceStatus::Skipped => this.child("Skipped"),
                                SourceStatus::Queued => this,
                            }),
                    )
                    .children(if shows {
                        self.render_card(ix, window, cx)
                    } else {
                        None
                    })
                    .into_any_element(),
            );
        }
        let min_rows = self.rows.min(self.sources.len().max(1)) as f32;
        let list = div()
            .id(self.key("sources"))
            .test_support()
            .track_focus(&self.focus)
            .key_context("DeepResearchSources")
            .on_key_down(cx.listener(Self::key_down))
            .role(Role::ListBox)
            .aria_label("Sources")
            .relative()
            .mt(px(4.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .map(|this| {
                if stacked {
                    this.max_h(px(184.))
                } else {
                    this.flex_grow(1.)
                        .flex_basis(px(0.))
                        .min_h(px(ROW_H * min_rows))
                }
            })
            .child(note(&self.spots, Slot::List))
            .when(self.sources.is_empty(), |this| {
                this.child(
                    div()
                        .py(px(10.))
                        .px(px(6.))
                        .text_size(px(12.))
                        .text_color(look::ink::muted(cx))
                        .child("Looking for sources…"),
                )
            })
            .children(rows);
        v_flex()
            .min_w_0()
            .child(
                h_flex()
                    .h(px(24.))
                    .px(px(6.))
                    .justify_between()
                    .text_size(px(13.))
                    .text_color(look::ink::muted(cx))
                    .child("Sources")
                    .when(now.is_some(), |this| {
                        this.child(
                            div()
                                .h(px(18.))
                                .px(px(6.))
                                .rounded(corner::sm(cx))
                                .bg(theme.info.opacity(0.14))
                                .text_color(crate::common::readable(
                                    theme.info,
                                    theme.info.opacity(0.14),
                                    cx,
                                ))
                                .text_size(px(11.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .child("Reading"),
                        )
                    }),
            )
            .child(list)
            .when(!stacked, |this| this.h_full())
            .into_any_element()
    }

    pub(super) fn render_card(
        &self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let source = self.sources.get(ix)?;
        let theme = cx.theme().clone();
        let p = Presence::new(self.key(format!("card-{ix}")), true)
            .transition(over(180, ease_out()))
            .sample(window, cx)
            .progress;
        let feeds: Vec<SharedString> = source
            .sections
            .iter()
            .filter_map(|id| self.sections.iter().find(|s| &s.id == id))
            .map(|s| s.title.clone())
            .collect();
        let quote = source.quote.clone().map(|quote| {
            let mut text = StyledText::new(quote.clone());
            if let Some(start) = source.mark.as_ref().and_then(|m| quote.find(m.as_ref())) {
                let end = start + source.mark.as_ref().map_or(0, |m| m.len());
                text = text.with_highlights(vec![(
                    start..end,
                    HighlightStyle {
                        background_color: Some(theme.warning.opacity(0.22)),
                        ..Default::default()
                    },
                )]);
            }
            text
        });
        let card = v_flex()
            .id(self.key("card"))
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("{} card", source.title))
            .absolute()
            .top(relative(1.))
            .mt(px(4. - 4. * (1. - p)))
            .left(px(-6.))
            .right(px(-6.))
            .opacity(p)
            .gap(px(10.))
            .p(px(12.))
            .rounded(corner::xl(cx))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow(look::surface::floating(cx))
            .cursor_default()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .gap(px(10.))
                    .min_w_0()
                    .child(tile(source, 24., cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(16.))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(source.title.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(look::ink::muted(cx))
                                    .child(source.domain.clone()),
                            ),
                    ),
            )
            .children(quote.map(|text| {
                div()
                    .py(px(8.))
                    .px(px(10.))
                    .rounded(corner::lg(cx))
                    .bg(look::ink::wash(cx))
                    .shadow(look::surface::well(cx))
                    .text_size(px(12.5))
                    .line_height(px(19.))
                    .text_color(theme.foreground)
                    .line_clamp(4)
                    .text_ellipsis()
                    .child(text)
            }))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(look::ink::muted(cx))
                    .child(if feeds.is_empty() {
                        "Feeds no section yet"
                    } else {
                        "Feeds"
                    })
                    .children(feeds.into_iter().map(|title| {
                        div()
                            .max_w_full()
                            .truncate()
                            .px(px(6.))
                            .rounded(corner::sm(cx))
                            .bg(look::ink::wash_strong(cx))
                            .text_size(px(11.5))
                            .line_height(px(18.))
                            .child(title)
                    })),
            );
        Some(deferred(card).with_priority(1).into_any_element())
    }
}
