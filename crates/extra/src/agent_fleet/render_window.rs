use super::*;

impl AgentFleet {
    pub(super) fn render_window(
        &self,
        agent: &FleetAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shown = Presence::new(
            ElementId::Name(format!("fleet-window-{}", agent.id).into()),
            true,
        )
        .transition(over(220, ease_out()))
        .sample(window, cx)
        .progress;
        let theme = cx.theme().clone();
        let muted = theme.muted_foreground;
        let text = look::ink::muted(cx);
        let ask = match agent.status {
            FleetStatus::Waiting => agent
                .ask
                .clone()
                .map(|ask| ("Needs your answer", ask, true)),
            FleetStatus::Failed => agent
                .error
                .clone()
                .map(|error| ("What went wrong", error, false)),
            _ => None,
        };
        let done = agent
            .steps
            .iter()
            .filter(|step| step.status == FleetStatus::Done)
            .count();
        let id = agent.id.clone();
        let owner = cx.entity().downgrade();
        let answer = |answer: FleetAnswer| {
            let entity = owner.clone();
            let id = id.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let id = id.clone();
                _ = entity.update(cx, |this, cx| this.answer(id, answer, cx));
            }
        };
        let mut steps: Vec<AnyElement> = Vec::new();
        for (ix, step) in agent.steps.iter().enumerate() {
            let strong = matches!(
                step.status,
                FleetStatus::Running | FleetStatus::Waiting | FleetStatus::Failed
            );
            let faint = step.status.quiet();
            let appear = Presence::new(
                ElementId::Name(format!("fleet-step-{}-{ix}", agent.id).into()),
                true,
            )
            .transition(over(260, ease_out()).delay(Duration::from_millis(40 * ix.min(8) as u64)))
            .sample(window, cx)
            .progress;
            steps.push(
                h_flex()
                    .gap(px(8.))
                    .h(px(28.))
                    .px(px(6.))
                    .rounded(corner::sm(cx))
                    .opacity(appear)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_caption()
                            .text_color(if faint {
                                look::ink::faint(cx)
                            } else if strong {
                                look::ink::strong(cx)
                            } else {
                                text
                            })
                            .when(strong, |this| this.font_medium())
                            .child(step.title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(if faint {
                                look::ink::faint(cx)
                            } else if strong {
                                theme.foreground
                            } else {
                                muted
                            })
                            .when(strong, |this| this.font_medium())
                            .child(match (&step.took, step.status) {
                                (Some(took), FleetStatus::Done) => took.clone(),
                                (_, status) => status.word().into(),
                            }),
                    )
                    .into_any_element(),
            );
        }
        v_flex()
            .id(ElementId::Name(format!("fleet-tasks-{}", agent.id).into()))
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("Tasks of {}", agent.name))
            .mt(px(6. - 4. * (1. - shown)))
            .gap(px(2.))
            .p(px(6.))
            .rounded(corner::container(cx))
            .bg(theme.popover)
            .shadow(look::surface::floating(cx))
            .opacity(shown)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when_some(ask, |this, (label, body, waiting)| {
                this.child(
                    v_flex()
                        .gap(px(4.))
                        .pt(px(4.))
                        .px(px(6.))
                        .pb(px(8.))
                        .child(div().text_label_small().child(label))
                        .child(div().text_caption().text_color(text).child(body))
                        .child(
                            h_flex()
                                .justify_end()
                                .gap(px(6.))
                                .mt(px(6.))
                                .child(small_button(
                                    ElementId::Name(format!("fleet-no-{}", agent.id).into()),
                                    if waiting { "Reject" } else { "Dismiss" },
                                    false,
                                    answer(if waiting {
                                        FleetAnswer::Reject
                                    } else {
                                        FleetAnswer::Dismiss
                                    }),
                                    window,
                                    cx,
                                ))
                                .child(small_button(
                                    ElementId::Name(format!("fleet-yes-{}", agent.id).into()),
                                    if waiting { "Approve" } else { "Retry" },
                                    true,
                                    answer(if waiting {
                                        FleetAnswer::Approve
                                    } else {
                                        FleetAnswer::Retry
                                    }),
                                    window,
                                    cx,
                                )),
                        ),
                )
            })
            .when(!steps.is_empty(), |this| {
                this.child(
                    h_flex()
                        .justify_between()
                        .gap(px(8.))
                        .pt(px(2.))
                        .px(px(6.))
                        .pb(px(6.))
                        .text_label_small()
                        .child("Tasks")
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_normal()
                                .text_color(muted)
                                .child(format!("{done} of {} done", agent.steps.len())),
                        ),
                )
                .child(
                    v_flex()
                        .p(px(2.))
                        .rounded(corner::md(cx))
                        .bg(theme.foreground.opacity(0.04))
                        .children(steps),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_branch(
        &self,
        open_ix: usize,
        agent: &FleetAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let link = cx.theme().info;
        let faint = look::ink::hairline(cx);
        let card = cx.theme().background;
        let mut elbows = elbows(&agent.children, 0.);
        if let Some(ix) = self.popped_under(&agent.children) {
            // An open window pushes the cards after it down by a height not
            // known here, so the lines stop at the card that holds it.
            elbows.truncate(ix + 1);
        }
        let shown = Presence::new(
            ElementId::Name(format!("fleet-links-{}", agent.id).into()),
            true,
        )
        .transition(over(320, ease_out()))
        .sample(window, cx)
        .progress;
        let subs: Vec<AnyElement> = agent
            .children
            .iter()
            .enumerate()
            .map(|(ix, kid)| self.render_sub(ix, kid, window, cx))
            .collect();
        // The line leaves the open main card from its right edge, runs into
        // the gap and branches into every sub-agent's card.
        let from = open_ix as f32 * (MAIN_H + MAIN_GAP) + MAIN_H / 2. - 4.;
        let links = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let left = bounds.origin.x;
                let top = bounds.origin.y;
                let start = point(left, top + px(from));
                let trunk = left + px(COLUMN_GAP / 2.);
                for (y, quiet) in elbows.iter().rev() {
                    branch_line(
                        start,
                        point(trunk, top + px(*y)),
                        left + px(COLUMN_GAP),
                        if *quiet { faint } else { link },
                        window,
                    );
                }
                port(start, card, link, window);
            },
        )
        .absolute()
        .top_0()
        .left(px(-COLUMN_GAP))
        .w(px(COLUMN_GAP))
        .h_full();
        v_flex()
            .id(ElementId::Name(format!("fleet-branch-{}", agent.id).into()))
            .role(Role::Tree)
            .aria_label(format!("Sub-agents of {}", agent.name))
            .relative()
            .gap(px(SUB_GAP))
            .opacity(shown)
            .child(links)
            .children(subs)
            .into_any_element()
    }
}

