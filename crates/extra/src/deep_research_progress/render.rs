use super::*;

impl DeepResearchProgress {
    pub(super) fn render_foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let [read, found, cites, words, written] = tally(&self.sources, &self.sections);
        let stacked = self.stacked();
        let stat = |icon: AssetIcon, label: &'static str, value: AnyElement| {
            h_flex()
                .flex_none()
                .gap(px(6.))
                .id(self.key(format!("stat-{label}")))
                .role(Role::Group)
                .child(
                    Icon::new(icon)
                        .size(px(14.))
                        .text_color(look::ink::muted(cx)),
                )
                .when(!stacked, |this| {
                    this.child(
                        div()
                            .text_size(px(12.))
                            .text_color(look::ink::muted(cx))
                            .child(label),
                    )
                })
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look::ink::strong(cx))
                        .child(value),
                )
        };
        let total = self.sections.len() as u64;
        h_flex()
            .justify_between()
            .gap(px(12.))
            .min_h(px(52.))
            .py(px(8.))
            .pr(px(14.))
            .pl(px(if stacked { 14. } else { 18. }))
            .border_t(px(0.5))
            .border_color(look::ink::hairline(cx))
            .child(
                h_flex()
                    .min_w_0()
                    .gap(px(if stacked { 14. } else { 18. }))
                    .child(stat(
                        AssetIcon::Earth,
                        "Sources",
                        h_flex()
                            .gap(px(4.))
                            .child(format!("{read}"))
                            .child(
                                div()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(look::ink::muted(cx))
                                    .child(format!("/ {found}")),
                            )
                            .into_any_element(),
                    ))
                    .child(stat(
                        AssetIcon::Quotes,
                        "Citations",
                        format!("{cites}").into_any_element(),
                    ))
                    .child(stat(
                        AssetIcon::TextAlignLeft,
                        "Words",
                        RollingNumber::grouped(self.key("words"), words)
                            .line_height(px(20.))
                            .into_any_element(),
                    )),
            )
            .child(if self.status == ResearchStatus::Done && self.openable {
                Button::new(self.key("open"))
                    .small()
                    .primary()
                    .label("Open report")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ResearchEvent::Open)))
                    .into_any_element()
            } else {
                h_flex()
                    .id(self.key("ring"))
                    .role(Role::Status)
                    .aria_label(format!("{written} of {total} sections written"))
                    .flex_none()
                    .gap(px(6.))
                    .child(ring(
                        if total == 0 {
                            0.
                        } else {
                            written as f32 / total as f32
                        },
                        look::ink::hairline(cx),
                        theme.info,
                    ))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(format!("{written}/{total}")),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(look::ink::muted(cx))
                            .child("sections"),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }
}

impl Render for DeepResearchProgress {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let stacked = self.stacked();
        {
            let mut spots = self.spots.borrow_mut();
            spots.rows.truncate(self.sources.len());
            spots.sections.truncate(self.sections.len());
        }
        let head = self.render_head(still, cx);
        let sources = self.render_sources(still, window, cx);
        let sections = self.render_sections(still, window, cx);
        let foot = self.render_foot(cx);

        // The line from the source being read to the section it feeds.
        let link = (self.status == ResearchStatus::Running)
            .then(|| reading(&self.sources).zip(fed_section(&self.sources, &self.sections)))
            .flatten();
        let lights = link.is_some() && !still && !stacked;
        let phase = Rc::new(Cell::new(0.));
        let shared = phase.clone();
        let spots = self.spots.clone();
        let (blue, fill) = (theme.info, theme.background);
        let wire = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let Some((from, to)) = link else { return };
                let spots = spots.borrow();
                let (Some(Some(row)), Some(Some(sec))) =
                    (spots.rows.get(from), spots.sections.get(to))
                else {
                    return;
                };
                // A row scrolled out of the list has no line.
                if let Some(list) = spots.list {
                    let mid = row.center().y;
                    if mid < list.origin.y || mid > list.origin.y + list.size.height {
                        return;
                    }
                }
                let a = (
                    f32::from(row.origin.x + row.size.width) + 6.,
                    f32::from(row.center().y),
                );
                let b = (f32::from(sec.origin.x), f32::from(sec.center().y));
                let points = if (a.1 - b.1).abs() < 1. {
                    vec![a, b]
                } else {
                    let x = (a.0 + b.0) / 2.;
                    round_corners(&[a, (x, a.1), (x, b.1), b], 8.)
                };
                wire_stroke(&points, 1.25, blue.opacity(0.55), window);
                if lights {
                    wire_light(&points, shared.get(), blue, window);
                }
                wire_port(a, fill, blue, window);
                wire_port(b, fill, blue, window);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let wire = div().absolute().top_0().left_0().size_full().child(wire);
        let wire = if lights {
            wire.with_animation(
                self.key("light"),
                Animation::new(LIGHT).repeat(),
                move |this, t| {
                    phase.set(t);
                    this
                },
            )
            .into_any_element()
        } else {
            wire.into_any_element()
        };

        let measured = self.width.clone();
        let entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if before == 0. || (before < STACK_BELOW) != (now < STACK_BELOW) {
                    _ = entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let body = if stacked {
            v_flex()
                .gap(px(14.))
                .pt(px(12.))
                .px(px(10.))
                .pb(px(14.))
                .child(sources)
                .child(sections)
                .into_any_element()
        } else {
            let mut left = div().h_full().child(sources);
            left.style().flex_grow = Some(1.);
            left.style().flex_basis = Some(px(0.).into());
            left.style().min_size.width = Some(px(0.).into());
            let mut right = div().child(sections);
            right.style().flex_grow = Some(1.3);
            right.style().flex_basis = Some(px(0.).into());
            right.style().min_size.width = Some(px(0.).into());
            h_flex()
                .relative()
                .items_stretch()
                .gap(px(36.))
                .pt(px(12.))
                .px(px(14.))
                .pb(px(14.))
                .child(left)
                .child(right)
                .child(wire)
                .into_any_element()
        };

        let announce = now_line(&self.sources, &self.sections, self.status);
        v_flex()
            .id(self.key("root"))
            .role(Role::Region)
            .aria_label(format!("Deep research: {}", self.question))
            .relative()
            .w_full()
            .rounded(corner::xl(cx))
            .bg(theme.background)
            .shadow(look::surface::resting(cx))
            .text_body()
            .text_color(theme.foreground)
            .child(ruler)
            .child(head)
            .child(body)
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
