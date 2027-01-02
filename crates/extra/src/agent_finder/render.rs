use super::*;

impl Render for AgentFinder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = match &self.search {
            Some((field, _)) => field.clone(),
            None => {
                let field = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
                let events = cx.subscribe(&field, |this, field, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        let query = field.read(cx).value();
                        this.search_for(query, cx);
                    }
                });
                self.search = Some((field.clone(), events));
                field
            }
        };
        if let Some(text) = self.refill.take() {
            search.update(cx, |field, cx| field.set_value(text, window, cx));
        }
        let search_focused = search.focus_handle(cx).is_focused(window);
        let search_ring = search_focused && window.last_input_was_keyboard();
        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let text = look::ink::muted(cx);
        let quiet = theme.muted_foreground;
        let line = look::ink::hairline(cx);
        let wash = look::ink::wash(cx);
        // A focused field also takes the press tint. Keep one hint color
        // from rest through pointer and keyboard entry.
        let search_fill = look::ink::wash_strong(cx);
        let (_, focused_fill) = isonomic_ui::component::press_fills(search_fill, cx);
        let search_surface = crate::common::held_surface(theme.background, focused_fill, cx);
        let search_hint = crate::common::readable(quiet, search_surface, cx);

        let (agents, files) = self.here();
        let count = match self.found() {
            Some((agents, files)) => match agents.len() + files.len() {
                1 => "1 found".to_string(),
                many => format!("{many} found"),
            },
            None => count_line(agents, files.len()),
        };
        let here = self.path.last().and_then(|id| find(&self.agents, id));
        let subtitle: Option<SharedString> = match here {
            Some(agent) => Some(holds(agent).into()),
            None => self.subtitle.clone(),
        };
        let heading = self.heading();

        // Only the current view joins the Tab order. Keep both handles
        // alive so changing view does not drop focus from the toolbar.
        let mut view_focus = |name: &'static str, view| {
            let key = SharedString::from(format!("finder-{}-{name}", cx.entity_id()));
            window
                .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
                .tab_stop(self.view == view)
        };
        let icon_focus = view_focus("icons", FinderView::Icons);
        let list_focus = view_focus("list", FinderView::List);

        let tool = |id: &'static str,
                    icon: AssetIcon,
                    label: &'static str,
                    enabled: bool,
                    on_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .justify_center()
                .size(px(28.))
                .rounded(corner::md(cx))
                .text_color(if enabled {
                    text
                } else {
                    theme.foreground.opacity(0.22)
                })
                .when(enabled, |this| {
                    this.press_tint(cx).key_stop(cx).on_click(on_click)
                })
                .pressable(enabled)
                .child(Icon::new(icon).size(px(16.)))
                // Read out as disabled, as it looks, when there is nowhere
                // to go.
                .a11y_disabled(!enabled)
        };
        let entity = cx.entity().downgrade();
        let act = move |f: fn(&mut AgentFinder, &mut Context<AgentFinder>)| {
            let entity = entity.clone();
            Box::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                _ = entity.update(cx, |this, cx| {
                    f(this, cx);
                    this.refocus(window, cx);
                });
            }) as Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>
        };

        let view_button =
            |id: &'static str, view: FinderView, icon: AssetIcon, label: &'static str| {
                let on = self.view == view;
                let entity = cx.entity().downgrade();
                div()
                    .id(id)
                    .role(Role::RadioButton)
                    .aria_label(label)
                    .aria_toggled(if on { Toggled::True } else { Toggled::False })
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(30.))
                    .h(px(24.))
                    .rounded(corner::sm(cx))
                    .text_color(if on { ink } else { text })
                    .when(on, |this| {
                        this.bg(theme.background)
                            .shadow(look::surface::knob(cx))
                            .press_tint_on(theme.background, cx)
                    })
                    .when(!on, |this| this.press_tint(cx))
                    .key_stop(cx)
                    .track_focus(match view {
                        FinderView::Icons => &icon_focus,
                        FinderView::List => &list_focus,
                    })
                    .pressable(true)
                    .on_click(move |_, window, cx| {
                        _ = entity.update(cx, |this, cx| {
                            this.set_view(view, cx);
                            this.refocus(window, cx);
                        });
                    })
                    .child(Icon::new(icon).size(px(16.)))
            };

        let width = self.width.clone();
        let grid = FinderGrid::new(width.get());
        // Keep an active search editable across a resize.
        let show_search = grid.details || search_focused || !self.query.is_empty();
        let bar = h_flex()
            .flex_none()
            .gap(px(10.))
            .h(px(52.))
            .pl(px(10.))
            .pr(px(12.))
            .border_b(px(0.5))
            .border_color(line)
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(2.))
                    .child(tool(
                        "finder-back",
                        AssetIcon::ChevronLeft,
                        "Back",
                        !self.back.is_empty(),
                        act(AgentFinder::go_back),
                    ))
                    .child(tool(
                        "finder-forward",
                        AssetIcon::ChevronRight,
                        "Forward",
                        !self.forward.is_empty(),
                        act(AgentFinder::go_forward),
                    )),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.))
                            .line_height(px(19.))
                            .font_semibold()
                            .text_color(ink)
                            .child(heading),
                    )
                    .children(subtitle.map(|subtitle| {
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(quiet)
                            .child(subtitle)
                    })),
            )
            .child(
                h_flex()
                    .id("finder-views")
                    .role(Role::RadioGroup)
                    .aria_label("View")
                    .on_key_down(cx.listener(Self::view_key_down))
                    .flex_none()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(corner::md(cx))
                    .bg(wash)
                    .child(view_button(
                        "finder-view-icons",
                        FinderView::Icons,
                        AssetIcon::Grid,
                        "Icons",
                    ))
                    .child(view_button(
                        "finder-view-list",
                        FinderView::List,
                        AssetIcon::ListBulleted,
                        "List",
                    )),
            )
            .when(show_search, |this| {
                this.child(
                    // A grey well rather than an outlined box; a ring shows only
                    // when the keyboard brought focus here.
                    div()
                        .id("finder-search-well")
                        .flex_none()
                        .w(px(if grid.details { 170. } else { 104. }))
                        .rounded(corner::md(cx))
                        .border_1()
                        .border_color(if search_ring {
                            cx.theme().ring
                        } else {
                            cx.theme().transparent
                        })
                        .field_well(search_fill, search_focused, cx)
                        .child(
                            Input::new(&search)
                                .id("finder-search")
                                .placeholder_color(search_hint)
                                .small()
                                .appearance(false)
                                .cleanable(true)
                                .prefix(
                                    Icon::new(AssetIcon::Search).size(px(14.)).text_color(quiet),
                                )
                                .aria_label("Search the run"),
                        ),
                )
            });

        // The path bar: every folder from the top to here.
        let mut crumbs: Vec<AnyElement> = Vec::new();
        let names: Vec<(Vec<SharedString>, SharedString)> =
            std::iter::once((Vec::new(), self.title.clone()))
                .chain(self.path.iter().enumerate().map(|(ix, id)| {
                    let name = find(&self.agents, id)
                        .map(|agent| agent.name.clone())
                        .unwrap_or_default();
                    (self.path[..=ix].to_vec(), name)
                }))
                .collect();
        let last = names.len() - 1;
        for (ix, (path, name)) in names.into_iter().enumerate() {
            if ix > 0 {
                crumbs.push(
                    div()
                        .mx(px(2.))
                        .text_color(quiet)
                        .child(Icon::new(AssetIcon::ChevronRight).size(px(11.)))
                        .into_any_element(),
                );
            }
            let entity = cx.entity().downgrade();
            crumbs.push(
                h_flex()
                    .id(ElementId::Name(format!("finder-crumb-{ix}").into()))
                    .role(Role::Link)
                    .aria_label(name.clone())
                    .min_w_0()
                    .gap(px(4.))
                    .h(px(20.))
                    .px(px(4.))
                    .rounded(corner::sm(cx))
                    .text_color(if ix == last { ink } else { text })
                    .press_tint(cx)
                    .key_stop_inside(cx)
                    .pressable(true)
                    .on_click(move |_, window, cx| {
                        let path = path.clone();
                        _ = entity.update(cx, |this, cx| {
                            this.clear_search(window, cx);
                            this.go(path, cx);
                            this.refocus(window, cx);
                        });
                    })
                    .child(folder_art(14., None, cx))
                    .child(div().min_w_0().truncate().child(name))
                    .into_any_element(),
            );
        }
        let pathbar = h_flex()
            .flex_none()
            .gap(px(10.))
            .h(px(26.))
            .px(px(12.))
            .border_t(px(0.5))
            .border_color(line)
            .text_size(px(11.))
            .line_height(px(16.))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .children(crumbs),
            )
            .child(div().flex_none().text_color(quiet).child(count));

        let content = match self.view {
            _ if !self.query.is_empty() => self.render_icons(window, cx),
            FinderView::Icons => self.render_icons(window, cx),
            FinderView::List => self.render_list(window, cx),
        };
        let content_key = format!("{}-{:?}", self.path.join("/"), self.view);
        let content_in = Presence::new(
            ElementId::Name(format!("finder-in-{content_key}").into()),
            true,
        )
        .transition(over(260, ease()))
        .sample(window, cx)
        .progress;
        let quick_look = self.render_quick_look(window, cx);
        let ring = self.focus.is_focused(window)
            && window.last_input_was_keyboard()
            && self.selected.is_none();
        let details = self.render_details(cx);

        v_flex()
            .id("agent-finder")
            .test_support()
            .role(Role::Region)
            .aria_label(self.title.clone())
            .key_context("AgentFinder")
            .on_key_down(cx.listener(Self::key_down))
            .relative()
            .w_full()
            .h(px(440.))
            .overflow_hidden()
            .rounded(cx.theme().radius_2xl())
            .bg(theme.background)
            .shadow(look::surface::resting(cx))
            .text_color(ink)
            .text_body()
            .child(
                canvas(
                    move |bounds, window, _| {
                        if width.replace(bounds.size.width) != bounds.size.width {
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(bar)
            .child(
                h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("finder-content")
                            .flex_1()
                            .min_w_0()
                            .when(ring, |this| this.shadow(vec![focus_ring_shadow(true, cx)]))
                            .overflow_y_scroll()
                            .opacity(content_in)
                            .on_click({
                                let entity = cx.entity().downgrade();
                                let focus = self.focus.clone();
                                move |_, window, cx| {
                                    focus.focus(window, cx);
                                    _ = entity.update(cx, |this, cx| this.select(None, cx));
                                }
                            })
                            .child(content),
                    )
                    .when(grid.details, |this| this.child(details)),
            )
            .child(pathbar)
            .children(quick_look)
    }
}
