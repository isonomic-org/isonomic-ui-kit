use super::*;

impl ToolCallCard {
    pub(super) fn initial_state(
        &self,
        window: &mut Window,
        cx: &mut App,
        now: Instant,
    ) -> isonomic_ui::Entity<CardState> {
        let status = self.status;
        let opens_itself = self.open_on_error && status == ToolCallStatus::Failed;
        window.use_keyed_state(self.id.clone(), cx, |_, _| CardState {
            open: self.default_open || opens_itself,
            auto_opened: !self.default_open && opens_itself,
            last_status: status,
            started: now,
            measured: None,
            show_all: [false; 2],
            arguments_open: self.arguments_open,
            code: Default::default(),
            ticker: None,
        })
    }

    pub(super) fn observe_status(&self, state: &mut CardState, now: Instant) {
        let status = self.status;
        if state.last_status != status {
            if status == ToolCallStatus::Running {
                state.started = now;
                state.measured = None;
            } else if state.last_status == ToolCallStatus::Running {
                state.measured = Some(now.saturating_duration_since(state.started));
            }
            if self.open_on_error {
                (state.open, state.auto_opened) =
                    after_status_change(state.last_status, status, state.open, state.auto_opened);
            }
            state.last_status = status;
        }
        if status == ToolCallStatus::Running
            && let Some(started_at) = self.started_at
        {
            state.started = started_at;
        }
    }
}

