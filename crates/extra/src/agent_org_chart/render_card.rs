use super::*;

pub(super) fn card_top(y: f32, lift: f32, grown: f32) -> f32 {
    // The root starts flush with the top of the scrollable area.
    (y - lift + 4. * (1. - grown)).max(0.)
}

impl AgentOrgChart {
    pub(super) fn render_card(
        &self,
        ix: usize,
        (x, y): (f32, f32),
        lit: &[usize],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let node = &self.nodes[ix];
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let amber = theme.warning;
        let status = shown_status(&self.nodes, ix, &self.escalations);
        let asks: Vec<&OrgEscalation> = self
            .escalations
            .iter()
            .filter(|esc| escalation_target(&self.nodes, esc) == Some(ix))
            .collect();
        let asking = node.kind == OrgKind::Agent
            && self
                .escalations
                .iter()
                .any(|esc| esc.from.as_ref() == node.id.as_ref());
        // The ring marks the keyboard cursor, so a click alone draws none.
        let focused =
            self.focus.is_focused(window) && window.last_input_was_keyboard() && self.cursor == ix;
        let on = lit.contains(&ix);
        let dim = !lit.is_empty() && !on;
        let fade = transition(
            ElementId::Name(format!("org-dim-{}", node.id).into()),
            if dim { 0.45_f32 } else { 1. },
            over(240, ease()),
            window,
            cx,
        );
        let lift = transition(
            ElementId::Name(format!("org-lift-{}", node.id).into()),
            if on && !self.list { 1.0_f32 } else { 0. },
            over(240, ease()),
            window,
            cx,
        );
        let order = reading_order(&self.nodes)
            .iter()
            .position(|(seen, _)| *seen == ix)
            .unwrap_or(0);
        let grown = Presence::new(ElementId::Name(format!("org-in-{}", node.id).into()), true)
            .transition(over(360, settle()).delay(Duration::from_millis(60 * order.min(12) as u64)))
            .sample(window, cx)
            .progress;

        // Opaque, so the shadow underneath does not show through the tray.
        let tray = theme.background.blend(theme.secondary);
        let surface = theme.background;
        let muted = look::ink::muted(cx);
        let sub_text = match node.kind {
            OrgKind::Person => node.role.clone(),
            OrgKind::Agent => node.model.clone(),
        };

        let top =
            h_flex()
                .relative()
                .h(px(TOP_H))
                .px(px(10.))
                .gap(px(9.))
                .rounded(corner::container(cx))
                .bg(surface)
                .shadow(look::surface::resting(cx))
                .when(!asks.is_empty(), |this| {
                    this.bg(look::mix(surface, amber, 0.08))
                        .border_1()
                        .border_color(amber.opacity(0.35))
                })
                .when(node.kind == OrgKind::Agent && asks.is_empty(), |this| {
                    let color = node.color.unwrap_or(theme.info);
                    // A soft wash of the agent's colour that fades out
                    // across the card.
                    this.bg(linear_gradient(
                        90.,
                        linear_color_stop(surface.blend(color.opacity(0.12)), 0.),
                        linear_color_stop(surface, 1.),
                    ))
                })
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .child(lead(node, 30., status == OrgStatus::Working, still, cx))
                        .when(asking || !asks.is_empty(), |this| {
                            let size = if node.kind == OrgKind::Person { 7. } else { 9. };
                            let edge = if node.kind == OrgKind::Person {
                                0.
                            } else {
                                -2.
                            };
                            this.child(
                                div()
                                    .absolute()
                                    .top(px(edge))
                                    .right(px(edge))
                                    .size(px(size))
                                    .rounded_full_style(cx)
                                    .bg(amber)
                                    .border_2()
                                    .border_color(surface),
                            )
                        }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(node.name.clone()),
                        )
                        .children(sub_text.map(|sub| {
                            div().truncate().text_caption().text_color(muted).child(sub)
                        })),
                );

