use super::*;

// Apply the smallest vertical adjustment in the current frame's coordinates.
// An outer scroll moves the list origin, so a queued inner scroll could use
// stale bounds on the next frame.
fn reveal_range(handle: &ScrollHandle, top: Pixels, bottom: Pixels) -> bool {
    let viewport = handle.bounds();
    let mut offset = handle.offset();
    if top < viewport.top() || bottom - top > viewport.size.height {
        offset.y += viewport.top() - top;
    } else if bottom > viewport.bottom() {
        offset.y += viewport.bottom() - bottom;
    } else {
        return false;
    }
    handle.set_offset(offset);
    true
}

impl Menu {
    pub(super) fn render(
        self: &Rc<Self>,
        window: &mut Window,
        cx: &mut Context<PopoverState>,
    ) -> AnyElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let accent = theme.info;
        let radius = theme.radius;

        let visible = self.visible(cx);
        let lit_row = self.active.or(self.chosen);
        let columns_width = px(COLUMN * self.columns.len() as f32);
        let largest = self
            .models
            .iter()
            .filter_map(|model| model.context)
            .max()
            .unwrap_or(0);
        let context_heading = self.look.context_column.clone();

        let target = lit_row
            .filter(|ix| visible.contains(ix) || Some(*ix) == self.more_at())
            .or(visible.first().copied());