impl RenderOnce for ToolCallCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let theme_success = theme.success;
        let theme_info = theme.info;
        let danger = theme.danger;
        let mono = theme.mono_font_family.clone();
        let highlight_theme = theme.highlight_theme.clone();

        // The ticker and the displayed duration must advance on the same clock.
        let now = cx.background_executor().now();
        let status = self.status;
        let state = self
            .group_state
            .clone()
            .unwrap_or_else(|| self.initial_state(window, cx, now));
        let (open, elapsed, show_all) = state.update(cx, |state, cx| {
            self.observe_status(state, now);
            if status == ToolCallStatus::Running {
                if state.ticker.is_none() {
                    state.ticker = Some(ticker(cx));
                }
                (
                    state.open,
                    Some(now.saturating_duration_since(state.started)),
                    state.show_all,
                )
            } else {
                state.ticker = None;
                (state.open, state.measured, state.show_all)
            }
        });
        let open = self.open.unwrap_or(open);
        let child_id = |name: &'static str| ElementId::from((self.id.clone(), name));
        let height = transition(
            child_id("body-height"),
            if open { 1.0_f32 } else { 0. },
            over(380, ease_out()),
            window,
            cx,
        );
        let shown = transition(
            child_id("body-fade"),
            if open { 1.0_f32 } else { 0. },
            over(240, ease()),
            window,
            cx,
        );
        let turn = transition(
            child_id("chevron"),
            if open { 0.5_f32 } else { 0. },
            over(360, ease_out()),
            window,
            cx,
        );
        let showing = open || height > 0.;
        let hovered = hover_state(child_id("hover"), window, cx);
        let lit = transition(
            child_id("hover-fade"),
            if *hovered.read(cx) { 1.0_f32 } else { 0. },
            over(160, ease()),
            window,
            cx,
        );
        let arguments_open = state.read(cx).arguments_open;
        // The folded preview of what came back.
        let preview = self
            .result
            .as_deref()
            .filter(|_| self.result_preview && !open && status == ToolCallStatus::Success)
            .map(|result| (one_line(result, PREVIEW_CHARS), result_size(result)));
        let fields = self
            .arguments
            .as_deref()
            .filter(|_| self.foldable_arguments)
            .map(field_names)
            .unwrap_or_default();

        // Lay out and colour the code only while it shows.
        let mut code: [Option<(SharedString, Styles)>; 2] = [None, None];
        if showing {
            for (ix, raw) in [&self.arguments, &self.result].into_iter().enumerate() {
                let Some(raw) = raw else {
                    continue;
                };
                let key = {
                    let mut hasher = DefaultHasher::new();
                    raw.hash(&mut hasher);
                    (Arc::as_ptr(&highlight_theme) as usize).hash(&mut hasher);
                    hasher.finish()
                };
                code[ix] = Some(state.update(cx, |state, _| {
                    let cached = &mut state.code[ix];
                    if cached.key != key {
                        let (text, styles) = match pretty_json(raw) {
                            Some(text) => {
                                let mut highlighter = SyntaxHighlighter::new("json");
                                highlighter.update(None, &Rope::from_str(&text), None);
                                let styles =
                                    highlighter.styles(&(0..text.len()), highlight_theme.as_ref());
                                (text, styles)
                            }
                            None => (raw.to_string(), Vec::new()),
                        };
                        *cached = Code {
                            key,
                            text: text.into(),
                            styles,
                        };
                    }
                    (cached.text.clone(), cached.styles.clone())
                }));
            }
        }

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        let time = match status {
            ToolCallStatus::Running => elapsed.map(|elapsed| format_duration(elapsed, true)),
            ToolCallStatus::Success => self
                .duration
                .or(elapsed)
                .map(|elapsed| format_duration(elapsed, false)),
            ToolCallStatus::Failed => Some("Failed".into()),
        };

        let status_key = match status {
            ToolCallStatus::Running => "running",
            ToolCallStatus::Success => "done",
            ToolCallStatus::Failed => "failed",
        };
        let entered = Presence::new(ElementId::from((self.id.clone(), status_key)), true)
            .transition(over(360, Easing::Linear))
            .sample(window, cx)
            .progress;
        let drawn = transition(
            child_id("check"),
            if status == ToolCallStatus::Success {
                1.0_f32
            } else {
                0.
            },
            over(360, ease_out()),
            window,
            cx,
        );
        // The same hover and press fills as every other pressable surface, so
        // the line visibly answers the pointer.
        let (wash, held) = press_fills(transparent_black(), cx);
        let ok = theme_success;
        let brand = theme_info;
        let glyph: AnyElement = match status {
            ToolCallStatus::Running => Spinner::new().xsmall().color(brand).into_any_element(),
            ToolCallStatus::Success => div()
                .flex_none()
                .size(px(16.))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| paint_tick(bounds, drawn, ok, window),
                    )
                    .size_full(),
                )
                .into_any_element(),
            ToolCallStatus::Failed => Icon::new(IconName::Close)
                .size(px(14.))
                .text_color(danger)
                .into_any_element(),
        };
        // The state's glyph sits at the start of the line.
        let mark = div()
            .debug_selector(|| "tool-call-mark".into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(16.))
            .opacity(entered)
            .child(glyph);

        let mut head_words = call_name(
            self.question.as_ref().unwrap_or(&self.name),
            self.summary.as_deref(),
            status,
            time.as_deref(),
        );
        if let Some((_, size)) = &preview {
            head_words.push_str(&match size {
                Some(size) => format!(", returned {size}"),
                None => ", returned a result".to_string(),
            });
        }
        let asks = self.question.is_some();
        let head = Pressable::new((self.id.clone(), "head"))
            .map(|header| style_call_header(header, cx))
            .accessibility_label(head_words)
            .aria_expanded(open)
            .track_focus(&focus)
            .on_click({
                let state = state.clone();
                let on_open_change = self.on_open_change.clone();
                let controlled = self.open.is_some();
                move |_, window, cx| {
                    if !controlled {
                        state.update(cx, |state, cx| {
                            state.open = !open;
                            state.auto_opened = false;
                            cx.notify();
                        });
                    }
                    if let Some(handler) = &on_open_change {
                        handler(!open, window, cx);
                    }
                }
            })
            .on_hover(track_hover(hovered))
            .debug_selector(|| "tool-call-head".into())
            .justify_start()
            .gap_2p5()
            .w_full()
            .py(px(8.))
            .pl(px(10.))
            .pr(px(10.))
            .line_height(px(20.))
            .rounded(cx.theme().radius)
            .bg(look::mix(wash.opacity(0.), wash, lit))
            // The eased hover wash above, and a firmer one while held.
            .active(move |style| style.bg(held))
            .when(is_focused, |this| this.focus_ring_style(window, cx))
            .when(asks, |this| this.items_start())
            .child(mark)
            .map(|this| match self.question.clone() {
                // A question and its answer, on two lines or more.
                Some(question) => this.child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .pt(px(2.))
                        .child(
                            div()
                                .debug_selector(|| "tool-call-question".into())
                                .text_body()
                                .child(question),
                        )
                        .children(self.summary.clone().map(|answer| {
                            div()
                                .debug_selector(|| "tool-call-answer".into())
                                .text_body()
                                .text_color(quiet)
                                .child(answer)
                        })),
                ),
                None => this
                    .child(
                        div()
                            .flex_none()
                            .max_w(relative(0.5))
                            .truncate()
                            .text_body()
                            .font_medium()
                            .child(self.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_caption()
                            .text_color(quiet)
                            .children(self.summary.clone()),
                    ),
            })
            .children(time.map(|time| {
                div()
                    .flex_none()
                    // Center the 16 px caption on the question's first 20 px line
                    // below its 2 px top padding, just like the chevron.
                    .when(asks, |this| this.mt(px(4.)))
                    .debug_selector(|| "tool-call-time".into())
                    .text_caption()
                    .text_color(if status == ToolCallStatus::Failed {
                        danger
                    } else {
                        quiet
                    })
                    .child(time)
            }))
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(px(16.))
                    .flex_none()
                    .when(asks, |this| this.mt(px(4.)))
                    .text_color(quiet)
                    .rotate(percentage(turn * 0.5)),
            );

        let body = showing.then(|| {
            let [arguments, result] = code;
            let has_arguments = arguments.is_some();
            let has_result = result.is_some();
            let has_detail = self.detail.is_some();
            let toggle = |ix: usize| {
                let state = state.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| {
                        state.show_all[ix] = !state.show_all[ix];
                        cx.notify();
                    })
                }
            };
            let note = |text: &'static str| div().text_color(quiet).child(text);

            let content = v_flex()
                .debug_selector(|| "tool-call-content".into())
                .w_full()
                .gap_3()
                .p_3()
                .border_t_1()
                .border_color(look::ink::hairline(cx))
                .opacity(shown)
                .when(status == ToolCallStatus::Failed, |this| {
                    let message = self.error.unwrap_or_else(|| "The tool call failed.".into());
                    this.child(
                        h_flex()
                            .items_start()
                            .gap_2()
                            .py_2()
                            .pl_3()
                            .pr_2()
                            .rounded(cx.theme().radius)
                            .bg(danger.opacity(0.1))
                            .text_color(danger)
                            .child(
                                Icon::new(IconName::Close)
                                    .size(px(14.))
                                    .mt(px(3.))
                                    .flex_none()
                                    .text_color(danger),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(mono.clone())
                                    .text_size(px(12.))
                                    .line_height(px(20.))
                                    .child(message),
                            )
                            .when_some(self.on_retry, |this, on_retry| {
                                this.child(
                                    Button::new((self.id.clone(), "retry"))
                                        .danger()
                                        .rounded_full_style(cx)
                                        .h(px(28.))
                                        .px_3()
                                        .icon(IconName::RefreshCw)
                                        .label("Retry")
                                        .on_click(move |_, window, cx| on_retry(window, cx)),
                                )
                            }),
                    )
                })
                .when_some(arguments, |this, (text, styles)| {
                    let id = ElementId::from((self.id.clone(), "arguments"));
                    if !self.foldable_arguments {
                        return this.child(code_section(
                            id,
                            ("Arguments", "Copy arguments"),
                            text,
                            styles,
                            show_all[0],
                            toggle(0),
                            cx,
                        ));
                    }
                    let fold = {
                        let state = state.clone();
                        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            state.update(cx, |state, cx| {
                                state.arguments_open = !state.arguments_open;
                                cx.notify();
                            })
                        }
                    };
                    let names = fields.join(", ");
                    let disclosure = Button::new((id.clone(), "fold"))
                        .ghost()
                        .xsmall()
                        .icon(if arguments_open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .label("Arguments")
                        .accessibility_label(arguments_words(arguments_open, fields.len()))
                        .on_click(fold);
                    if arguments_open {
                        this.child(v_flex().gap_1().child(h_flex().child(disclosure)).child(
                            code_section(
                                id,
                                ("", "Copy arguments"),
                                text,
                                styles,
                                show_all[0],
                                toggle(0),
                                cx,
                            ),
                        ))
                    } else {
                        this.child(
                            h_flex().gap_2().child(disclosure).child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(mono.clone())
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(names),
                            ),
                        )
                    }
                })
                .children(self.detail)
                .when_some(result, |this, (text, styles)| {
                    let id = ElementId::from((self.id.clone(), "result"));
                    this.child(code_section(
                        id,
                        ("Result", "Copy result"),
                        text,
                        styles,
                        show_all[1],
                        toggle(1),
                        cx,
                    ))
                })
                .when(!has_result && status == ToolCallStatus::Running, |this| {
                    this.child(note("Waiting for the result…"))
                })
                .when(
                    !has_arguments
                        && !has_result
                        && !has_detail
                        && status == ToolCallStatus::Success,
                    |this| this.child(note("No arguments or result.")),
                );
            MotionReveal::new(child_id("body"), height, content.into_any_element())
        });

        let preview = preview.map(|(line, size)| {
            h_flex()
                .gap_2()
                .mt(px(-2.))
                .pl(px(40.))
                .pr_3()
                .pb_2p5()
                .text_caption()
                .text_color(quiet)
                // Fades in as the body folds away.
                .opacity(1. - shown)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(mono.clone())
                        .child(line),
                )
                .children(size.map(|size| div().flex_none().child(size)))
        });

        v_flex()
            .id(self.id.clone())
            .debug_selector(|| "tool-call-card".into())
            .w_full()
            .p_1()
            .rounded(cx.theme().radius_lg)
            .bg(fill)
            .shadow(resting_shadow(cx))
            .text_color(ink)
            .text_body()
            .line_height(relative(1.45))
            .on_key_down({
                let state = state.clone();
                let on_open_change = self.on_open_change.clone();
                let controlled = self.open.is_some();
                move |event, window, cx| {
                    // Escape anywhere in an open card folds it and puts focus
                    // back on its head; with nothing open it goes on to
                    // whatever holds the card.
                    if event.keystroke.key != "escape" || !open {
                        return;
                    }
                    // A card held open by its owner with no way to ask it
                    // to close lets Escape go on.
                    if controlled && on_open_change.is_none() {
                        return;
                    }
                    if !controlled {
                        state.update(cx, |state, cx| {
                            state.open = false;
                            state.auto_opened = false;
                            cx.notify();
                        });
                    }
                    if let Some(handler) = &on_open_change {
                        handler(false, window, cx);
                    }
                    focus.focus(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(head)
            .children(preview)
            .children(body)
            .refine_style(&self.style)
    }
}
