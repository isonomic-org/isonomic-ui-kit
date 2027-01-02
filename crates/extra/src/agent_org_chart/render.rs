use super::*;

impl Render for AgentOrgChart {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let amber = theme.warning;
        let lay = layout(&self.nodes, self.list);
        let focused = self.focus.is_focused(window);
        // The chain under the pointer, or under the keyboard, comes forward.
        let lit: Vec<usize> = match (self.hovered, focused) {
            (Some(ix), _) if ix < self.nodes.len() => chain(&self.nodes, ix),
            (None, true) if self.cursor < self.nodes.len() => chain(&self.nodes, self.cursor),
            _ => Vec::new(),
        };

        // Lines, with the ones an escalation travels marked.
        let mut edges: Vec<(Vec<(f32, f32)>, bool, bool)> = Vec::new();
        let mut trails: Vec<(Vec<(f32, f32)>, f32)> = Vec::new();
        let mut escalated: Vec<(usize, usize)> = Vec::new();
        for esc in &self.escalations {
            let (Some(from), Some(to)) = (
                find(&self.nodes, &esc.from),
                escalation_target(&self.nodes, esc),
            ) else {
                continue;
            };
            let up = chain(&self.nodes, from);
            let mut path: Vec<(f32, f32)> = Vec::new();
            for pair in up.windows(2) {
                escalated.push((pair[1], pair[0]));
                let mut leg = edge_points(lay.at[pair[1]], lay.at[pair[0]], self.list);
                leg.reverse();
                if !path.is_empty() {
                    leg.remove(0);
                }
                path.extend(leg);
                if pair[1] == to {
                    break;
                }
            }
            let travelled =
                Presence::new(ElementId::Name(format!("org-esc-{}", esc.id).into()), true)
                    .transition(over(900, settle()))
                    .sample(window, cx)
                    .progress;
            if path.len() >= 2 {
                trails.push((path, travelled));
            }
        }
        for (kid, (x, y)) in lay.at.iter().enumerate() {
            if !lay.placed[kid] {
                continue;
            }
            let Some(up) = parent_of(&self.nodes, kid) else {
                continue;
            };
            if !lay.placed[up] {
                continue;
            }
            let on = lit.contains(&kid) && lit.contains(&up);
            let esc = escalated.contains(&(up, kid));
            edges.push((
                round_corners(&edge_points(lay.at[up], (*x, *y), self.list), 6.),
                on,
                esc,
            ));
        }
        // Pale grey lines, as the original draws them; the lit chain is a
        // step firmer.
        let edge = look::ink::faint_mark(cx);
        let edge_strong = look::ink::subtle(cx);
        let edge_dim = look::ink::hairline(cx);
        let any_lit = !lit.is_empty();
        let port_fill = theme.background;
        let lines = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let origin = bounds.origin;
                for (points, on, _) in &edges {
                    let color = if *on {
                        edge_strong
                    } else if any_lit {
                        edge_dim
                    } else {
                        edge
                    };
                    stroke(origin, points, color, window);
                    arrowhead(origin, points, color, window);
                }
                for (points, travelled) in &trails {
                    // The escalation's light runs up from the agent; the line
                    // behind it turns amber.
                    let done = partial(points, *travelled);
                    stroke(origin, &done, amber, window);
                }
                for (points, on, esc) in &edges {
                    let ring = if *esc {
                        amber
                    } else if *on {
                        edge_strong
                    } else {
                        edge
                    };
                    // The port sits just under the card, clear of its edge.
                    let (x, y) = points[0];
                    port(origin, (x, y + 4.), port_fill, ring, window);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let placed: Vec<usize> = (0..self.nodes.len()).filter(|&ix| lay.placed[ix]).collect();
        let mut cards = Vec::new();
        for ix in placed {
            cards.push(self.render_card(ix, lay.at[ix], &lit, window, cx));
        }
        let width = self.viewport.width();
        self.viewport.reveal(
            (focused && window.last_input_was_keyboard())
                .then(|| lay.at.get(self.cursor))
                .flatten()
                .map(|&(x, _)| (self.cursor, x, x + CARD_W)),
        );
        let details = self
            .open
            .filter(|ix| *ix < self.nodes.len() && lay.placed[*ix])
            .map(|ix| {
                let (x, y) = lay.at[ix];
                let offset = self.viewport.scroll.offset().x.to_f64() as f32;
                let left = details_left(x, lay.width, width, offset, self.list);
                self.render_details(ix, (left, y), window, cx)
            });

        let waiting = self.escalations.len();
        let entity = cx.entity().downgrade();
        let announce = self.escalations.last().and_then(|esc| {
            let from = find(&self.nodes, &esc.from)?;
            let to = escalation_target(&self.nodes, esc)?;
            Some(format!(
                "{} asks {}: {}",
                self.nodes[from].name, self.nodes[to].name, esc.label
            ))
        });

        v_flex()
            .id("agent-org-chart")
            .min_w_0()
            .w_full()
            .text_body()
            .text_color(theme.foreground)
            .child(
                h_flex()
                    .min_h(px(20.))
                    .mb(px(18.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.title.clone()),
                    )
                    .child(
                        h_flex()
                            .ml_auto()
                            .min_w_0()
                            .gap(px(8.))
                            .when(waiting > 0, |this| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .h(px(20.))
                                        .px(px(7.))
                                        .rounded(corner::md(cx))
                                        .bg(amber.opacity(0.14))
                                        .text_size(px(12.))
                                        .line_height(px(20.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(crate::common::readable(
                                            amber,
                                            theme
                                                .background
                                                .blend(theme.muted)
                                                .blend(amber.opacity(0.14)),
                                            cx,
                                        ))
                                        .child(format!("{waiting} waiting")),
                                )
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_caption()
                                    .text_color(look::ink::muted(cx))
                                    .child(count_line(&self.nodes, &self.escalations)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("org-chart-tree")
                    .test_support()
                    .track_focus(&self.focus)
                    .key_context("AgentOrgChart")
                    .on_key_down(cx.listener(Self::key_down))
                    .role(Role::Tree)
                    .aria_label(self.title.clone())
                    .w_full()
                    .relative()
                    .min_w_0()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        _ = entity.update(cx, |this, cx| {
                            if this.open.take().is_some() {
                                cx.emit(OrgEvent::Open(None));
                                cx.notify();
                            }
                        });
                    })
                    .child(if self.nodes.is_empty() {
                        div()
                            .w_full()
                            .py(px(24.))
                            .text_center()
                            .text_color(look::ink::muted(cx))
                            .child("Nobody in the chart yet")
                            .into_any_element()
                    } else {
                        div()
                            .id("org-diagram")
                            .w_full()
                            .overflow_x_scroll()
                            .track_scroll(&self.viewport.scroll)
                            .flex()
                            .child(
                                div()
                                    .relative()
                                    .flex_none()
                                    .when(!self.list, |this| this.mx_auto())
                                    .w(px(lay.width))
                                    .h(px(lay.height))
                                    .child(self.viewport.measure())
                                    .child(lines)
                                    .children(cards),
                            )
                            .into_any_element()
                    })
                    // The popover can extend below the last row.
                    .children(details),
            )
            .children(announce.map(|text| {
                div()
                    .id("org-announce")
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
