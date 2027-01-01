use super::*;

impl WorkbenchFile {
    /// Its icon and the icon's color.
    pub fn icon(mut self, icon: AssetIcon, color: Hsla) -> Self {
        self.icon = Some(icon);
        self.color = Some(color);
        self
    }
}

impl AgentWorkbench {
    pub(super) fn render_user(&self, cx: &App) -> AnyElement {
        card(cx)
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(12.))
            .px(px(14.))
            .pb(px(14.))
            .child(note(&self.spots, Slot::User))
            .child(
                h_flex()
                    .gap(px(8.))
                    .min_w_0()
                    .child(
                        Avatar::new()
                            .name(self.user.name.clone())
                            .with_size(px(26.)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.user.name.clone()),
                    ),
            )
            .child(
                well(cx)
                    .py(px(8.))
                    .px(px(10.))
                    .rounded_tl(corner::sm(cx))
                    .rounded_tr(corner::container(cx))
                    .rounded_b(corner::container(cx))
                    .child(
                        div()
                            .text_body()
                            .text_color(cx.theme().foreground)
                            .line_clamp(4)
                            .text_ellipsis()
                            .child(self.user.message.clone()),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_agent(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let running = running_step(&self.steps, self.done).map(|s| s.id.clone());
        let busy = running.is_some();
        let state = agent_state(&self.steps, self.done);
        let chip = h_flex()
            .flex_none()
            .h(px(22.))
            .px(px(8.))
            .rounded(corner::md(cx))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .map(|this| match state {
                "Done" => this
                    .gap(px(4.))
                    .bg(theme.success.opacity(0.16))
                    .text_color(crate::common::readable(
                        theme.success,
                        theme.success.opacity(0.16),
                        cx,
                    ))
                    .child(
                        Icon::new(AssetIcon::Checkmark)
                            .size(px(12.))
                            .text_color(theme.success),
                    ),
                "Working" => this
                    .gap(px(6.))
                    .bg(theme.info.opacity(0.16))
                    .text_color(crate::common::readable(
                        theme.info,
                        theme.info.opacity(0.16),
                        cx,
                    ))
                    .when(busy, |this| {
                        this.child(Spinner::new().arc().with_size(px(12.)).color(theme.info))
                    }),
                _ => this
                    .bg(look::ink::wash_strong(cx))
                    .text_color(look::ink::muted(cx)),
            })
            .child(state);

        let shown = shown_steps(&self.steps);
        let mut rows: Vec<AnyElement> = Vec::new();
        if shown.is_empty() {
            rows.push(
                h_flex()
                    .h(px(24.))
                    .text_color(look::ink::muted(cx))
                    .child("Waiting for a request")
                    .into_any_element(),
            );
        }
        for step in shown {
            let live = running.as_ref() == Some(&step.id);
            let came = Presence::new(self.key(format!("step-{}", step.id), cx), true)
                .transition(over(320, ease()))
                .sample(window, cx)
                .progress;
            let text = step_text(step, self.done);
            rows.push(
                h_flex()
                    .id(self.key(format!("row-{}", step.id), cx))
                    .role(Role::Label)
                    .aria_label(if live {
                        format!("{text}, running")
                    } else {
                        text.to_string()
                    })
                    .relative()
                    .top(px(-8. * (1. - came)))
                    .opacity(came)
                    .h(px(24.))
                    .gap(px(8.))
                    .min_w_0()
                    .child(step_mark(live, 12., cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if live {
                                theme.foreground
                            } else {
                                look::ink::muted(cx)
                            })
                            .child(if live && !still {
                                ShimmerText::new(text)
                                    .id(self.key(format!("shine-{}", step.id), cx))
                                    .into_any_element()
                            } else {
                                text.into_any_element()
                            }),
                    )
                    .children(step_logo(step.at.as_ref(), &self.tools, cx))
                    .into_any_element(),
            );
        }

        let name = self.agent.name.clone();
        let base = card(cx)
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(12.))
            .px(px(14.))
            .pb(px(14.))
            .child(note(&self.spots, Slot::Agent))
            .child(
                h_flex()
                    .gap(px(8.))
                    .min_w_0()
                    .child(tile(26., 7., cx).child(pixel_mark(
                        self.key("mark", cx),
                        &self.agent.id,
                        theme.info,
                        busy,
                        still,
                        3.,
                    )))
                    .child(who(name.clone(), self.agent.subtitle.clone(), cx))
                    .child(chip),
            )
            .child(
                well(cx)
                    .id(self.key("work", cx))
                    .role(Role::Log)
                    .aria_label("Steps")
                    .flex()
                    .flex_col()
                    .h(px(24. * ROWS as f32 + 12.))
                    .py(px(6.))
                    .px(px(10.))
                    .rounded(corner::lg(cx))
                    .overflow_hidden()
                    .text_body()
                    .children(rows),
            );
        let id = self.key("agent", cx);
        let pop = self.render_pop(&WorkbenchTarget::Agent, window, cx);
        self.opener_button(base, id, WorkbenchTarget::Agent, &name, pop, window, cx)
    }

    pub(super) fn render_files(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let (shown, more) = if self.files.len() <= MOST {
            (self.files.len(), 0)
        } else {
            (MOST - 1, self.files.len() - (MOST - 1))
        };
        let mut rows = Vec::new();
        for ix in 0..shown {
            let file = self.files[ix].clone();
            let target = WorkbenchTarget::File(file.id.clone());
            let reading = self.reading.as_ref() == Some(&file.id);
            let open = self.open.as_ref() == Some(&target);
            let fill = look::ink::wash(cx);
            let base = h_flex()
                .relative()
                .h(px(28.))
                .px(px(4.))
                .gap(px(8.))
                .rounded(corner::md(cx))
                .min_w_0()
                .hover(move |s| s.bg(fill))
                .when(open, |this| this.bg(fill))
                .when(reading, |this| this.bg(theme.info.opacity(0.14)))
                .child(note(&self.spots, Slot::Row(ix)))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .child(
                            Icon::new(file.icon.unwrap_or(AssetIcon::Document))
                                .size(px(15.))
                                .text_color(file.color.unwrap_or(look::ink::muted(cx))),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .text_color(theme.foreground)
                        .child(file.name.clone()),
                )
                .children(file.meta.clone().map(|meta| {
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .line_height(px(20.))
                        .text_color(look::ink::muted(cx))
                        .child(meta)
                }));
            let id = self.key(format!("file-{}", file.id), cx);
            let pop = self.render_pop(&target, window, cx);
            rows.push(self.opener_button(base, id, target.clone(), &file.name, pop, window, cx));
        }
        card(cx)
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(12.))
            .px(px(10.))
            .pb(px(10.))
            .child(note(&self.spots, Slot::Files))
            .child(
                h_flex()
                    .gap(px(10.))
                    .px(px(4.))
                    .min_w_0()
                    .child(
                        tile(30., 8., cx).child(
                            Icon::new(AssetIcon::Folder)
                                .size(px(18.))
                                .text_color(theme.info),
                        ),
                    )
                    .child(who(
                        "Uploaded files".into(),
                        Some(file_count(self.files.len()).into()),
                        cx,
                    )),
            )
            .child(v_flex().children(rows).when(more > 0, |this| {
                this.child(
                    div()
                        .pl(px(28.))
                        .text_size(px(12.))
                        .line_height(px(24.))
                        .text_color(look::ink::muted(cx))
                        .child(format!("+{more} more")),
                )
            }))
            .into_any_element()
    }

