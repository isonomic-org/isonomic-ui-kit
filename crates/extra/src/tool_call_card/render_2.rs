use super::*;
use isonomic_ui::base::LogicalStyledExt as _;

impl ToolCallCard {
    /// Set the icon on the left.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }
}

impl Styled for ToolCallCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ToolCallGroup {
    /// Set the label shown once nothing is running. Defaults to what the
    /// calls did, from their summaries ("Read plans.pdf, searched the
    /// web"), when each of up to three calls has one; "Used 4 tools"
    /// otherwise.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl Styled for ToolCallGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A folded group removes its cards from the tree. Keep each call's
/// timing with the group so reopening it never restarts a live timer.
#[derive(Default)]
struct CallClock {
    started: Option<Instant>,
    elapsed: Option<Duration>,
}

impl CallClock {
    fn observe(&mut self, call: &mut ToolCallCard, now: Instant) {
        if call.status == ToolCallStatus::Running {
            self.started = call.started_at.or(self.started).or(Some(now));
            self.elapsed = None;
            call.started_at = self.started;
        } else {
            if let Some(started) = self.started.take() {
                self.elapsed = Some(now.saturating_duration_since(started));
            }
            call.duration = call.duration.or(self.elapsed);
        }
    }
}

impl RenderOnce for ToolCallGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let subtle = isonomic_ui::component::look::ink::subtle(cx);
        let faint = isonomic_ui::component::look::ink::faint(cx);
        let raised = theme.popover;
        let danger = theme.danger;
        let radius = corner::container(cx);
        let info = theme.info;
        let in_reply = self.in_reply;

        let is_running = |call: &&ToolCallCard| call.status == ToolCallStatus::Running;
        let running = self.calls.iter().any(|call| is_running(&call));
        let failed = self
            .calls
            .iter()
            .filter(|call| call.status == ToolCallStatus::Failed)
            .count();
        let earliest = self
            .calls
            .iter()
            .filter(is_running)
            .filter_map(|call| call.started_at)
            .min();
        let durations: Vec<_> = self.calls.iter().map(|call| call.duration).collect();
        let icons: Vec<_> = self
            .calls
            .iter()
            .rev()
            .take(3)
            .rev()
            .map(|call| call.icon.clone())
            .collect();

