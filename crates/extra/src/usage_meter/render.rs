use super::*;

impl RenderOnce for UsageMeter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let accent = theme.info;
        let warning = theme.warning;
        let amber = theme.yellow;
        let danger = theme.danger;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| MeterState {
            hovered: None,
            period: None,
            day: None,
            metric: None,
            kept: None,
        });
        let (hovered, kept, kept_period) = {
            let state = state.read(cx);
            (state.hovered, state.kept, state.period.clone())
        };
        let keyed_focus = |name: String, window: &mut Window, cx: &mut App| {
            window
                .use_keyed_state(
                    ElementId::NamedChild(self.id.clone().into(), name.into()),
                    cx,
                    |_, cx| cx.focus_handle().tab_stop(true),
                )
                .read(cx)
                .clone()
        };
        let row_focus: Vec<FocusHandle> = (0..self.parts.len())
            .map(|ix| keyed_focus(format!("row-focus-{ix}"), window, cx))
            .collect();
        let period_focus: Rc<Vec<FocusHandle>> = Rc::new(
            (0..self.periods.len())
                .map(|ix| keyed_focus(format!("period-focus-{ix}"), window, cx))
                .collect(),
        );
        let keyboard = window.last_input_was_keyboard();
        // The row the keyboard is on is highlighted as if pointed at.
        let focused_row = row_focus
            .iter()
            .position(|handle| handle.is_focused(window))
            .filter(|_| keyboard);
        let hovered = hovered
            .or(focused_row)
            .or(kept)
            .filter(|ix| *ix < self.parts.len());
        let period = self
            .period
            .clone()
            .or(kept_period)
            .or_else(|| self.periods.first().map(|(id, _)| id.clone()));

        let used: f64 = self.parts.iter().map(|part| part.amount).sum();
        let level = usage_level(used, self.allowance, self.warn_at);
        let share = percent(used, self.allowance);
        let colors: Vec<Hsla> = self
            .parts
            .iter()
            .enumerate()
            .map(|(ix, part)| {
                part.color.unwrap_or_else(|| match part_strength(ix) {
                    Some(strength) => accent.opacity(strength),
                    None => quiet.opacity(0.45),
                })
            })
            .collect();
        let hover = |ix: usize| {
            let state = state.clone();
            move |hovered: &bool, _: &mut Window, cx: &mut App| {
                let next = hovered.then_some(ix);
                state.update(cx, |state, cx| {
                    if *hovered || state.hovered == Some(ix) {
                        state.hovered = next;
                        cx.notify();
                    }
                })
            }
        };

        let caption = match (self.plan.clone(), self.renews_in.map(renewal_words)) {
            (Some(plan), Some(renewal)) => Some(format!("{plan}, {renewal}")),
            (Some(plan), None) => Some(plan.to_string()),
            (None, Some(renewal)) => Some(renewal),
            (None, None) => None,
        };
        let periods: Vec<SharedString> = self.periods.iter().map(|(id, _)| id.clone()).collect();
        let pick_period: Rc<dyn Fn(usize, &mut Window, &mut App)> = {
            let state = state.clone();
            let on_period_change = self.on_period_change.clone();
            let current = period.clone();
            Rc::new(move |ix, window, cx| {
                let Some(id) = periods.get(ix).cloned() else {
                    return;
                };
                if current.as_ref() == Some(&id) {
                    return;
                }
                state.update(cx, |state, cx| {
                    state.period = Some(id.clone());
                    cx.notify();
                });
                if let Some(handler) = &on_period_change {
                    handler(&id, window, cx);
                }
            })
        };
        let switch = (!self.periods.is_empty()).then(|| {
            h_flex()
                .flex_none()
                .gap_1()
                .children(self.periods.iter().enumerate().map(|(ix, (id, label))| {
                    let is_selected = period.as_ref() == Some(id);
                    let handle = period_focus[ix].clone();
                    let ring = keyboard && handle.is_focused(window);
                    let rest = if is_selected {
                        chip
                    } else {
                        isonomic_ui::transparent_black()
                    };
                    let pick = pick_period.clone();
                    let key_pick = pick_period.clone();
                    let around = period_focus.clone();
                    div()
                        .id(("period", ix))
                        .track_focus(&handle)
                        .role(Role::RadioButton)
                        .aria_label(label.clone())
                        .aria_selected(is_selected)
                        .flex()
                        .items_center()
                        .h(px(28.))
                        .px_2p5()
                        .rounded(radius)
                        .border_1()
                        .border_color(line)
                        .text_body()
                        .cursor_pointer()
                        .bg(rest)
                        .press_tint_on(rest, cx)
                        .map(|this| {
                            if is_selected {
                                this.font_medium()
                            } else {
                                this.text_color(quiet)
                            }
                        })
                        .when(ring, |this| this.focus_ring_style(window, cx))
                        .on_key_down(move |event, window, cx| {
                            if event.keystroke.modifiers.modified() {
                                return;
                            }
                            let key = event.keystroke.key.as_str();
                            // Arrows move along the switch and pick, as in a
                            // set of radio buttons.
                            if let Some(next) = step_along(key, ix, around.len(), "right", "left") {
                                around[next].focus(window, cx);
                                key_pick(next, window, cx);
                                cx.stop_propagation();
                            }
                        })
                        .on_click(move |_, window, cx| pick(ix, window, cx))
                        .child(label.clone())
                }))
        });

        let tag = match level {
            UsageLevel::Fine => h_flex().bg(chip).child(format!("{share}%")),
            UsageLevel::Low => h_flex()
                .bg(warning.opacity(0.18))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .size_3()
                        .text_color(warning),
                )
                .child(format!("{share}%, running low")),
            UsageLevel::Out => h_flex()
                .bg(danger.opacity(0.16))
                .child(Icon::new(IconName::CircleAlert).size_3().text_color(danger))
                .child(format!("{share}%, used up")),
        }
        .flex_none()
        .gap_1()
        .px_1p5()
        .rounded(corner::sm(cx))
        .text_label_small();

        let bar = h_flex()
            .w_full()
            .h(px(6.))
            .gap(px(2.))
            .rounded(corner::xs(cx))
            .overflow_hidden()
            .bg(chip)
            .children(self.parts.iter().enumerate().map(|(ix, part)| {
                let width = if self.allowance > 0. {
                    (part.amount / self.allowance).clamp(0., 1.) as f32
                } else {
                    0.
                };
                let dimmed = hovered.is_some_and(|hovered| hovered != ix);
                let words = format!(
                    "{}: {} {}",
                    part.label,
                    amount_words(part.amount),
                    self.unit
                );
                div()
                    .id(("part", ix))
                    .h_full()
                    .w(relative(width))
                    .bg(colors[ix].opacity(if dimmed { 0.35 } else { 1. }))
                    .on_hover(hover(ix))
                    .tooltip(move |window, cx| Tooltip::new(words.clone()).build(window, cx))
            }));

        let list = self.parts.iter().enumerate().map(|(ix, part)| {
            let rest = if hovered == Some(ix) {
                chip
            } else {
                isonomic_ui::transparent_black()
            };
            let count = self.parts.len();
            h_flex()
                .id(("row", ix))
                .track_focus(&row_focus[ix])
                .role(Role::ListItem)
                .aria_label(format!(
                    "{}: {} {}, {}%",
                    part.label,
                    amount_words(part.amount),
                    self.unit,
                    percent(part.amount, used)
                ))
                .aria_selected(kept == Some(ix))
                .gap_2()
                .h(px(32.))
                .px_1()
                .rounded(radius)
                .cursor_pointer()
                .bg(rest)
                .press_tint_on(rest, cx)
                .when(keyboard && focused_row == Some(ix), |this| {
                    this.focus_ring_style(window, cx)
                })
                .on_hover(hover(ix))
                .on_key_down({
                    let row_focus = row_focus.clone();
                    move |event, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let key = event.keystroke.key.as_str();
                        if let Some(next) = step_along(key, ix, count, "down", "up") {
                            row_focus[next].focus(window, cx);
                            cx.stop_propagation();
                        }
                    }
                })
                .on_click({
                    let state = state.clone();
                    move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.kept = (state.kept != Some(ix)).then_some(ix);
                            cx.notify();
                        })
                    }
                })
                .child(
                    div()
                        .flex_none()
                        .size_2()
                        .rounded(corner::xs(cx))
                        .bg(colors[ix]),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(part.label.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .font_medium()
                        .child(amount_words(part.amount)),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(36.))
                        .text_right()
                        .text_color(quiet)
                        .child(format!("{}%", percent(part.amount, used))),
                )
        });
        let list: Vec<_> = list.collect();

        let peak = self.daily.iter().flatten().copied().fold(0., f64::max);
        let days =
            (!self.daily.is_empty()).then(|| {
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .text_caption()
                            .text_color(quiet)
                            // A small capitals heading, as the section's name.
                            .child(
                                div()
                                    .flex_1()
                                    .text_eyebrow()
                                    .child(self.daily_label.to_uppercase()),
                            )
                            .children(daily_average(&self.daily).map(|average| {
                                format!("{} a day on average", amount_words(average.round()))
                            })),
                    )
                    .child(h_flex().items_end().gap(px(2.)).h(px(32.)).children(
                        self.daily.iter().map(|day| {
                            let height = match day {
                                Some(amount) if peak > 0. => (amount / peak * 32.).max(2.) as f32,
                                _ => 2.,
                            };
                            div().flex_1().h(px(height)).rounded(corner::hair(cx)).bg(
                                if day.is_some() {
                                    quiet.opacity(0.3)
                                } else {
                                    line
                                },
                            )
                        }),
                    ))
            });

        let history = self.history.as_ref().map(|history| {
            let handle = keyed_focus("history-focus".into(), window, cx);
            let (day, metric) = {
                let s = state.read(cx);
                (s.day, s.metric.unwrap_or(history.metric))
            };
            let theme = cx.theme();
            let palette = [
                theme.chart_1,
                theme.chart_2,
                theme.chart_3,
                theme.chart_4,
                theme.chart_5,
            ];
            let history_ring = theme.ring;
            let model_colors: Vec<Hsla> = history
                .models
                .iter()
                .enumerate()
                .map(|(ix, m)| m.color.unwrap_or(palette[ix % palette.len()]))
                .collect();
            let stacks = stack_days(&history.models, metric);
            let known = stacks.len();
            let day = day.filter(|d| *d < known);
            let total_days = history.days.len().max(known).max(1);
            let peak = stacks
                .iter()
                .map(|d| d.iter().sum::<f64>())
                .fold(0., f64::max)
                .max(1e-9);
            let sign = history.currency.clone();
            let amount = {
                let sign = sign.clone();
                move |v: f64| match metric {
                    UsageMetric::Tokens => token_words(v),
                    UsageMetric::Cost => money_words(&sign, v),
                }
            };
            const BARS: f32 = 72.;
            let bars = (0..total_days).map(|ix| {
                let stack = stacks.get(ix);
                let total: f64 = stack.map_or(0., |d| d.iter().sum());
                let dim = day.is_some_and(|d| d != ix);
                let set_day = state.clone();
                div()
                    .id(("history-day", ix))
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .when(day == Some(ix), |this| {
                        this.rounded(corner::xs(cx)).bg(look::ink::wash(cx))
                    })
                    .on_hover(move |over, _, cx| {
                        set_day.update(cx, |state, cx| {
                            if *over && ix < known {
                                state.day = Some(ix);
                                cx.notify();
                            } else if !*over && state.day == Some(ix) {
                                state.day = None;
                                cx.notify();
                            }
                        })
                    })
                    .child(match stack {
                        Some(stack) => v_flex()
                            .mx(px(1.))
                            .h(relative((total / peak) as f32))
                            .min_h(px(2.))
                            .rounded_t(corner::xs(cx))
                            .overflow_hidden()
                            .children(stack.iter().enumerate().rev().map(|(m, v)| {
                                div()
                                    .w_full()
                                    .flex_basis(relative((*v / total.max(1e-9)) as f32))
                                    .flex_shrink_0()
                                    .bg(model_colors[m].opacity(if dim { 0.35 } else { 0.9 }))
                            }))
                            .into_any_element(),
                        None => div()
                            .mx(px(1.))
                            .h(px(2.))
                            .rounded(corner::hair(cx))
                            .bg(line)
                            .into_any_element(),
                    })
            });
            let running = running_cost(&history.models);
            let spent = running.last().copied().unwrap_or(0.);
            let projected = projected_spend(&running, total_days);
            let budget = history.budget;
            let top = budget.unwrap_or(0.).max(projected).max(spent).max(1e-9);
            let over = budget.is_some_and(|b| projected > b);
            let pace_color = if budget.is_some_and(|b| spent >= b) {
                danger
            } else if over {
                warning
            } else {
                accent
            };
            let plot_running = running;
            let budget_plot = canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    let step = w / total_days as f32;
                    let at = |ix: f32, v: f64| {
                        point(
                            bounds.left() + px(step * (ix + 0.5)),
                            bounds.top() + px(h - 2. - (v / top) as f32 * (h - 4.)),
                        )
                    };
                    if let Some(budget) = budget {
                        let y = bounds.top() + px(h - 2. - (budget / top) as f32 * (h - 4.));
                        let mut path = PathBuilder::stroke(px(1.)).dash_array(&[px(3.), px(3.)]);
                        path.move_to(point(bounds.left(), y));
                        path.line_to(point(bounds.right(), y));
                        if let Ok(path) = path.build() {
                            window.paint_path(path, quiet);
                        }
                    }
                    if plot_running.len() > 1 {
                        let mut path = PathBuilder::stroke(px(2.));
                        path.move_to(at(0., plot_running[0]));
                        for (ix, v) in plot_running.iter().enumerate().skip(1) {
                            path.line_to(at(ix as f32, *v));
                        }
                        if let Ok(path) = path.build() {
                            window.paint_path(path, pace_color);
                        }
                    }
                    if let Some(last) = plot_running.last()
                        && plot_running.len() < total_days
                    {
                        let mut path = PathBuilder::stroke(px(1.5)).dash_array(&[px(2.), px(3.)]);
                        path.move_to(at(plot_running.len() as f32 - 1., *last));
                        path.line_to(at(total_days as f32 - 1., projected));
                        if let Ok(path) = path.build() {
                            window.paint_path(path, pace_color.opacity(0.7));
                        }
                    }
                },
            )
            .size_full();
            let readout = match day {
                Some(d) => {
                    let stack = &stacks[d];
                    let total: f64 = stack.iter().sum();
                    let name = history.days.get(d).cloned().unwrap_or_default();
                    let mut words = format!("{name}: {}", amount(total));
                    for (m, v) in stack.iter().enumerate() {
                        if *v > 0. {
                            words.push_str(&format!(
                                ", {} {}",
                                history.models[m].label,
                                amount(*v)
                            ));
                        }
                    }
                    words
                }
                None => {
                    let total: f64 = stacks.iter().flatten().sum();
                    format!("{} so far over {known} of {total_days} days", amount(total))
                }
            };
            let metric_state = state.clone();
            let key_state = state.clone();
            let legend = history.models.iter().enumerate().map(|(m, model)| {
                let total: f64 = stacks.iter().map(|d| d[m]).sum();
                h_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .size(px(8.))
                            .rounded(corner::xs(cx))
                            .bg(model_colors[m]),
                    )
                    .child(div().text_color(quiet).child(model.label.clone()))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .child(amount(total)),
                    )
            });
            let first = history.days.first().cloned().unwrap_or_default();
            let last_day = history.days.last().cloned().unwrap_or_default();
            v_flex()
                .gap_2()
                .pt_3()
                .border_t_1()
                .border_color(line)
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_caption()
                                .text_color(quiet)
                                .child("By model, each day"),
                        )
                        .child(
                            ToggleButtonSet::new(
                                ElementId::NamedChild(
                                    self.id.clone().into(),
                                    "history-metric".into(),
                                ),
                                vec![ToggleItem::text("Tokens"), ToggleItem::text("Cost")],
                                vec![metric == UsageMetric::Tokens, metric == UsageMetric::Cost],
                            )
                            .segmented(true)
                            .mode(PressMode::ExactlyOne)
                            .label("Count by")
                            .on_change(move |next, _, cx| {
                                metric_state.update(cx, |state, cx| {
                                    state.metric = Some(if next.get(1).copied().unwrap_or(false) {
                                        UsageMetric::Cost
                                    } else {
                                        UsageMetric::Tokens
                                    });
                                    cx.notify();
                                })
                            }),
                        ),
                )
                .child(
                    h_flex()
                        .id((self.id.clone(), "history-plot"))
                        .test_support()
                        .h(px(BARS))
                        .items_end()
                        .rounded(corner::sm(cx))
                        .tab_index(0)
                        .track_focus(&handle)
                        .role(Role::Group)
                        .aria_label(format!(
                            "{} by model over the period. {readout}",
                            match metric {
                                UsageMetric::Tokens => "Tokens",
                                UsageMetric::Cost => "Cost",
                            }
                        ))
                        .on_key_down(move |event: &KeyDownEvent, _, cx| {
                            let now = key_state.read(cx).day;
                            let Some(next) = step_day(now, event.keystroke.key.as_str(), known)
                            else {
                                return;
                            };
                            key_state.update(cx, |state, cx| {
                                state.day = next;
                                cx.notify();
                            });
                            cx.stop_propagation();
                        })
                        .children(bars)
                        // Paint above even full-height bars without changing their bounds.
                        .when(keyboard && handle.is_focused(window), |this| {
                            this.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded(corner::sm(cx))
                                    .border_1()
                                    .border_color(history_ring),
                            )
                        }),
                )
                .child(
                    h_flex()
                        .text_size(px(10.))
                        .line_height(px(16.))
                        .text_color(quiet)
                        .child(div().flex_1().child(first))
                        .child(last_day),
                )
                .child(
                    div()
                        .text_caption()
                        .text_color(ink)
                        .min_h(px(16.))
                        .child(readout),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_x_4()
                        .gap_y_1()
                        .text_caption()
                        .children(legend),
                )
                .child(
                    div()
                        .id((self.id.clone(), "budget-plot"))
                        .relative()
                        .h(px(44.))
                        .mt_1()
                        .role(Role::Image)
                        .aria_label(pace_words(&sign, spent, projected, budget))
                        .child(budget_plot)
                        .when_some(budget, |this, budget| {
                            this.child(
                                div()
                                    .absolute()
                                    .right_0()
                                    .top(px((44. - 2. - (budget / top) as f32 * 40.) - 16.))
                                    .text_size(px(10.))
                                    .line_height(px(16.))
                                    .text_color(quiet)
                                    .child(format!("Budget {}", money_words(&sign, budget))),
                            )
                        }),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .text_caption()
                        .text_color(if over { warning } else { quiet })
                        .when(over, |this| {
                            this.child(Icon::new(IconName::TriangleAlert).size_3())
                        })
                        .child(pace_words(&sign, spent, projected, budget)),
                )
        });

        let limits = (!self.limits.is_empty()).then(|| {
            h_flex()
                .items_start()
                .gap_4()
                .pt_3()
                .border_t_1()
                .border_color(line)
                .children(self.limits.iter().map(|limit| {
                    let share = limit
                        .cap
                        .filter(|cap| *cap > 0.)
                        .map(|cap| (limit.used / cap).clamp(0., 1.) as f32);
                    let near = share.is_some_and(|share| share >= self.warn_at);
                    let of = match (limit.cap, &limit.unit) {
                        (Some(cap), Some(unit)) => format!("of {} {unit}", amount_words(cap)),
                        (Some(cap), None) => format!("of {}", amount_words(cap)),
                        (None, _) => "no cap".into(),
                    };
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_1()
                                .text_caption()
                                .text_color(quiet)
                                .child(div().truncate().child(limit.label.clone()))
                                .when(near, |this| {
                                    this.child(
                                        div()
                                            .flex_none()
                                            .size(px(6.))
                                            .rounded_full_style(cx)
                                            .bg(amber),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .flex_none()
                                        .font_medium()
                                        .child(amount_words(limit.used)),
                                )
                                .child(div().truncate().text_color(quiet).child(of)),
                        )
                        .map(|this| match share {
                            Some(share) => this.child(
                                div()
                                    .w_full()
                                    .h(px(3.))
                                    .rounded(corner::xs(cx))
                                    .bg(chip)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(share))
                                            .rounded(corner::xs(cx))
                                            .bg(if near { amber } else { accent }),
                                    ),
                            ),
                            // No cap: a dashed line where the track would be.
                            None => this.child(
                                div()
                                    .w_full()
                                    .border_t_2()
                                    .border_dashed()
                                    .border_color(line),
                            ),
                        })
                }))
        });

        let left = (self.allowance - used).max(0.);
        let remaining = match level {
            UsageLevel::Out => format!("No {} remaining", self.unit),
            _ => format!("{} {} remaining", amount_words(left), self.unit),
        };
        let button = self.on_action.clone().map(|handler| {
            let button = Button::new((self.id.clone(), "action")).small();
            let button = match level {
                UsageLevel::Fine => button.outline().label(self.action_label.clone()),
                _ => button.primary().label(self.low_action_label.clone()),
            };
            button.on_click(move |_, window, cx| handler(level, window, cx))
        });

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(460.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .line_height(relative(1.45))
            .shadow(resting_shadow(cx))
            .child(
                v_flex()
                    .gap_3()
                    .p_4()
                    .child(
                        h_flex()
                            .items_start()
                            .gap_3()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_body_large()
                                            .font_medium()
                                            .child(self.title),
                                    )
                                    .children(caption.map(|caption| {
                                        div()
                                            .truncate()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child(caption)
                                    })),
                            )
                            .children(switch),
                    )
                    .child(
                        h_flex()
                            .items_end()
                            .gap_2()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_medium()
                                    .line_height(relative(1.1))
                                    .child(amount_words(used)),
                            )
                            .child(div().flex_1().min_w_0().truncate().text_color(quiet).child(
                                format!("of {} {}", amount_words(self.allowance), self.unit),
                            ))
                            .child(tag),
                    )
                    .child(bar)
                    .child(v_flex().children(list))
                    .children(days)
                    .children(history)
                    .children(limits),
            )
            .child(
                h_flex()
                    .gap_3()
                    .min_h(px(44.))
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(line)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(quiet)
                            .child(remaining),
                    )
                    .children(button),
            )
            .refine_style(&self.style)
    }
}
