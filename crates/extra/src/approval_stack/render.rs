use super::*;

impl RenderOnce for ApprovalStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let warning = theme.warning;
        let success = Tone::Success.color(cx);
        let danger = Tone::Danger.color(cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        let ring = is_focused && window.last_input_was_keyboard();
        let ui = window.use_keyed_state(child_id("deck".into()), cx, |_, _| DeckUi::default());

        let waiting = self.requests.len();
        let total = waiting + self.decided;
        let at = ui.read(cx).at.min(waiting.saturating_sub(1));
        let context_open = ui.read(cx).context;
        let front = self.requests.get(at).cloned();

        let key_down = {
            let front = front.as_ref().map(|r| r.id.clone());
            let decide = self.on_decide.clone();
            let undo = self.on_undo.clone();
            let can_undo = self.last.is_some() || self.note.is_some();
            let scoped = self.grant_scopes;
            let on_grant = self.on_grant.clone();
            let ui = ui.clone();
            let focus = focus.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() || !focus.is_focused(window) {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if matches!(key, "left" | "right") {
                    let next = match key {
                        "left" => at.saturating_sub(1),
                        _ => (at + 1).min(waiting.saturating_sub(1)),
                    };
                    if next != at {
                        ui.update(cx, |ui, cx| {
                            ui.at = next;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    return;
                }
                if scoped && let Some(scope) = GrantScope::of_key(key) {
                    if let Some(id) = &front {
                        send_grant(
                            std::slice::from_ref(id),
                            scope,
                            &on_grant,
                            &decide,
                            window,
                            cx,
                        );
                        cx.stop_propagation();
                    }
                    return;
                }
                let decision = match key {
                    "a" => StackDecision::Approve,
                    "r" => StackDecision::Reject,
                    "e" => StackDecision::Edit,
                    "u" => {
                        if let (true, Some(undo)) = (can_undo, &undo) {
                            undo(window, cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    // Escape closes the full context or an opened decided
                    // row; with nothing open it lets go of the deck.
                    "escape" => {
                        let closed = ui.update(cx, |ui, cx| {
                            let open = ui.context || ui.decided_open.is_some();
                            ui.context = false;
                            ui.decided_open = None;
                            if open {
                                cx.notify();
                            }
                            open
                        });
                        if !closed {
                            window.blur(cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    _ => return,
                };
                if let (Some(id), Some(decide)) = (&front, &decide) {
                    decide(id, decision, window, cx);
                    cx.stop_propagation();
                }
            }
        };

        // The overview: the goal, whether anything waits on the reviewer,
        // and the figures under it.
        let header = v_flex()
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill)
            .child(
                h_flex()
                    .gap_2()
                    .px_3()
                    .py_2p5()
                    .border_b_1()
                    .border_color(line)
                    .child(
                        Icon::new(isonomic_ui::assets::IconName::Layers)
                            .small()
                            .text_color(quiet),
                    )
                    .child(div().flex_none().font_medium().child("Approvals"))
                    .children(self.goal.clone().map(|goal| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(quiet)
                            .child(goal)
                    }))
                    .when(self.goal.is_none(), |this| this.child(div().flex_1()))
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1()
                            .px_1p5()
                            .rounded(corner::sm(cx))
                            .bg(if waiting > 0 {
                                warning.opacity(0.14)
                            } else {
                                success.opacity(0.12)
                            })
                            .text_caption()
                            .text_color(if waiting > 0 { warning } else { success })
                            .child(
                                div()
                                    .size(px(6.))
                                    .rounded_full_style(cx)
                                    .bg(if waiting > 0 { warning } else { success }),
                            )
                            .child(if waiting > 0 {
                                "Waiting on you"
                            } else {
                                "All caught up"
                            }),
                    ),
            )
            .child({
                let figure = |label: &'static str, value: String, first: bool| {
                    v_flex()
                        .gap_0p5()
                        .px_3()
                        .py_2()
                        .when(!first, |this| this.border_l_1().border_color(line))
                        .child(div().text_label_small().text_color(quiet).child(label))
                        .child(div().child(value))
                };
                h_flex()
                    .child(figure("WAITING ON YOU", waiting.to_string(), true))
                    .child(figure(
                        "DECIDED",
                        format!("{}/{}", self.decided, total),
                        false,
                    ))
                    .children(
                        self.run
                            .clone()
                            .map(|run| figure("RUN", run.to_string(), false).flex_1().min_w_0()),
                    )
            });

        let deck = match &front {
            Some(request) => {
                let (tone, risk_word) = risk_tone(request.risk);
                let tone_color = tone.color(cx);
                let blocking = !request.holds.is_empty();
                let button = |label: &'static str, decision: StackDecision| {
                    let decide = self.on_decide.clone();
                    let id = request.id.clone();
                    Button::new(child_id(format!("{label}-{}", request.id)))
                        .map(|this| match decision {
                            StackDecision::Approve => this.primary(),
                            StackDecision::Reject => this.outline(),
                            StackDecision::Edit => this
                                .ghost()
                                .icon(Icon::new(isonomic_ui::assets::IconName::Edit)),
                        })
                        .label(label)
                        .accessibility_label(format!("{label}: {}", request.action))
                        .on_click(move |_, window, cx| {
                            if let Some(decide) = &decide {
                                decide(&id, decision, window, cx);
                            }
                        })
                };
                let peeks = (waiting.saturating_sub(1)).min(2);
                let byline = [
                    Some(request.from.to_string()),
                    request.kind.as_ref().map(|k| k.to_string()),
                    (!request.asked.is_empty()).then(|| request.asked.to_string()),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" \u{b7} ");
                let diff = request.diff.clone().map(|(file, lines)| {
                    v_flex()
                        .gap_1p5()
                        .child(div().text_label_small().text_color(quiet).child("CHANGES"))
                        .child(
                            v_flex()
                                .rounded(radius)
                                .border_1()
                                .border_color(line)
                                .bg(chip.opacity(0.5))
                                .overflow_hidden()
                                .font_family(theme_mono(cx))
                                .text_body()
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_1p5()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(file),
                                )
                                .children(lines.into_iter().map(|line_| {
                                    let (sign, text, tint) = match line_ {
                                        DiffLine::Same(t) => (" ", t, None),
                                        DiffLine::Removed(t) => ("-", t, Some(danger)),
                                        DiffLine::Added(t) => ("+", t, Some(success)),
                                    };
                                    h_flex()
                                        .px_2p5()
                                        .gap_3()
                                        .when_some(tint, |this, tint| this.bg(tint.opacity(0.1)))
                                        .child(
                                            div()
                                                .w(px(8.))
                                                .flex_none()
                                                .text_color(tint.unwrap_or(quiet))
                                                .child(sign),
                                        )
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_color(tint.unwrap_or(ink))
                                                .child(text),
                                        )
                                })),
                        )
                });
                let details = (!request.details.is_empty()).then(|| {
                    let ui = ui.clone();
                    let toggle = div()
                        .id(child_id(format!("context-{}", request.id)))
                        .flex()
                        .items_center()
                        .gap_1()
                        .self_start()
                        .px_1()
                        .ml(px(-4.))
                        .rounded(corner::sm(cx))
                        .cursor_pointer()
                        .press_tint(cx)
                        .key_stop(cx)
                        .role(Role::Button)
                        .aria_label(if context_open {
                            "Hide the full context"
                        } else {
                            "Show the full context"
                        })
                        .aria_expanded(context_open)
                        .text_color(quiet)
                        .on_click(move |_, _, cx| {
                            ui.update(cx, |ui, cx| {
                                ui.context = !ui.context;
                                cx.notify();
                            })
                        })
                        .child("Full context")
                        .child(
                            Icon::new(if context_open {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .xsmall(),
                        );
                    v_flex().gap_2().child(toggle).when(context_open, |this| {
                        this.child(
                            v_flex()
                                .rounded(radius)
                                .border_1()
                                .border_color(line)
                                .children(request.details.iter().enumerate().map(
                                    |(ix, (label, value))| {
                                        h_flex()
                                            .gap_3()
                                            .px_3()
                                            .py_1p5()
                                            .when(ix > 0, |this| {
                                                this.border_t_1().border_color(line)
                                            })
                                            .child(
                                                div()
                                                    .w(px(96.))
                                                    .flex_none()
                                                    .text_caption()
                                                    .text_color(quiet)
                                                    .child(label.clone()),
                                            )
                                            .child(div().flex_1().min_w_0().child(value.clone()))
                                    },
                                )),
                        )
                    })
                });
                let approve: AnyElement = if self.grant_scopes {
                    h_flex()
                        .gap_2()
                        .children(GrantScope::ALL.into_iter().map(|scope| {
                            let on_grant = self.on_grant.clone();
                            let on_decide = self.on_decide.clone();
                            let id = request.id.clone();
                            Button::new(child_id(format!("grant-{}-{}", scope.key(), id)))
                                .map(|this| match scope {
                                    GrantScope::Once => this.primary(),
                                    _ => this.outline(),
                                })
                                .label(scope.label())
                                .accessibility_label(format!(
                                    "Allow {}: {}",
                                    scope.words(),
                                    request.action
                                ))
                                .on_click(move |_, window, cx| {
                                    send_grant(
                                        std::slice::from_ref(&id),
                                        scope,
                                        &on_grant,
                                        &on_decide,
                                        window,
                                        cx,
                                    )
                                })
                        }))
                        .into_any_element()
                } else {
                    button("Approve", StackDecision::Approve).into_any_element()
                };
                div()
                    .relative()
                    .pt(px(peeks as f32 * 6.))
                    .children((0..peeks).rev().map(|n| {
                        let depth = n + 1;
                        div()
                            .absolute()
                            .left(px(depth as f32 * 10.))
                            .right(px(depth as f32 * 10.))
                            .top(px((peeks - depth) as f32 * 6.))
                            .h(px(40.))
                            .rounded(radius_lg)
                            .border_1()
                            .border_color(line)
                            .bg(fill)
                    }))
                    .child(
                        v_flex()
                            .relative()
                            .gap_3()
                            .p_4()
                            .rounded(radius_lg)
                            .border_1()
                            .border_color(line)
                            .bg(fill)
                            .shadow(lifted_shadow(cx))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(Icon::new(IconName::Bot).small().text_color(quiet))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(quiet)
                                            .child(byline),
                                    )
                                    .child(if blocking {
                                        h_flex()
                                            .flex_none()
                                            .gap_1()
                                            .px_1p5()
                                            .rounded(corner::sm(cx))
                                            .bg(warning.opacity(0.14))
                                            .text_caption()
                                            .text_color(warning)
                                            .child(
                                                Icon::new(isonomic_ui::assets::IconName::Locked)
                                                    .xsmall(),
                                            )
                                            .child("Blocking")
                                    } else {
                                        h_flex()
                                            .flex_none()
                                            .gap_1()
                                            .px_1p5()
                                            .rounded(corner::sm(cx))
                                            .bg(tone.tint(cx))
                                            .text_caption()
                                            .text_color(tone_color)
                                            .child(
                                                div()
                                                    .size(px(6.))
                                                    .rounded_full_style(cx)
                                                    .bg(tone_color),
                                            )
                                            .child(risk_word)
                                    }),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_medium()
                                    .line_height(relative(1.3))
                                    .child(request.action.clone()),
                            )
                            .children(
                                request
                                    .summary
                                    .clone()
                                    .map(|s| div().text_color(quiet).child(s)),
                            )
                            .children(diff)
                            .children(details)
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(button("Ask for changes", StackDecision::Edit))
                                    .child(div().flex_1())
                                    .child(button("Reject", StackDecision::Reject))
                                    .child(approve),
                            ),
                    )
                    .into_any_element()
            }
            None => v_flex()
                .items_center()
                .gap_2()
                .py_8()
                .rounded(radius_lg)
                .border_1()
                .border_dashed()
                .border_color(line)
                .child(Icon::new(IconName::CircleCheck).text_color(success))
                .child(div().font_medium().child("Nothing waiting"))
                .child(
                    div()
                        .text_caption()
                        .text_color(quiet)
                        .child(format!("{} decided", self.decided)),
                )
                .into_any_element(),
        };

        // Under the card: what it holds up, and the pager.
        let pager = (waiting > 1).then(|| {
            let page = |delta: isize, icon: IconName, label: &'static str| {
                let ui = ui.clone();
                let next = at.saturating_add_signed(delta).min(waiting - 1);
                Button::new(child_id(format!("page-{label}")))
                    .ghost()
                    .xsmall()
                    .icon(icon)
                    .accessibility_label(format!("{label} request"))
                    .disabled(next == at)
                    .on_click(move |_, _, cx| {
                        ui.update(cx, |ui, cx| {
                            ui.at = next;
                            cx.notify();
                        })
                    })
            };
            h_flex()
                .flex_none()
                .gap_1()
                .text_color(quiet)
                .child(page(-1, IconName::ChevronLeft, "Previous"))
                .child(format!("{} of {waiting}", at + 1))
                .child(page(1, IconName::ChevronRight, "Next"))
        });
        let holds = front.as_ref().filter(|r| !r.holds.is_empty()).map(|r| {
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_1p5()
                .child(
                    Icon::new(isonomic_ui::assets::IconName::Locked)
                        .xsmall()
                        .text_color(warning),
                )
                .child(div().flex_none().text_color(warning).child(format!(
                    "Holds {} step{}:",
                    r.holds.len(),
                    if r.holds.len() == 1 { "" } else { "s" }
                )))
                .child(
                    div().min_w_0().truncate().text_color(quiet).child(
                        r.holds
                            .iter()
                            .map(|s| s.to_string())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                )
        });
        let under = (holds.is_some() || pager.is_some()).then(|| {
            h_flex()
                .gap_2()
                .px_1()
                .text_caption()
                .children(holds)
                .when(front.as_ref().is_none_or(|r| r.holds.is_empty()), |this| {
                    this.child(div().flex_1())
                })
                .children(pager)
        });

        let (deck, key_down, words): (AnyElement, KeyHandler, String) = if self.queue {
            self.queue_view(ring, window, cx)
        } else {
            (
                deck,
                Rc::new(key_down),
                match &front {
                    Some(request) => {
                        format!("{waiting} requests waiting. Showing: {}", request.action)
                    }
                    None => "No requests waiting".to_string(),
                },
            )
        };

        // The decided list, newest first, or the undo line alone.
        let undo_button = || {
            let undo = self.on_undo.clone();
            Button::new(child_id("undo".into()))
                .xsmall()
                .ghost()
                .label("Undo")
                .accessibility_label("Undo the last decision")
                .on_click(move |_, window, cx| {
                    if let Some(undo) = &undo {
                        undo(window, cx);
                    }
                })
                .into_any_element()
        };
        let can_undo = self.on_undo.is_some();
        let decided_len = self.history.len();
        let decided_open = ui
            .read(cx)
            .decided_open
            .filter(|(_, len)| *len == decided_len)
            .map(|(ix, _)| ix);
        let decided_list = (!self.history.is_empty()).then(|| {
            v_flex()
                .gap_1p5()
                .child(
                    div()
                        .px_1()
                        .text_label_small()
                        .text_color(quiet)
                        .child("DECIDED"),
                )
                .children(self.history.iter().enumerate().map(|(ix, done)| {
                    let (icon, color) = match done.decision {
                        StackDecision::Approve => (IconName::Check, success),
                        StackDecision::Reject => (IconName::Close, danger),
                        StackDecision::Edit => (IconName::Undo, quiet),
                    };
                    let open = decided_open == Some(ix);
                    let row = h_flex()
                        .id(child_id(format!("decided-{ix}")))
                        .gap_2()
                        .px_3()
                        .h(px(36.))
                        .rounded(radius_lg)
                        .pressable(true)
                        .press_tint(cx)
                        .key_stop_inside(cx)
                        .role(Role::Button)
                        .aria_label(format!(
                            "{}: {}",
                            decision_words(done.decision),
                            done.action
                        ))
                        .aria_expanded(open)
                        .on_click({
                            let ui = ui.clone();
                            move |_, _, cx| {
                                ui.update(cx, |ui, cx| {
                                    ui.decided_open =
                                        if open { None } else { Some((ix, decided_len)) };
                                    cx.notify();
                                })
                            }
                        })
                        .child(Icon::new(icon).xsmall().text_color(color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(done.action.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .text_color(quiet)
                                .child(done.from.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .child(decision_words(done.decision)),
                        )
                        .when(!done.when.is_empty(), |this| {
                            this.child(
                                div()
                                    .flex_none()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(format!("\u{b7} {}", done.when)),
                            )
                        })
                        .child(
                            Icon::new(if open {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .xsmall()
                            .text_color(quiet),
                        );
                    // The newest decision keeps its Undo beside the row,
                    // open or not; opened, a row also says who asked.
                    let undoable = ix == 0 && can_undo;
                    v_flex()
                        .rounded(radius_lg)
                        .border_1()
                        .border_color(line)
                        .bg(fill)
                        .child(
                            h_flex()
                                .child(row.flex_1().min_w_0())
                                .when(undoable, |this| {
                                    this.child(div().flex_none().pr_1p5().child(undo_button()))
                                }),
                        )
                        .when(open, |this| {
                            this.child(
                                h_flex()
                                    .gap_2()
                                    .px_3()
                                    .pb_2()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(div().flex_1().min_w_0().child(format!(
                                        "Asked by {}. {}{}.",
                                        done.from,
                                        decision_words(done.decision),
                                        if done.when.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" {}", done.when)
                                        }
                                    ))),
                            )
                        })
                }))
        });
        let undo_line = if self.history.is_empty() {
            self.note
                .clone()
                .map(|note| note.to_string())
                .or_else(|| {
                    self.last
                        .clone()
                        .map(|(action, decision)| format!("{}: {action}", decision_words(decision)))
                })
                .map(|words| {
                    h_flex()
                        .gap_2()
                        .px_1()
                        .text_caption()
                        .text_color(quiet)
                        .child(div().flex_1().min_w_0().truncate().child(words))
                        .child(undo_button())
                })
        } else {
            None
        };

        v_flex()
            .id(self.id.clone())
            .track_focus(&focus)
            .on_key_down({
                let focus = focus.clone();
                move |event, window, cx| {
                    if focus.is_focused(window) {
                        key_down(event, window, cx);
                    }
                }
            })
            .role(Role::Region)
            .aria_label(words)
            .w_full()
            .max_w(px(580.))
            .gap_4()
            .p_1()
            .rounded(radius_lg)
            .text_body_large()
            .text_color(ink)
            .when(ring, |this| this.focus_ring_style(window, cx))
            .child(header)
            .child(deck)
            .children(under)
            .children(undo_line)
            .children(decided_list)
            .refine_style(&self.style)
    }
}
