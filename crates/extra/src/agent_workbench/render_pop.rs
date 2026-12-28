use super::*;

impl AgentWorkbench {
    /// The info card for this target, while it is open or fading out.
    pub(super) fn render_pop(
        &self,
        target: &WorkbenchTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.shown.as_ref() != Some(target) {
            return None;
        }
        let present = self.open.as_ref() == Some(target);
        let sample = Presence::new(self.key(format!("pop-{}", self.laps), cx), present)
            .transition(if present {
                over(180, ease_out())
            } else {
                Transition::new(Duration::from_millis(130))
            })
            .sample(window, cx);
        if !sample.should_render() {
            return None;
        }
        let p = sample.progress;
        let theme = cx.theme().clone();
        let muted = look::ink::muted(cx);
        let ink = theme.foreground;

        let (head, details, label, lines): (AnyElement, Vec<Detail>, &str, Vec<WorkbenchStep>) =
            match target {
                WorkbenchTarget::Agent => (
                    h_flex()
                        .gap(px(10.))
                        .px(px(2.))
                        .child(tile(26., 7., cx).child(pixel_mark(
                            self.key("pop-mark", cx),
                            &self.agent.id,
                            theme.info,
                            false,
                            true,
                            3.,
                        )))
                        .child(who(
                            self.agent.name.clone(),
                            self.agent.subtitle.clone(),
                            cx,
                        ))
                        .into_any_element(),
                    self.agent.details.clone(),
                    "Steps",
                    self.steps.clone(),
                ),
                WorkbenchTarget::Tool(id) => {
                    let tool = self.tools.iter().find(|t| &t.id == id)?;
                    let state = tool_state(&self.steps, self.done, id);
                    (
                        h_flex()
                            .gap(px(10.))
                            .px(px(2.))
                            .child(
                                tile(30., 8., cx).child(
                                    Icon::new(tool.icon)
                                        .size(px(17.))
                                        .text_color(tool.color.unwrap_or(look::ink::icon(cx))),
                                ),
                            )
                            .child(who(tool.name.clone(), tool.scope.clone(), cx))
                            .child(tag(state, cx))
                            .into_any_element(),
                        tool.details.clone(),
                        "For this request",
                        self.steps
                            .iter()
                            .filter(|s| matches!(&s.at, Some(StepAt::Tool(t)) if t == id))
                            .cloned()
                            .collect(),
                    )
                }
                WorkbenchTarget::File(id) => {
                    let file = self.files.iter().find(|f| &f.id == id)?;
                    (
                        h_flex()
                            .gap(px(10.))
                            .px(px(2.))
                            .child(
                                tile(30., 8., cx).child(
                                    Icon::new(file.icon.unwrap_or(AssetIcon::Document))
                                        .size(px(17.))
                                        .text_color(file.color.unwrap_or(muted)),
                                ),
                            )
                            .child(who(file.name.clone(), file.meta.clone(), cx))
                            .into_any_element(),
                        file.details.clone(),
                        "",
                        Vec::new(),
                    )
                }
            };
        let running = running_step(&self.steps, self.done).map(|s| s.id.clone());
        let is_file = matches!(target, WorkbenchTarget::File(_));
        let opener = self.opener(target);
        let entity = cx.entity().downgrade();
        let pop = v_flex()
            .id(self.key("pop", cx))
            .role(Role::Dialog)
            .aria_label(match target {
                WorkbenchTarget::Agent => format!("{} details", self.agent.name),
                _ => "Details".into(),
            })
            .absolute()
            .top(relative(1.))
            .mt(px(if is_file { 6. } else { 8. } - 4. * (1. - p)))
            .map(|this| {
                if is_file {
                    this.left(px(-10.)).right(px(-10.))
                } else {
                    this.left_0().w_full()
                }
            })
            .opacity(p)
            .gap(px(10.))
            .p(px(12.))
            .rounded(corner::xl(cx))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow(look::surface::floating(cx))
            .cursor_default()
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(move |event: &MouseDownEvent, _, cx| {
                // A press on the button that opened it is that button's to
                // handle: it closes the card itself.
                if opener.is_some_and(|b| b.contains(&event.position)) {
                    return;
                }
                _ = entity.update(cx, |this, cx| this.close(cx));
            })
            .child(head)
            .when(!details.is_empty(), |this| {
                this.child(
                    well(cx)
                        .flex()
                        .flex_col()
                        .py(px(4.))
                        .px(px(10.))
                        .rounded(corner::lg(cx))
                        .text_size(px(12.))
                        .line_height(px(24.))
                        .children(details.into_iter().map(|(label, value)| {
                            h_flex()
                                .gap(px(16.))
                                .min_w_0()
                                .child(div().flex_none().text_color(muted).child(label))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_right()
                                        .text_color(ink)
                                        .child(value),
                                )
                        })),
                )
            })
            .when(!label.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap(px(2.))
                        .px(px(2.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(muted)
                                .child(label),
                        )
                        .map(|this| {
                            if lines.is_empty() {
                                this.child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(24.))
                                        .text_color(muted)
                                        .child("Nothing yet"),
                                )
                            } else {
                                this.children(lines.iter().map(|step| {
                                    let live = running.as_ref() == Some(&step.id);
                                    h_flex()
                                        .h(px(24.))
                                        .gap(px(8.))
                                        .min_w_0()
                                        .text_size(px(12.))
                                        .text_color(if live { ink } else { muted })
                                        .child(step_mark(live, 11., cx))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .child(step_text(step, self.done)),
                                        )
                                }))
                            }
                        }),
                )
            });
        Some(deferred(pop).with_priority(1).into_any_element())
    }
}

