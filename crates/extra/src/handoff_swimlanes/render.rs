use super::*;
use crate::common::focus_ring_shadow;

const GATE_LABEL_W: f32 = 160.;

impl Ui {
    fn reveal_focus(&self, focused: Option<(Target, f32, f32)>, width: f32) {
        // Leave manual scrolling alone until focus or its layout changes.
        let next = focused.map(|(target, left, w)| (target, left, w, width));
        if self.revealed.replace(next) == next {
            return;
        }
        if let Some((_, left, w)) = focused {
            let mut offset = self.scroll.offset();
            let margin = 4.; // Leave room for the two-pixel ring and rounding.
            let start = -f32::from(offset.x);
            let end = left + w + margin;
            let start = start.max(end - width).min(left - margin).max(0.);
            offset.x = px(-start);
            self.scroll.set_offset(offset);
        }
    }
}

impl RenderOnce for HandoffSwimlanes {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let placed = place(&self.lanes, &self.tasks);
        let count = placed.len();
        let lanes = self.lanes.len();
        let state = run_state(&self.tasks, &placed);

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui::default());
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();
        let width = area.get().size.width.to_f64() as f32;
        let width = if width > 0. { width } else { 900. };
        let narrow = width < NARROW;
        let names_w = if narrow {
            MARKS_W
        } else if width < 1000. {
            NAMES_W - 28.
        } else {
            NAMES_W
        };
        let cols = placed.iter().map(|p| p.col + 1).max().unwrap_or(0);
        // A column of markers alone (a start, an end, an approval) is narrow,
        // so the boxes get the room for their names.
        let mark_cols: Vec<bool> = (0..cols)
            .map(|c| {
                placed
                    .iter()
                    .filter(|p| p.col == c)
                    .all(|p| self.tasks[p.source].kind != TaskKind::Task)
            })
            .collect();
        let inset = names_w + PAD * 2.;
        let room = diagram_room(&mark_cols, width - inset);
        let (lefts, box_w) = fitted_columns(&mark_cols, room);
        // An approval carries its name under it; every lane is tall enough
        // for the tallest marker and its name to sit inside it.
        let stack_of = |task: &SwimTask| marker_stack(task.kind, !task.title.is_empty());
        let tallest = placed
            .iter()
            .map(|p| stack_of(&self.tasks[p.source]))
            .fold(0., f32::max);
        let lane_h = self.lane_height.max(tallest + 8.);
        let height = lane_h * lanes.max(1) as f32;

        let open = ui.read(cx).open.filter(|t| match t {
            Target::Lane(ix) => *ix < lanes,
            Target::Task(ix) => *ix < count,
        });
        let hovered = ui.read(cx).hovered.filter(|ix| *ix < count);
        let still = cx.reduce_motion();

        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let card_bg = theme.background;
        let amber = theme.yellow;
        let red = theme.red;
        let blue = theme.blue;
        let palette = [
            theme.blue,
            theme.magenta,
            theme.green,
            theme.cyan,
            theme.red,
        ];
        let mut agents = 0;
        let lane_colors: Vec<Hsla> = self
            .lanes
            .iter()
            .map(|l| match (l.color, l.kind) {
                (Some(c), _) => c,
                (None, LaneKind::Person) => ink,
                (None, LaneKind::Tool) => quiet,
                (None, LaneKind::Agent) => {
                    agents += 1;
                    palette[(agents - 1) % palette.len()]
                }
            })
            .collect();

        // Where each task's shape sits, in the diagram's own space.
        let x0 = names_w + PAD;
        let shape = |ix: usize| -> (f32, f32, f32, f32) {
            let p = &placed[ix];
            let task = &self.tasks[p.source];
            let lane_top = p.lane as f32 * lane_h;
            let cy = lane_top + lane_h / 2.;
            // A marker and its name are centred in the lane together.
            let marker_top = lane_top + (lane_h - stack_of(task)) / 2.;
            let left = x0 + lefts[p.col];
            // A marker sits in the middle of its narrow column.
            let mid = |size: f32| {
                if mark_cols[p.col] {
                    left + (MARK_COL - size) / 2.
                } else {
                    left
                }
            };
            match task.kind {
                TaskKind::Task => (left, cy - BOX_H / 2., box_w, BOX_H),
                TaskKind::Gate => (mid(DIAMOND), marker_top, DIAMOND, DIAMOND),
                TaskKind::Start | TaskKind::End => (mid(CIRCLE), marker_top, CIRCLE, CIRCLE),
            }
        };
        let shapes: Vec<(f32, f32, f32, f32)> = (0..count).map(shape).collect();
        let status = |ix: usize| self.tasks[placed[ix].source].status;

        // Each handover as a line from the right of one shape to the left of
        // the next, bending in the gap between them.
        let edges: Vec<(usize, usize, Vec<(f32, f32)>)> = (0..count)
            .flat_map(|to| {
                let shapes = &shapes;
                placed[to].from.iter().map(move |from| {
                    let a = shapes[*from];
                    let b = shapes[to];
                    // A marker's name sits under it, so lines leave its edge.
                    let start = (a.0 + a.2, a.1 + a.3 / 2.);
                    let end = (b.0 - 2., b.1 + b.3 / 2.);
                    let mid = (start.0 + end.0) / 2.;
                    let mid = if (b.0 - start.0) > 40. {
                        b.0 - 12.
                    } else {
                        mid
                    };
                    let points = if (start.1 - end.1).abs() < 0.5 {
                        vec![start, end]
                    } else {
                        round_corners(&[start, (mid, start.1), (mid, end.1), end], 8.)
                    };
                    (*from, to, points)
                })
            })
            .collect();

        let lit = |from: usize, to: usize| hovered.is_none_or(|h| h == from || h == to);
        let lines_layer = {
            let edges = edges.clone();
            let dims: Vec<bool> = edges.iter().map(|(f, t, _)| !lit(*f, *t)).collect();
            // A handoff that has happened is a firm line; one still to come
            // is a fainter dashed one.
            let settled: Vec<bool> = edges
                .iter()
                .map(|(f, _, _)| matches!(status(*f), TaskStatus::Done | TaskStatus::Failed))
                .collect();
            let shades: Vec<Hsla> = settled
                .iter()
                .map(|settled| ink.opacity(if *settled { 0.4 } else { 0.2 }))
                .collect();
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let (ox, oy) = (bounds.left().to_f64() as f32, bounds.top().to_f64() as f32);
                    for (n, (_, _, points)) in edges.iter().enumerate() {
                        let color = if dims[n] {
                            shades[n].opacity(0.08)
                        } else {
                            shades[n]
                        };
                        let moved: Vec<(f32, f32)> =
                            points.iter().map(|(x, y)| (x + ox, y + oy)).collect();
                        if settled[n] {
                            wire_stroke(&moved, 1.25, color, window);
                        } else {
                            dashed_wire(&moved, 1.25, (4., 3.), color, window);
                        }
                        if let Some(end) = moved.last() {
                            let mut head = PathBuilder::fill();
                            head.move_to(point(px(end.0 + 2.), px(end.1)));
                            head.line_to(point(px(end.0 - 4.), px(end.1 - 3.5)));
                            head.line_to(point(px(end.0 - 4.), px(end.1 + 3.5)));
                            head.close();
                            if let Ok(path) = head.build() {
                                window.paint_path(path, color);
                            }
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
        };

        // A box hands over through a small port on its right edge, drawn
        // over the box's border where its lines leave.
        let ports_layer = {
            let mut ports: Vec<((f32, f32), Hsla)> = Vec::new();
            for (from, to, points) in &edges {
                if self.tasks[placed[*from].source].kind != TaskKind::Task {
                    continue;
                }
                let Some(start) = points.first().copied() else {
                    continue;
                };
                let settled = matches!(status(*from), TaskStatus::Done | TaskStatus::Failed);
                let shade = ink.opacity(if settled { 0.4 } else { 0.25 });
                let color = if lit(*from, *to) {
                    shade
                } else {
                    shade.opacity(0.08)
                };
                if !ports.iter().any(|(at, _)| *at == start) {
                    ports.push((start, color));
                }
            }
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let (ox, oy) = (bounds.left().to_f64() as f32, bounds.top().to_f64() as f32);
                    for ((x, y), color) in &ports {
                        let centre = point(px(x + ox), px(y + oy));
                        window.paint_quad(
                            fill(Bounds::centered_at(centre, size(px(7.), px(7.))), card_bg)
                                .corner_radii(px(3.5))
                                .border_widths(px(1.25))
                                .border_color(*color),
                        );
                    }
                },
            )
            .absolute()
            .inset_0()
        };

        // A light runs along every handover happening now.
        let lights: Vec<AnyElement> = if still {
            Vec::new()
        } else {
            edges
                .iter()
                .enumerate()
                .filter(|(_, (from, to, _))| {
                    matches!(status(*to), TaskStatus::Active | TaskStatus::Waiting)
                        && !matches!(status(*from), TaskStatus::Queued)
                })
                .map(|(n, (_, to, points))| {
                    let to_task = &self.tasks[placed[*to].source];
                    let color = if to_task.kind == TaskKind::Gate {
                        amber
                    } else {
                        lane_colors[placed[*to].lane]
                    };
                    let points = points.clone();
                    div()
                        .absolute()
                        .inset_0()
                        .with_animation(
                            part(format!("light-{n}")),
                            Animation::new(Duration::from_millis(1_800)).repeat(),
                            move |this, t| {
                                let points = points.clone();
                                this.child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            let (ox, oy) = (
                                                bounds.left().to_f64() as f32,
                                                bounds.top().to_f64() as f32,
                                            );
                                            let moved: Vec<(f32, f32)> = points
                                                .iter()
                                                .map(|(x, y)| (x + ox, y + oy))
                                                .collect();
                                            let run = (t * 1.4).min(1.);
                                            if run < 1. {
                                                wire_light(&moved, run, color, window);
                                            }
                                        },
                                    )
                                    .absolute()
                                    .inset_0(),
                                )
                            },
                        )
                        .into_any_element()
                })
                .collect()
        };

        let lane_of = |ix: usize| &self.lanes[placed[ix].lane];
        let describe_task = |ix: usize| -> String {
            let task = &self.tasks[placed[ix].source];
            let lane = lane_of(ix);
            let what = match task.kind {
                TaskKind::Gate => "approval, ",
                TaskKind::Start => "start, ",
                TaskKind::End => "end, ",
                TaskKind::Task => "",
            };
            format!(
                "{}, {what}{}, {}",
                task.title,
                lane.name,
                task.status.words()
            )
        };
        let names = |list: Vec<usize>| -> String {
            let names: Vec<String> = list
                .into_iter()
                .map(|ix| {
                    format!(
                        "{} ({})",
                        self.tasks[placed[ix].source].title,
                        lane_of(ix).name
                    )
                })
                .collect();
            names.join(", ")
        };

        let select = {
            let handler = self.on_select.clone();
            let ids: Vec<SharedString> = placed
                .iter()
                .map(|p| self.tasks[p.source].id.clone())
                .collect();
            Rc::new(
                move |t: Option<Target>, window: &mut Window, cx: &mut App| {
                    if let Some(handler) = &handler {
                        match t {
                            Some(Target::Task(ix)) => handler(Some(&ids[ix]), window, cx),
                            Some(Target::Lane(_)) => {}
                            None => handler(None, window, cx),
                        }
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
                    cx.notify();
                    ui.open
                });
                select(now, window, cx);
            })
        };
        let hover = {
            let ui = ui.clone();
            Rc::new(move |ix: usize, inside: bool, cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    if inside {
                        ui.hovered = Some(ix);
                    } else if ui.hovered == Some(ix) {
                        ui.hovered = None;
                    }
                    cx.notify();
                });
            })
        };

        // Lane names, then the shapes column by column, top to bottom: the
        // order Tab takes.
        let mut focused = None;
        let mut focus_for =
            |target: Target, left: f32, w: f32, window: &mut Window, cx: &mut App| {
                let handle = window
                    .use_keyed_state(part(format!("focus-{target:?}")), cx, |_, cx| {
                        cx.focus_handle().tab_index(0).tab_stop(true)
                    })
                    .read(cx)
                    .clone();
                if handle.is_focused(window) {
                    focused = Some((target, left, w));
                }
                handle
            };
        let lane_rows: Vec<AnyElement> =
            self.lanes
                .iter()
                .enumerate()
                .map(|(ix, lane)| {
                    let toggle = toggle.clone();
                    let color = lane_colors[ix];
                    let busy = placed
                        .iter()
                        .any(|p| p.lane == ix && self.tasks[p.source].status == TaskStatus::Active);
                    // A person gets the full mark in ink.
                    let mark = if lane.kind == LaneKind::Person {
                        v_flex()
                            .flex_none()
                            .size(px(16.))
                            .items_center()
                            .justify_center()
                            .gap(px(1.5))
                            .children((0..3).map(|_| {
                                h_flex().gap(px(1.5)).children((0..3).map(|_| {
                                    div().size(px(3.)).rounded(corner::hair(cx)).bg(color)
                                }))
                            }))
                            .into_any_element()
                    } else {
                        pixel_mark(
                            part(format!("lane-mark-{ix}")),
                            &lane.name,
                            color,
                            busy,
                            still,
                            3.,
                        )
                    };
                    let empty = !placed.iter().any(|p| p.lane == ix);
                    let mut words = format!("{} lane", lane.name);
                    if let Some(role) = &lane.role {
                        words.push_str(&format!(", {role}"));
                    }
                    if empty {
                        words.push_str(", nothing to hand over yet");
                    }
                    h_flex()
                        .id(part(format!("lane-{ix}")))
                        .track_focus(&focus_for(Target::Lane(ix), 0., names_w, window, cx))
                        .debug_selector(|| format!("swim-lane-{ix}"))
                        .tab_index(0)
                        .absolute()
                        .left_0()
                        .top(px(ix as f32 * lane_h))
                        .w(px(names_w))
                        .h(px(lane_h))
                        .px_2()
                        .gap_2()
                        .rounded(corner::lg(cx))
                        .cursor_pointer()
                        .press_tint(cx)
                        .focus_visible(|this| this.border_2().border_color(blue))
                        .role(Role::Button)
                        .aria_label(words)
                        .aria_expanded(open == Some(Target::Lane(ix)))
                        .on_click(move |_, window, cx| toggle(Target::Lane(ix), window, cx))
                        .child(mark)
                        .when(!narrow, |this| {
                            this.child(
                                v_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_label()
                                            .text_color(ink)
                                            .child(lane.name.clone()),
                                    )
                                    .children(lane.role.clone().map(|role| {
                                        div()
                                            .truncate()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child(role)
                                    })),
                            )
                        })
                        .into_any_element()
                })
                .collect();

        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by_key(|ix| (placed[*ix].col, placed[*ix].lane));
        let task_els: Vec<AnyElement> = order
            .into_iter()
            .map(|ix| {
                let task = &self.tasks[placed[ix].source];
                let (left, top, w, h) = shapes[ix];
                let color = lane_colors[placed[ix].lane];
                let dim = hovered.is_some_and(|h| {
                    h != ix && !placed[ix].from.contains(&h) && !placed[h].from.contains(&ix)
                });
                let is_open = open == Some(Target::Task(ix));
                let toggle = toggle.clone();
                let hover = hover.clone();
                let tone = match task.status {
                    TaskStatus::Waiting => amber,
                    TaskStatus::Failed => red,
                    TaskStatus::Active => color,
                    _ => ink,
                };
                // Reveal the centered caption as well as the diamond and its ring.
                let focus_w = if task.kind == TaskKind::Gate {
                    w.max(GATE_LABEL_W)
                } else {
                    w
                };
                let focus_left = left + (w - focus_w) / 2.;
                let base = div()
                    .id(part(format!("task-{ix}")))
                    .track_focus(&focus_for(
                        Target::Task(ix),
                        focus_left,
                        focus_w,
                        window,
                        cx,
                    ))
                    .debug_selector(|| format!("swim-task-{ix}"))
                    .tab_index(0)
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .cursor_pointer()
                    .opacity(match (dim, task.status) {
                        (true, _) => 0.3,
                        (false, TaskStatus::Skipped) => 0.5,
                        _ => 1.,
                    })
                    .role(Role::Button)
                    .when(task.kind != TaskKind::Task, |this| {
                        let ring = focus_ring_shadow(false, cx);
                        this.focus_visible(move |style| {
                            style.bg(blue.opacity(0.1)).shadow(vec![ring])
                        })
                    })
                    .aria_label(describe_task(ix))
                    .aria_expanded(is_open)
                    .on_hover(move |inside, _, cx| hover(ix, *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::Task(ix), window, cx));
                match task.kind {
                    TaskKind::Task => {
                        let (fill, edge) = match task.status {
                            TaskStatus::Queued | TaskStatus::Skipped => {
                                (card_bg, ink.opacity(0.08))
                            }
                            TaskStatus::Active => (color.opacity(0.08), color.opacity(0.45)),
                            TaskStatus::Waiting => (amber.opacity(0.1), amber),
                            TaskStatus::Done => (ink.opacity(0.03), ink.opacity(0.1)),
                            TaskStatus::Failed => (red.opacity(0.08), red.opacity(0.45)),
                        };
                        let glyph = match task.status {
                            TaskStatus::Done => Some((CatalogIcon::CheckmarkFilled, quiet)),
                            TaskStatus::Failed => Some((CatalogIcon::ErrorFilled, red)),
                            TaskStatus::Waiting => Some((CatalogIcon::Hourglass, amber)),
                            _ => None,
                        };
                        let (hover_fill, held_fill) = isonomic_ui::component::press_fills(fill, cx);
                        let body = base
                            .w(px(w))
                            .h(px(h))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_2()
                            .overflow_hidden()
                            .rounded(corner::lg(cx))
                            .bg(fill)
                            .border_1()
                            .border_color(if is_open { blue } else { edge })
                            .hover(move |this| this.border_color(ink.opacity(0.4)).bg(hover_fill))
                            .active(move |this| this.bg(held_fill))
                            .focus_visible(|this| this.border_2().border_color(blue))
                            .children(glyph.filter(|_| w >= 112.).map(|(icon, c)| {
                                div()
                                    .flex_none()
                                    .text_color(c)
                                    .child(Icon::new(icon).size(px(12.)))
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .line_clamp(2)
                                    .text_caption()
                                    .line_height(px(15.))
                                    .font_medium()
                                    .line_through_when(task.status == TaskStatus::Skipped)
                                    .text_color(if task.status == TaskStatus::Queued {
                                        quiet
                                    } else {
                                        ink
                                    })
                                    .child(task.title.clone()),
                            );
                        match task.status {
                            TaskStatus::Active if !still => {
                                // A band of the agent's colour sweeps across.
                                body.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .w(px(w * 0.5))
                                        .with_animation(
                                            part(format!("shimmer-{ix}")),
                                            Animation::new(Duration::from_millis(1_600)).repeat(),
                                            move |this, t| {
                                                this.left(px(-w * 0.5 + t * w * 1.5)).bg(
                                                    linear_gradient(
                                                        90.,
                                                        linear_color_stop(color.opacity(0.), 0.),
                                                        linear_color_stop(color.opacity(0.18), 1.),
                                                    ),
                                                )
                                            },
                                        ),
                                )
                                .into_any_element()
                            }
                            _ => body.into_any_element(),
                        }
                    }
                    TaskKind::Gate => {
                        let waiting = task.status == TaskStatus::Waiting;
                        let fill = match task.status {
                            TaskStatus::Waiting => amber.opacity(0.18),
                            TaskStatus::Done => ink.opacity(0.06),
                            TaskStatus::Failed => red.opacity(0.12),
                            _ => card_bg,
                        };
                        let edge = if is_open { blue } else { tone.opacity(0.8) };
                        let diamond = canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let c = bounds.center();
                                let r = px(DIAMOND / 2. - 1.);
                                let pts = [
                                    point(c.x, c.y - r),
                                    point(c.x + r, c.y),
                                    point(c.x, c.y + r),
                                    point(c.x - r, c.y),
                                ];
                                let mut body = PathBuilder::fill();
                                body.add_polygon(&pts, true);
                                if let Ok(path) = body.build() {
                                    window.paint_path(path, card_bg);
                                }
                                let mut wash = PathBuilder::fill();
                                wash.add_polygon(&pts, true);
                                if let Ok(path) = wash.build() {
                                    window.paint_path(path, fill);
                                }
                                let mut line = PathBuilder::stroke(px(1.5));
                                line.move_to(pts[0]);
                                for p in &pts[1..] {
                                    line.line_to(*p);
                                }
                                line.close();
                                if let Ok(path) = line.build() {
                                    window.paint_path(path, edge);
                                }
                            },
                        )
                        .absolute()
                        .inset_0();
                        let shape = div()
                            .relative()
                            .size(px(DIAMOND))
                            .flex_none()
                            .child(diamond);
                        let shape = if waiting && !still {
                            shape
                                .child(
                                    div()
                                        .absolute()
                                        .inset(px(5.))
                                        .rounded(corner::xs(cx))
                                        .with_animation(
                                            part(format!("breathe-{ix}")),
                                            Animation::new(Duration::from_millis(2_400)).repeat(),
                                            move |this, t| {
                                                let swell =
                                                    0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                                                this.bg(amber.opacity(0.35 * swell))
                                            },
                                        ),
                                )
                                .into_any_element()
                        } else {
                            shape.into_any_element()
                        };
                        // The approval's name hangs under the diamond, as
                        // wide as it needs, inside the lane.
                        base.h(px(h))
                            .w(px(w))
                            .rounded(corner::md(cx))
                            .press_tint(cx)
                            .child(shape)
                            .child(
                                div()
                                    .absolute()
                                    .top(px(h + LABEL_GAP))
                                    .left(px((w - GATE_LABEL_W) / 2.))
                                    .w(px(GATE_LABEL_W))
                                    .flex()
                                    .justify_center()
                                    .child(
                                        div()
                                            .debug_selector(|| format!("swim-caption-{ix}"))
                                            .px_1p5()
                                            .rounded(corner::md(cx))
                                            .border_1()
                                            .border_color(ink.opacity(0.1))
                                            .bg(card_bg)
                                            .whitespace_nowrap()
                                            .text_caption()
                                            .text_color(crate::common::readable(
                                                if waiting { amber } else { quiet },
                                                card_bg,
                                                cx,
                                            ))
                                            .child(task.title.clone()),
                                    ),
                            )
                            .into_any_element()
                    }
                    TaskKind::Start | TaskKind::End => {
                        let reached = matches!(task.status, TaskStatus::Done)
                            || (task.kind == TaskKind::Start && state != RunState::NotStarted)
                            || (task.kind == TaskKind::End && state == RunState::Done);
                        // A start or an end is a ring; its name is spoken.
                        // The ring fills its spot, so the tint goes on the
                        // ring's own fill.
                        let fill = if reached && task.kind == TaskKind::End {
                            ink
                        } else {
                            card_bg
                        };
                        let (lit, held) = isonomic_ui::component::press_fills(fill, cx);
                        let press = press_state(part(format!("ring-held-{ix}")), window, cx);
                        let fill = if *press.read(cx) { held } else { fill };
                        base.h(px(h))
                            .w(px(w))
                            .rounded_full_style(cx)
                            .group("swim-ring")
                            .track_press(press)
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(CIRCLE))
                                    .rounded_full_style(cx)
                                    .bg(fill)
                                    .group_hover("swim-ring", move |this| {
                                        this.bg(if fill == held { held } else { lit })
                                    })
                                    .border(px(if task.kind == TaskKind::End { 3. } else { 1.5 }))
                                    .border_color(if is_open {
                                        blue
                                    } else if reached {
                                        ink.opacity(0.8)
                                    } else {
                                        ink.opacity(0.3)
                                    }),
                            )
                            .into_any_element()
                    }
                }
            })
            .collect();

        let stripes: Vec<AnyElement> = (0..lanes)
            .map(|ix| {
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(ix as f32 * lane_h))
                    .h(px(lane_h))
                    .when(ix > 0, |this| {
                        this.border_t_1().border_color(ink.opacity(0.06))
                    })
                    .into_any_element()
            })
            .collect();
        let empties: Vec<AnyElement> = (0..lanes)
            .filter(|ix| !placed.iter().any(|p| p.lane == *ix))
            .map(|ix| {
                div()
                    .absolute()
                    .left(px(x0))
                    .top(px(ix as f32 * lane_h))
                    .h(px(lane_h))
                    .flex()
                    .items_center()
                    .text_caption()
                    .text_color(quiet)
                    .child("Nothing to hand over yet")
                    .into_any_element()
            })
            .collect();

        ui.read(cx).reveal_focus(focused, width);
        let scroll = ui.read(cx).scroll.clone();
        let measure = canvas(
            |bounds, _, _| bounds,
            move |_, bounds, window, _| {
                if area.replace(bounds).size.width != bounds.size.width {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .inset_0();

        let diagram = {
            let ui = ui.clone();
            let select = select.clone();
            div()
                .id(part("lanes".into()))
                .test_support()
                .role(Role::Group)
                .aria_label(format!(
                    "{}, {}",
                    self.title.clone().unwrap_or("Handoffs".into()),
                    state.words()
                ))
                .relative()
                .w_full()
                .min_w(px(room + inset))
                .h(px(height))
                .overflow_hidden()
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" && ui.read(cx).open.is_some() {
                        ui.update(cx, |ui, cx| {
                            ui.open = None;
                            cx.notify();
                        });
                        select(None, window, cx);
                        cx.stop_propagation();
                    }
                })
                .children(stripes)
                .when(lanes == 0, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_caption()
                            .text_color(quiet)
                            .child("Nothing to hand over yet"),
                    )
                })
                .child(lines_layer)
                .children(lights)
                .children(lane_rows)
                .children(empties)
                .children(task_els)
                .child(ports_layer)
        };

        let close = {
            move |cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    ui.open = None;
                    cx.notify();
                })
            }
        };
        let details = open.map(|t| {
            let body = v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04));
            match t {
                Target::Lane(ix) => {
                    let lane = &self.lanes[ix];
                    let kind = match lane.kind {
                        LaneKind::Person => "Person",
                        LaneKind::Agent => "Agent",
                        LaneKind::Tool => "Tool",
                    };
                    let own: Vec<String> = placed
                        .iter()
                        .filter(|p| p.lane == ix)
                        .map(|p| {
                            let task = &self.tasks[p.source];
                            format!("{} ({})", task.title, task.status.words().to_lowercase())
                        })
                        .collect();
                    body.child(div().text_label().text_color(ink).child(lane.name.clone()))
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(match &lane.role {
                                    Some(role) => format!("{kind} · {role}"),
                                    None => kind.to_string(),
                                }),
                        )
                        .when_some(lane.description.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(if own.is_empty() {
                                    "Nothing to hand over yet".to_string()
                                } else {
                                    own.join(" · ")
                                }),
                        )
                }
                Target::Task(ix) => {
                    let task = &self.tasks[placed[ix].source];
                    let from: Vec<usize> = placed[ix].from.clone();
                    let to: Vec<usize> = (0..count)
                        .filter(|j| placed[*j].from.contains(&ix))
                        .collect();
                    let mut facts = vec![
                        lane_of(ix).name.to_string(),
                        task.status.words().to_string(),
                    ];
                    if let Some(d) = &task.duration {
                        facts.push(d.to_string());
                    }
                    let waiting_gate =
                        task.kind == TaskKind::Gate && task.status == TaskStatus::Waiting;
                    let approve = self
                        .on_approve
                        .clone()
                        .filter(|_| waiting_gate)
                        .map(|handler| {
                            let id = task.id.clone();
                            let close = close.clone();
                            Button::new(part("approve".into()))
                                .primary()
                                .small()
                                .label("Approve")
                                .on_click(move |_, window, cx| {
                                    handler(&id, window, cx);
                                    close(cx);
                                })
                        });
                    let reject = self
                        .on_reject
                        .clone()
                        .filter(|_| waiting_gate)
                        .map(|handler| {
                            let id = task.id.clone();
                            let close = close.clone();
                            Button::new(part("reject".into()))
                                .ghost()
                                .small()
                                .label("Reject")
                                .on_click(move |_, window, cx| {
                                    handler(&id, window, cx);
                                    close(cx);
                                })
                        });
                    let actions = approve.is_some() || reject.is_some();
                    body.child(div().text_label().text_color(ink).child(task.title.clone()))
                        .child(
                            div()
                                .text_caption()
                                .text_color(match task.status {
                                    TaskStatus::Waiting => {
                                        crate::common::readable(amber, card_bg, cx)
                                    }
                                    TaskStatus::Failed => red,
                                    _ => quiet,
                                })
                                .child(facts.join(" · ")),
                        )
                        .when_some(task.detail.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                        .when(!from.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(format!("From {}", names(from))),
                            )
                        })
                        .when(!to.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(format!("Hands over to {}", names(to))),
                            )
                        })
                        .when(actions, |this| {
                            this.child(h_flex().gap_2().pt_1().children(approve).children(reject))
                        })
                }
            }
        });

        let tone = match state {
            RunState::Waiting => amber,
            RunState::Failed => red,
            RunState::Running => blue,
            _ => quiet,
        };
        let state_fill = card_bg.blend(tone.opacity(0.1));
        let label_ink = match state {
            RunState::Done | RunState::NotStarted => {
                state_fill.blend(isonomic_ui::component::look::ink::muted(cx))
            }
            _ => tone,
        };
        // The state reads as a soft pill in its tone.
        let aside = h_flex()
            .id(part("state".into()))
            .gap_1p5()
            .px_2()
            .py_0p5()
            .rounded(corner::md(cx))
            .bg(tone.opacity(0.1))
            .role(Role::Status)
            .aria_label(state.words())
            .text_caption()
            .text_color(crate::common::readable(label_ink, state_fill, cx))
            .child(div().size(px(6.)).rounded_full_style(cx).bg(tone))
            .child(state.words());
        let head = div().text_body().text_color(quiet).child(format!(
            "{} {}, {} {}",
            lanes,
            if lanes == 1 { "lane" } else { "lanes" },
            count,
            if count == 1 { "step" } else { "steps" }
        ));

        // One flat card: the title line with the totals and the state, a
        // rule, then the lanes.
        panel(cx)
            .id(self.id.clone())
            .w_full()
            .v_flex()
            .child(
                h_flex()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(ink.opacity(0.06))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_label()
                            .font_medium()
                            .child(self.title.clone().unwrap_or("Handoffs".into())),
                    )
                    .child(head)
                    .child(aside),
            )
            .child(
                v_flex()
                    .px_4()
                    .pt_2()
                    .pb_4()
                    .gap_3()
                    .child(
                        div()
                            .id(part("scroll".into()))
                            .debug_selector(|| "swim-scroll".into())
                            .track_scroll(&scroll)
                            .relative()
                            .w_full()
                            .min_w_0()
                            .overflow_x_scroll()
                            .child(measure)
                            .child(diagram),
                    )
                    .children(details),
            )
            .refine_style(&self.style)
    }
}
