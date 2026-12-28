use super::*;

impl ApprovalStack {
    /// The triage queue, its keys, and what a screen reader hears for it.
    pub(super) fn queue_view(
        &self,
        keyboard: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyElement, KeyHandler, String) {
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let ui = window.use_keyed_state(child_id("queue".into()), cx, |_, _| QueueUi::default());
        let requests = Rc::new(self.requests.clone());
        let (filter, cursor, picked, hovered) = ui.update(cx, |ui, _| {
            // Forget requests that were decided elsewhere.
            ui.picked.retain(|id| requests.iter().any(|r| &r.id == id));
            if ui
                .cursor
                .as_ref()
                .is_some_and(|id| !requests.iter().any(|r| &r.id == id))
            {
                ui.cursor = None;
            }
            (
                ui.filter,
                ui.cursor.clone(),
                ui.picked.clone(),
                ui.hovered.clone(),
            )
        });
        let order = triage(&requests, filter);
        let shown: Rc<Vec<SharedString>> =
            Rc::new(order.iter().map(|ix| requests[*ix].id.clone()).collect());
        let cursor_at = cursor
            .as_ref()
            .and_then(|id| shown.iter().position(|s| s == id));
        let chosen = targets(&picked, &shown, cursor.as_ref());
        let counts = risk_counts(&requests);
        let picked_shown = shown.iter().filter(|id| picked.contains(id)).count();

        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let chip = theme.muted;
        let selected_fill = theme.info.opacity(0.08);
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;

        let grant = {
            let on_grant = self.on_grant.clone();
            let on_decide = self.on_decide.clone();
            let ui = ui.clone();
            Rc::new(
                move |ids: &[SharedString],
                      scope: GrantScope,
                      window: &mut Window,
                      cx: &mut App| {
                    ui.update(cx, |ui, cx| {
                        ui.picked.retain(|id| !ids.contains(id));
                        cx.notify();
                    });
                    send_grant(ids, scope, &on_grant, &on_decide, window, cx);
                },
            )
        };
        let reject = {
            let on_reject_many = self.on_reject_many.clone();
            let on_decide = self.on_decide.clone();
            let ui = ui.clone();
            Rc::new(
                move |ids: &[SharedString], window: &mut Window, cx: &mut App| {
                    ui.update(cx, |ui, cx| {
                        ui.picked.retain(|id| !ids.contains(id));
                        cx.notify();
                    });
                    send_reject(ids, &on_reject_many, &on_decide, window, cx);
                },
            )
        };

        // Filter buttons: all, then each risk with how many wait at it.
        let filter_button = |label: String, risk: Option<RequestRisk>, count: usize| {
            let ui = ui.clone();
            let name = match risk {
                Some(risk) => risk_tone(risk).1.to_string(),
                None => "All risks".to_string(),
            };
            Button::new(child_id(format!(
                "filter-{}",
                risk.map(|r| risk_tone(r).1).unwrap_or("all")
            )))
            .ghost()
            .xsmall()
            .selected(filter == risk)
            .label(label)
            .accessibility_label(format!(
                "{name}, {count} waiting{}",
                if filter == risk { ", shown" } else { "" }
            ))
            .on_click(move |_, _, cx| {
                ui.update(cx, |ui, cx| {
                    ui.filter = risk;
                    cx.notify();
                })
            })
        };
        let filters = h_flex()
            .gap_1()
            .flex_wrap()
            .child(filter_button(
                format!("All {}", requests.len()),
                None,
                requests.len(),
            ))
            .children(
                [RequestRisk::High, RequestRisk::Medium, RequestRisk::Low]
                    .into_iter()
                    .zip(counts)
                    .map(|(risk, count)| {
                        let word = match risk {
                            RequestRisk::High => "High",
                            RequestRisk::Medium => "Medium",
                            RequestRisk::Low => "Low",
                        };
                        filter_button(format!("{word} {count}"), Some(risk), count)
                    }),
            );

        // The bar that acts on the picked rows, or on the cursor's row.
        let all_picked = !shown.is_empty() && picked_shown == shown.len();
        let none_chosen = chosen.is_empty();
        let bar = h_flex()
            .flex_wrap()
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded(radius)
            .bg(chip)
            .child(
                Checkbox::new(child_id("pick-all".into()))
                    .checked(all_picked)
                    .disabled(shown.is_empty())
                    .label(if picked_shown == 0 {
                        "Pick all".to_string()
                    } else {
                        format!("{picked_shown} picked")
                    })
                    .accessibility_label(if all_picked {
                        "Pick all shown, all picked".to_string()
                    } else {
                        format!("Pick all shown, {picked_shown} of {} picked", shown.len())
                    })
                    .on_click({
                        let ui = ui.clone();
                        let shown = shown.clone();
                        move |_, _, cx| {
                            ui.update(cx, |ui, cx| {
                                toggle_all(&mut ui.picked, &shown);
                                cx.notify();
                            })
                        }
                    }),
            )
            .child(div().flex_1())
            .child(
                Button::new(child_id("reject-picked".into()))
                    .xsmall()
                    .outline()
                    .danger()
                    .label("Reject")
                    .disabled(none_chosen)
                    .accessibility_label(format!("Reject {}", count_words(chosen.len())))
                    .on_click({
                        let reject = reject.clone();
                        let chosen = chosen.clone();
                        move |_, window, cx| reject(&chosen, window, cx)
                    }),
            )
            .children(GrantScope::ALL.into_iter().map(|scope| {
                let grant = grant.clone();
                let chosen = chosen.clone();
                Button::new(child_id(format!("grant-picked-{}", scope.key())))
                    .xsmall()
                    .map(|this| match scope {
                        GrantScope::Once => this.primary(),
                        _ => this.outline(),
                    })
                    .label(scope.label())
                    .disabled(none_chosen)
                    .accessibility_label(format!(
                        "Allow {} {}",
                        count_words(chosen.len()),
                        scope.words()
                    ))
                    .on_click(move |_, window, cx| grant(&chosen, scope, window, cx))
            }));

        // The rows, under a heading for each risk while every risk shows.
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut last_risk = None;
        for (at, ix) in order.iter().enumerate() {
            let request = &requests[*ix];
            if filter.is_none() && last_risk != Some(request.risk) {
                last_risk = Some(request.risk);
                let count = counts[2 - request.risk as usize];
                rows.push(
                    div()
                        .px_2()
                        .pt_2()
                        .pb_0p5()
                        .text_eyebrow()
                        .text_color(quiet)
                        .child(format!(
                            "{} \u{b7} {count}",
                            risk_tone(request.risk).1.to_uppercase()
                        ))
                        .into_any_element(),
                );
            }
            let (tone, risk_word) = risk_tone(request.risk);
            let tone_color = tone.color(cx);
            let is_picked = picked.contains(&request.id);
            let is_cursor = keyboard && cursor_at == Some(at);
            let hover = look::hover_fade(
                child_id(format!("row-hover-{}", request.id)),
                hovered.as_ref() == Some(&request.id) || is_cursor,
                window,
                cx,
            );
            let rest = if is_picked { selected_fill } else { fill };
            let (_, held) = press_fills(rest.blend(chip), cx);
            let id = request.id.clone();
            rows.push(
                h_flex()
                    .id(child_id(format!("row-{}", request.id)))
                    .role(Role::ListItem)
                    .aria_label(row_words(request, is_picked))
                    .aria_selected(is_picked)
                    .gap_2p5()
                    .px_2()
                    .py_1p5()
                    .rounded(radius)
                    .bg(look::mix(rest, rest.blend(chip), hover))
                    .active(move |style| style.bg(held))
                    .when(is_cursor, |this| this.focus_ring_style(window, cx))
                    .pressable(true)
                    .on_hover({
                        let ui = ui.clone();
                        let id = id.clone();
                        move |over, _, cx| {
                            ui.update(cx, |ui, cx| {
                                if *over {
                                    ui.hovered = Some(id.clone());
                                } else if ui.hovered.as_ref() == Some(&id) {
                                    ui.hovered = None;
                                }
                                cx.notify();
                            })
                        }
                    })
                    .on_click({
                        let ui = ui.clone();
                        let id = id.clone();
                        move |_, _, cx| {
                            ui.update(cx, |ui, cx| {
                                ui.cursor = Some(id.clone());
                                cx.notify();
                            })
                        }
                    })
                    .child(
                        Checkbox::new(child_id(format!("pick-{}", request.id)))
                            .checked(is_picked)
                            .tab_stop(false)
                            .accessibility_label(format!(
                                "Pick {}, {}",
                                request.action,
                                if is_picked { "picked" } else { "not picked" }
                            ))
                            .on_click({
                                let ui = ui.clone();
                                move |_, _, cx| {
                                    ui.update(cx, |ui, cx| {
                                        toggle_pick(&mut ui.picked, &id);
                                        cx.notify();
                                    })
                                }
                            }),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(request.action.clone()))
                            .child(div().truncate().text_caption().text_color(quiet).child(
                                if request.asked.is_empty() {
                                    request.from.to_string()
                                } else {
                                    format!("{} \u{b7} {}", request.from, request.asked)
                                },
                            )),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1()
                            .px_1p5()
                            .rounded(corner::sm(cx))
                            .bg(tone.tint(cx))
                            .text_caption()
                            .text_color(tone_color)
                            .child(div().size(px(6.)).rounded_full_style(cx).bg(tone_color))
                            .child(risk_word),
                    )
                    .into_any_element(),
            );
        }
        let empty = rows.is_empty();