        let foot =
            match node.kind {
                OrgKind::Person => {
                    let first_ask = asks.first().map(|esc| {
                        find(&self.nodes, &esc.from)
                            .map(|from| self.nodes[from].name.clone())
                            .unwrap_or_else(|| esc.from.clone())
                    });
                    match first_ask {
                        Some(from) => h_flex()
                            .gap(px(6.))
                            .flex_1()
                            .min_w_0()
                            .text_color(amber)
                            .font_weight(FontWeight::MEDIUM)
                            .child(div().min_w_0().truncate().child(format!("{from} asks")))
                            .child(div().flex_none().ml_auto().child("\u{2192}"))
                            .into_any_element(),
                        None => {
                            let kids = children_of(&self.nodes, Some(ix));
                            h_flex()
                                .gap(px(6.))
                                .min_w_0()
                                .when(!kids.is_empty(), |this| {
                                    this.child(h_flex().flex_none().gap(px(2.)).children(
                                        kids.iter().take(3).map(|&kid| {
                                            lead(&self.nodes[kid], 14., false, true, cx)
                                        }),
                                    ))
                                })
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if kids.is_empty() {
                                            look::ink::faint(cx)
                                        } else {
                                            theme.muted_foreground
                                        })
                                        .child(foot_line(&self.nodes, ix)),
                                )
                                .into_any_element()
                        }
                    }
                }
                OrgKind::Agent => h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(tool_tiles(&node.tools, tray, cx))
                    .when(node.tools.len() > 3, |this| {
                        this.child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(muted)
                                .child(format!("+{}", node.tools.len() - 3)),
                        )
                    })
                    .when(node.tools.is_empty(), |this| {
                        this.child(div().text_color(look::ink::faint(cx)).child("No tools"))
                    })
                    .child(
                        div()
                            .flex_none()
                            .ml_auto()
                            .font_weight(FontWeight::MEDIUM)
                            .map(|this| match status {
                                OrgStatus::Waiting => this
                                    .h(px(18.))
                                    .mr(px(-4.))
                                    .px(px(5.))
                                    .rounded(corner::sm(cx))
                                    .bg(amber.opacity(0.14))
                                    .line_height(px(18.))
                                    .text_color(crate::common::readable(
                                        amber,
                                        tray.blend(amber.opacity(0.14)),
                                        cx,
                                    )),
                                OrgStatus::Idle => this.text_color(look::ink::faint(cx)),
                                OrgStatus::Working => this.text_color(theme.muted_foreground),
                            })
                            .child(status.word()),
                    )
                    .into_any_element(),
            };

        let entity = cx.entity().downgrade();
        let hover_entity = entity.clone();
        div()
            .id(ElementId::Name(format!("org-card-{}", node.id).into()))
            .test_support()
            .role(Role::TreeItem)
            .aria_label(spoken(&self.nodes, ix, &self.escalations))
            .aria_expanded(self.open == Some(ix))
            .absolute()
            .left(px(x))
            .top(px(card_top(y, lift, grown)))
            .w(px(CARD_W))
            .h(px(CARD_H))
            .flex()
            .flex_col()
            .rounded(corner::container(cx))
            .bg(tray)
            .shadow(if on {
                look::surface::resting_hover(cx)
            } else {
                look::surface::resting(cx)
            })
            .opacity(fade * grown)
            .cursor_pointer()
            .press_tint_on(tray, cx)
            .when(focused, |this| this.border_2().border_color(theme.ring))
            .on_hover(move |hovered, _, cx| {
                let hovered = *hovered;
                _ = hover_entity.update(cx, |this, cx| {
                    let next = if hovered {
                        Some(ix)
                    } else if this.hovered == Some(ix) {
                        None
                    } else {
                        this.hovered
                    };
                    if next != this.hovered {
                        this.hovered = next;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_: &ClickEvent, window, cx| {
                _ = entity.update(cx, |this, cx| {
                    this.focus.focus(window, cx);
                    this.toggle(ix, cx);
                });
            })
            .child(top)
            .child(
                h_flex()
                    .h(px(CARD_H - TOP_H))
                    .px(px(10.))
                    .gap(px(6.))
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(muted)
                    .child(foot),
            )
            .into_any_element()
    }
}