    pub(super) fn render_tool(
        &mut self,
        ix: usize,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tool = self.tools[ix].clone();
        let state = tool_state(&self.steps, self.done, &tool.id);
        let now = (state == ToolState::Calling)
            .then(|| running_step(&self.steps, self.done))
            .flatten()
            .map(|step| step_text(step, self.done));
        let what: AnyElement = match now {
            Some(text) if !still => ShimmerText::new(text)
                .id(self.key(format!("tool-shine-{}", tool.id), cx))
                .into_any_element(),
            Some(text) => text.into_any_element(),
            None => tool
                .last
                .clone()
                .unwrap_or_else(|| "Nothing yet".into())
                .into_any_element(),
        };
        let calling = state == ToolState::Calling;
        let base = card(cx)
            .flex()
            .flex_col()
            .gap(px(10.))
            .py(px(12.))
            .px(px(14.))
            .child(note(&self.spots, Slot::Tool(ix)))
            .child(
                h_flex()
                    .items_start()
                    .gap(px(10.))
                    .min_w_0()
                    .child(
                        tile(30., 8., cx).child(
                            Icon::new(tool.icon)
                                .size(px(17.))
                                .text_color(tool.color.unwrap_or(look::ink::icon(cx))),
                        ),
                    )
                    .child(who(tool.name.clone(), tool.scope.clone(), cx))
                    .child(tag(state, cx)),
            )
            .child(
                h_flex()
                    .h(px(20.))
                    .gap(px(8.))
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if calling {
                                cx.theme().foreground
                            } else {
                                look::ink::muted(cx)
                            })
                            .child(what),
                    )
                    .when(!calling, |this| {
                        this.children(tool.when.clone().map(|when| {
                            div()
                                .flex_none()
                                .text_color(look::ink::faint(cx))
                                .child(when)
                        }))
                    }),
            );
        let target = WorkbenchTarget::Tool(tool.id.clone());
        let id = self.key(format!("tool-{}", tool.id), cx);
        let pop = self.render_pop(&target, window, cx);
        self.opener_button(base, id, target, &tool.name, pop, window, cx)
    }

    pub(super) fn render_more(&self, from: usize, cx: &App) -> AnyElement {
        let rest = &self.tools[from..];
        card(cx)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(10.))
            .py(px(12.))
            .px(px(14.))
            .child(
                h_flex().children(rest.iter().take(3).enumerate().map(|(i, tool)| {
                    tile(30., 8., cx)
                        .when(i > 0, |this| this.ml(px(-6.)))
                        .child(
                            Icon::new(tool.icon)
                                .size(px(17.))
                                .text_color(tool.color.unwrap_or(look::ink::icon(cx))),
                        )
                })),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .text_color(look::ink::muted(cx))
                    .child(format!("+{} more tools", rest.len())),
            )
            .into_any_element()
    }
}
