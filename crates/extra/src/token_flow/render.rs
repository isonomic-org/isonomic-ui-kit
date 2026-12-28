use super::*;

impl RenderOnce for TokenFlow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let edges = Rc::new(clean_links(
            &self.links,
            &self.sources,
            &self.models,
            &self.outcomes,
        ));
        let lens = [self.sources.len(), self.models.len(), self.outcomes.len()];

        let default_unit = self.default_unit;
        let ui = window.use_keyed_state(part("ui".into()), cx, move |_, _| Ui {
            unit: default_unit,
            hovered: None,
            focused: None,
            open: false,
        });
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();

        // Each card is its own Tab stop; the arrows move between them.
        let card_focus: Rc<[Vec<FocusHandle>; 3]> = Rc::new(std::array::from_fn(|col| {
            (0..lens[col])
                .map(|ix| {
                    window
                        .use_keyed_state(part(format!("card-focus-{col}-{ix}")), cx, |_, cx| {
                            cx.focus_handle().tab_stop(true)
                        })
                        .read(cx)
                        .clone()
                })
                .collect()
        }));
        let focused_card = (0..3).find_map(|col| {
            card_focus[col]
                .iter()
                .position(|handle| handle.is_focused(window))
                .map(|ix| (col, ix))
        });

        let unit = self.unit.unwrap_or(ui.read(cx).unit);
        let valid = |node: (usize, usize)| node.1 < lens[node.0];
        let focused = focused_card.or(ui.read(cx).focused.filter(|n| valid(*n)));
        let hovered = ui.read(cx).hovered.filter(|n| valid(*n));
        let open = ui.read(cx).open && focused.is_some();
        let lit_node = hovered.or(focused);

        let width = area.get().size.width.to_f64() as f32;
        let compact = width > 0. && width < COMPACT;
        let card_w = if compact { 84. } else { 168. };
        let min_card = lens.map(|len| if len > 7 { CARD_DENSE } else { CARD });

        // Bands ease to new widths; the numbers on the cards roll with them.
        let raw: Vec<f64> = edges.iter().map(|edge| edge.value(unit)).collect();
        let peak = raw.iter().copied().fold(0., f64::max).max(1e-9);
        let ease = Transition::new(Duration::from_millis(420));
        let values: Vec<f64> = edges
            .iter()
            .zip(&raw)
            .map(|(edge, value)| {
                let key = format!("band-{}-{}-{}", edge.stage, edge.from, edge.to);
                transition(part(key), (value / peak) as f32, ease.clone(), window, cx) as f64 * peak
            })
            .collect();
        let card_h = if lens.iter().any(|len| *len > 7) {
            CARD_DENSE
        } else {
            EVEN_CARD
        };
        let placement = place_even(&edges, &values, lens, self.height, card_h);
        let sizes = node_values(&edges, &values, lens);
        let exact = node_values(&edges, &raw, lens);
        let exact_tokens = node_values(
            &edges,
            &edges.iter().map(|e| e.tokens).collect::<Vec<_>>(),
            lens,
        );
        let exact_cost = node_values(
            &edges,
            &edges.iter().map(|e| e.cost).collect::<Vec<_>>(),
            lens,
        );
        let column_total = |sizes: &[Vec<f64>; 3]| {
            let first = sizes[0].iter().sum::<f64>();
            if first > 0. {
                first
            } else {
                sizes[1].iter().sum::<f64>()
            }
        };
        let total = column_total(&exact);
        let total_tokens = column_total(&exact_tokens);
        let total_cost = column_total(&exact_cost);

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line = ink.opacity(0.1);
        let nodes: [Vec<Node>; 3] = [
            self.sources
                .iter()
                .map(|s| Node {
                    label: s.label.clone(),
                    color: s.color.unwrap_or(s.kind.color(cx)),
                    icon: Some(s.kind.icon()),
                    apps: s.apps.iter().take(3).cloned().collect(),
                    more: s.total.unwrap_or(s.apps.len()).saturating_sub(3),
                })
                .collect(),
            self.models
                .iter()
                .map(|m| Node {
                    label: m.label.clone(),
                    color: m.color.unwrap_or(quiet.opacity(0.55)),
                    icon: None,
                    apps: Vec::new(),
                    more: 0,
                })
                .collect(),
            self.outcomes
                .iter()
                .map(|o| Node {
                    label: o.label.clone(),
                    color: o.color.unwrap_or(o.tone.color(cx)),
                    icon: Some(o.tone.icon()),
                    apps: Vec::new(),
                    more: 0,
                })
                .collect(),
        ];
        let nodes = Rc::new(nodes);
        let lit = lit_node.map(|node| lit_edges(&edges, node));
        let lit_cards: Option<Vec<(usize, usize)>> = lit.as_ref().map(|lit| {
            let mut cards = vec![lit_node.unwrap_or((0, 0))];
            for (edge, on) in edges.iter().zip(lit) {
                if *on {
                    let (from, to) = edge.ends();
                    cards.push(from);
                    cards.push(to);
                }
            }
            cards
        });

        let describe = |node: (usize, usize)| -> String {
            let (col, ix) = node;
            let name = &nodes[col][ix].label;
            let tokens = exact_tokens[col][ix];
            let cost = exact_cost[col][ix];
            let share = if total > 0. {
                (exact[col][ix] / total * 100.).round()
            } else {
                0.
            };
            let mut words = format!(
                "{name}, {} tokens, {}, {share}% of all",
                format_tokens(tokens),
                format_cost(cost)
            );
            if col == 1
                && let Some(price) = self.models[ix].price
            {
                words.push_str(&format!(", {} per 1K", format_cost(price / 1_000.)));
            }
            let mut parts = Vec::new();
            for edge in edges.iter() {
                let (from, to) = edge.ends();
                if from == node {
                    parts.push(format!(
                        "{} {}",
                        nodes[to.0][to.1].label,
                        format_value(edge.value(unit), unit)
                    ));
                }
            }
            if !parts.is_empty() {
                words.push_str(&format!(": to {}", parts.join(", ")));
            } else if col == 2 {
                let from: Vec<String> = edges
                    .iter()
                    .filter(|edge| edge.ends().1 == node)
                    .map(|edge| {
                        format!(
                            "{} {}",
                            nodes[1][edge.from].label,
                            format_value(edge.value(unit), unit)
                        )
                    })
                    .collect();
                if !from.is_empty() {
                    words.push_str(&format!(": from {}", from.join(", ")));
                }
            }
            words
        };

        // The bands, with a soft wave of fill sweeping across them.
        let bands = {
            let edges = edges.clone();
            let nodes = nodes.clone();
            let bands = placement.bands.clone();
            let period = if self.streaming { 1_600 } else { 3_200 };
            div().absolute().inset_0().with_animation(
                part("wave".into()),
                Animation::new(Duration::from_millis(period)).repeat(),
                move |this, t| {
                    let edges = edges.clone();
                    let nodes = nodes.clone();
                    let bands = bands.clone();
                    let lit = lit.clone();
                    this.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, _, window, _| {
                                let w = bounds.size.width.to_f64() as f32;
                                let x = [card_w, (w + card_w) / 2.];
                                let to_x = [(w - card_w) / 2., w - card_w];
                                let wave_at = -0.2 + t * 1.4;
                                for (ix, edge) in edges.iter().enumerate() {
                                    let (leave, arrive, thick) = bands[ix];
                                    if thick < 0.3 {
                                        continue;
                                    }
                                    let thin = thick <= THIN;
                                    let thick = thick.max(1.);
                                    let (from, to) = edge.ends();
                                    let a = nodes[from.0][from.1].color;
                                    let b = if thin { a } else { nodes[to.0][to.1].color };
                                    let strength = match (&lit, thin) {
                                        (Some(lit), true) if lit[ix] => 1.,
                                        (Some(_), true) => 0.15,
                                        (None, true) => 0.7,
                                        (Some(lit), false) if lit[ix] => 0.5,
                                        (Some(_), false) => 0.08,
                                        (None, false) => 0.28,
                                    };
                                    let x0 = x[edge.stage];
                                    let x1 = to_x[edge.stage];
                                    let path = |grow: f32| {
                                        band_path(bounds, x0, x1, leave, arrive, thick + grow)
                                    };
                                    if let Some(path) = path(0.) {
                                        window.paint_path(
                                            path,
                                            linear_gradient(
                                                90.,
                                                linear_color_stop(a.opacity(strength), 0.),
                                                linear_color_stop(b.opacity(strength), 1.),
                                            ),
                                        );
                                    }
                                    let centre = (x0 + x1) / 2. / w.max(1.);
                                    let swell = (-((wave_at - centre) / 0.16).powi(2)).exp();
                                    if swell > 0.02
                                        && lit.as_ref().is_none_or(|lit| lit[ix])
                                        && let Some(path) = path(0.)
                                    {
                                        window.paint_path(path, b.opacity(0.18 * swell));
                                    }
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                },
            )
        };

        let measure = {
            canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0()
        };

        let (card_hover, card_held) =
            isonomic_ui::component::press_fills(cx.theme().background, cx);
        let card = |node: (usize, usize)| -> AnyElement {
            let (col, ix) = node;
            let info = &nodes[col][ix];
            let (top, h) = placement.cards[col][ix];
            let dense = h < CARD - 1. || min_card[col] < CARD;
            let here = focused == Some(node);
            let dim = lit_cards
                .as_ref()
                .is_some_and(|cards| !cards.contains(&node));
            let shown = sizes[col][ix];
            let number = format_value(shown, unit);
            let fraction = if total > 0. {
                (exact[col][ix] / total) as f32
            } else {
                0.
            };
            let share_words = format!("{}%", (fraction * 100.).round());
            let mark: AnyElement = match info.icon {
                // A bare glyph in the kind's colour.
                Some(icon) => div()
                    .flex()
                    .flex_none()
                    .text_color(info.color)
                    .child(Icon::new(icon).size(px(16.)))
                    .into_any_element(),
                None => div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(22.))
                    .rounded(corner::md(cx))
                    .bg(isonomic_ui::white())
                    .border_1()
                    .border_color(line)
                    .text_badge()
                    .text_color(isonomic_ui::black())
                    .child(
                        info.label
                            .chars()
                            .next()
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_default(),
                    )
                    .into_any_element(),
            };
            let apps = (!info.apps.is_empty() && !compact && !dense && h >= 64.).then(|| {
                h_flex()
                    .flex_none()
                    .children(info.apps.iter().enumerate().map(|(n, app)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .when(n > 0, |this| this.ml(px(-5.)))
                            .rounded_full_style(cx)
                            .border_1()
                            .border_color(theme.background)
                            .bg(info.color.opacity(0.22))
                            .text_eyebrow()
                            .text_color(ink)
                            .child(app.chars().next().map(String::from).unwrap_or_default())
                    }))
                    .when(info.more > 0, |this| {
                        this.child(
                            div()
                                .ml_1()
                                .text_eyebrow()
                                .text_color(quiet)
                                .child(format!("+{}", info.more)),
                        )
                    })
            });
            let x = match col {
                0 => div().left_0(),
                1 => div().left(isonomic_ui::relative(0.5)).ml(px(-card_w / 2.)),
                _ => div().right_0(),
            };
            let words = describe(node);
            let ui_hover = ui.clone();
            let ui_click = ui.clone();
            let focus = card_focus[col][ix].clone();
            x.id(part(format!("card-{col}-{ix}")))
                .track_focus(&focus)
                .key_stop(cx)
                .absolute()
                .top(px(top))
                .h(px(h))
                .w(px(card_w))
                .flex()
                .items_center()
                .gap_2()
                .px(px(10.))
                .pt(px(4.))
                .pb(px(5.))
                .rounded(node_radius(theme.radius_lg))
                .bg(theme.background)
                .shadow(resting_shadow(cx))
                .when(here, |this| this.border_2().border_color(theme.blue))
                .opacity(if dim { 0.4 } else { 1. })
                .cursor_pointer()
                .hover({
                    let lifted = resting_hover_shadow(cx);
                    move |this| this.shadow(lifted).bg(card_hover)
                })
                .active(move |this| this.bg(card_held))
                .role(Role::Button)
                .aria_label(words)
                .on_hover(move |inside, _, cx| {
                    ui_hover.update(cx, |ui, cx| {
                        if *inside {
                            ui.hovered = Some(node);
                        } else if ui.hovered == Some(node) {
                            ui.hovered = None;
                        }
                        cx.notify();
                    });
                })
                .on_click(move |_, window, cx| {
                    ui_click.update(cx, |ui, cx| {
                        ui.open = !(ui.open && ui.focused == Some(node));
                        ui.focused = Some(node);
                        cx.notify();
                    });
                    focus.focus(window, cx);
                })
                .child(mark)
                .when(!compact, |this| {
                    if dense {
                        this.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(ink)
                                .child(info.label.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .text_color(quiet)
                                .child(number.clone()),
                        )
                    } else {
                        this.child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_body()
                                        .line_height(px(16.))
                                        .text_color(ink)
                                        .child(info.label.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.))
                                        .line_height(px(14.))
                                        .text_color(quiet)
                                        .child(number.clone()),
                                )
                                // Its share of the whole, as a short bar.
                                .when(h >= SHARE_BAR_ROOM, |this| {
                                    this.child(
                                        h_flex()
                                            .mt_1()
                                            .gap_1p5()
                                            .child(share_bar(info.color, fraction, cx))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.))
                                                    .line_height(px(14.))
                                                    .text_color(quiet)
                                                    .child(share_words.clone()),
                                            ),
                                    )
                                })
                                .children(apps.map(|apps| apps.mt_1())),
                        )
                    }
                })
                .when(compact, |this| {
                    this.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_caption()
                            .text_color(ink)
                            .child(if col == 1 {
                                format!("{} {number}", info.label)
                            } else {
                                number.clone()
                            }),
                    )
                })
                .into_any_element()
        };
        let cards: Vec<AnyElement> = (0..3)
            .flat_map(|col| (0..lens[col]).map(move |ix| (col, ix)))
            .map(card)
            .collect();

        // The details of the focused card, opened beside it.
        let details = focused.filter(|_| open).map(|node| {
            let (col, ix) = node;
            let (top, _) = placement.cards[col][ix];
            let info = &nodes[col][ix];
            let flows = |incoming: bool| -> Vec<String> {
                edges
                    .iter()
                    .filter(|edge| {
                        let (from, to) = edge.ends();
                        if incoming { to == node } else { from == node }
                    })
                    .map(|edge| {
                        let (from, to) = edge.ends();
                        let other = if incoming { from } else { to };
                        format!(
                            "{}: {} tokens, {}",
                            nodes[other.0][other.1].label,
                            format_tokens(edge.tokens),
                            format_cost(edge.cost)
                        )
                    })
                    .collect()
            };
            let section = |title: &str, rows: Vec<String>| {
                (!rows.is_empty()).then(|| {
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_eyebrow()
                                .text_color(quiet)
                                .child(title.to_string()),
                        )
                        .children(
                            rows.into_iter()
                                .map(|row| div().text_caption().text_color(ink).child(row)),
                        )
                })
            };
            let ui_out = ui.clone();
            let side = match col {
                2 => div().right(px(card_w + 8.)),
                1 => div()
                    .left(isonomic_ui::relative(0.5))
                    .ml(px(card_w / 2. + 8.)),
                _ => div().left(px(card_w + 8.)),
            };
            side.id(part("details".into()))
                .absolute()
                .top(px(top))
                .w(px(232.))
                .v_flex()
                .gap_2()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(theme.popover)
                .border_1()
                .border_color(line)
                .shadow_lg()
                .role(Role::Dialog)
                .aria_label(format!("{} details", info.label))
                .occlude()
                .on_mouse_down_out(move |_, _, cx| {
                    ui_out.update(cx, |ui, cx| {
                        ui.open = false;
                        cx.notify();
                    });
                })
                .child(div().text_label().text_color(ink).child(info.label.clone()))
                .child(div().text_caption().text_color(quiet).child(format!(
                    "{} tokens · {}",
                    format_tokens(exact_tokens[col][ix]),
                    format_cost(exact_cost[col][ix])
                )))
                .when(col == 1, |this| {
                    this.when_some(self.models[ix].price, |this, price| {
                        this.child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(format!("{} / 1K tokens", format_cost(price / 1_000.))),
                        )
                    })
                })
                .children(section("In", flows(true)))
                .children(section("Out", flows(false)))
        });

        let diagram = {
            let ui = ui.clone();
            let cards_at = placement.cards.clone();
            let card_keys = card_focus.clone();
            let diagram_focus = focus.clone();
            div()
                .id(part("diagram".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!(
                    "{}: {} tokens, {}",
                    self.title,
                    format_tokens(total_tokens),
                    format_cost(total_cost)
                ))
                .when_some(focused.map(describe), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(placement.height))
                .rounded(corner::lg(cx))
                .focus_visible(|this| this.bg(ink.opacity(0.03)))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let on_card = (0..3).find_map(|col| {
                        card_keys[col]
                            .iter()
                            .position(|handle| handle.is_focused(window))
                            .map(|ix| (col, ix))
                    });
                    if on_card.is_none() && !diagram_focus.is_focused(window) {
                        return;
                    }
                    let key = event.keystroke.key.as_str();
                    let moved = ui.update(cx, |ui, cx| {
                        let at = on_card.or(ui.focused.filter(|n| n.1 < cards_at[n.0].len()));
                        let mut moved = None;
                        match (key, at) {
                            ("escape", _) => {
                                // A focused card stays lit, so only an open
                                // detail, a hover or a remembered card that is
                                // drawn without focus counts as a change.
                                let valid = |n: &(usize, usize)| n.1 < cards_at[n.0].len();
                                let remembered = ui.focused.filter(valid);
                                let changes = (ui.open && at.is_some())
                                    || ui.hovered.filter(valid).is_some()
                                    || (on_card.is_none() && remembered.is_some());
                                if !changes {
                                    return None;
                                }
                                ui.open = false;
                                ui.focused = None;
                                ui.hovered = None;
                            }
                            // On a card, its own keyboard click toggles it.
                            ("enter" | "space", Some(at)) if on_card.is_none() => {
                                ui.focused = Some(at);
                                ui.open = !ui.open;
                            }
                            ("up" | "down" | "left" | "right" | "home" | "end", None) => {
                                match step((0, 0), "home", &cards_at) {
                                    Some(first) => moved = Some(first),
                                    None => return None,
                                }
                            }
                            (_, Some(at)) => match step(at, key, &cards_at) {
                                Some(next) => moved = Some(next),
                                None => return None,
                            },
                            _ => return None,
                        }
                        if let Some(next) = moved {
                            ui.focused = Some(next);
                            ui.open = false;
                        }
                        cx.notify();
                        Some(moved)
                    });
                    let Some(moved) = moved else {
                        return;
                    };
                    if let Some((col, ix)) = moved
                        && let Some(handle) = card_keys[col].get(ix)
                    {
                        window.focus(handle, cx);
                    }
                    cx.stop_propagation();
                })
                .child(measure)
                .child(bands)
                .children(cards)
                .children(details)
        };

        let switch = {
            let make = |choice: FlowUnit, label: &'static str, spoken: &'static str| {
                let ui = ui.clone();
                let handler = self.on_unit_change.clone();
                let controlled = self.unit.is_some();
                Button::new(part(format!("unit-{label}")))
                    .ghost()
                    .xsmall()
                    .selected(unit == choice)
                    .label(label)
                    .accessibility_label(spoken)
                    .on_click(move |_, window, cx| {
                        if !controlled {
                            ui.update(cx, |ui, cx| {
                                ui.unit = choice;
                                cx.notify();
                            });
                        }
                        if let Some(handler) = &handler {
                            handler(choice, window, cx);
                        }
                    })
            };
            h_flex()
                .id(part("unit".into()))
                .role(Role::RadioGroup)
                .aria_label("Show tokens or cost")
                .gap_0p5()
                .child(make(FlowUnit::Tokens, "Tokens", "Tokens"))
                .child(make(FlowUnit::Cost, "$", "Cost in dollars"))
                .into_any_element()
        };

        let previous = match unit {
            FlowUnit::Tokens => self.previous.0,
            FlowUnit::Cost => self.previous.1,
        };
        // The change is a tinted pill: green when it went down.
        let badge = (!self.streaming)
            .then(|| change(total, previous))
            .flatten()
            .map(|(words, less)| {
                let tone = if less { theme.green } else { theme.red };
                div()
                    .debug_selector(|| "token-flow-change".into())
                    .flex_none()
                    .px(px(6.))
                    .pt(px(2.))
                    .pb(px(3.))
                    .rounded(corner::sm(cx))
                    .bg(tone.opacity(0.16))
                    .text_caption()
                    .line_height(px(15.))
                    .font_medium()
                    .text_color(tone)
                    .child(words)
            });
        let faint_rule = isonomic_ui::component::look::ink::hairline(cx);
        // The total in large figures, then its unit and the cost.
        let headline = h_flex()
            .items_baseline()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "token-flow-total".into())
                    .text_size(px(22.))
                    .line_height(px(26.))
                    .font_medium()
                    .text_color(ink)
                    .child(format_tokens(total_tokens)),
            )
            .child(
                div()
                    .text_caption()
                    .line_height(px(15.))
                    .text_color(quiet)
                    .child(if self.streaming {
                        "tokens so far"
                    } else {
                        "tokens"
                    }),
            )
            .child(div().w(px(1.)).h(px(12.)).bg(faint_rule))
            .child(
                div()
                    .text_caption()
                    .line_height(px(15.))
                    .text_color(quiet)
                    .child(format_cost(total_cost)),
            )
            .children(badge);

        let title_bar = h_flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .size(px(16.))
                    .rounded(corner::sm(cx))
                    .bg(theme.blue),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_label()
                    .line_height(px(16.))
                    .text_color(ink)
                    .child(self.title.clone()),
            )
            .child(switch);

        // One flat card.
        v_flex()
            .id(self.id.clone())
            .debug_selector(|| "token-flow-card".into())
            .w_full()
            .gap_3()
            .px_4()
            .py(px(14.))
            .rounded(theme.radius_lg)
            .bg(theme.background)
            .shadow(resting_shadow(cx))
            .child(title_bar)
            .child(headline)
            .child(diagram)
            .refine_style(&self.style)
    }
}
