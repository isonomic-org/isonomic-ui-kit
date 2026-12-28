use super::*;

impl<T, B, V> Plot for BarChart<T, B, V>
where
    B: Eq + Hash + Into<SharedString> + 'static,
    V: PlotValue,
{
    fn prepaint(
        &mut self,
        _bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut App,
    ) -> Vec<AnyElement> {
        self.horizontal_gaps = if self.alignment.is_horizontal() {
            self.measure_horizontal_gaps(window)
        } else {
            (0., 0.)
        };
        if self.value_axis && !self.alignment.is_horizontal() {
            self.value_label_gap = value_axis_gap(self.value_tick_labels(), window);
        }
        vec![]
    }

    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let (Some(band_fn), Some(value_fn)) = (self.band.as_ref(), self.value.as_ref()) else {
            return;
        };

        let total_width = bounds.size.width.as_f32();
        let total_height = bounds.size.height.as_f32();
        let alignment = self.alignment;
        let is_horizontal = alignment.is_horizontal();

        // Band scale spans the full extent perpendicular to the value axis. Shared with the
        // tooltip via `band_scale()` so the bars and the hover crosshair stay aligned.
        let Some(band_scale) = self.band_scale(bounds) else {
            return;
        };
        let band_width = band_scale.band_width();

        let Some((value_scale, baseline, far)) = self.value_scale(bounds) else {
            return;
        };

        // Where zero sits along the value axis. Bars grow from here rather than from
        // the geometric baseline, so negative values extend to the opposite side. With
        // no negative data zero is the domain minimum and this is the baseline.
        let zero_pixel = value_scale.tick(&V::zero()).unwrap_or(baseline);
        let band_offset = self.band_offset();

        // Grid lines and the zero line span their bounds edge to edge, so they are
        // painted into bounds inset by the value-axis gap. Without this they run
        // straight through the value-axis labels.
        let value_axis_gap = self.value_axis_gap();
        let plot_bounds = if is_horizontal {
            Bounds {
                origin: bounds.origin,
                size: Size::new(bounds.size.width, bounds.size.height - px(value_axis_gap)),
            }
        } else {
            Bounds {
                origin: bounds.origin + point(px(value_axis_gap), px(0.)),
                size: Size::new(bounds.size.width - px(value_axis_gap), bounds.size.height),
            }
        };

        // Draw band axis (with categorical labels).
        let mut axis = PlotAxis::new().stroke(cx.theme().border);
        if self.label_axis {
            match alignment {
                BarAlignment::Bottom | BarAlignment::Top => {
                    axis = axis.x(zero_pixel);

                    // Labels are placed one at a time rather than through
                    // `x_label`, because a chart with negative values needs them
                    // on either side of the zero line: each label goes on the side
                    // its own bar leaves empty.
                    let labeled =
                        labeled_items(self.band_slots(), self.band_tick_count, self.tick_margin);
                    let labels = self
                        .data
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| labeled[*i])
                        .filter_map(|(_, d)| {
                            let band_x = band_scale.tick(&band_fn(d))?;
                            let value = value_fn(d).to_f32().unwrap_or(0.);
                            let label_y = if label_below_zero_line(value, alignment) {
                                zero_pixel + TEXT_GAP
                            } else {
                                zero_pixel - TEXT_GAP - TEXT_SIZE
                            };

                            Some(
                                Text::new(
                                    band_fn(d).into(),
                                    point(px(band_x + band_offset + band_width / 2.), px(label_y)),
                                    cx.theme().muted_foreground,
                                )
                                .align(TextAlign::Center),
                            )
                        })
                        .collect();
                    PlotLabel::new(labels).paint(&bounds, window, cx);
                }
                BarAlignment::Left | BarAlignment::Right => {
                    let labels = build_band_labels(
                        &self.data,
                        band_fn.as_ref(),
                        &band_scale,
                        band_width,
                        &labeled_items(self.band_slots(), self.band_tick_count, self.tick_margin),
                        cx.theme().muted_foreground,
                    );
                    let (side, align) = if matches!(alignment, BarAlignment::Left) {
                        (AxisLabelSide::Start, TextAlign::Right)
                    } else {
                        (AxisLabelSide::End, TextAlign::Left)
                    };
                    axis = axis
                        .y(zero_pixel)
                        .y_label_side(side)
                        .y_label(labels.into_iter().map(|t| t.align(align)));
                }
            }
        }
        axis.paint(&plot_bounds, window, cx);

        let value_ticks = value_tick_positions(far, baseline, self.value_tick_count);
        let steps = value_ticks.len() - 1;

        // Draw grid, excluding the line at the baseline.
        if self.grid {
            let grid = Grid::new().stroke(cx.theme().chart_grid);
            let grid = if self.grid_dashed {
                grid.dash_array(&[px(4.), px(2.)])
            } else {
                grid
            };
            let lines = value_ticks[..steps].to_vec();
            let grid = if is_horizontal {
                grid.x(lines)
            } else {
                grid.y(lines)
            };
            grid.paint(&plot_bounds, window);
        }

        // Labels inside the plot are painted after the bars, so no bar covers them.
        let mut inside_labels = None;
        if self.value_axis {
            // Ticks run from `far` (the domain maximum) to `baseline` (the minimum),
            // so the labels walk the domain in the same direction.
            let color = cx.theme().muted_foreground;
            let texts = self
                .value_tick_labels()
                .into_iter()
                .zip(value_ticks.iter().copied());

            match self.value_axis_label_placement {
                // The labels go in the gap `band_scale` kept clear for them,
                // right-aligned against the plot area for vertical bars and centred
                // under it otherwise.
                AxisLabelPlacement::Outside => {
                    let labels = texts.map(|(text, tick)| AxisText::new(text, px(tick), color));
                    let value_axis = if is_horizontal {
                        PlotAxis::new()
                            .x_axis(false)
                            .x(px(total_height - VALUE_AXIS_GAP))
                            .x_label(labels.map(|t| t.align(TextAlign::Center)))
                    } else {
                        PlotAxis::new()
                            .y_axis(false)
                            .y(px(value_axis_gap - TEXT_GAP * 2.))
                            .y_label(labels.map(|t| t.align(TextAlign::Right)))
                    };
                    value_axis.paint(&bounds, window, cx);
                }
                // Over the plot beside each grid line: above it for vertical bars
                // but for the topmost, which would leave the plot, and along the
                // bottom edge for horizontal ones.
                AxisLabelPlacement::Inside => {
                    let labels = texts
                        .map(|(text, tick)| {
                            if is_horizontal {
                                Text::new(text, point(tick, total_height - TEXT_HEIGHT), color)
                                    .align(TextAlign::Center)
                            } else {
                                let top = if tick < TEXT_HEIGHT {
                                    tick + TEXT_GAP
                                } else {
                                    tick - TEXT_HEIGHT
                                };
                                Text::new(text, point(TEXT_GAP, top), color)
                            }
                        })
                        .collect();
                    inside_labels = Some(PlotLabel::new(labels));
                }
            }
        }

        // Draw bars.
        let band_fn_cloned = band_fn.clone();
        let value_fn_cloned = value_fn.clone();
        let default_fill: Background = cx.theme().chart_2.into();
        let fill = self.fill.clone();
        let fill_gradient = self.fill_gradient.clone();
        let label_color = cx.theme().foreground;
        let label_color_fn = self.label_color.clone();
        let min_length = self.min_length;

        // Chart bounds in pixel space, with origin (0, 0) and size equal to
        // the full chart extent. Passed to user `fill` closures so they can
        // position chart-wide backgrounds (gradients, patterns, etc.).
        let chart_bounds: Bounds<f32> = Bounds {
            origin: Point::new(0., 0.),
            size: Size::new(total_width, total_height),
        };

        // Chart data range in f32 — passed to `fill_gradient` callers and used
        // by the `chart_to_bar` remap helper.
        let chart_range = self.gradient_range();

        // The hovered bar keeps its color while the others fade behind it. The
        // highlight band springs between bars, so each bar's emphasis follows the
        // band's distance from it and the focus hands over as the band slides.
        let hover = self.hover;
        let step = band_scale.step().max(f32::EPSILON);
        let emphasis = move |frame: Bounds<f32>| -> f32 {
            let Some(hover) = hover else {
                return 1.;
            };
            let center = if is_horizontal {
                frame.origin.y + frame.size.height / 2.
            } else {
                frame.origin.x + frame.size.width / 2.
            };
            let distance = ((center - hover.center).abs() / step).min(1.);
            1. - HOVER_DIM * hover.focus * distance
        };

        // Every bar grows out of the zero line together as the chart appears,
        // the way Chart.js draws bars in.
        let appear = self.appear.get().progress();

        let mut bar = Bar::new()
            .data(&self.data)
            .alignment(alignment)
            .band_width(band_width)
            .cross(move |d| band_scale.tick(&band_fn_cloned(d)).map(|t| t + band_offset))
            .base(move |_| zero_pixel)
            .value(move |d| {
                let end = bar_end(
                    &value_scale,
                    value_fn_cloned(d),
                    zero_pixel,
                    alignment,
                    min_length,
                )?;
                Some(zero_pixel + (end - zero_pixel) * appear)
            })
            .corner_radii(self.corner_radii);

        bar = match (fill, fill_gradient) {
            (_, Some(fg)) => {
                let value_fn_for_grad = value_fn.clone();
                bar.fill(move |d, frame, alignment| {
                    let v = value_fn_for_grad(d).to_f32().unwrap_or(0.);
                    let [s0, s1] = bar_gradient(fg.as_ref(), d, v, chart_range.clone());
                    let bg: Background = linear_gradient(alignment.gradient_angle(), s0, s1);
                    bg.opacity(emphasis(frame))
                })
            }
            (Some(f), _) => bar.fill(move |d, frame, alignment| {
                f(d, frame, chart_bounds, alignment).opacity(emphasis(frame))
            }),
            _ => bar.fill(move |_, frame, _| default_fill.opacity(emphasis(frame))),
        };

        if let Some(label) = self.label.as_ref() {
            let label = label.clone();
            let text_align = match alignment {
                BarAlignment::Bottom | BarAlignment::Top => TextAlign::Center,
                BarAlignment::Left => TextAlign::Left,
                BarAlignment::Right => TextAlign::Right,
            };
            bar = bar.label(move |d, p| {
                // A value label rides the end of its bar and fades in with it.
                let color = label_color_fn
                    .as_ref()
                    .map_or(label_color, |f| f(d))
                    .opacity(appear);
                vec![Text::new(label(d), p, color).align(text_align)]
            });
        }

        bar.paint(&bounds, window, cx);
        if let Some(labels) = inside_labels {
            labels.paint(&bounds, window, cx);
        }
    }

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn interactive(&self) -> bool {
        self.interactive
    }

    fn appear(&mut self, appear: PlotAppear, _window: &mut Window, _cx: &mut App) {
        self.appear.update(appear);
    }

    fn appear_generation(&self) -> Option<u64> {
        self.appear.generation()
    }

    fn tooltip_state(
        &self,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
        _cx: &App,
    ) -> Option<TooltipState> {
        let band_fn = self.band.as_ref()?;
        self.value.as_ref()?;

        // Skip the tooltip when the cursor is over the axis labels, not a bar.
        if !self.is_over_bars(position, bounds) {
            return None;
        }

        // Only the band scale is needed to hit-test which bar is hovered; the label
        // gaps were measured in `prepaint`, so no `window` is required here.
        let is_horizontal = self.alignment.is_horizontal();
        let band_scale = self.band_scale(bounds)?;
        let band_width = band_scale.band_width();

        let band_offset = self.band_offset();
        let cursor_band = if is_horizontal {
            position.y
        } else {
            position.x
        };
        let index = band_scale.nearest_index(cursor_band.as_f32() - band_offset);
        let d = self.data.get(index)?;
        let center = band_scale.tick(&band_fn(d))? + band_offset + band_width / 2.;

        // Vertical bars: vertical crosshair at the bar's x. Horizontal bars: horizontal
        // crosshair at the bar's y. The box tracks the cursor either way.
        let cross_line = if is_horizontal {
            point(position.x, px(center))
        } else {
            point(px(center), position.y)
        };

        Some(TooltipState::new(index, cross_line, vec![]))
    }

    fn hover(&mut self, hover: Option<&PlotHover>, window: &mut Window, cx: &mut App) {
        self.hover = hover.map(|hover| {
            // The band slides to the hovered bar; on the first hovered frame it
            // adopts the bar instead of travelling from where the last hover ended.
            let target = if self.alignment.is_horizontal() {
                hover.state().cross_line.y
            } else {
                hover.state().cross_line.x
            };
            let center = hover.glide(("bar-chart", "band"), target, window, cx);
            BarHover {
                center: center.as_f32(),
                focus: hover.progress(),
            }
        });
    }

    fn tooltip(
        &self,
        state: &TooltipState,
        cursor: Point<Pixels>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let (band_fn, value_fn) = (self.band.as_ref()?, self.value.as_ref()?);
        let d = self.data.get(state.index)?;
        let name = self.name.clone().unwrap_or_default();

        // Highlight the hovered bar with a translucent band the width of the bar, instead
        // of a hairline. Confined to the plot area so it doesn't cover the axis labels,
        // and centered where the band has glided to, which the other bars also fade by.
        let band_scale = self.band_scale(bounds)?;
        let band_width = band_scale.band_width();
        let center = self.hover.map_or(state.cross_line, |hover| {
            if self.alignment.is_horizontal() {
                point(state.cross_line.x, px(hover.center))
            } else {
                point(px(hover.center), state.cross_line.y)
            }
        });
        let (start, length) = self.value_extent(bounds);
        let cross_line = if self.alignment.is_horizontal() {
            CrossLine::new(center)
                .horizontal()
                .h_span(start, length)
                .band(px(band_width))
        } else {
            CrossLine::new(center)
                .span(start, length)
                .band(px(band_width))
        };

        let frame = self.bar_frame(d, &band_scale, bounds).unwrap_or_default();
        let swatch = self.bar_color(d, frame, bounds, cx);

        // Follow the cursor; `hover` already glides the band.
        let tooltip = Tooltip::new(cursor, bounds.size)
            .glide(false)
            .gap(px(8.))
            .cross_line(cross_line);

        let tooltip = self.tooltip_content.apply(
            tooltip,
            d,
            || Some(band_fn(d).into()),
            || Some([(swatch, name, value_fn(d).to_f64()?)]),
            window,
            cx,
        )?;

        Some(tooltip.into_any_element())
    }
}