        let now = cx.background_executor().now();
        // Use the supplied durations above for the group total. A call's
        // inferred duration is for its own line only, since calls can overlap.
        window.with_id((self.id.clone(), "call-clocks"), |window| {
            for call in &mut self.calls {
                window.with_global_id(call.id.clone(), |id, window| {
                    window.with_element_state(id, |previous: Option<CallClock>, _| {
                        let mut clock = previous.unwrap_or_default();
                        clock.observe(call, now);
                        ((), clock)
                    });
                });
            }
        });
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| GroupState {
            open: self.default_open,
            started: None,
            accumulated: Duration::ZERO,
            ticker: None,
        });
        let (open, measured) = state.update(cx, |state, cx| {
            if running {
                // Count from the earliest running call that knows when it
                // started, so the group never shows less than its calls.
                if state.started.is_none() {
                    state.started = Some(earliest.unwrap_or(now));
                }
                if state.ticker.is_none() {
                    state.ticker = Some(ticker(cx));
                }
            } else {
                if let Some(started) = state.started.take() {
                    state.accumulated += now.saturating_duration_since(started);
                }
                state.ticker = None;
            }
            let live = state.started.map_or(Duration::ZERO, |started| {
                now.saturating_duration_since(started)
            });
            (state.open, state.accumulated + live)
        });
        let total = if running {
            Some(measured)
        } else {
            self.duration
                .or_else(|| total_duration(&durations))
                .or_else(|| (!measured.is_zero()).then_some(measured))
        };

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        let title = if running {
            self.running_label.clone()
        } else {
            self.label.clone().unwrap_or_else(|| {
                summary_label(self.calls.iter().map(|call| call.summary.as_deref()))
                    .unwrap_or_else(|| count_label(self.calls.len()))
                    .into()
            })
        };

        // Read as one line: "Used 4 tools, 1 failed, 3.1s".
        let name = [
            Some(title.to_string()),
            (!running && failed > 0).then(|| format!("{failed} failed")),
            total.map(|total| format_duration(total, running)),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
        let child_id = |name: &'static str| ElementId::from((self.id.clone(), name));
        let height = transition(
            child_id("calls-height"),
            if open { 1.0_f32 } else { 0. },
            over(380, ease_out()),
            window,
            cx,
        );
        let shown = transition(
            child_id("calls-fade"),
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
        let head = Pressable::new((self.id.clone(), "head"))
            .map(|header| style_call_header(header, cx))
            .accessibility_label(name)
            .aria_expanded(open)
            .track_focus(&focus)
            .on_click({
                let state = state.clone();
                move |_, _, cx| {
                    state.update(cx, |state, cx| {
                        state.open = !state.open;
                        cx.notify();
                    })
                }
            })
            .justify_start()
            .min_w_0()
            .max_w_full()
            .map(|this| {
                if in_reply {
                    return this
                        .gap_2()
                        .w_full()
                        .h(px(46.))
                        .px_3()
                        .text_body()
                        .rounded(radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(raised)
                        .press_tint_on(raised, cx)
                        .child(
                            Icon::new(isonomic_ui::assets::IconName::Tools)
                                .size(px(16.))
                                .flex_none()
                                .text_color(quiet),
                        );
                }
                this.h(px(36.))
                    .ps(px(5.), cx)
                    .pe(px(10.), cx)
                    .gap(px(9.))
                    .rounded(radius)
                    .press_tint(cx)
                    .child(
                        // Three overlapping tool tiles occupy 62 px in the compact header.
                        h_flex()
                            .debug_selector(|| "tool-call-stack".into())
                            .flex_none()
                            .children(icons.into_iter().enumerate().map(|(ix, icon)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(24.))
                                    .when(ix > 0, |this| this.ms(-px(5.), cx))
                                    .rounded(corner::inner(radius, px(3.)))
                                    .bg(raised)
                                    .shadow(resting_shadow(cx))
                                    .text_color(quiet)
                                    .child(Icon::new(icon).size(px(13.)))
                            })),
                    )
            })
            .when(is_focused, |this| this.focus_ring_style(window, cx))
            .map(|this| {
                if running {
                    this.child(
                        ShimmerText::new(title)
                            .id((self.id.clone(), "title"))
                            .truncate(),
                    )
                } else {
                    this.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_medium()
                            .text_color(subtle)
                            .child(title),
                    )
                }
            })
            .when(in_reply, |this| this.child(div().flex_1()))
            .when(
                in_reply && !running && failed == 0 && !self.calls.is_empty(),
                |this| {
                    this.child(
                        Icon::new(isonomic_ui::assets::IconName::CheckmarkFilled)
                            .size(px(14.))
                            .flex_none()
                            .text_color(info),
                    )
                },
            )
            .when(!running && failed > 0, |this| {
                this.child(
                    div()
                        .flex_none()
                        .when(!in_reply, |this| this.ms(-px(4.), cx))
                        .text_color(danger)
                        .child(format!("· {failed} failed")),
                )
            })
            .children(total.map(|total| {
                let time = format_duration(total, running);
                div()
                    .flex_none()
                    // Separate the compact title and time by 5 px within the
                    // wider spacing between icons.
                    .when(!in_reply, |this| this.ms(-px(4.), cx))
                    .text_color(if in_reply { quiet } else { faint })
                    .child(if in_reply { time } else { format!("· {time}") })
            }))
            .child(
                Icon::new(IconName::ChevronDown)
                    .map(|icon| {
                        if in_reply {
                            icon.xsmall()
                        } else {
                            icon.small()
                        }
                    })
                    .flex_none()
                    .text_color(quiet)
                    .rotate(percentage(turn)),
            );

        v_flex()
            .id(self.id.clone())
            .w_full()
            .gap_2()
            .text_color(ink)
            .text_body()
            .line_height(relative(1.45))
            .on_key_down({
                let state = state.clone();
                move |event, window, cx| {
                    // Escape in an open list folds it and puts focus back on
                    // its head; only then does it stop there.
                    if event.keystroke.key == "escape" && open {
                        state.update(cx, |state, cx| {
                            state.open = false;
                            cx.notify();
                        });
                        focus.focus(window, cx);
                        cx.stop_propagation();
                    }
                }
            })
            .child(h_flex().child(head))
            .when(open || height > 0., |this| {
                // The reveal clips, so leave the cards' shadows room inside it.
                this.child(
                    div().m(px(-4.)).child(MotionReveal::new(
                        child_id("calls"),
                        height,
                        v_flex()
                            .w_full()
                            .gap_2()
                            .p(px(4.))
                            .opacity(shown)
                            .children(self.calls)
                            .into_any_element(),
                    )),
                )
            })
            .refine_style(&self.style)
    }
}
