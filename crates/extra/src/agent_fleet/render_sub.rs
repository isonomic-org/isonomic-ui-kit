use super::*;

impl AgentFleet {
    pub(super) fn render_main(
        &self,
        ix: usize,
        agent: &FleetAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.open.as_ref() == Some(&agent.id);
        let someone_open = self.open.is_some();
        let lead = self.leads[ix].clone();
        let focused = lead.is_focused(window);
        let ring = focused && window.last_input_was_keyboard();
        let hovered = window.use_keyed_state(
            ElementId::Name(format!("fleet-hover-{}", agent.id).into()),
            cx,
            |_, _| false,
        );
        let is_hovered = *hovered.read(cx);
        let target = if !someone_open || is_open {
            1.
        } else if is_hovered || focused {
            0.85
        } else {
            0.45
        };
        let opacity = transition(
            ElementId::Name(format!("fleet-dim-{}", agent.id).into()),
            target,
            over(320, ease_out()),
            window,
            cx,
        );
        let lift = transition(
            ElementId::Name(format!("fleet-lift-{}", agent.id).into()),
            if is_hovered { 1.0_f32 } else { 0. },
            over(200, ease()),
            window,
            cx,
        );
        let (say, share) = summary(agent);
        let say_color = if agent
            .children
            .iter()
            .any(|kid| kid.status == FleetStatus::Waiting)
        {
            cx.theme().warning
        } else if agent
            .children
            .iter()
            .any(|kid| kid.status == FleetStatus::Failed)
        {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };
        let ring_color = say_color;
        let entity = cx.entity().downgrade();
        let focus = lead.clone();
        v_flex()
            .id(ElementId::Name(format!("fleet-main-{}", agent.id).into()))
            .test_support()
            .track_focus(&lead)
            .role(Role::Button)
            .aria_label(format!("{}, {}, {say}", agent.name, agent.status.word()))
            .aria_expanded(is_open)
            .gap(px(6.))
            .h(px(MAIN_H))
            .pt(px(10.))
            .px(px(10.))
            .pb(px(8.))
            .rounded(corner::container(cx))
            .shadow(if lift > 0.5 {
                look::surface::resting_hover(cx)
            } else {
                look::surface::resting(cx)
            })
            .when(ring, |this| this.focus_ring_style(window, cx))
            .pressable(true)
            .press_tint_on(cx.theme().background, cx)
            .bg(cx.theme().background)
            .on_hover({
                move |over, window, cx| {
                    hovered.update(cx, |state, _| *state = *over);
                    window.refresh();
                }
            })
            .on_click(move |_, window, cx| {
                focus.focus(window, cx);
                _ = entity.update(cx, |this, cx| this.toggle(ix, cx));
            })
            .child(div().opacity(opacity).child(card_top(agent, cx)))
            .child(div().opacity(opacity).child(task_line(agent, cx)))
            .child(
                h_flex()
                    .gap(px(8.))
                    .min_h(px(20.))
                    .opacity(opacity)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(5.))
                            .text_badge()
                            .text_color(say_color)
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        paint_share_ring(bounds, share, ring_color, window)
                                    },
                                )
                                .flex_none()
                                .size(px(10.)),
                            )
                            .child(div().min_w_0().truncate().child(say)),
                    )
                    .child(cost_line(agent.branch_cost(), agent.took, cx)),
            )
            .into_any_element()
    }

    pub(super) fn render_sub(
        &self,
        ix: usize,
        agent: &FleetAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entered = Presence::new(
            ElementId::Name(format!("fleet-rise-{}", agent.id).into()),
            true,
        )
        .transition(over(360, ease_out()).delay(Duration::from_millis(60 * ix.min(8) as u64)))
        .sample(window, cx)
        .progress;
        let popped = self.popped.as_ref() == Some(&agent.id);
        let quiet = agent.status.quiet();
        let clickable = agent.has_window();
        let tasks = match agent.steps.len() {
            0 => None,
            1 => Some("1 task".to_string()),
            n => Some(format!("{n} tasks")),
        };
        let entity = cx.entity().downgrade();
        let id = agent.id.clone();
        let card = v_flex()
            .id(ElementId::Name(format!("fleet-sub-{}", agent.id).into()))
            .test_support()
            .role(Role::TreeItem)
            .aria_label(format!("{}, {}", agent.name, agent.status.word()))
            .when(clickable, |this| this.aria_expanded(popped))
            .relative()
            .gap(px(6.))
            .h(px(SUB_H))
            .pt(px(10.))
            .px(px(10.))
            .pb(px(8.))
            .rounded(corner::lg(cx))
            .bg(cx.theme().background)
            .shadow(if popped {
                look::surface::resting_hover(cx)
            } else {
                look::surface::resting(cx)
            })
            .opacity(entered)
            .ml(px(-8. * (1. - entered)))
            .when(clickable, |this| {
                this.pressable(true)
                    .press_tint_on(cx.theme().background, cx)
                    .on_click(move |_, _, cx| {
                        let id = id.clone();
                        _ = entity.update(cx, |this, cx| {
                            this.popped = if this.popped.as_ref() == Some(&id) {
                                None
                            } else {
                                Some(id)
                            };
                            cx.notify();
                        });
                    })
            })
            .child(
                div()
                    .when(quiet, |this| this.opacity(0.6))
                    .child(card_top(agent, cx)),
            )
            .child(
                div()
                    .when(quiet, |this| this.opacity(0.6))
                    .child(task_line(agent, cx)),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .min_h(px(20.))
                    .when(quiet, |this| this.opacity(0.6))
                    .child(cost_line(agent.cost, agent.took, cx))
                    .child(div().flex_1())
                    .map(|this| {
                        if agent.needs_answer() {
                            let label = if agent.status == FleetStatus::Failed {
                                "Resolve"
                            } else {
                                "Answer"
                            };
                            let entity = cx.entity().downgrade();
                            let id = agent.id.clone();
                            this.child(small_button(
                                ElementId::Name(format!("fleet-review-{}", agent.id).into()),
                                label,
                                false,
                                move |_, _, cx| {
                                    let id = id.clone();
                                    _ = entity.update(cx, |this, cx| {
                                        this.popped = Some(id);
                                        cx.notify();
                                    });
                                },
                                window,
                                cx,
                            ))
                        } else {
                            this.children(tasks.map(|tasks| {
                                div()
                                    .text_size(px(11.))
                                    .line_height(px(16.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(tasks)
                            }))
                        }
                    }),
            );
        let nested: Vec<AnyElement> = agent
            .children
            .iter()
            .enumerate()
            .map(|(ix, kid)| self.render_sub(ix, kid, window, cx))
            .collect();
        v_flex()
            .child(card)
            .when(popped, |this| {
                this.child(self.render_window(agent, window, cx))
            })
            .when(!nested.is_empty() && !popped, |this| {
                this.child(self.render_nested(agent, nested, cx))
            })
            .into_any_element()
    }

    /// A sub-agent's own sub-agents, set in under its card with a line down
    /// from the card into each of them.
    pub(super) fn render_nested(
        &self,
        agent: &FleetAgent,
        nested: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let link = cx.theme().info;
        let faint = look::ink::hairline(cx);
        let card = cx.theme().background;
        let mut elbows = elbows(&agent.children, SUB_GAP);
        if let Some(ix) = self.popped_under(&agent.children) {
            elbows.truncate(ix + 1);
        }
        let links = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let x = bounds.origin.x + px(16.);
                let top = bounds.origin.y;
                for (y, quiet) in elbows.iter().rev() {
                    branch_line(
                        point(x, top),
                        point(x, top + px(*y)),
                        bounds.origin.x + px(INDENT),
                        if *quiet { faint } else { link },
                        window,
                    );
                }
                port(point(x, top), card, link, window);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .w(px(INDENT))
        .h_full();
        v_flex()
            .relative()
            .pl(px(INDENT))
            .pt(px(SUB_GAP))
            .gap(px(SUB_GAP))
            .child(links)
            .children(nested)
            .into_any_element()
    }
}
