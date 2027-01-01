use super::*;

impl RenderOnce for AgentStateMachine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let states = Rc::new(self.states.clone());
        let count = states.len();
        let links = clean_transitions(&states, &self.transitions);
        let cells = arrange(&states, &links);

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui {
            hovered: None,
            focused: None,
            open: None,
            last: None,
            moved: None,
        });
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let keyboard = window.last_input_was_keyboard();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();

        let current = self
            .current
            .as_ref()
            .and_then(|id| states.iter().position(|s| &s.id == id));
        // When the agent moves on, light the line it took.
        if ui.read(cx).last != self.current {
            let before = ui.read(cx).last.clone();
            let line = before.and_then(|before| {
                let from = states.iter().position(|s| s.id == before)?;
                links
                    .iter()
                    .position(|l| l.from == from && Some(l.to) == current)
            });
            let current_id = self.current.clone();
            ui.update(cx, |ui, _| {
                let seen = ui.last.is_some();
                ui.last = current_id;
                if let (true, Some(line)) = (seen, line) {
                    let n = ui.moved.map_or(1, |(_, n)| n + 1);
                    ui.moved = Some((line, n));
                }
            });
        }

        let width = area.get().size.width.to_f64() as f32;
        let geometry = lay_out(&cells, &links, if width > 0. { width } else { 900. });

        let valid = |t: Target| match t {
            Target::State(ix) => ix < count,
            Target::Line(ix) => ix < links.len(),
        };
        let hovered = ui.read(cx).hovered.filter(|t| valid(*t));
        // Every state and every count is a Tab stop of its own.
        let mut stop = |name: String| {
            window
                .use_keyed_state(part(name), cx, |_, cx| cx.focus_handle().tab_stop(true))
                .read(cx)
                .clone()
        };
        let state_stops: Vec<FocusHandle> = (0..count)
            .map(|ix| stop(format!("stop-state-{ix}")))
            .collect();
        let line_stops: Vec<FocusHandle> = (0..links.len())
            .map(|n| stop(format!("stop-line-{n}")))
            .collect();
        let focused = state_stops.iter().position(|stop| stop.is_focused(window));
        let open = ui.read(cx).open.filter(|t| valid(*t));
        let moved = ui.read(cx).moved.filter(|(l, _)| *l < links.len());

        let lit_lines: Option<Vec<bool>> = hovered.map(|t| match t {
            Target::State(ix) => links.iter().map(|l| l.from == ix || l.to == ix).collect(),
            Target::Line(n) => (0..links.len()).map(|m| m == n).collect(),
        });
        let lit_states: Option<Vec<bool>> = hovered.map(|t| {
            let mut on = vec![false; count];
            match t {
                Target::State(ix) => {
                    on[ix] = true;
                    for l in &links {
                        if l.from == ix {
                            on[l.to] = true;
                        }
                        if l.to == ix {
                            on[l.from] = true;
                        }
                    }
                }
                Target::Line(n) => {
                    on[links[n].from] = true;
                    on[links[n].to] = true;
                }
            }
            on
        });

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line_color = ink.opacity(0.1);
        let fill = theme.background;
        let blue = theme.blue;
        let amber = theme.yellow;
        let agent_color = theme.blue;
        let format = self.format_time.clone();
        let reached = |ix: usize| current == Some(ix) || states[ix].visits.unwrap_or(0) > 0;
        let tone = |ix: usize| -> Hsla {
            match states[ix].kind {
                StateKind::Waiting => amber,
                StateKind::Error => theme.red,
                StateKind::Final if reached(ix) => theme.green,
                StateKind::Final => quiet,
                StateKind::Normal => states[ix].color.unwrap_or(blue),
            }
        };
        let tones: Vec<Hsla> = (0..count).map(tone).collect();

        let describe_state = |ix: usize| -> String {
            let state = &states[ix];
            let mut words = state.label.to_string();
            if current == Some(ix) {
                words.push_str(", current state");
            }
            match state.kind {
                StateKind::Waiting => words.push_str(", waits for a person"),
                StateKind::Error => words.push_str(", error"),
                StateKind::Final => words.push_str(", final"),
                StateKind::Normal => {}
            }
            if let Some(visits) = state.visits {
                let times = if visits == 1 { "time" } else { "times" };
                words.push_str(&format!(", entered {visits} {times}"));
            }
            if let Some(time) = state.time.filter(|t| t.is_finite()) {
                words.push_str(&format!(", {} here", format(time)));
            }
            let leads: Vec<String> = links
                .iter()
                .filter(|l| l.from == ix)
                .map(|l| {
                    format!(
                        "{} on {}",
                        states[l.to].label, self.transitions[l.source].label
                    )
                })
                .collect();
            if !leads.is_empty() {
                words.push_str(&format!(". Leads to {}", leads.join(", ")));
            }
            words
        };
        let describe_line = |n: usize| -> String {
            let link = &links[n];
            let t = &self.transitions[link.source];
            let route = if link.from == link.to {
                format!("{} again", states[link.from].label)
            } else {
                format!("{} to {}", states[link.from].label, states[link.to].label)
            };
            match t.count {
                Some(c) => {
                    let times = if c == 1 { "time" } else { "times" };
                    format!("{}: {route}, {c} {times}", t.label)
                }
                None => format!("{}: {route}", t.label),
            }
        };

        let select = {
            let handler = self.on_select.clone();
            let ids: Vec<SharedString> = states.iter().map(|s| s.id.clone()).collect();
            let line_ids: Vec<SharedString> = links.iter().map(|l| l.id.clone()).collect();
            Rc::new(
                move |t: Option<Target>, window: &mut Window, cx: &mut App| {
                    if let Some(handler) = &handler {
                        let selection = t.map(|t| match t {
                            Target::State(ix) => MachineSelection::State(ids[ix].clone()),
                            Target::Line(n) => MachineSelection::Transition(line_ids[n].clone()),
                        });
                        handler(selection.as_ref(), window, cx);
                    }
                },
            )
        };
        let toggle = {
            let ui = ui.clone();
            let select = select.clone();
            Rc::new(move |t: Target, window: &mut Window, cx: &mut App| {
                let now = ui.update(cx, |ui, cx| {
                    ui.open = if ui.open == Some(t) { None } else { Some(t) };
                    if let Target::State(ix) = t {
                        ui.focused = Some(ix);
                    }
                    cx.notify();
                    ui.open
                });
                select(now, window, cx);
            })
        };
        let hover = {
            let ui = ui.clone();
            Rc::new(move |t: Target, inside: bool, cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    if inside {
                        ui.hovered = Some(t);
                    } else if ui.hovered == Some(t) {
                        ui.hovered = None;
                    }
                    cx.notify();
                });
            })
        };

        // The lines, their arrowheads, the start dot and the light.
        let drawing = {
            let geometry = geometry.clone();
            let lit = lit_lines.clone();
            let taken: Vec<bool> = links
                .iter()
                .map(|l| self.transitions[l.source].count.unwrap_or(0) > 0)
                .collect();
            let first = geometry.cards.first().copied();
            let draw = move |bounds: Bounds<Pixels>,
                             light: Option<(usize, f32)>,
                             window: &mut Window| {
                let at = |(x, y): (f32, f32)| point(bounds.left() + px(x), bounds.top() + px(y));
                if let Some((x, y)) = first {
                    let dot = (x - 20., y + CARD_H / 2.);
                    let mut path = PathBuilder::fill();
                    for k in 0..=16 {
                        let a = k as f32 / 16. * std::f32::consts::TAU;
                        let p = at((dot.0 + 4. * a.cos(), dot.1 + 4. * a.sin()));
                        if k == 0 {
                            path.move_to(p)
                        } else {
                            path.line_to(p)
                        }
                    }
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink.opacity(0.7));
                    }
                    let mut stem = PathBuilder::stroke(px(1.25));
                    stem.move_to(at((dot.0 + 4., dot.1)));
                    stem.line_to(at((x - 2., dot.1)));
                    if let Ok(stem) = stem.build() {
                        window.paint_path(stem, ink.opacity(0.4));
                    }
                }
                let polyline =
                    |points: &[(f32, f32)], width: f32, color: Hsla, window: &mut Window| {
                        if points.len() < 2 {
                            return;
                        }
                        let mut path = PathBuilder::stroke(px(width));
                        path.move_to(at(points[0]));
                        for spot in &points[1..] {
                            path.line_to(at(*spot));
                        }
                        if let Ok(path) = path.build() {
                            window.paint_path(path, color);
                        }
                    };
                for (n, (p, route)) in geometry.lines.iter().enumerate() {
                    let strong = lit.as_ref().is_none_or(|l| l[n]);
                    let color = match (strong, taken[n]) {
                        // Pale lines, as the original draws them.
                        (false, _) => ink.opacity(0.06),
                        (true, true) => ink.opacity(0.3),
                        (true, false) => ink.opacity(0.17),
                    };
                    let path = machine_route(p, *route);
                    polyline(&path, 1.25, color, window);
                    if *route != Route::Retry {
                        let start = at(p[0]);
                        wire_port(
                            (f32::from(start.x), f32::from(start.y)),
                            fill,
                            color,
                            window,
                        );
                    }
                    let before = path
                        .get(path.len().saturating_sub(2))
                        .copied()
                        .unwrap_or(p[0]);
                    let (dx, dy) = (p[3].0 - before.0, p[3].1 - before.1);
                    let len = (dx * dx + dy * dy).sqrt().max(0.01);
                    let (ux, uy) = (dx / len, dy / len);
                    // A small filled head rather than an open chevron.
                    let mut head = PathBuilder::fill();
                    head.move_to(at((p[3].0 - ux * 5. + uy * 3., p[3].1 - uy * 5. - ux * 3.)));
                    head.line_to(at(p[3]));
                    head.line_to(at((p[3].0 - ux * 5. - uy * 3., p[3].1 - uy * 5. + ux * 3.)));
                    head.close();
                    if let Ok(head) = head.build() {
                        window.paint_path(head, color);
                    }
                }
                if let Some((n, t)) = light
                    && t < 1.
                {
                    let (p, route) = &geometry.lines[n];
                    let path = machine_route(p, *route);
                    let head_at = t * 1.25;
                    for k in 0..10 {
                        let a = (head_at - k as f32 * 0.03).min(1.);
                        let b = a - 0.03;
                        if b < 0. {
                            break;
                        }
                        polyline(
                            &stretch(&path, b, a),
                            2.5,
                            blue.opacity(0.95 * (1. - k as f32 / 10.)),
                            window,
                        );
                    }
                }
            };
            let draw = Rc::new(draw);
            match moved {
                Some((line, n)) => div()
                    .absolute()
                    .inset_0()
                    .with_animation(
                        part(format!("light-{n}")),
                        Animation::new(Duration::from_millis(900)),
                        move |this, t| {
                            let draw = draw.clone();
                            this.child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        draw(bounds, Some((line, t)), window)
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                        },
                    )
                    .into_any_element(),
                None => canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| draw(bounds, None, window),
                )
                .absolute()
                .inset_0()
                .into_any_element(),
            }
        };

        let measure = {
            canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0()
        };

        let card = |ix: usize| -> AnyElement {
            let state = &states[ix];
            let (left, top) = geometry.cards[ix];
            let color = tones[ix];
            let here = focused == Some(ix) && keyboard;
            let now = current == Some(ix);
            let stop = state_stops[ix].clone();
            let key_stop = stop.clone();
            let key_toggle = toggle.clone();
            let dim = lit_states.as_ref().is_some_and(|l| !l[ix]);
            let toggle = toggle.clone();
            let hover = hover.clone();
            let icon: AnyElement = match state.kind {
                StateKind::Normal => div()
                    .flex_none()
                    .size(px(8.))
                    .rounded_full_style(cx)
                    .bg(color)
                    .into_any_element(),
                kind => div()
                    .flex_none()
                    .text_color(color)
                    .child(
                        Icon::new(match kind {
                            StateKind::Waiting => CatalogIcon::Hourglass,
                            StateKind::Error => CatalogIcon::WarningFilled,
                            _ => CatalogIcon::CenterCircle,
                        })
                        .size(px(14.)),
                    )
                    .into_any_element(),
            };
            let mut facts: Vec<String> = Vec::new();
            if let Some(time) = state.time.filter(|t| t.is_finite()) {
                facts.push(format(time));
            }
            if let Some(visits) = state.visits {
                facts.push(format_count(visits));
            }
            let tools = state.tools.len();
            let shown = if tools > 3 { 2 } else { tools };
            let wash = match state.kind {
                StateKind::Waiting => amber.opacity(0.1),
                StateKind::Error if reached(ix) => theme.red.opacity(0.08),
                StateKind::Final if reached(ix) => theme.green.opacity(0.08),
                _ if now => agent_color.opacity(0.08),
                _ => theme.background,
            };
            let body =
                div()
                    .id(part(format!("state-{ix}")))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(geometry.card_w))
                    .h(px(CARD_H))
                    .v_flex()
                    .justify_center()
                    .gap_0p5()
                    .px_3()
                    .rounded(corner::xl(cx))
                    .bg(wash)
                    .border_1()
                    .border_color(if here {
                        blue
                    } else if now && state.kind == StateKind::Waiting {
                        amber
                    } else if now {
                        agent_color.opacity(0.6)
                    } else if state.kind == StateKind::Error {
                        theme.red.opacity(0.5)
                    } else {
                        line_color
                    })
                    .when(here || now, |this| this.border_2())
                    .opacity(if dim { 0.35 } else { 1. })
                    .cursor_pointer()
                    .hover(|this| this.border_color(ink.opacity(0.3)))
                    .active(|this| this.bg(ink.opacity(0.06)))
                    .track_focus(&stop)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if key_stop.is_focused(window)
                            && matches!(event.keystroke.key.as_str(), "enter" | "space")
                        {
                            key_toggle(Target::State(ix), window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .role(Role::Button)
                    .aria_label(describe_state(ix))
                    .aria_expanded(open == Some(Target::State(ix)))
                    .on_hover(move |inside, _, cx| hover(Target::State(ix), *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::State(ix), window, cx))
                    .child(
                        h_flex().gap_2().child(icon).child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_body_large()
                                .text_color(if reached(ix) || now {
                                    ink
                                } else {
                                    ink.opacity(0.8)
                                })
                                .child(state.label.clone()),
                        ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .pl(px(16.))
                            .child(
                                div()
                                    .flex_none()
                                    .text_body()
                                    .text_color(if now {
                                        // The waiting state breathes up to an 18% wash.
                                        let surface = if state.kind == StateKind::Waiting {
                                            amber.opacity(0.18)
                                        } else {
                                            wash
                                        };
                                        crate::common::readable(color, surface, cx)
                                    } else {
                                        quiet
                                    })
                                    .child(if facts.is_empty() {
                                        "Not reached".to_string()
                                    } else {
                                        facts.join(" · ")
                                    }),
                            )
                            .child(div().flex_1())
                            .when(!state.apps.is_empty(), |this| {
                                this.child(
                                    h_flex()
                                        .flex_none()
                                        .gap_0p5()
                                        .p_0p5()
                                        .rounded(corner::sm(cx))
                                        .border_1()
                                        .border_color(line_color)
                                        .children(state.apps.iter().take(3).map(|app| {
                                            Icon::new(*app).size(px(13.)).text_color(ink)
                                        })),
                                )
                            })
                            .when(state.apps.is_empty(), |this| {
                                this.child(
                                    h_flex()
                                        .flex_none()
                                        .children(state.tools.iter().take(shown).enumerate().map(
                                            |(n, tool)| {
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(16.))
                                                    .when(n > 0, |this| this.ml(px(-4.)))
                                                    .rounded(corner::sm(cx))
                                                    .border_1()
                                                    .border_color(theme.background)
                                                    .bg(ink.opacity(0.1))
                                                    .text_eyebrow()
                                                    .text_color(ink)
                                                    .child(
                                                        tool.chars()
                                                            .next()
                                                            .map(String::from)
                                                            .unwrap_or_default(),
                                                    )
                                            },
                                        ))
                                        .when(tools > 3, |this| {
                                            this.child(
                                                div()
                                                    .ml_1()
                                                    .text_eyebrow()
                                                    .text_color(quiet)
                                                    .child(format!("+{}", tools - 2)),
                                            )
                                        }),
                                )
                            }),
                    );
            if now && state.kind == StateKind::Waiting {
                body.with_animation(
                    part(format!("breathe-{ix}")),
                    Animation::new(Duration::from_millis(2_400)).repeat(),
                    move |this, t| {
                        let swell = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        this.bg(amber.opacity(0.08 + 0.1 * swell))
                    },
                )
                .into_any_element()
            } else if now {
                body.with_animation(
                    part(format!("glow-{ix}")),
                    Animation::new(Duration::from_millis(1_800)).repeat(),
                    move |this, t| {
                        let swell = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        this.border_color(agent_color.opacity(0.4 + 0.5 * swell))
                    },
                )
                .into_any_element()
            } else {
                body.into_any_element()
            }
        };
        let cards: Vec<AnyElement> = (0..count).map(card).collect();

        let counts: Vec<AnyElement> = links
            .iter()
            .enumerate()
            .map(|(n, link)| {
                let (p, _) = &geometry.lines[n];
                let spot = p[4];
                let t = &self.transitions[link.source];
                let dim = lit_lines.as_ref().is_some_and(|l| !l[n]);
                let toggle = toggle.clone();
                let hover = hover.clone();
                // A transition not taken yet still names its count, 0×.
                let text = format_count(t.count.unwrap_or(0));
                let is_open = open == Some(Target::Line(n));
                let stop = line_stops[n].clone();
                let ring = stop.is_focused(window) && keyboard;
                let key_stop = stop.clone();
                let key_toggle = toggle.clone();
                let badge = div()
                    .id(part(format!("line-{n}")))
                    .track_focus(&stop)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if key_stop.is_focused(window)
                            && matches!(event.keystroke.key.as_str(), "enter" | "space")
                        {
                            key_toggle(Target::Line(n), window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .absolute()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner::full(cx))
                    .bg(theme.background)
                    .border_1()
                    .border_color(if is_open || ring { blue } else { line_color })
                    .when(ring, |this| this.border_2())
                    .opacity(if dim { 0.35 } else { 1. })
                    .cursor_pointer()
                    .hover(|this| this.border_color(ink.opacity(0.3)))
                    .active(|this| this.bg(ink.opacity(0.08)))
                    .role(Role::Button)
                    .aria_label(describe_line(n))
                    .aria_expanded(is_open)
                    .on_hover(move |inside, _, cx| hover(Target::Line(n), *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::Line(n), window, cx));
                badge
                    .left(px(spot.0 - 13.))
                    .top(px(spot.1 - 9.))
                    .min_w(px(26.))
                    .h(px(18.))
                    .px_1()
                    .text_caption()
                    .text_color(if t.count.unwrap_or(0) > 0 { ink } else { quiet })
                    .child(text)
                    .into_any_element()
            })
            .collect();

        let diagram = {
            let ui = ui.clone();
            let select = select.clone();
            let cards_at: Vec<(f32, f32)> = geometry.cards.clone();
            div()
                .id(part("diagram".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!(
                    "{} state diagram",
                    self.title.clone().unwrap_or(self.agent.clone())
                ))
                .when_some(focused.map(describe_state), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(geometry.height))
                .rounded(corner::lg(cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let at = state_stops.iter().position(|stop| stop.is_focused(window));
                    match (key, at) {
                        ("escape", _) => {
                            ui.update(cx, |ui, cx| {
                                ui.open = None;
                                cx.notify();
                            });
                            select(None, window, cx);
                        }
                        (_, Some(ix)) => match step(ix, key, &cards_at) {
                            Some(next) => {
                                state_stops[next].focus(window, cx);
                                ui.update(cx, |ui, cx| {
                                    ui.focused = Some(next);
                                    cx.notify();
                                })
                            }
                            None => return,
                        },
                        _ => return,
                    }
                    cx.stop_propagation();
                })
                .child(measure)
                .child(drawing)
                .children(cards)
                .children(counts)
        };

        let details = open.map(|t| {
            let body = v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04));
            match t {
                Target::State(ix) => {
                    let state = &states[ix];
                    let waiting_now = state.kind == StateKind::Waiting && current == Some(ix);
                    let actions = waiting_now
                        .then(|| {
                            let approve = self.on_approve.clone().map(|handler| {
                                let id = state.id.clone();
                                let ui = ui.clone();
                                Button::new(part("approve".into()))
                                    .primary()
                                    .small()
                                    .label("Approve")
                                    .on_click(move |_, window, cx| {
                                        handler(&id, window, cx);
                                        ui.update(cx, |ui, cx| {
                                            ui.open = None;
                                            cx.notify();
                                        });
                                    })
                            });
                            let reject = self.on_reject.clone().map(|handler| {
                                let id = state.id.clone();
                                let ui = ui.clone();
                                Button::new(part("reject".into()))
                                    .ghost()
                                    .small()
                                    .label("Reject")
                                    .on_click(move |_, window, cx| {
                                        handler(&id, window, cx);
                                        ui.update(cx, |ui, cx| {
                                            ui.open = None;
                                            cx.notify();
                                        });
                                    })
                            });
                            (approve.is_some() || reject.is_some())
                                .then(|| h_flex().gap_2().pt_1().children(approve).children(reject))
                        })
                        .flatten();
                    body.child(
                        div()
                            .text_label()
                            .text_color(ink)
                            .child(state.label.clone()),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(quiet)
                            .child(describe_state(ix)),
                    )
                    .when_some(state.description.clone(), |this, d| {
                        this.child(div().text_body().text_color(ink).child(d))
                    })
                    .when(!state.tools.is_empty(), |this| {
                        this.child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(format!("Tools: {}", state.tools.join(", "))),
                        )
                    })
                    .children(actions)
                }
                Target::Line(n) => {
                    let t = &self.transitions[links[n].source];
                    body.child(div().text_label().text_color(ink).child(describe_line(n)))
                        .when_some(t.detail.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                }
            }
        });

        let mark = {
            let bits = mark_bits(&self.agent);
            div().flex_none().size(px(12.)).flex().flex_wrap().children(
                bits.into_iter()
                    .map(move |on| div().size(px(4.)).when(on, |this| this.bg(agent_color))),
            )
        };
        let where_now = current
            .map(|ix| format!("In {}", states[ix].label))
            .unwrap_or_else(|| "Not started".into());
        let now_color = current.map_or(quiet, |ix| tones[ix]);
        let taken_total: usize = self.transitions.iter().filter_map(|t| t.count).sum();
        let head = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(mark)
            .child(
                div()
                    .flex_none()
                    .text_title()
                    .font_medium()
                    .text_color(ink)
                    .child(self.title.clone().unwrap_or(self.agent.clone())),
            )
            .when(self.title.is_some(), |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_body()
                        .text_color(quiet)
                        .child(self.agent.clone()),
                )
            })
            .children(self.model.clone().map(|m| {
                h_flex()
                    .min_w_0()
                    .gap_1()
                    .text_body()
                    .text_color(quiet)
                    .child(
                        Icon::new(CatalogIcon::AiGenerate)
                            .size(px(14.))
                            .text_color(quiet),
                    )
                    .child(div().truncate().child(m))
            }));
        let aside = h_flex()
            .flex_none()
            .gap_3()
            .child(div().text_body().text_color(quiet).child(format!(
                "{taken_total} transition{}",
                if taken_total == 1 { "" } else { "s" }
            )))
            .child(
                h_flex()
                    .id(part("now".into()))
                    .role(Role::Status)
                    .aria_label(where_now.clone())
                    .gap_1p5()
                    .h(px(22.))
                    .px_2()
                    .rounded(corner::md(cx))
                    .bg(now_color.opacity(0.1))
                    .text_body()
                    .font_medium()
                    .text_color(crate::common::readable(
                        now_color,
                        now_color.opacity(0.1),
                        cx,
                    ))
                    .child(div().size(px(6.)).rounded_full_style(cx).bg(now_color))
                    .child(where_now),
            );

        // One flat white card: the header row sits on the same surface as
        // the diagram, with no tray behind it.
        panel(cx)
            .w_full()
            .id(self.id.clone())
            .child(
                h_flex()
                    .gap_3()
                    .pl(px(22.))
                    .pr(px(18.))
                    .pt(px(18.))
                    .pb_2()
                    .child(head)
                    .child(aside),
            )
            .child(
                div()
                    .px(px(22.))
                    .pt_2()
                    .pb(px(22.))
                    .v_flex()
                    .gap_3()
                    .child(diagram)
                    .children(details),
            )
            .refine_style(&self.style)
    }
}
