use super::*;

pub(super) fn station_label() -> isonomic_ui::Div {
    div()
        .h(px(LABEL_H))
        .text_body()
        .line_height(px(LABEL_H))
        .text_center()
        .truncate()
}

impl RenderOnce for AgentMetroMap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let (stations, routes) = clean(&self.stations, &self.lines);
        let count = stations.len();

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui::default());
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        // Every station is a Tab stop of its own.
        let stops: Vec<FocusHandle> = (0..count)
            .map(|ix| {
                window
                    .use_keyed_state(part(format!("stop-{ix}")), cx, |_, cx| {
                        cx.focus_handle().tab_stop(true)
                    })
                    .read(cx)
                    .clone()
            })
            .collect();
        let keyboard = window.last_input_was_keyboard();
        // A train that moved on glides to its new stop.
        for route in &routes {
            let id = self.lines[route.source].id.clone();
            let before = ui.read(cx).trains.get(&id).cloned();
            match before {
                Some((last, _)) if last == route.at => {}
                Some((last, glide)) => {
                    let n = glide.map_or(1, |(_, _, n)| n + 1);
                    let next = match (last, route.at) {
                        (Some(from), Some(to)) => Some((from, to, n)),
                        _ => glide,
                    };
                    ui.update(cx, |ui, _| {
                        ui.trains.insert(id, (route.at, next));
                    });
                }
                None => ui.update(cx, |ui, _| {
                    ui.trains.insert(id, (route.at, None));
                }),
            }
        }

        let viewport = &ui.read(cx).viewport;
        let minimum = minimum_width(&stations);
        let width = viewport.width().max(minimum);
        let geometry = Rc::new(lay_out(&stations, &routes, width));
        let measure = viewport.measure();
        let scroll = viewport.scroll.clone();

        let valid = |t: Target| match t {
            Target::Station(ix) => ix < count,
            Target::Line(ix) => ix < routes.len(),
        };
        let hovered = ui.read(cx).hovered.filter(|t| valid(*t));
        let focused = stops.iter().position(|stop| stop.is_focused(window));
        let open = ui.read(cx).open.filter(|t| valid(*t));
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
            theme.yellow,
            theme.cyan,
            theme.red,
        ];
        let colors: Vec<Hsla> = routes
            .iter()
            .enumerate()
            .map(|(r, route)| {
                self.lines[route.source]
                    .color
                    .unwrap_or(palette[r % palette.len()])
            })
            .collect();

        // Which lines run through each station, and which trains are at it.
        let through: Vec<Vec<usize>> = (0..count)
            .map(|ix| {
                (0..routes.len())
                    .filter(|r| routes[*r].stops.contains(&ix))
                    .collect()
            })
            .collect();
        let trains_at: Vec<Vec<usize>> = (0..count)
            .map(|ix| {
                (0..routes.len())
                    .filter(|r| {
                        let route = &routes[*r];
                        self.lines[route.source].status == LineStatus::Running
                            && route.at.map(|a| route.stops[a]) == Some(ix)
                    })
                    .collect()
            })
            .collect();
        let passed = |ix: usize| {
            routes.iter().any(|route| match route.at {
                Some(a) => route.stops[..=a].contains(&ix),
                None => false,
            })
        };

        let lit_routes: Option<Vec<bool>> = hovered.map(|t| match t {
            Target::Station(ix) => (0..routes.len())
                .map(|r| through[ix].contains(&r))
                .collect(),
            Target::Line(n) => (0..routes.len()).map(|r| r == n).collect(),
        });
        let lit_stations: Option<Vec<bool>> = hovered.map(|t| match t {
            Target::Station(ix) => (0..count).map(|j| j == ix).collect(),
            Target::Line(n) => (0..count).map(|j| routes[n].stops.contains(&j)).collect(),
        });

        let describe_station = |ix: usize| -> String {
            let s = &stations[ix];
            let mut words = s.label.to_string();
            let names: Vec<String> = through[ix]
                .iter()
                .map(|r| self.lines[routes[*r].source].name.to_string())
                .collect();
            if names.len() > 1 {
                words.push_str(&format!(", interchange, {} lines", join_and(&names)));
            } else if let Some(name) = names.first() {
                words.push_str(&format!(", {name} line"));
            }
            match s.status {
                Some(StationStatus::Waiting) => words.push_str(", waiting for approval"),
                Some(StationStatus::Failed) => words.push_str(", failed"),
                None => {}
            }
            match trains_at[ix].len() {
                0 if passed(ix) => words.push_str(", done"),
                0 => {}
                1 => words.push_str(", a train is here"),
                n => words.push_str(&format!(", {n} trains are here")),
            }
            words
        };
        let describe_line = |r: usize| -> String {
            let route = &routes[r];
            let line = &self.lines[route.source];
            let mut words = format!("{} line", line.name);
            if let Some(model) = &line.model {
                words.push_str(&format!(", {model}"));
            }
            let total = route.stops.len();
            match (line.status, route.at) {
                (LineStatus::Idle, _) | (_, None) => words.push_str(", not started"),
                (LineStatus::Done, _) => words.push_str(&format!(", arrived, {total} stations")),
                (LineStatus::Running, Some(a)) => words.push_str(&format!(
                    ", at {}, {} of {total} stations",
                    stations[route.stops[a]].label,
                    a + 1
                )),
            }
            words
        };

        let select = {
            let handler = self.on_select.clone();
            let ids: Vec<SharedString> = stations.iter().map(|s| s.id.clone()).collect();
            let line_ids: Vec<SharedString> = routes
                .iter()
                .map(|r| self.lines[r.source].id.clone())
                .collect();
            Rc::new(
                move |t: Option<Target>, window: &mut Window, cx: &mut App| {
                    if let Some(handler) = &handler {
                        let selection = t.map(|t| match t {
                            Target::Station(ix) => MetroSelection::Station(ids[ix].clone()),
                            Target::Line(n) => MetroSelection::Line(line_ids[n].clone()),
                        });
                        handler(selection.as_ref(), window, cx);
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
                    if let Target::Station(ix) = t {
                        ui.focused = Some(ix);
                    }
                    cx.notify();
                    ui.open
                });
                select(now, window, cx);
            })
        };
        let hover = {
            let ui = ui.clone();
            Rc::new(move |t: Target, inside: bool, cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    if inside {
                        ui.hovered = Some(t);
                    } else if ui.hovered == Some(t) {
                        ui.hovered = None;
                    }
                    cx.notify();
                });
            })
        };

        // The lines: full colour behind each train, see-through ahead. On
        // first view they fade in one after another.
        let lines_layer = {
            let geometry = geometry.clone();
            let colors = colors.clone();
            let lit = lit_routes.clone();
            let ahead: Vec<Option<usize>> = routes
                .iter()
                .map(|route| match self.lines[route.source].status {
                    LineStatus::Done => None,
                    LineStatus::Idle => Some(0),
                    LineStatus::Running => Some(route.at.unwrap_or(0)),
                })
                .collect();
            let lines = routes.len().max(1) as f32;
            let draw = Rc::new(
                move |bounds: Bounds<Pixels>, intro: f32, window: &mut Window| {
                    let (ox, oy) = (bounds.left().to_f64() as f32, bounds.top().to_f64() as f32);
                    for leg in &geometry.legs {
                        let r = leg.route;
                        let fade = ((intro * (lines + 1.) - r as f32) / 1.5).clamp(0., 1.);
                        if fade <= 0. {
                            continue;
                        }
                        let dim = lit.as_ref().is_some_and(|l| !l[r]);
                        let behind = ahead[r].is_none_or(|a| leg.leg < a);
                        let strength = match (behind, dim) {
                            // Lines stay pale and thin so the stations and
                            // their names carry the map.
                            (true, false) => 0.5,
                            (false, false) => 0.22,
                            (true, true) => 0.12,
                            (false, true) => 0.06,
                        };
                        let points: Vec<(f32, f32)> = round_corners(&leg.points, 14.)
                            .into_iter()
                            .map(|(x, y)| (x + ox, y + oy))
                            .collect();
                        wire_stroke(&points, LINE_W, colors[r].opacity(strength * fade), window);
                    }
                },
            );
            if still {
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| draw(bounds, 1., window),
                )
                .absolute()
                .inset_0()
                .into_any_element()
            } else {
                div()
                    .absolute()
                    .inset_0()
                    .with_animation(
                        part("intro-lines".into()),
                        Animation::new(Duration::from_millis(250 + 60 * routes.len() as u64)),
                        move |this, t| {
                            let draw = draw.clone();
                            this.child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| draw(bounds, t, window),
                                )
                                .absolute()
                                .inset_0(),
                            )
                        },
                    )
                    .into_any_element()
            }
        };

        let keyboard_stop = focused.filter(|_| keyboard);
        ui.read(cx)
            .viewport
            .reveal(keyboard_stop.map(|ix| {
                let x = geometry.stations[ix].0;
                let label = geometry.labels[ix];
                (
                    ix,
                    (x - HUB_R - 4.).min(label.left),
                    (x + HUB_R + 4.).max(label.left + label.width),
                )
            }));

        let station_radius = |ix: usize| {
            if through[ix].len() > 1 {
                HUB_R
            } else {
                STOP_R
            }
        };
        let station = |ix: usize| -> AnyElement {
            let s = &stations[ix];
            let (x, y) = geometry.stations[ix];
            let hub = through[ix].len() > 1;
            let r = station_radius(ix);
            let dim = lit_stations.as_ref().is_some_and(|l| !l[ix]);
            let ring = match s.status {
                Some(StationStatus::Waiting) => amber,
                Some(StationStatus::Failed) => red,
                None if hub || through[ix].is_empty() => ink.opacity(0.45),
                None => {
                    let line = through[ix][0];
                    if passed(ix) || self.lines[routes[line].source].status == LineStatus::Done {
                        colors[line]
                    } else {
                        colors[line].opacity(0.45)
                    }
                }
            };
            let fill = match s.status {
                Some(StationStatus::Waiting) => amber.opacity(0.22),
                Some(StationStatus::Failed) => red.opacity(0.18),
                None => card_bg,
            };
            let toggle = toggle.clone();
            let hover = hover.clone();
            let stop = stops[ix].clone();
            let key_stop = stop.clone();
            let key_toggle = toggle.clone();
            let dot = div()
                .id(part(format!("station-{ix}")))
                .track_focus(&stop)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if key_stop.is_focused(window)
                        && matches!(event.keystroke.key.as_str(), "enter" | "space")
                    {
                        key_toggle(Target::Station(ix), window, cx);
                        cx.stop_propagation();
                    }
                })
                .absolute()
                .left(px(x - r))
                .top(px(y - r))
                .size(px(r * 2.))
                .rounded_full_style(cx)
                .bg(fill)
                .border(px(1.5))
                .border_color(ring)
                .opacity(if dim { 0.3 } else { 1. })
                .cursor_pointer()
                .hover(|this| this.border_color(ink))
                .active(|this| this.bg(ink.opacity(0.18)))
                .role(Role::Button)
                .aria_label(describe_station(ix))
                .aria_expanded(open == Some(Target::Station(ix)))
                .on_hover(move |inside, _, cx| hover(Target::Station(ix), *inside, cx))
                .on_click(move |_, window, cx| toggle(Target::Station(ix), window, cx));
            let dot = if s.status == Some(StationStatus::Waiting) && !still {
                dot.with_animation(
                    part(format!("breathe-{ix}")),
                    Animation::new(Duration::from_millis(2_400)).repeat(),
                    move |this, t| {
                        let swell = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        this.bg(amber.opacity(0.15 + 0.35 * swell))
                    },
                )
                .into_any_element()
            } else {
                dot.into_any_element()
            };
            let label = geometry.labels[ix];
            div()
                .child(dot)
                .child(
                    station_label()
                        .absolute()
                        .left(px(label.left))
                        .top(px(label.top))
                        .w(px(label.width))
                        .px_1()
                        .rounded(corner::sm(cx))
                        .bg(card_bg)
                        // Names sit quietly beside the lines, as the original
                        // has them; only a stop that needs someone is coloured.
                        .text_color(match s.status {
                            Some(StationStatus::Waiting) => amber,
                            Some(StationStatus::Failed) => red,
                            None => quiet,
                        })
                        .opacity(if dim { 0.35 } else { 1. })
                        .child(s.label.clone()),
                )
                .into_any_element()
        };
        let station_els: Vec<AnyElement> = (0..count).map(station).collect();
        let stations_layer = div().absolute().inset_0().children(station_els);

        // A train per running or finished line, at its stop; several trains
        // at one station sit side by side.
        let trains: Vec<AnyElement> = routes
            .iter()
            .enumerate()
            .filter_map(|(r, route)| {
                let line = &self.lines[route.source];
                let at = route.at?;
                if line.status == LineStatus::Idle {
                    return None;
                }
                let stop = route.stops[at];
                // The train waits on its line just before the station, so
                // the station and its state stay in sight.
                // Several trains at one station queue up one behind another.
                let queue = (0..r)
                    .filter(|m| {
                        let other = &routes[*m];
                        self.lines[other.source].status != LineStatus::Idle
                            && other.at.map(|a| other.stops[a]) == Some(stop)
                    })
                    .count() as f32;
                let radius = station_radius(stop);
                let gap = radius + TRAIN / 2. + 2. + queue * (TRAIN + 3.);
                let approach = if at > 0 {
                    track(&geometry.legs, r, at - 1, at)
                } else {
                    track(&geometry.legs, r, (at + 1).min(route.stops.len() - 1), at)
                };
                let before = |path: &[(f32, f32)]| -> Option<(f32, f32)> {
                    let len = length(path);
                    (len > gap * 2.).then(|| {
                        stretch(path, 0., 1. - gap / len)
                            .last()
                            .copied()
                            .unwrap_or(path[0])
                    })
                };
                let (x, y) = geometry.stations[stop];
                let dim = lit_routes.as_ref().is_some_and(|l| !l[r]);
                let running = line.status == LineStatus::Running;
                let body = div()
                    .absolute()
                    .size(px(TRAIN))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner::sm(cx))
                    .bg(colors[r])
                    .border_2()
                    .border_color(card_bg)
                    .opacity(if dim { 0.3 } else { 1. })
                    .child(pixel_mark(
                        part(format!("mark-{r}")),
                        &line.name,
                        theme.background,
                        running,
                        still,
                        2.,
                    ));
                let spot = before(&approach).unwrap_or((x, y));
                let home = (spot.0 - TRAIN / 2., spot.1 - TRAIN / 2.);
                let glide = ui
                    .read(cx)
                    .trains
                    .get(&line.id)
                    .and_then(|(_, g)| *g)
                    .filter(|(from, to, _)| *to == at && *from < route.stops.len());
                Some(match glide {
                    Some((from, to, n)) if !still => {
                        let path = track(&geometry.legs, r, from, to);
                        let end = 1. - gap / length(&path).max(gap * 2.);
                        let color = colors[r];
                        let light = path.clone();
                        div()
                            .absolute()
                            .inset_0()
                            .child(div().absolute().inset_0().with_animation(
                                part(format!("light-{r}-{n}")),
                                Animation::new(Duration::from_millis(900)),
                                move |this, t| {
                                    let light = light.clone();
                                    this.child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, window, _| {
                                                let (ox, oy) = (
                                                    bounds.left().to_f64() as f32,
                                                    bounds.top().to_f64() as f32,
                                                );
                                                let moved: Vec<(f32, f32)> = light
                                                    .iter()
                                                    .map(|(x, y)| (x + ox, y + oy))
                                                    .collect();
                                                if t < 1. {
                                                    wire_light(&moved, t, color, window);
                                                }
                                            },
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                },
                            ))
                            .child(body.with_animation(
                                part(format!("glide-{r}-{n}")),
                                Animation::new(Duration::from_millis(800)),
                                move |this, t| {
                                    let eased = 1. - (1. - t).powi(3);
                                    let p = stretch(&path, 0., (eased * end).max(0.001))
                                        .last()
                                        .copied()
                                        .unwrap_or(spot);
                                    this.left(px(p.0 - TRAIN / 2.)).top(px(p.1 - TRAIN / 2.))
                                },
                            ))
                            .into_any_element()
                    }
                    _ => body.left(px(home.0)).top(px(home.1)).into_any_element(),
                })
            })
            .collect();

        // Nearby trains overlap the outer edge of the keyboard focus ring.
        let focus_ring = keyboard_stop.map(|ix| {
            let (x, y) = geometry.stations[ix];
            let radius = station_radius(ix) + 4.;
            div()
                .absolute()
                .left(px(x - radius))
                .top(px(y - radius))
                .size(px(radius * 2.))
                .rounded_full_style(cx)
                .border_2()
                .border_color(blue)
        });

        let map = {
            let ui = ui.clone();
            let select = select.clone();
            let points = geometry.stations.clone();
            div()
                .id(part("map".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!(
                    "{} metro map",
                    self.title.clone().unwrap_or("Run".into())
                ))
                .when_some(focused.map(describe_station), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(geometry.height))
                .rounded(corner::lg(cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let at = stops.iter().position(|stop| stop.is_focused(window));
                    match (key, at) {
                        ("escape", _) => {
                            ui.update(cx, |ui, cx| {
                                ui.open = None;
                                cx.notify();
                            });
                            select(None, window, cx);
                        }
                        (_, Some(ix)) => match step(ix, key, &points) {
                            Some(next) => {
                                stops[next].focus(window, cx);
                                ui.update(cx, |ui, cx| {
                                    ui.focused = Some(next);
                                    cx.notify();
                                })
                            }
                            None => return,
                        },
                        _ => return,
                    }
                    cx.stop_propagation();
                })
                .min_w_0()
                .overflow_x_scroll()
                .track_scroll(&scroll)
                .child(
                    div()
                        .relative()
                        .w_full()
                        .min_w(px(minimum))
                        .h_full()
                        .child(measure)
                        .child(lines_layer)
                        .child(stations_layer)
                        .children(trains)
                        .children(focus_ring),
                )
        };

        let legend = h_flex()
            .flex_wrap()
            .gap_2()
            .children(routes.iter().enumerate().map(|(r, route)| {
                let line = &self.lines[route.source];
                let toggle = toggle.clone();
                let hover = hover.clone();
                let is_open = open == Some(Target::Line(r));
                h_flex()
                    .id(part(format!("line-{r}")))
                    .tab_index(0)
                    .gap_2()
                    .h(px(28.))
                    .px_2()
                    .rounded(corner::lg(cx))
                    .border_1()
                    .border_color(if is_open { blue } else { ink.opacity(0.1) })
                    .cursor_pointer()
                    .hover(|this| this.bg(ink.opacity(0.04)))
                    .active(|this| this.bg(ink.opacity(0.08)))
                    .focus_visible(|this| this.border_2().border_color(blue))
                    .role(Role::Button)
                    .aria_label(describe_line(r))
                    .aria_expanded(is_open)
                    .on_hover(move |inside, _, cx| hover(Target::Line(r), *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::Line(r), window, cx))
                    .child(
                        div()
                            .w(px(14.))
                            .h(px(4.))
                            .rounded_full_style(cx)
                            .bg(colors[r]),
                    )
                    .child(div().text_label().text_color(ink).child(line.name.clone()))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(18.))
                            .rounded(corner::sm(cx))
                            .bg(colors[r].opacity(0.12))
                            .child(pixel_mark(
                                part(format!("chip-mark-{r}")),
                                &line.name,
                                colors[r],
                                false,
                                true,
                                2.,
                            )),
                    )
            }));

        let details = open.map(|t| {
            let body = v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04));
            match t {
                Target::Station(ix) => {
                    let s = &stations[ix];
                    let waiting = s.status == Some(StationStatus::Waiting);
                    let close = {
                        let ui = ui.clone();
                        move |cx: &mut App| {
                            ui.update(cx, |ui, cx| {
                                ui.open = None;
                                cx.notify();
                            })
                        }
                    };
                    let approve = self.on_approve.clone().filter(|_| waiting).map(|handler| {
                        let id = s.id.clone();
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
                    let reject = self.on_reject.clone().filter(|_| waiting).map(|handler| {
                        let id = s.id.clone();
                        Button::new(part("reject".into()))
                            .ghost()
                            .small()
                            .label("Reject")
                            .on_click(move |_, window, cx| {
                                handler(&id, window, cx);
                                close(cx);
                            })
                    });
                    let has_actions = approve.is_some() || reject.is_some();
                    body.child(div().text_label().text_color(ink).child(s.label.clone()))
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(describe_station(ix)),
                        )
                        .when_some(s.detail.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                        .when(!s.tools.is_empty() || s.duration.is_some(), |this| {
                            let mut facts = Vec::new();
                            if !s.tools.is_empty() {
                                facts.push(format!("Tools: {}", s.tools.join(", ")));
                            }
                            if let Some(d) = &s.duration {
                                facts.push(d.to_string());
                            }
                            this.child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(facts.join(" · ")),
                            )
                        })
                        .when(has_actions, |this| {
                            this.child(h_flex().gap_2().pt_1().children(approve).children(reject))
                        })
                }
                Target::Line(r) => {
                    let route = &routes[r];
                    body.child(div().text_label().text_color(ink).child(describe_line(r)))
                        .child(h_flex().flex_wrap().gap_x_2().gap_y_1().children(
                            route.stops.iter().enumerate().map(|(k, ix)| {
                                let reached = route.at.is_some_and(|a| k <= a);
                                let here = route.at == Some(k)
                                    && self.lines[route.source].status == LineStatus::Running;
                                h_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .size(px(8.))
                                            .rounded_full_style(cx)
                                            .border_2()
                                            .border_color(colors[r])
                                            .when(reached, |this| this.bg(colors[r])),
                                    )
                                    .child(
                                        div()
                                            .text_caption()
                                            .text_color(if reached { ink } else { quiet })
                                            .when(here, |this| this.font_semibold())
                                            .child(stations[*ix].label.clone()),
                                    )
                            }),
                        ))
                }
            }
        });

        let running = routes
            .iter()
            .filter(|r| self.lines[r.source].status == LineStatus::Running && r.at.is_some())
            .count();
        let waiting = stations
            .iter()
            .filter(|s| s.status == Some(StationStatus::Waiting))
            .count();
        let summary = match (running, waiting) {
            (0, 0)
                if routes
                    .iter()
                    .all(|r| self.lines[r.source].status == LineStatus::Done) =>
            {
                "All lines arrived".to_string()
            }
            (0, 0) => "Not started".to_string(),
            (n, 0) => format!("{n} running"),
            (n, w) => format!("{n} running · {w} waiting"),
        };
        // The run's state is read out by a status with no size rather than
        // written in the corner, which the original keeps clear.
        let status = div()
            .id(part("summary".into()))
            .role(Role::Status)
            .aria_label(summary)
            .absolute()
            .size_0()
            .overflow_hidden();
        panel(cx)
            .id(self.id.clone())
            .relative()
            .child(status)
            .w_full()
            .min_w_0()
            .border_1()
            .border_color(look::ink::hairline(cx))
            .p_5()
            .v_flex()
            .gap_3()
            .child(
                h_flex().gap_3().child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_title()
                        .child(self.title.clone().unwrap_or("Run".into())),
                ),
            )
            .child(legend)
            .child(map)
            .children(details)
            .refine_style(&self.style)
    }
}