        // Enter in the search picks the model the arrows are on, or the first
        // one left, and closes the menu.
        if self.search.is_some() {
            let menu = self.clone();
            let popover = cx.entity();
            let enter: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
                if target.is_some() && target == menu.more_at() {
                    let menu = menu.clone();
                    popover.update(cx, |popover, cx| menu.open_more(popover, window, cx));
                    return;
                }
                if let Some(model) = target.and_then(|ix| menu.models.get(ix)) {
                    (menu.pick)(&model.id, window, cx);
                }
                popover.update(cx, |popover, cx| popover.dismiss(window, cx));
            });
            *self.state.read(cx).enter.borrow_mut() = Some(enter);
        }

        let state = self.state.read(cx);
        let scroll = state.scroll.clone();
        let panel_scroll = state.panel_scroll.clone();
        let reveal = state.reveal.take();
        let mut target_child = None;
        let mut rows = Vec::new();
        for (at, &ix) in visible.iter().enumerate() {
            let model = &self.models[ix];
            if list::starts_group(&self.models, &visible, at) {
                rows.push(
                    div()
                        .flex_none()
                        .h(px(24.))
                        .px_2()
                        .pt_1()
                        .text_eyebrow()
                        .text_color(quiet)
                        .children(model.provider.clone())
                        .into_any_element(),
                );
            }
            let is_lit = lit_row == Some(ix);
            // Provider headings are children too. Use the rendered index,
            // including when the search has hidden the previous selection.
            if target == Some(ix) {
                target_child = Some(rows.len());
                if reveal {
                    scroll.scroll_to_item(rows.len());
                }
            }
            let is_chosen = self.chosen == Some(ix);
            let row_id = row_id(self.id.clone(), &model.id);
            let wash = look::hover_fade(row_id.clone(), self.active == Some(ix), window, cx);
            let rest = if self.look.chosen_fill && is_chosen {
                chip
            } else {
                chip.opacity(0.)
            };
            rows.push(
                h_flex()
                    .flex_none()
                    .id(row_id.clone())
                    .test_support()
                    .role(Role::ListBoxOption)
                    .aria_label(list::row_words(model, &self.columns))
                    .aria_selected(is_chosen)
                    .gap_2p5()
                    .min_h(px(row_height(model.tagline.is_some())))
                    .px_2()
                    .when_some(self.look.row_padding, |this, edges| {
                        this.pt(edges.top)
                            .pr(edges.right)
                            .pb(edges.bottom)
                            .pl(edges.left)
                    })
                    .rounded(radius)
                    .cursor_pointer()
                    .bg(look::mix(rest, chip, wash))
                    .on_hover({
                        let state = self.state.clone();
                        move |hovered, _, cx| {
                            if !*hovered {
                                return;
                            }
                            state.update(cx, |state, cx| {
                                if state.active != Some(ix) {
                                    state.active = Some(ix);
                                    cx.notify();
                                }
                            })
                        }
                    })
                    .on_click(cx.listener({
                        let menu = self.clone();
                        move |popover, _, window, cx| {
                            if let Some(model) = menu.models.get(ix) {
                                (menu.pick)(&model.id, window, cx);
                            }
                            popover.dismiss(window, cx);
                        }
                    }))
                    .when(self.look.tile, |this| this.child(tile(model, ROW_MARK, cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(div().truncate().font_medium().child(model.name.clone()))
                                    .when(is_chosen && !self.look.trailing_check, |this| {
                                        this.child(
                                            Icon::new(IconName::Check).xsmall().text_color(accent),
                                        )
                                    }),
                            )
                            .children(model.tagline.clone().map(|tagline| {
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(tagline)
                            })),
                    )
                    .when(!self.columns.is_empty(), |this| {
                        if model.ratings.is_empty() {
                            this.child(
                                div()
                                    .flex_none()
                                    .w(columns_width)
                                    .text_center()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child("Not fixed"),
                            )
                        } else {
                            this.child(h_flex().flex_none().children(
                                self.columns.iter().enumerate().map(|(column, name)| {
                                    self.meter(
                                        ElementId::NamedChild(
                                            row_id.clone().into(),
                                            format!("meter-{column}").into(),
                                        ),
                                        name,
                                        model.ratings.get(column).copied().unwrap_or(0),
                                        is_lit,
                                        cx,
                                    )
                                }),
                            ))
                        }
                    })
                    .when(context_heading.is_some(), |this| {
                        this.child(
                            h_flex()
                                .flex_none()
                                .w(px(CONTEXT_COLUMN))
                                .gap_1p5()
                                .justify_end()
                                .when_some(model.context, |this, tokens| {
                                    this.child(
                                        Progress::new(ElementId::NamedChild(
                                            row_id.clone().into(),
                                            "context".into(),
                                        ))
                                        .small()
                                        .w(px(26.))
                                        .value(list::context_fraction(tokens, largest) * 100.)
                                        .color(if is_lit { accent } else { quiet.opacity(0.6) })
                                        .accessibility_label(format!(
                                            "Context, {} tokens",
                                            context_words(tokens)
                                        )),
                                    )
                                    .child(
                                        div()
                                            .w(px(30.))
                                            .text_right()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child(context_words(tokens)),
                                    )
                                }),
                        )
                    })
                    .when(self.look.trailing_check, |this| {
                        // Every row keeps the slot, so names line up whether or
                        // not the row is the chosen one.
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size_4()
                                .when(is_chosen, |this| {
                                    this.child(
                                        Icon::new(IconName::Check).xsmall().text_color(accent),
                                    )
                                }),
                        )
                    })
                    .into_any_element(),
            );
        }
        if visible.is_empty() {
            let query = self
                .search
                .as_ref()
                .map(|search| search.read(cx).value().to_string())
                .unwrap_or_default();
            rows.push(
                div()
                    .px_2()
                    .py_3()
                    .text_center()
                    .text_caption()
                    .text_color(quiet)
                    .child(format!("No models match \u{201c}{query}\u{201d}"))
                    .into_any_element(),
            );
        }

        // A setting's levels, as a row of segments.
        let segments = |ix: usize, setting: &PickerSetting, level: usize| {
            h_flex()
                .flex_none()
                .gap_0p5()
                .p_0p5()
                .rounded(radius)
                .bg(chip)
                .id(SharedString::from(format!("levels-{ix}")))
                .role(Role::RadioGroup)
                .aria_label(setting.label.clone())
                .children(setting.levels.iter().enumerate().map(|(n, name)| {
                    let set = self.set.clone();
                    div()
                        .id(SharedString::from(format!("level-{ix}-{n}")))
                        .role(Role::RadioButton)
                        .aria_label(name.clone())
                        .aria_selected(n == level)
                        .flex()
                        .items_center()
                        .h(px(24.))
                        .px_2()
                        .rounded(radius)
                        .cursor_pointer()
                        .text_caption()
                        .map(|this| {
                            if n == level {
                                this.bg(fill).font_medium()
                            } else {
                                this.text_color(quiet)
                            }
                        })
                        .on_click(move |_, window, cx| set(ix, SettingChange::Level(n), window, cx))
                        .child(name.clone())
                }))
        };
        let settings = self.settings.iter().enumerate().map(|(ix, setting)| {
            let (on, level) = self.switched[ix];
            let set = self.set.clone();
            let icon_slot = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(18.))
                .children(
                    setting
                        .icon
                        .clone()
                        .map(|icon| Icon::new(icon).small().text_color(quiet)),
                );
            let label = div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(setting.label.clone());
            if !setting.switchable {
                // Always on: the label and its levels share one row.
                return v_flex().flex_none().child(
                    h_flex()
                        .gap_2p5()
                        .h(px(32.))
                        .px_2()
                        .when(setting.icon.is_some(), |this| this.child(icon_slot))
                        .child(label)
                        .when(!setting.levels.is_empty(), |this| {
                            this.child(segments(ix, setting, level))
                        }),
                );
            }
            v_flex()
                .flex_none()
                .child(
                    h_flex()
                        .gap_2p5()
                        .h(px(32.))
                        .px_2()
                        .child(icon_slot)
                        .child(label)
                        .child(
                            Switch::new(("switch", ix))
                                .small()
                                .checked(on)
                                .accessibility_label(setting.label.clone())
                                .on_change(move |on, window, cx| {
                                    set(ix, SettingChange::Switched(*on), window, cx)
                                }),
                        ),
                )
                .when(on && !setting.levels.is_empty(), |this| {
                    this.child(
                        h_flex()
                            .gap_2p5()
                            .h(px(32.))
                            .pl(px(36.))
                            .pr_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(quiet)
                                    .child(setting.levels_label.clone()),
                            )
                            .child(segments(ix, setting, level)),
                    )
                })
        });
        let settings: Vec<_> = settings.collect();

        let note = lit_row.and_then(|ix| self.models.get(ix)?.note.clone());
        let hint = |keys: &'static str| Keystroke::parse(keys).ok().map(KeyHint::new);

        // Reserve a full row before giving the settings their own scrollbar.
        // At very small sizes even the fixed controls need to scroll together.
        let available = (window.viewport_size().height - px(18.)).max(px(0.));
        let header =
            !self.columns.is_empty() || self.look.header.is_some() || context_heading.is_some();
        let footer = footer_shows(&self.look, self.more.is_some());
        let has_tagline = visible.iter().any(|&ix| self.models[ix].tagline.is_some());
        let mut list_min = px(row_height(has_tagline) + 8.);
        if header {
            list_min += px(24.) + self.look.row_gap.unwrap_or_default();
        }
        let mut reserved = list_min;
        if self.search.is_some() {
            reserved += px(40.);
        }
        if self.more.is_some() {
            reserved += px(41.);
        }
        if footer {
            reserved += px(34.);
        }
        let settings_max = (available - reserved).max(px(41.));

        // More follows the optional search, the list and the optional settings.
        let more_child = (target.is_some() && target == self.more_at())
            .then_some(usize::from(self.search.is_some()) + 1 + usize::from(!settings.is_empty()));
        let previous_panel = panel_scroll.bounds();
        let previous = scroll.bounds();
        let measured = scroll.clone();
        let panel = panel_scroll.clone();
        let view = cx.entity_id();
        v_flex()
            .on_children_prepainted(move |_, window, cx| {
                let list = measured.bounds();
                // Wheel and hover can move either viewport without resizing it.
                if !reveal
                    && list.size == previous.size
                    && panel.bounds().size == previous_panel.size
                {
                    return;
                }
                let moved = if let Some(index) = more_child
                    && let Some(section) = panel.bounds_for_item(index)
                {
                    let y = panel.offset().y;
                    reveal_range(&panel, section.top() + y, section.bottom() + y)
                } else if let Some(index) = target_child
                    && let Some(row) = measured.bounds_for_item(index)
                {
                    // Child bounds include the panel offset, but not the list's own scroll.
                    let y = measured.offset().y;
                    let moved_row = reveal_range(&measured, row.top() + y, row.bottom() + y);
                    let moved_list = reveal_range(&panel, list.top(), list.bottom());
                    moved_row || moved_list
                } else {
                    false
                };
                if moved {
                    window.defer(cx, move |_, cx| cx.notify(view));
                }
            })
            .id(ElementId::NamedChild(
                self.id.clone().into(),
                "panel".into(),
            ))
            .test_support()
            .max_h(available)
            .overflow_y_scroll()
            .track_scroll(&panel_scroll)
            .track_focus(&self.focus)
            .on_key_down(cx.listener({
                let menu = self.clone();
                move |popover, event, window, cx| menu.key_down(popover, event, window, cx)
            }))
            .w_full()
            .text_body()
            .line_height(relative(1.4))
            .text_color(ink)
            .children(self.search.as_ref().map(|search| {
                div().flex_none().p_1().pb_0().child(
                    Input::new(search)
                        .small()
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(quiet))
                        .cleanable(true),
                )
            }))
            .child(
                v_flex()
                    .min_h(list_min)
                    .p_1()
                    .when_some(self.look.row_gap, |this, gap| this.gap(gap))
                    .when(header, |this| {
                        this.child(
                            h_flex()
                                .flex_none()
                                .h(px(24.))
                                .px_2()
                                // Small capitals over the list, as a
                                // table's headings.
                                .text_eyebrow()
                                .text_color(quiet)
                                .child(
                                    div().flex_1().child(
                                        self.look
                                            .header
                                            .as_deref()
                                            .unwrap_or("Model")
                                            .to_uppercase(),
                                    ),
                                )
                                .children(self.columns.iter().map(|column| {
                                    div()
                                        .flex_none()
                                        .w(px(COLUMN))
                                        .truncate()
                                        .text_center()
                                        .child(column.to_uppercase())
                                }))
                                .children(context_heading.clone().map(|heading| {
                                    div()
                                        .flex_none()
                                        .w(px(CONTEXT_COLUMN))
                                        .truncate()
                                        .text_right()
                                        .child(heading.to_uppercase())
                                })),
                        )
                    })
                    .child(
                        v_flex()
                            .id(list_id(self.id.clone()))
                            .test_support()
                            .role(Role::ListBox)
                            .aria_label("Models")
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .when_some(self.look.row_gap, |this, gap| this.gap(gap))
                            .children(rows),
                    ),
            )
            .when(!settings.is_empty(), |this| {
                this.child(
                    v_flex()
                        .flex_none()
                        .id(ElementId::NamedChild(
                            self.id.clone().into(),
                            "settings".into(),
                        ))
                        .test_support()
                        .max_h(settings_max)
                        .overflow_y_scroll()
                        .p_1()
                        .border_t_1()
                        .border_color(line)
                        .children(settings),
                )
            })
            .when_some(self.more.clone(), |this, (label, _)| {
                let more_at = self.models.len();
                let is_active = self.active == Some(more_at);
                // The ring is for the keyboard; the pointer gets the wash.
                let ring = is_active && window.last_input_was_keyboard();
                let section = div().flex_none().p_1().border_t_1().border_color(line);
                this.child(
                    section.child(
                        h_flex()
                            .id(ElementId::NamedChild(self.id.clone().into(), "more".into()))
                            .test_support()
                            .role(Role::Button)
                            .aria_label(label.clone())
                            .gap_2p5()
                            .h(px(32.))
                            .px_2()
                            .rounded(radius)
                            .cursor_pointer()
                            .when(is_active, |this| this.bg(chip))
                            .when(ring, |this| this.focus_ring_style(window, cx))
                            .on_hover({
                                let state = self.state.clone();
                                move |hovered, _, cx| {
                                    if !*hovered {
                                        return;
                                    }
                                    state.update(cx, |state, cx| {
                                        if state.active != Some(more_at) {
                                            state.active = Some(more_at);
                                            cx.notify();
                                        }
                                    })
                                }
                            })
                            .on_click(cx.listener({
                                let menu = self.clone();
                                move |popover, _, window, cx| menu.open_more(popover, window, cx)
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(ROW_MARK))
                                    .child(Icon::new(IconName::Plus).small().text_color(quiet)),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(label)),
                    ),
                )
            })
            .when(footer, |this| {
                this.child(
                    h_flex()
                        .flex_none()
                        .gap_1()
                        .h(px(34.))
                        .px_3()
                        .border_t_1()
                        .border_color(line)
                        .text_caption()
                        .text_color(quiet)
                        .child(div().flex_1().min_w_0().truncate().children(note))
                        .children(hint("up"))
                        .children(hint("down"))
                        .children(hint("enter")),
                )
            })
            .into_any_element()
    }
}