impl Render for AgentWorkbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let width = self.width.get();
        let stacked = width > 0. && width < STACK_BELOW;
        let (tool_count, rest) = tool_spots(self.tools.len());

        // Forget where things were: a card that is no longer drawn has no spot.
        {
            let mut spots = self.spots.borrow_mut();
            spots.tools.truncate(tool_count);
            spots.rows.truncate(self.files.len().min(MOST));
        }

        let user = self.render_user(cx);
        let agent = self.render_agent(still, window, cx);
        let files = self.render_files(window, cx);
        let mut tools: Vec<AnyElement> = (0..tool_count)
            .map(|ix| self.render_tool(ix, still, window, cx))
            .collect();
        if rest > 0 {
            tools.push(self.render_more(tool_count, cx));
        }
        let spots_shown = tools.len();

        // The line in use, and which way the light runs on it.
        let active = running_step(&self.steps, self.done).and_then(|step| match &step.at {
            Some(StepAt::User) => Some(WireEnd::User),
            Some(StepAt::Files) => Some(WireEnd::Files),
            Some(StepAt::Tool(id)) => self
                .tools
                .iter()
                .take(tool_count)
                .position(|t| &t.id == id)
                .map(WireEnd::Tool),
            None => None,
        });
        let phase = Rc::new(Cell::new(0.));
        let spots = self.spots.clone();
        let blue = theme.info;
        // Pale blue connectors, as the original draws them; the one in use
        // is a step stronger.
        let wire = blue.opacity(0.32);
        let fill = theme.background;
        let lights = active.is_some() && !still;
        let shared = phase.clone();
        let wire_layer = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let spots = spots.borrow();
                let t = shared.get();
                for (points, end) in wires(&spots, tool_count) {
                    let on = active == Some(end);
                    stroke(
                        &points,
                        1.25,
                        if on { blue.opacity(0.55) } else { wire },
                        window,
                    );
                    if on && lights {
                        light(&points, t, blue, window);
                    }
                    let ring = if on { blue } else { blue.opacity(0.4) };
                    if let (Some(a), Some(b)) = (points.first(), points.last()) {
                        port(*a, fill, ring, window);
                        port(*b, fill, ring, window);
                    }
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let wire_layer = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(wire_layer);
        let wire_layer = if lights {
            wire_layer
                .with_animation(
                    self.key("light", cx),
                    Animation::new(LIGHT).repeat(),
                    move |this, t| {
                        phase.set(t);
                        this
                    },
                )
                .into_any_element()
        } else {
            wire_layer.into_any_element()
        };

        let measured = self.width.clone();
        let entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before < STACK_BELOW) != (now < STACK_BELOW) || before == 0. {
                    _ = entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let gap = 16.;
        let column = ((width - 2. * gap) / 3.).max(0.);
        let tools_row = if stacked {
            v_flex().gap(px(12.)).children(tools).into_any_element()
        } else if spots_shown <= 2 && width > 0. {
            h_flex()
                .justify_center()
                .items_start()
                .gap(px(gap))
                .children(tools.into_iter().map(|t| div().w(px(column)).child(t)))
                .into_any_element()
        } else {
            h_flex()
                .items_start()
                .gap(px(gap))
                .children(tools.into_iter().map(|t| grow(div(), 1.).child(t)))
                .into_any_element()
        };

        let stage = if stacked {
            v_flex()
                .gap(px(12.))
                .child(user)
                .child(agent)
                .child(files)
                .child(tools_row)
                .into_any_element()
        } else {
            v_flex()
                .relative()
                .gap(px(64.))
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(36.))
                        .child(grow(div(), 1.).child(user))
                        .child(grow(div(), 1.45).child(agent))
                        .child(grow(div(), 1.1).child(files)),
                )
                .child(tools_row)
                .child(wire_layer)
                .into_any_element()
        };

        let announce = running_step(&self.steps, self.done)
            .map(|step| step_text(step, self.done))
            .or_else(|| self.done.then(|| "Done".into()));
        div()
            .id(self.key("root", cx))
            .role(Role::Region)
            .aria_label(self.title.clone())
            .key_context("AgentWorkbench")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .relative()
            .w_full()
            .text_body()
            .text_color(theme.foreground)
            .child(ruler)
            .child(stage)
            .children(announce.map(|text| {
                div()
                    .id(self.key("announce", cx))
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
