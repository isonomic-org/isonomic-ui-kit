use super::*;

impl AgentFinder {
    pub(super) fn render_quick_look(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = Presence::new("finder-quick-look", self.quick_look.is_some())
            .transition(over(260, ease_out()))
            .sample(window, cx);
        if !shown.should_render() {
            return None;
        }
        let id = self.quick_look.clone()?;
        let (file, _) = find_file(&self.agents, &id)?;
        let theme = cx.theme().clone();
        let quiet = theme.muted_foreground;
        let line = look::ink::hairline(cx);
        let code = look::ink::wash(cx);
        let mono = theme.mono_font_family.clone();
        let section = |head: &'static str, body: SharedString, bad: bool| {
            v_flex()
                .child(
                    div()
                        .mb(px(6.))
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .font_semibold()
                        .text_color(quiet)
                        .child(head),
                )
                .child(
                    div()
                        .py(px(10.))
                        .px(px(12.))
                        .rounded(corner::lg(cx))
                        .bg(if bad { theme.danger.opacity(0.1) } else { code })
                        .text_color(if bad { theme.danger } else { theme.foreground })
                        .font_family(mono.clone())
                        .text_size(px(11.5))
                        .line_height(px(17.))
                        .child(body),
                )
        };
        let sub = [Some(file.kind_word()), file.size.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        let close = {
            let this = cx.entity().downgrade();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                _ = this.update(cx, |this, cx| {
                    this.quick_look = None;
                    cx.notify();
                });
            }
        };
        let empty = file.request.is_none() && file.response.is_none();
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .bg(theme.overlay)
                .opacity(shown.progress)
                .child(
                    v_flex()
                        .id("finder-quick-look-card")
                        .test_support()
                        .role(Role::Dialog)
                        .aria_label(format!("Quick look: {}", file.name))
                        .w(px(480.))
                        .max_w_full()
                        .max_h_full()
                        .overflow_hidden()
                        .rounded(corner::xl(cx))
                        .bg(theme.popover)
                        .shadow(look::surface::floating(cx))
                        .mt(px(12. * (1. - shown.progress)))
                        .child(
                            h_flex()
                                .flex_none()
                                .gap(px(8.))
                                .h(px(46.))
                                .pl(px(14.))
                                .pr(px(8.))
                                .border_b(px(0.5))
                                .border_color(line)
                                .child(document_art(file, 16., cx))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(13.))
                                                .line_height(px(16.))
                                                .font_semibold()
                                                .child(file.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.))
                                                .line_height(px(14.))
                                                .text_color(quiet)
                                                .child(sub),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("finder-quick-look-close")
                                        .role(Role::Button)
                                        .aria_label("Close")
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(28.))
                                        .rounded(corner::md(cx))
                                        .text_color(look::ink::muted(cx))
                                        .hover(|this| this.bg(look::ink::wash(cx)))
                                        .pressable(true)
                                        .on_click(close)
                                        .child(Icon::new(AssetIcon::Close).size(px(16.))),
                                ),
                        )
                        .child(
                            v_flex()
                                .id("finder-quick-look-body")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .gap(px(14.))
                                .p(px(14.))
                                .when_some(file.request.clone(), |this, request| {
                                    this.child(section("Request", request, false))
                                })
                                .when_some(file.response.clone(), |this, response| {
                                    this.child(section("Response", response, file.failed))
                                })
                                .when(empty, |this| {
                                    this.child(
                                        div()
                                            .py(px(18.))
                                            .text_center()
                                            .text_color(look::ink::muted(cx))
                                            .child("Nothing was recorded for this call."),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .flex_none()
                                .gap(px(8.))
                                .min_h(px(36.))
                                .px(px(14.))
                                .border_t(px(0.5))
                                .border_color(line)
                                .text_caption()
                                .text_color(look::ink::muted(cx))
                                .children(
                                    file.tool
                                        .clone()
                                        .map(|tool| div().font_family(mono.clone()).child(tool)),
                                )
                                .children(
                                    file.duration
                                        .clone()
                                        .map(|d| div().text_color(quiet).child(d)),
                                )
                                .child(
                                    h_flex()
                                        .ml_auto()
                                        .gap(px(5.))
                                        .when(file.failed, |this| this.text_color(theme.danger))
                                        .child(div().size(px(6.)).rounded_full_style(cx).bg(
                                            if file.failed {
                                                theme.danger
                                            } else {
                                                theme.success
                                            },
                                        ))
                                        .child(if file.failed { "Failed" } else { "Succeeded" }),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}

impl AgentFinder {
    /// The side panel: what is selected, or the folder showing, and what it
    /// adds up to.
    pub(super) fn render_details(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let line = look::ink::hairline(cx);
        let row = |label: &'static str, value: SharedString, color: Option<Hsla>| {
            h_flex()
                .h(px(28.))
                .gap_2()
                .border_b(px(0.5))
                .border_color(line)
                .text_caption()
                .child(div().flex_none().text_color(quiet).child(label))
                .child(div().flex_1())
                // A failed count carries a dot of its colour before it.
                .when_some(color, |this, color| {
                    this.child(
                        div()
                            .flex_none()
                            .size(px(6.))
                            .rounded_full_style(cx)
                            .bg(color),
                    )
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_right()
                        .when_some(color, |this, color| this.text_color(color))
                        .child(value),
                )
        };
        let agent = match &self.selected {
            Some(FinderItem::Agent(id)) => find(&self.agents, id),
            Some(FinderItem::File(_)) => None,
            None => self.path.last().and_then(|id| find(&self.agents, id)),
        };
        let file = match &self.selected {
            Some(FinderItem::File(id)) => find_file(&self.agents, id),
            _ => None,
        };
        let totals = |agents: &[FinderAgent], own: (usize, usize, u64)| {
            let (count, calls, failed, tokens) = run_totals(agents);
            let failed = failed + own.1;
            vec![
                row("Agents", count.to_string().into(), None),
                row("Tool calls", (calls + own.0).to_string().into(), None),
                row(
                    "Failed calls",
                    failed.to_string().into(),
                    (failed > 0).then_some(theme.danger),
                ),
                row("Tokens", format_tokens(tokens + own.2).into(), None),
            ]
        };
        let (art, name, note, words, heading, rows): (
            AnyElement,
            SharedString,
            SharedString,
            Option<SharedString>,
            &'static str,
            Vec<Div>,
        ) = if let Some((file, owner)) = file {
            let mut rows = vec![row("Agent", owner.name.clone(), None)];
            rows.extend(file.tool.clone().map(|tool| row("Tool", tool, None)));
            rows.extend(file.size.clone().map(|size| row("Size", size, None)));
            rows.extend(file.duration.clone().map(|time| row("Took", time, None)));
            if file.failed {
                rows.push(row("Result", "Failed".into(), Some(theme.danger)));
            }
            (
                document_art(file, 76., cx).into_any_element(),
                file.name.clone(),
                file.kind_word(),
                None,
                "This call",
                rows,
            )
        } else if let Some(agent) = agent {
            let failed = agent.files.iter().filter(|file| file.failed).count();
            let mut rows: Vec<Div> = agent
                .model
                .clone()
                .map(|model| row("Model", model, None))
                .into_iter()
                .collect();
            rows.extend(totals(
                &agent.children,
                (agent.files.len(), failed, agent.tokens.unwrap_or(0)),
            ));
            (
                folder_art(84., Some(&agent.name), cx).into_any_element(),
                agent.name.clone(),
                match agent.status {
                    FinderStatus::Idle => holds(agent).into(),
                    status => format!("{}, {}", status.word(), holds(agent)).into(),
                },
                agent.task.clone(),
                "This agent",
                rows,
            )
        } else {
            (
                folder_art(84., Some(&self.title), cx).into_any_element(),
                self.title.clone(),
                count_line(&self.agents, 0).into(),
                self.subtitle.clone(),
                "This run",
                totals(&self.agents, (0, 0, 0)),
            )
        };
        div()
            .id("finder-details")
            .role(Role::Group)
            .aria_label(format!("Details of {name}"))
            .flex_none()
            .w(px(196.))
            .overflow_y_scroll()
            .border_l(px(0.5))
            .border_color(line)
            .px(px(14.))
            .pt(px(22.))
            .pb_3()
            .child(
                v_flex()
                    .items_center()
                    .text_center()
                    .child(art)
                    .child(div().mt_3().w_full().text_label().child(name))
                    .child(div().w_full().text_caption().text_color(quiet).child(note))
                    .children(words.map(|words| {
                        div()
                            .mt_2()
                            .w_full()
                            .text_caption()
                            .text_color(quiet)
                            .child(words)
                    })),
            )
            .child(div().mt_4().mb_1().text_label_small().child(heading))
            .children(rows)
    }
}
