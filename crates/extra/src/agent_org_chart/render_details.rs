use super::*;

impl AgentOrgChart {
    pub(super) fn render_details(
        &self,
        ix: usize,
        (x, y): (f32, f32),
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let node = &self.nodes[ix];
        let theme = cx.theme().clone();
        let amber = theme.warning;
        let still = cx.reduce_motion();
        let shown = Presence::new(ElementId::Name("org-details".into()), true)
            .transition(over(180, settle()))
            .sample(window, cx)
            .progress;
        let left = (x + CARD_W / 2. - POP_W / 2.).clamp(0., (width - POP_W).max(0.));
        let asks: Vec<OrgEscalation> = self
            .escalations
            .iter()
            .filter(|esc| escalation_target(&self.nodes, esc) == Some(ix))
            .cloned()
            .collect();
        let status = shown_status(&self.nodes, ix, &self.escalations);
        let muted = look::ink::muted(cx);
        let ink = look::ink::strong(cx);

        let fact = |label: &'static str, value: AnyElement| {
            h_flex()
                .items_start()
                .gap(px(8.))
                .text_size(px(12.))
                .line_height(px(18.))
                .child(div().w(px(76.)).flex_none().text_color(muted).child(label))
                .child(div().flex_1().min_w_0().text_color(ink).child(value))
        };
        let mut facts: Vec<AnyElement> = Vec::new();
        if node.kind == OrgKind::Agent {
            facts.push(fact("Status", status.word().into_any_element()).into_any_element());
            if let Some(task) = &node.task {
                facts.push(
                    fact(
                        "Task",
                        div()
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(task.clone())
                            .into_any_element(),
                    )
                    .into_any_element(),
                );
            }
        }
        if let Some(up) = parent_of(&self.nodes, ix) {
            facts.push(
                fact(
                    if node.kind == OrgKind::Agent && self.nodes[up].kind == OrgKind::Person {
                        "Owner"
                    } else {
                        "Reports to"
                    },
                    h_flex()
                        .gap(px(6.))
                        .child(lead(&self.nodes[up], 18., false, true, cx))
                        .child(div().truncate().child(self.nodes[up].name.clone()))
                        .into_any_element(),
                )
                .into_any_element(),
            );
        }
        let kids = children_of(&self.nodes, Some(ix));

        let button = |esc: &OrgEscalation, approve: bool, cx: &mut Context<Self>| {
            let entity = cx.entity().downgrade();
            let id = esc.id.clone();
            let label = if approve { "Approve" } else { "Reply" };
            div()
                .id(ElementId::Name(format!("org-{label}-{}", esc.id).into()))
                .test_support()
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .h(px(24.))
                .px(px(7.))
                .rounded(corner::sm(cx))
                .text_caption()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .map(|this| {
                    if approve {
                        this.bg(ink).text_color(theme.background)
                    } else {
                        this.bg(theme.background)
                            .text_color(ink)
                            .shadow(look::surface::resting(cx))
                    }
                })
                .press_tint_on(if approve { ink } else { theme.background }, cx)
                .on_click(move |_: &ClickEvent, _, cx| {
                    let id = id.clone();
                    _ = entity.update(cx, |_, cx| {
                        cx.emit(if approve {
                            OrgEvent::Approve(id)
                        } else {
                            OrgEvent::Reply(id)
                        });
                    });
                })
                .child(label)
        };

        let mut ask_boxes = Vec::new();
        for esc in &asks {
            let from = find(&self.nodes, &esc.from);
            ask_boxes.push(
                v_flex()
                    .mt(px(10.))
                    .p(px(10.))
                    .gap(px(4.))
                    .rounded(corner::lg(cx))
                    .bg(look::mix(theme.background, amber, 0.08))
                    .border_1()
                    .border_color(amber.opacity(0.35))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .children(
                                from.map(|from| lead(&self.nodes[from], 18., false, still, cx)),
                            )
                            .child(div().truncate().text_caption().text_color(amber).child(
                                format!(
                                    "{} asks",
                                    from.map_or(esc.from.clone(), |from| {
                                        self.nodes[from].name.clone()
                                    })
                                ),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .line_clamp(3)
                            .text_ellipsis()
                            .child(esc.label.clone()),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .gap(px(6.))
                            .mt(px(4.))
                            .child(button(esc, false, cx))
                            .child(button(esc, true, cx)),
                    )
                    .into_any_element(),
            );
        }

        v_flex()
            .id("org-details")
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("{} details", node.name))
            .absolute()
            .left(px(left))
            .top(px(y + CARD_H + 8. - 4. * (1. - shown)))
            .w(px(POP_W))
            .p(px(12.))
            .rounded(corner::xl(cx))
            .bg(theme.popover)
            .shadow(look::surface::floating(cx))
            .opacity(shown)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .gap(px(9.))
                    .child(lead(node, 28., status == OrgStatus::Working, still, cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ink)
                                    .child(node.name.clone()),
                            )
                            .child(div().truncate().text_caption().text_color(muted).child(
                                match node.kind {
                                    OrgKind::Person => node.role.clone().unwrap_or_default(),
                                    OrgKind::Agent => node.model.clone().unwrap_or_default(),
                                },
                            )),
                    ),
            )
            .children(ask_boxes)
            .when(!facts.is_empty(), |this| {
                this.child(
                    v_flex()
                        .mt(px(10.))
                        .pt(px(10.))
                        .gap(px(6.))
                        .border_t_1()
                        .border_color(look::ink::hairline(cx))
                        .children(facts),
                )
            })
            .when(!node.tools.is_empty(), |this| {
                this.child(
                    div()
                        .mt(px(10.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(look::ink::hairline(cx))
                        .text_caption()
                        .text_color(muted)
                        .child("Tools"),
                )
                .child(h_flex().flex_wrap().mt(px(8.)).gap_y(px(6.)).children(
                    node.tools.iter().map(|tool| {
                        h_flex()
                            .w(px((POP_W - 24. - 10.) / 2.))
                            .h(px(20.))
                            .gap(px(7.))
                            .text_caption()
                            .text_color(ink)
                            .child(tool_tiles(std::slice::from_ref(tool), theme.popover, cx))
                            .child(div().truncate().child(tool.name.clone()))
                    }),
                ))
            })
            .when(!kids.is_empty(), |this| {
                this.child(
                    div()
                        .mt(px(10.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(look::ink::hairline(cx))
                        .text_caption()
                        .text_color(muted)
                        .child(foot_line(&self.nodes, ix)),
                )
                .child(
                    v_flex()
                        .mt(px(6.))
                        .gap(px(2.))
                        .children(kids.iter().map(|&kid| {
                            let status = shown_status(&self.nodes, kid, &self.escalations);
                            h_flex()
                                .h(px(26.))
                                .gap(px(7.))
                                .text_caption()
                                .text_color(ink)
                                .child(lead(&self.nodes[kid], 18., false, true, cx))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(self.nodes[kid].name.clone()),
                                )
                                .when(self.nodes[kid].kind == OrgKind::Agent, |this| {
                                    this.child(
                                        div()
                                            .flex_none()
                                            .text_color(match status {
                                                OrgStatus::Waiting => amber,
                                                OrgStatus::Idle => look::ink::faint(cx),
                                                OrgStatus::Working => theme.muted_foreground,
                                            })
                                            .child(status.word()),
                                    )
                                })
                        })),
                )
            })
            .into_any_element()
    }
}
