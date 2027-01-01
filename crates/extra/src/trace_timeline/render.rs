use super::*;

impl RenderOnce for TraceTimeline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_sm = corner::sm(cx);
        let corner_xs = corner::xs(cx);
        let corner_md = corner::md(cx);
        let corner_full = corner::full(cx);
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let accent = theme.primary;
        let ring = theme.ring;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let danger = Tone::Danger.color(cx);
        let wash = look::ink::wash(cx);

        let now = self.now;
        let span_of = |s: &TraceSpan| s.end.unwrap_or(now);
        let zoomed = self.zoom.as_ref().and_then(|id| find(&self.spans, id));
        let trail: Vec<&TraceSpan> = zoomed
            .map(|z| span_path(&self.spans, &z.id))
            .unwrap_or_default();
        let roots: &[TraceSpan] = match zoomed {
            Some(z) => std::slice::from_ref(z),
            None => &self.spans,
        };
        let (w0, w1) = match zoomed {
            Some(z) => zoom_window(z, now),
            None => (
                0,
                self.spans.iter().map(span_of).max().unwrap_or(now).max(now),
            ),
        };
        let wide = (w1 - w0).max(1) as f32;
        let (all_tokens, all_cost) = self.spans.iter().fold((0u64, 0u64), |(t, c), s| {
            let (st, sc) = s.totals();
            (t + st, c + sc)
        });
        let running = {
            fn count(spans: &[TraceSpan]) -> usize {
                spans
                    .iter()
                    .map(|s| usize::from(s.end.is_none()) + count(&s.children))
                    .sum()
            }
            count(&self.spans)
        };
        let (span_count, failures) = {
            fn walk(spans: &[TraceSpan]) -> (usize, usize) {
                spans.iter().fold((0, 0), |(n, f), s| {
                    let (cn, cf) = walk(&s.children);
                    (n + 1 + cn, f + usize::from(s.failed) + cf)
                })
            }
            walk(&self.spans)
        };
        let zoom_to = self.on_zoom.clone();

        // The header's view switch.
        let view_switch = self.on_view.clone().map(|on_view| {
            ToggleButtonSet::new(
                part("view".into()),
                TraceView::EVERY
                    .iter()
                    .map(|v| ToggleItem::text(v.words()))
                    .collect(),
                TraceView::EVERY.iter().map(|v| *v == self.view).collect(),
            )
            .segmented(true)
            .mode(PressMode::ExactlyOne)
            .label("View")
            .on_change(move |next, window, cx| {
                let ix = next.iter().position(|on| *on).unwrap_or(0);
                on_view(TraceView::EVERY[ix.min(1)], window, cx)
            })
        });

        // The trail back out of a zoom.
        let crumbs = (!trail.is_empty()).then(|| {
            let mut items = vec![("whole".to_string(), "Whole run".into(), None)];
            items.extend(
                trail
                    .iter()
                    .map(|s| (format!("to-{}", s.id), s.label.clone(), Some(s.id.clone()))),
            );
            let last = items.len() - 1;
            h_flex()
                .gap_1()
                .px_4()
                .pt_2()
                .text_caption()
                .child(Icon::new(CatalogIcon::ZoomIn).xsmall().text_color(quiet))
                .children(items.into_iter().enumerate().flat_map(
                    |(ix, (key, label, target)): (
                        usize,
                        (String, SharedString, Option<SharedString>),
                    )| {
                        let here = ix == last;
                        let zoom_to = zoom_to.clone();
                        let crumb = div()
                            .id(part(format!("crumb-{key}")))
                            .px_1()
                            .rounded(corner_sm)
                            .text_color(if here { ink } else { quiet })
                            // Where the zoom is now reads as a label; the
                            // steps back out are links.
                            .role(if here { Role::Label } else { Role::Link })
                            .aria_label(if here {
                                format!("{label}, zoomed here")
                            } else {
                                format!("Zoom out to {label}")
                            })
                            .when(!here && zoom_to.is_some(), |this| {
                                this.cursor_pointer().press_tint(cx).on_click(
                                    move |_, window, cx| {
                                        if let Some(zoom_to) = &zoom_to {
                                            zoom_to(target.as_ref(), window, cx);
                                        }
                                    },
                                )
                            })
                            .child(label);
                        let sep = (ix > 0).then(|| div().text_color(quiet).child("/"));
                        sep.into_iter()
                            .map(IntoElement::into_any_element)
                            .chain(std::iter::once(crumb.into_any_element()))
                            .collect::<Vec<_>>()
                    },
                ))
        });

        let body = match self.view {
            TraceView::Timeline => {
                let ticks = axis_ticks(w0, w1);
                let live_at =
                    (running > 0 && now >= w0 && now <= w1).then(|| (now - w0) as f32 / wide);
                let grid_line = look::ink::hairline(cx);
                let accent = theme.info;
                let grid = {
                    let ticks = ticks.clone();
                    move || {
                        ticks
                            .iter()
                            .map(|(t, _)| {
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(relative(*t))
                                    .w_px()
                                    .bg(grid_line)
                            })
                            .chain(live_at.map(|t| {
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(relative(t))
                                    .w_px()
                                    .bg(accent.opacity(0.7))
                            }))
                            .collect::<Vec<_>>()
                    }
                };
                let rows: Vec<_> = trace_rows(roots, &self.open)
                    .into_iter()
                    .map(|(span, depth)| {
                        let end = span_of(span);
                        let (tokens, cost) = span.totals();
                        let is_open = self.open.contains(&span.id);
                        let is_selected = self.selected.as_ref() == Some(&span.id);
                        let has_children = !span.children.is_empty();
                        let color = if span.failed {
                            danger
                        } else {
                            depth_color(depth, cx)
                        };
                        let select = self.on_select.clone();
                        let toggle = self.on_toggle.clone();
                        let (id, toggle_id) = (span.id.clone(), span.id.clone());
                        let rest = if is_selected { chip } else { chip.opacity(0.) };
                        let (bar_from, bar_to) = (span.start.max(w0), end.min(w1));
                        let bar = (bar_to > bar_from || (end == span.start && span.start >= w0))
                            .then(|| {
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(relative((bar_from - w0) as f32 / wide))
                                    .w(relative(
                                        (bar_to.saturating_sub(bar_from) as f32 / wide).max(0.004),
                                    ))
                                    .rounded(corner_xs)
                                    .border_1()
                                    .border_color(color.opacity(0.5))
                                    .bg(color.opacity(if is_selected { 0.5 } else { 0.22 }))
                                    .when(span.end.is_none(), |this| {
                                        this.border_r_2().border_color(color)
                                    })
                            });
                        h_flex()
                            .id(part(format!("span-{}", span.id)))
                            .h(px(28.))
                            .gap_2()
                            .px_2()
                            .rounded(radius)
                            .cursor_pointer()
                            .tab_index(0)
                            .focus_visible(move |s| s.border_2().border_color(ring))
                            .bg(rest)
                            .press_tint_on(rest, cx)
                            .role(Role::ListItem)
                            .aria_label(format!(
                                "{}, {}, {} tokens, {}{}",
                                span.label,
                                span.end
                                    .map(|e| span_time(e - span.start))
                                    .unwrap_or_else(|| "running".into()),
                                token_words(tokens),
                                cost_words(cost),
                                if span.failed { ", failed" } else { "" }
                            ))
                            .aria_selected(is_selected)
                            .when(has_children, |this| this.aria_expanded(is_open))
                            .on_click(move |_, window, cx| {
                                if let Some(select) = &select {
                                    select(&id, window, cx);
                                }
                            })
                            .child(
                                h_flex()
                                    .w(px(200.))
                                    .flex_none()
                                    .gap_1()
                                    .pl(px(depth as f32 * 14.))
                                    .child(
                                        div()
                                            .id(part(format!("fold-{}", span.id)))
                                            .size(px(16.))
                                            .flex_none()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(has_children, |this| {
                                                this.rounded(corner_sm)
                                                    .role(Role::Button)
                                                    .aria_label(if is_open {
                                                        format!("Fold {}", span.label)
                                                    } else {
                                                        format!("Unfold {}", span.label)
                                                    })
                                                    .aria_expanded(is_open)
                                                    .press_tint(cx)
                                                    .on_click(move |_, window, cx| {
                                                        cx.stop_propagation();
                                                        if let Some(toggle) = &toggle {
                                                            toggle(&toggle_id, window, cx);
                                                        }
                                                    })
                                                    .child(
                                                        Icon::new(if is_open {
                                                            IconName::ChevronDown
                                                        } else {
                                                            IconName::ChevronRight
                                                        })
                                                        .xsmall()
                                                        .text_color(quiet),
                                                    )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_caption()
                                            .when(span.failed, |this| this.text_color(danger))
                                            .child(span.label.clone()),
                                    ),
                            )
                            .child({
                                // The figures sit just past the bar's end,
                                // or tuck inside it when it reaches the edge.
                                let reach = (bar_to.saturating_sub(w0)) as f32 / wide;
                                let figures = format!(
                                    "{} · {}",
                                    span.end
                                        .map(|e| span_time(e - span.start))
                                        .unwrap_or_else(|| "running".into()),
                                    cost_words(cost)
                                );
                                div()
                                    .relative()
                                    .flex_1()
                                    .h_full()
                                    .children(grid())
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .top(px(8.))
                                            .h(px(12.))
                                            .children(bar),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .flex()
                                            .items_center()
                                            .whitespace_nowrap()
                                            .text_caption()
                                            .text_color(quiet)
                                            .map(|this| {
                                                if reach > 0.8 {
                                                    this.right(relative(1. - reach)).pr_1p5()
                                                } else {
                                                    this.left(relative(reach)).pl_1p5()
                                                }
                                            })
                                            .child(figures),
                                    )
                            })
                    })
                    .collect();
                v_flex()
                    .child(
                        h_flex()
                            .h(px(30.))
                            .gap_2()
                            .px_4()
                            .border_b_1()
                            .border_color(grid_line)
                            .text_caption()
                            .text_color(quiet)
                            .child(div().w(px(200.)).flex_none().child("SPAN"))
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .h_full()
                                    .children(grid())
                                    .children(ticks.iter().map(|(t, label)| {
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .left(relative(*t))
                                            .pl_1()
                                            .flex()
                                            .items_center()
                                            .whitespace_nowrap()
                                            .child(label.clone())
                                    }))
                                    .children(live_at.map(|t| {
                                        div()
                                            .absolute()
                                            .bottom(px(-3.))
                                            .left(relative(t))
                                            .ml(px(-2.5))
                                            .size(px(6.))
                                            .rounded(corner_full)
                                            .bg(accent)
                                    })),
                            ),
                    )
                    .child(v_flex().px_2().pb_2().children(rows))
                    .into_any_element()
            }
            TraceView::Flame => {
                let blocks = flame_blocks(roots, (w0, w1), now);
                let depth = blocks.iter().map(|b| b.depth + 1).max().unwrap_or(1);
                let at = self.selected.as_ref().and_then(|id| find(roots, id));
                let spoken = flame_words(zoomed, at, now);
                let tiles = blocks.into_iter().filter_map(|block| {
                    let span = find(roots, &block.id)?;
                    let is_selected = self.selected.as_ref() == Some(&span.id);
                    let base = if span.failed {
                        danger
                    } else {
                        depth_color(block.depth, cx)
                    };
                    let hovered = window.use_keyed_state(
                        part(format!("flame-hover-{}", span.id)),
                        cx,
                        |_, _| false,
                    );
                    let fade = look::hover_fade(
                        part(format!("flame-fade-{}", span.id)),
                        *hovered.read(cx),
                        window,
                        cx,
                    );
                    let strength = if is_selected { 0.5 } else { 0.22 + 0.14 * fade };
                    let select = self.on_select.clone();
                    let zoom_to = self.on_zoom.clone();
                    let id = span.id.clone();
                    let (tokens, cost) = span.totals();
                    Some(
                        div()
                            .id(part(format!("flame-{}", span.id)))
                            .absolute()
                            .top(px(block.depth as f32 * FLAME_ROW))
                            .left(relative(block.from))
                            .w(relative((block.to - block.from).max(0.003)))
                            .h(px(FLAME_ROW - 2.))
                            .pr(px(1.))
                            .child(
                                h_flex()
                                    .size_full()
                                    .px(px(6.))
                                    .gap_1()
                                    .rounded(corner_sm)
                                    .overflow_hidden()
                                    .border_l_2()
                                    .border_color(base)
                                    .bg(base.opacity(strength))
                                    .when(is_selected, |this| {
                                        this.shadow(vec![isonomic_ui::BoxShadow {
                                            color: base,
                                            offset: isonomic_ui::point(px(0.), px(0.)),
                                            blur_radius: px(0.),
                                            spread_radius: px(1.),
                                            inset: true,
                                        }])
                                    })
                                    .when(span.end.is_none(), |this| {
                                        this.border_r_2().border_color(base)
                                    })
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_caption()
                                            .text_color(if span.failed { danger } else { ink })
                                            .child(span.label.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .ml_auto()
                                            .text_size(px(10.))
                                            .line_height(px(16.))
                                            .text_color(crate::common::readable(
                                                quiet,
                                                base.opacity(strength),
                                                cx,
                                            ))
                                            .child(
                                                span.end
                                                    .map(|e| span_time(e - span.start))
                                                    .unwrap_or_else(|| "running".into()),
                                            ),
                                    ),
                            )
                            .cursor_pointer()
                            .tooltip({
                                let words = format!(
                                    "{} · {} · {} tokens · {}",
                                    span.label,
                                    span.end
                                        .map(|e| span_time(e - span.start))
                                        .unwrap_or_else(|| "running".into()),
                                    token_words(tokens),
                                    cost_words(cost)
                                );
                                move |window, cx| Tooltip::new(words.clone()).build(window, cx)
                            })
                            .on_hover(move |over, _, cx| {
                                hovered.update(cx, |state, cx| {
                                    *state = *over;
                                    cx.notify();
                                })
                            })
                            .on_click(move |_, window, cx| {
                                if let Some(select) = &select {
                                    select(&id, window, cx);
                                }
                                if let Some(zoom_to) = &zoom_to {
                                    zoom_to(Some(&id), window, cx);
                                }
                            }),
                    )
                });
                let key_roots = roots.to_vec();
                let key_trail: Vec<SharedString> = trail.iter().map(|s| s.id.clone()).collect();
                let key_at = self.selected.clone();
                let key_select = self.on_select.clone();
                let key_zoom = self.on_zoom.clone();
                v_flex()
                    .px_4()
                    .pt_3()
                    .pb_2()
                    .gap_1()
                    .child(
                        h_flex()
                            .text_size(px(10.))
                            .line_height(px(16.))
                            .text_color(quiet)
                            .child(div().flex_1().child(if w0 == 0 {
                                "0".to_string()
                            } else {
                                span_time(w0)
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .text_center()
                                    .child(span_time(w0 + (w1 - w0) / 2)),
                            )
                            .child(div().flex_1().text_right().child(span_time(w1))),
                    )
                    .child(
                        div()
                            .id(part("flame".into()))
                            .test_support()
                            .relative()
                            .w_full()
                            .h(px(depth as f32 * FLAME_ROW))
                            .rounded(corner_sm)
                            .role(Role::Group)
                            .aria_label(spoken)
                            .tab_index(0)
                            .focus_visible(move |s| s.border_2().border_color(ring))
                            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                                let key = event.keystroke.key.as_str();
                                match key {
                                    "enter" => {
                                        if let (Some(zoom), Some(at)) = (&key_zoom, &key_at) {
                                            zoom(Some(at), window, cx);
                                        }
                                    }
                                    "escape" => {
                                        let Some(zoom) = &key_zoom else { return };
                                        if key_trail.is_empty() {
                                            return;
                                        }
                                        let out =
                                            key_trail.len().checked_sub(2).map(|ix| &key_trail[ix]);
                                        zoom(out, window, cx);
                                    }
                                    _ => {
                                        let Some(next) =
                                            flame_step(&key_roots, key_at.as_deref(), key)
                                        else {
                                            return;
                                        };
                                        if let Some(select) = &key_select {
                                            select(&next, window, cx);
                                        }
                                    }
                                }
                                cx.stop_propagation();
                            })
                            .children(tiles),
                    )
                    .into_any_element()
            }
        };

        // The breakdown strip.
        let breakdown = self.breakdown.map(|metric| {
            let parts = breakdown_parts(&self.spans, zoomed, metric, now);
            let shares = breakdown_shares(&parts);
            let total: u64 = parts.iter().map(|p| p.value).sum();
            let color_of = |ix: usize, part: &BreakdownPart| {
                if part.id.is_none() {
                    quiet
                } else {
                    depth_color(ix, cx)
                }
            };
            let on_metric = self.on_breakdown.clone();
            let segments = parts.iter().enumerate().map(|(ix, p)| {
                div()
                    .h_full()
                    .flex_basis(relative(p.value as f32 / total.max(1) as f32))
                    .flex_shrink_0()
                    .bg(color_of(ix, p))
                    .when(ix > 0, |this| this.border_l_1().border_color(fill))
            });
            let legend = parts
                .iter()
                .zip(&shares)
                .enumerate()
                .map(|(ix, (p, share))| {
                    h_flex()
                        .id(part(format!("share-{ix}")))
                        .gap(px(6.))
                        .role(Role::ListItem)
                        .aria_label(format!(
                            "{}, {}, {share} percent",
                            p.label,
                            metric.amount(p.value)
                        ))
                        .child(div().size(px(8.)).rounded(corner_xs).bg(color_of(ix, p)))
                        .child(div().text_color(quiet).child(p.label.clone()))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ink)
                                .child(format!("{} · {share}%", metric.amount(p.value))),
                        )
                });
            v_flex()
                .id(part("breakdown".into()))
                .gap_2()
                .px_4()
                .py_3()
                .border_t_1()
                .border_color(line)
                .role(Role::List)
                .aria_label(format!(
                    "{} breakdown of {}",
                    metric.words(),
                    zoomed.map_or("the whole run".into(), |z| z.label.clone())
                ))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_eyebrow()
                                .text_color(quiet)
                                .child(format!(
                                    "{} by step · {}",
                                    metric.words().to_uppercase(),
                                    metric.amount(total)
                                )),
                        )
                        .when_some(on_metric, |this, on_metric| {
                            this.child(
                                ToggleButtonSet::new(
                                    part("metric".into()),
                                    TraceMetric::EVERY
                                        .iter()
                                        .map(|m| ToggleItem::text(m.words()))
                                        .collect(),
                                    TraceMetric::EVERY.iter().map(|m| *m == metric).collect(),
                                )
                                .segmented(true)
                                .mode(PressMode::ExactlyOne)
                                .label("Breakdown by")
                                .on_change(
                                    move |next, window, cx| {
                                        let ix = next.iter().position(|on| *on).unwrap_or(0);
                                        on_metric(TraceMetric::EVERY[ix.min(2)], window, cx)
                                    },
                                ),
                            )
                        }),
                )
                .child(
                    h_flex()
                        .h(px(8.))
                        .w_full()
                        .rounded(corner_sm)
                        .overflow_hidden()
                        .bg(wash)
                        .children(segments),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_x_4()
                        .gap_y_1()
                        .text_caption()
                        .children(legend),
                )
        });

        let picked = self.selected.as_ref().and_then(|id| find(&self.spans, id));
        let detail = picked
            .map(|span| {
                let (tokens, cost) = span.totals();
                format!(
                    "{}: {} from {}, {} tokens, {} ({:.0}% of the cost)",
                    span.label,
                    span.end
                        .map(|e| span_time(e - span.start))
                        .unwrap_or_else(|| "still running".into()),
                    span_time(span.start),
                    tokens,
                    cost_words(cost),
                    100. * cost as f64 / all_cost.max(1) as f64
                )
            })
            .unwrap_or_else(|| "Select a span for its figures.".into());
        let zoom_buttons = self.on_zoom.clone().map(|zoom| {
            let can_in = picked.is_some_and(|p| zoomed.is_none_or(|z| z.id != p.id));
            let target = picked.map(|p| p.id.clone());
            let out = trail.len().checked_sub(2).map(|ix| trail[ix].id.clone());
            let zoom_out = zoom.clone();
            h_flex()
                .gap_1()
                .flex_none()
                .when(can_in, |this| {
                    this.child(
                        Button::new(part("zoom-in".into()))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(CatalogIcon::ZoomIn))
                            .label("Zoom in")
                            .on_click(move |_, window, cx| zoom(target.as_ref(), window, cx)),
                    )
                })
                .when(zoomed.is_some(), |this| {
                    this.child(
                        Button::new(part("zoom-out".into()))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(CatalogIcon::ZoomOut))
                            .label("Zoom out")
                            .on_click(move |_, window, cx| zoom_out(out.as_ref(), window, cx)),
                    )
                })
        });

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(900.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .child(
                h_flex()
                    .gap_2()
                    .px_4()
                    .py_2p5()
                    .border_b_1()
                    .border_color(line)
                    .child(Icon::new(IconName::Network).small().text_color(quiet))
                    .child(div().flex_none().font_medium().child("Trace"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(quiet)
                            .children(self.title.clone()),
                    )
                    .when(running > 0, |this| {
                        // Still running: a live tag in the accent.
                        this.child(
                            h_flex()
                                .id(part("live".into()))
                                .role(Role::Status)
                                .aria_label(format!("Live, {running} running"))
                                .flex_none()
                                .gap_1()
                                .h(px(22.))
                                .px_2()
                                .rounded(corner_md)
                                .bg(accent.opacity(0.08))
                                .text_caption()
                                .font_medium()
                                .text_color(accent)
                                .child(div().size(px(6.)).rounded(corner_full).bg(accent))
                                .child("Live"),
                        )
                    })
                    .children(view_switch),
            )
            .child({
                let stat = |label: &'static str, value: String, last: bool| {
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .px_4()
                        .py_2p5()
                        .when(!last, |this| this.border_r_1().border_color(line))
                        .child(div().text_eyebrow().text_color(quiet).child(label))
                        .child(div().text_base().truncate().child(value))
                };
                h_flex()
                    .id(part("stats".into()))
                    .role(Role::Group)
                    .aria_label(format!(
                        "{} so far, {}, {all_tokens} tokens, {span_count} spans, {running} running, {failures} failed",
                        span_time(now),
                        cost_words(all_cost)
                    ))
                    .border_b_1()
                    .border_color(line)
                    .child(stat("DURATION", span_time(now), false))
                    .child(stat("COST", cost_words(all_cost), false))
                    .child(stat("TOKENS", token_words(all_tokens), false))
                    .child(stat("SPANS", span_count.to_string(), false))
                    .child(stat("RUNNING", running.to_string(), false))
                    .child(stat("ERRORS", failures.to_string(), true))
            })
            .children(crumbs)
            .child(body)
            .children(breakdown)
            .child(
                h_flex()
                    .gap_2()
                    .px_4()
                    .py_2()
                    .min_h(px(36.))
                    .border_t_1()
                    .border_color(line)
                    .text_caption()
                    .text_color(quiet)
                    .child(div().flex_1().min_w_0().child(detail))
                    .children(zoom_buttons),
            )
            .refine_style(&self.style)
    }
}