impl Render for AgentFleet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let muted = theme.muted_foreground;
        let totals = totals(&self.agents);
        let agents = self.agents.clone();

        self.add_leads(cx);
        let mut list: Vec<AnyElement> = Vec::new();
        for (ix, agent) in agents.iter().enumerate() {
            list.push(self.render_main(ix, agent, window, cx));
        }
        let branch = agents
            .iter()
            .enumerate()
            .find(|(_, agent)| self.open.as_ref() == Some(&agent.id))
            .filter(|(_, agent)| !agent.children.is_empty())
            .map(|(ix, agent)| self.render_branch(ix, agent, window, cx));
        if agents.is_empty() {
            list.push(
                div()
                    .py(px(28.))
                    .px(px(12.))
                    .rounded(corner::container(cx))
                    .border_1()
                    .border_color(look::ink::hairline(cx))
                    .text_center()
                    .text_caption()
                    .text_color(muted)
                    .child("No agents running")
                    .into_any_element(),
            );
        }

        let sums = [
            Some(format!(
                "{} {} / {} {}",
                totals.agents,
                if totals.agents == 1 {
                    "agent"
                } else {
                    "agents"
                },
                totals.subagents,
                if totals.subagents == 1 {
                    "sub-agent"
                } else {
                    "sub-agents"
                }
            )),
            (totals.running > 0).then(|| format!("{} running", totals.running)),
            (totals.waiting > 0).then(|| format!("{} needs you", totals.waiting)),
        ];

        v_flex()
            .id("agent-fleet")
            .test_support()
            .track_focus(&self.focus)
            .key_context("AgentFleet")
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, {
                let entity = cx.entity().downgrade();
                move |_, _, cx| {
                    _ = entity.update(cx, |this, cx| {
                        if this.popped.take().is_some() {
                            cx.notify();
                        }
                    });
                }
            })
            .w_full()
            .text_color(theme.foreground)
            .text_body()
            .child(
                h_flex()
                    .id("fleet-bar")
                    .role(Role::Status)
                    .aria_label(
                        sums.iter()
                            .flatten()
                            .cloned()
                            .chain(std::iter::once(format_cost(totals.cost)))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                    .flex_wrap()
                    .gap(px(8.))
                    .mb(px(16.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(16.))
                            .text_color(theme.info)
                            .child(Icon::new(AssetIcon::MagicWand).size(px(14.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(120.))
                            .truncate()
                            .font_medium()
                            .text_color(look::ink::strong(cx))
                            .child(self.title.clone()),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_x(px(10.))
                            .gap_y(px(4.))
                            .ml_auto()
                            .text_caption()
                            .text_color(muted)
                            .children(sums.into_iter().flatten().map(|sum| div().child(sum)))
                            .child(
                                div()
                                    .min_w(px(44.))
                                    .text_right()
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .child(format_cost(totals.cost)),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap(px(COLUMN_GAP))
                    .child(v_flex().flex_1().min_w_0().gap(px(MAIN_GAP)).children(list))
                    .children(branch.map(|branch| v_flex().flex_1().min_w_0().child(branch))),
            )
    }
}
