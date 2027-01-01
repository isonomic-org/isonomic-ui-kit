use super::*;

impl RenderOnce for PermissionPrompt {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let danger = theme.danger;
        let success = theme.success;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let mono = theme.mono_font_family.clone();
        let body_font = theme.font_family.clone();

        let scopes = offered_scopes(&self.scopes, self.risk);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| PromptState {
            scope: self.default_scope,
            decision: None,
            show_all: false,
            ticker: None,
            focus: cx.focus_handle().tab_stop(true),
            preview_focus: cx.focus_handle().tab_stop(true),
            preview_scroll: ScrollHandle::new(),
            preview_read: false,
        });
        let focus = state.read(cx).focus.clone();
        let deliberate = is_deliberate(self.deliberate, self.risk);
        let controlled = self.decision.is_some();
        let now = Instant::now();
        let (scope, decision, show_all) = state.update(cx, |state, cx| {
            if let Some(decision) = self.decision {
                state.decision = decision;
            }
            // The picked choice has to be one that is on offer.
            if !scopes.contains(&state.scope) {
                state.scope = scopes.first().copied().unwrap_or(PermissionScope::Once);
            }
            let running = state.decision.is_some_and(|decision| {
                decision.allow && decision.until.is_some_and(|until| now < until)
            });
            if !running {
                state.ticker = None;
            } else if state.ticker.is_none() {
                state.ticker = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_secs(1)).await;
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                }));
            }
            (state.scope, state.decision, state.show_all)
        });

        let decide: Decide = {
            let state = state.clone();
            let on_decision_change = self.on_decision_change.clone();
            Rc::new(move |decision, window, cx| {
                if !controlled {
                    state.update(cx, |state, cx| {
                        state.decision = decision;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_decision_change {
                    handler(decision.as_ref(), window, cx);
                }
            })
        };
        let duration = self.duration;
        let answer = move |allow: bool| {
            let at = Instant::now();
            PermissionDecision {
                allow,
                scope,
                at,
                until: (allow && scope == PermissionScope::Timed).then(|| at + duration),
            }
        };
        let has_preview = self.preview.is_some();
        let allow: Handler = {
            let decide = decide.clone();
            let state = state.clone();
            Rc::new(move |window, cx| {
                // Read where the preview stands now, not as it was drawn.
                let (read, scroll, preview_focus) = {
                    let state = state.read(cx);
                    (
                        state.preview_read,
                        state.preview_scroll.clone(),
                        state.preview_focus.clone(),
                    )
                };
                if allow_waits(has_preview, read, &scroll) {
                    // Put the keyboard where the rest can be read.
                    window.focus(&preview_focus, cx);
                    return;
                }
                decide(Some(answer(true)), window, cx)
            })
        };
        let deny: Handler = {
            let decide = decide.clone();
            Rc::new(move |window, cx| decide(Some(answer(false)), window, cx))
        };
        let ask_again = {
            let decide = decide.clone();
            move |_: &isonomic_ui::ClickEvent, window: &mut Window, cx: &mut App| {
                decide(None, window, cx)
            }
        };

        let card = v_flex()
            .id(self.id.clone())
            .test_support()
            .w_full()
            .max_w(px(424.))
            .overflow_hidden()
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body_large()
            .line_height(relative(1.45))
            .shadow(resting_shadow(cx));

        // Not answered: one quiet line with the cause.
        if let Some(why) = self.unanswered {
            return card
                .child(
                    h_flex()
                        .gap_3()
                        .px_3()
                        .py_2p5()
                        .child(Icon::new(why.icon()).small().flex_none().text_color(quiet))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .child(div().flex_none().font_medium().child(why.label()))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_color(quiet)
                                                .child(format!("· {}", self.action)),
                                        ),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(why.words()),
                                ),
                        ),
                )
                .refine_style(&self.style);
        }

        // Answered: one line, with what is left of a timed right.
        if let Some(decision) = decision {
            let left = decision
                .until
                .map(|until| until.saturating_duration_since(now));
            let ran_out = left.is_some_and(|left| left.is_zero());
            let (title, note, button) = match (decision.allow, decision.scope) {
                (false, _) => (
                    "Denied".to_string(),
                    format!("{} has been told no", self.who),
                    "Change",
                ),
                (true, _) if ran_out => (
                    "Ran out".to_string(),
                    "It has to be asked for again".to_string(),
                    "Ask again",
                ),
                (true, PermissionScope::Once) => (
                    "Allowed this once".to_string(),
                    "For this one time only".to_string(),
                    "Change",
                ),
                (true, PermissionScope::Chat) => (
                    "Allowed for this chat".to_string(),
                    "Until this chat ends".to_string(),
                    "Revoke",
                ),
                (true, PermissionScope::Timed) => (
                    format!("Allowed for {}", duration_words(duration)),
                    left.map(time_left).unwrap_or_default(),
                    "Revoke",
                ),
                (true, PermissionScope::Always) => (
                    "Allowed for good".to_string(),
                    "Until you revoke it".to_string(),
                    "Revoke",
                ),
            };
            let holds = decision.allow && !ran_out;
            let share = left
                .filter(|_| holds && !duration.is_zero())
                .map(|left| (left.as_secs_f32() / duration.as_secs_f32()).clamp(0., 1.));

            return card
                .child(
                    h_flex()
                        .gap_3()
                        .px_3()
                        .py_2p5()
                        .child(
                            Icon::new(if holds {
                                IconName::CircleCheck
                            } else {
                                IconName::CircleX
                            })
                            .small()
                            .flex_none()
                            .text_color(if holds {
                                success
                            } else {
                                danger
                            }),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .child(div().flex_none().font_medium().child(title))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_color(quiet)
                                                .child(format!("· {}", self.action)),
                                        ),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(note),
                                ),
                        )
                        .when(!self.frozen, |this| {
                            this.child(
                                Button::new((self.id.clone(), "again"))
                                    .ghost()
                                    .small()
                                    .label(button)
                                    .on_click(ask_again),
                            )
                        }),
                )
                .children(share.map(|share| {
                    div()
                        .h(px(2.))
                        .w_full()
                        .bg(chip)
                        .child(div().h_full().w(relative(share)).bg(success))
                }))
                .refine_style(&self.style);
        }

        let tag = match self.risk {
            PermissionRisk::Safe => None,
            PermissionRisk::Risky => {
                let (fill, ink) = crate::common::caution_badge(cx);
                Some((
                    "Risky",
                    fill,
                    ink,
                    IconName::TriangleAlert,
                    crate::common::caution_mark(cx),
                ))
            }
            PermissionRisk::Destructive => Some((
                "Destructive",
                danger.opacity(0.16),
                danger,
                IconName::CircleAlert,
                danger,
            )),
        };
        let allow_label = match scope {
            PermissionScope::Once => "Allow this once".to_string(),
            PermissionScope::Chat => "Allow for this chat".to_string(),
            PermissionScope::Timed => format!("Allow for {}", duration_words(duration)),
            PermissionScope::Always => "Allow for good".to_string(),
        };
        let scope_label = |scope: PermissionScope| match scope {
            PermissionScope::Once => "This once".to_string(),
            PermissionScope::Chat => "This chat".to_string(),
            PermissionScope::Timed => duration_words(duration),
            PermissionScope::Always => "For good".to_string(),
        };
        // The key that allows, drawn on the button and spoken to a screen reader.
        let allow_keys = if deliberate {
            "secondary-enter"
        } else {
            "enter"
        };
        // `secondary` names Command on a Mac and Control elsewhere, so it can
        // only be read with the platform in hand.
        let os = cx.platform_info().os;
        let spoken_allow = Keystroke::parse_with_os(allow_keys, os)
            .map(|stroke| spoken_keystroke(&stroke, cfg!(target_os = "macos")))
            .unwrap_or_default();
        let keys_note = format!(
            "{}{spoken_allow} allows, Escape denies",
            if scopes.len() > 1 {
                "Left and right arrows choose how long. "
            } else {
                ""
            }
        );
        let pick = |to: PermissionScope| {
            let state = state.clone();
            move |_: &isonomic_ui::ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.scope = to;
                    cx.notify();
                })
            }
        };
        let hint = |keys: &str| Keystroke::parse_with_os(keys, os).ok().map(KeyHint::new);
        let shown = if show_all {
            self.items.len()
        } else {
            self.preview_limit.min(self.items.len())
        };
        let hidden = self.items.len() - shown;
        let read_only = self.read_only;

        // A preview that is not laid out yet cannot say whether it fits:
        // draw again once it is. Once seen to its end, or seen to fit, it
        // stays read.
        let waits = has_preview
            && !read_only
            && state.update(cx, |state, _| {
                let scroll = &state.preview_scroll;
                if scroll.bounds().size.height <= px(0.) {
                    window.request_animation_frame();
                    return false;
                }
                if !state.preview_read && !unseen_below(scroll.offset().y, scroll.max_offset().y) {
                    state.preview_read = true;
                }
                !state.preview_read
            });

        // Clicking the text of the prompt (not a button) puts focus on it.
        let focus_here = {
            let focus = focus.clone();
            move |_: &isonomic_ui::MouseDownEvent, window: &mut Window, cx: &mut App| {
                window.focus(&focus, cx)
            }
        };
        // The prompt is a named group a keyboard can land on. It says what is
        // picked and which keys answer, so a screen reader hears both.
        let description = if read_only {
            "Read only".to_string()
        } else if waits {
            format!("{READ_TO_THE_END}. {keys_note}")
        } else {
            format!("{allow_label}. {keys_note}")
        };
        let description = if !read_only && self.risk == PermissionRisk::Destructive {
            format!("{IRREVERSIBLE_NOTE} {description}")
        } else {
            description
        };
        let card = card
            .when(!read_only, |card| card.track_focus(&focus))
            .role(Role::Group)
            .aria_label(format!("{} wants to {}", self.who, self.action))
            .aria_description(description);
        card.on_key_down({
            let allow = allow.clone();
            let deny = deny.clone();
            let state = state.clone();
            let scopes = scopes.clone();
            move |event, window, cx| {
                if read_only {
                    return;
                }
                let stroke = &event.keystroke;
                let press = PromptKey {
                    key: stroke.key.as_str(),
                    modified: stroke.modifiers.modified(),
                    secondary: stroke.modifiers.secondary(cx),
                    on_prompt: focus.is_focused(window),
                };
                match key_outcome(press, deliberate, &scopes, scope) {
                    KeyOutcome::Allow => allow(window, cx),
                    KeyOutcome::Deny => deny(window, cx),
                    KeyOutcome::Pick(next) => state.update(cx, |state, cx| {
                        state.scope = next;
                        cx.notify();
                    }),
                    KeyOutcome::Swallow => {}
                    KeyOutcome::Pass => return,
                }
                cx.stop_propagation();
            }
        })
        .child(
            v_flex()
                .on_mouse_down(isonomic_ui::MouseButton::Left, focus_here.clone())
                .gap_3()
                .p_4()
                .child(
                    h_flex()
                        .items_start()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size_8()
                                .rounded(radius)
                                .border_1()
                                .border_color(line)
                                .text_label_small()
                                .text_color(quiet)
                                .child(initials(&self.who)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    h_flex()
                                        .flex_wrap()
                                        .gap_1()
                                        .child(div().font_medium().child(self.who))
                                        .child(div().text_color(quiet).child("wants to"))
                                        .child(div().font_medium().child(self.action)),
                                )
                                .children(self.target.map(|target| {
                                    h_flex()
                                        .gap_1p5()
                                        .text_color(quiet)
                                        .children(
                                            self.target_icon.map(|icon| Icon::new(icon).xsmall()),
                                        )
                                        .child(div().truncate().child(target))
                                })),
                        )
                        .children(tag.map(|(word, fill, color, icon, mark_ink)| {
                            h_flex()
                                .flex_none()
                                .gap_1()
                                .px_1p5()
                                .rounded(corner::sm(cx))
                                .bg(fill)
                                .text_label_small()
                                .text_color(color)
                                .child(Icon::new(icon).size_3().text_color(mark_ink))
                                .child(word)
                        })),
                )
                .children(self.reason.map(|reason| {
                    div()
                        .ml(px(44.))
                        .pl_3()
                        .border_l_2()
                        .border_color(line)
                        .text_color(quiet)
                        .child(reason)
                })),
        )
        .children(self.preview.map(|preview| {
            let (preview_focus, scroll) = {
                let state = state.read(cx);
                (state.preview_focus.clone(), state.preview_scroll.clone())
            };
            let chars = preview.text.chars().count();
            let size_note = match chars {
                0 => String::new(),
                1 => "1 character. ".to_string(),
                n => format!("{} characters. ", group_thousands(n)),
            };
            let scroll_keys = scroll.clone();
            v_flex()
                .gap_1p5()
                .px_4()
                .py_3()
                .border_t_1()
                .border_color(line)
                .child(div().text_color(quiet).child(preview.title.clone()))
                // A wheel over the preview scrolls the preview. Without its
                // own bounce area, the scroll area around the card (a chat
                // thread) takes every wheel event first and the preview never
                // moves.
                .child(isonomic_ui::base::ScrollBounce::new(
                    (self.id.clone(), "preview-bounce"),
                    &scroll,
                    div()
                        .id((self.id.clone(), "preview"))
                        .test_support()
                        .track_focus(&preview_focus)
                        .role(Role::Document)
                        .aria_label(preview.title)
                        .aria_description(format!("{size_note}Up and down arrows scroll."))
                        .on_key_down(move |event, window, cx| {
                            if event.keystroke.modifiers.modified() {
                                return;
                            }
                            let height = scroll_keys.bounds().size.height;
                            let Some(down) = preview_scroll(&event.keystroke.key, height) else {
                                return;
                            };
                            let offset = scroll_keys.offset();
                            let most = scroll_keys.max_offset().y;
                            let y = (offset.y - down).clamp(-most, px(0.));
                            scroll_keys.set_offset(point(offset.x, y));
                            window.refresh();
                            cx.stop_propagation();
                        })
                        .max_h(preview.max_height)
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .on_scroll(|_, window, _| window.refresh())
                        .p_2()
                        .rounded(radius)
                        .border_1()
                        .border_color(line)
                        .bg(chip.opacity(0.5))
                        .when(preview_focus.is_focused(window), |this| {
                            this.border_color(cx.theme().ring)
                        })
                        .font_family(mono.clone())
                        .text_size(px(12.))
                        .line_height(px(18.))
                        // Wrapped and whole: no truncation, no ellipsis.
                        .whitespace_normal()
                        .when(chars > 0, |this| {
                            this.child(
                                div()
                                    .id("preview-text")
                                    .test_support()
                                    .w_full()
                                    .child(preview.text),
                            )
                        })
                        .children(preview.diff.map(|diff| {
                            div()
                                .when(chars > 0, |this| this.mt_2())
                                .font_family(body_font.clone())
                                .child(diff)
                        })),
                ))
        }))
        .when(!self.items.is_empty(), |this| {
            this.child(
                v_flex()
                    .on_mouse_down(isonomic_ui::MouseButton::Left, focus_here)
                    .gap_1()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(line)
                    .child(
                        h_flex()
                            .gap_2()
                            .text_color(quiet)
                            .child(self.preview_title)
                            .child(
                                div()
                                    .px_1()
                                    .rounded(corner::sm(cx))
                                    .border_1()
                                    .border_color(line)
                                    .text_caption()
                                    .child(self.items.len().to_string()),
                            ),
                    )
                    .children(self.items.into_iter().take(shown).map(|item| {
                        h_flex()
                            .gap_2p5()
                            .h(px(32.))
                            .child(Icon::new(item.icon).small().flex_none().text_color(quiet))
                            .child(div().flex_1().min_w_0().truncate().child(item.label))
                            .children(
                                item.meta
                                    .map(|meta| div().flex_none().text_color(quiet).child(meta)),
                            )
                    }))
                    .when(hidden > 0, |this| {
                        this.child(
                            div().child(
                                Button::new((self.id.clone(), "more"))
                                    .ghost()
                                    .xsmall()
                                    .label(format!("{hidden} more"))
                                    .on_click({
                                        let state = state.clone();
                                        move |_, _, cx| {
                                            state.update(cx, |state, cx| {
                                                state.show_all = true;
                                                cx.notify();
                                            })
                                        }
                                    }),
                            ),
                        )
                    }),
            )
        })
        .when(!read_only, |this| {
            this.child(
                v_flex()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(line)
                    .when(scopes.len() > 1, |this| {
                        this.child(
                            h_flex()
                                .id((self.id.clone(), "scopes"))
                                .role(Role::RadioGroup)
                                .aria_label("How long")
                                // Each choice is its own pill: the picked one
                                // white and edged, the rest a soft gray.
                                .gap_2()
                                .children(scopes.iter().enumerate().map(|(ix, option)| {
                                    let picked = *option == scope;
                                    div()
                                        .id((
                                            self.id.clone(),
                                            SharedString::from(format!("scope-{ix}")),
                                        ))
                                        .test_support()
                                        .role(Role::RadioButton)
                                        .aria_label(scope_label(*option))
                                        .aria_toggled(if picked {
                                            Toggled::True
                                        } else {
                                            Toggled::False
                                        })
                                        .aria_selected(picked)
                                        .flex()
                                        .flex_1()
                                        .items_center()
                                        .justify_center()
                                        .h(px(28.))
                                        .rounded(radius)
                                        .cursor_pointer()
                                        .map(|this| {
                                            if *option == scope {
                                                this.bg(fill)
                                                    .font_medium()
                                                    .shadow(resting_shadow(cx))
                                                    .press_tint_on(fill, cx)
                                            } else {
                                                this.bg(chip)
                                                    .text_color(quiet)
                                                    .press_tint_on(chip, cx)
                                            }
                                        })
                                        .on_click(pick(*option))
                                        .child(scope_label(*option))
                                })),
                        )
                    })
                    .when(self.risk == PermissionRisk::Destructive, |this| {
                        // The first sentence is its own labelled text, so a test
                        // and a screen reader find it by its words.
                        this.child(
                            h_flex()
                                .flex_wrap()
                                .gap_x_1()
                                .text_caption()
                                .text_color(quiet)
                                .child(
                                    div()
                                        .id((self.id.clone(), "irreversible"))
                                        .test_support()
                                        .role(Role::Label)
                                        .aria_label(IRREVERSIBLE_NOTE)
                                        .child(IRREVERSIBLE_NOTE),
                                )
                                .child("It is never allowed for good."),
                        )
                    })
                    .when(waits, |this| {
                        this.child(
                            h_flex()
                                .id("read-first")
                                .test_support()
                                .gap_1p5()
                                .text_caption()
                                .text_color(quiet)
                                .child(Icon::new(IconName::ArrowDown).xsmall().flex_none())
                                .child(READ_TO_THE_END),
                        )
                    })
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new((self.id.clone(), "deny"))
                                    .large()
                                    .accessibility_label("Deny")
                                    .child(
                                        h_flex().gap_1p5().child("Deny").children(hint("escape")),
                                    )
                                    .on_click(move |_, window, cx| deny(window, cx)),
                            )
                            .child({
                                let button = Button::new((self.id.clone(), "allow")).large();
                                // Allowing something that cannot be undone is the one
                                // place a danger action is solid.
                                let on_fill = if self.risk == PermissionRisk::Destructive {
                                    cx.theme().danger_foreground
                                } else {
                                    cx.theme().primary_foreground
                                };
                                let button = if self.risk == PermissionRisk::Destructive {
                                    let danger = cx.theme().danger;
                                    button.custom(
                                        ButtonCustomVariant::new(cx)
                                            .color(danger)
                                            .solid(true)
                                            .foreground(cx.theme().danger_foreground)
                                            .hover(danger.opacity(0.9))
                                            .active(danger.opacity(0.82)),
                                    )
                                } else {
                                    button.primary()
                                };
                                button
                                    .disabled(waits)
                                    .accessibility_label(allow_label.clone())
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(allow_label)
                                            // The hint takes the filled button's
                                            // own ink so it sits on the colour
                                            // instead of punching a grey hole in it.
                                            .children(hint(allow_keys).map(|key_hint| {
                                                key_hint
                                                    .bg(on_fill.opacity(0.16))
                                                    .text_color(on_fill)
                                            })),
                                    )
                                    .on_click(move |event, window, cx| {
                                        // With a deliberate allow key, Enter or
                                        // Space on a focused Allow button does
                                        // nothing: only a pointer or the modified
                                        // Enter allows.
                                        if deliberate && matches!(event, ClickEvent::Keyboard(_)) {
                                            return;
                                        }
                                        allow(window, cx)
                                    })
                            }),
                    ),
            )
        })
        .refine_style(&self.style)
    }
}