        let view = v_flex()
            .gap_2()
            .p_2()
            .rounded(radius_lg)
            .bg(fill)
            .shadow(resting_shadow(cx))
            .child(filters)
            .child(bar)
            .child(
                v_flex()
                    .id(child_id("rows".into()))
                    .role(Role::List)
                    .aria_label(format!("{} shown", count_words(shown.len())))
                    .gap_0p5()
                    .children(rows)
                    .when(empty, |this| {
                        this.child(
                            div()
                                .py_6()
                                .text_center()
                                .text_caption()
                                .text_color(quiet)
                                .child(if requests.is_empty() {
                                    "Nothing waiting"
                                } else {
                                    "Nothing waiting at this risk"
                                }),
                        )
                    }),
            )
            .into_any_element();

        let keys: KeyHandler = {
            let ui = ui.clone();
            let undo = self.on_undo.clone();
            let can_undo = self.last.is_some() || self.note.is_some();
            Rc::new(
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let key = event.keystroke.key.as_str();
                    if let Some(next) = queue_step(cursor_at, shown.len(), key) {
                        if cursor_at == Some(next) {
                            return;
                        }
                        let id = shown[next].clone();
                        ui.update(cx, |ui, cx| {
                            ui.cursor = Some(id);
                            cx.notify();
                        });
                        cx.stop_propagation();
                        return;
                    }
                    match key {
                        "space" => {
                            let Some(id) = cursor_at.and_then(|at| shown.get(at)).cloned() else {
                                return;
                            };
                            ui.update(cx, |ui, cx| {
                                toggle_pick(&mut ui.picked, &id);
                                cx.notify();
                            });
                        }
                        "f" => ui.update(cx, |ui, cx| {
                            ui.filter = next_filter(ui.filter);
                            ui.cursor = None;
                            cx.notify();
                        }),
                        "r" => reject(&chosen, window, cx),
                        "u" => {
                            if let (true, Some(undo)) = (can_undo, &undo) {
                                undo(window, cx);
                            }
                        }
                        key => match GrantScope::of_key(key) {
                            Some(scope) => grant(&chosen, scope, window, cx),
                            None => return,
                        },
                    }
                    cx.stop_propagation();
                },
            )
        };

        let words = format!(
            "{} waiting, {} high risk. {}. Up and Down move, Space picks, A, S or W allow, R \
             rejects, F changes the filter",
            requests.len(),
            counts[0],
            match filter {
                Some(risk) => format!("Showing {}", risk_tone(risk).1.to_lowercase()),
                None => "Showing all risks".to_string(),
            }
        );
        (view, keys, words)
    }
}
