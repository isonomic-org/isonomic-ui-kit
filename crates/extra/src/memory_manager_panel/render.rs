use super::*;

impl Render for MemoryManagerPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().to_string();
        let scopes = scopes_of(&self.items);
        let scope = self
            .scope
            .clone()
            .filter(|scope| scopes.iter().any(|(s, _)| s == scope));
        let mut shown: Vec<MemoryItem> = self
            .items
            .iter()
            .filter(|i| matches_search(i, &query))
            .filter(|i| scope.as_ref().is_none_or(|scope| &i.scope == scope))
            .cloned()
            .collect();
        // Kept together under a heading for each scope, in the tabs' order.
        let place = |item: &MemoryItem| {
            scopes
                .iter()
                .position(|(s, _)| *s == item.scope)
                .unwrap_or(scopes.len())
        };
        shown.sort_by_key(place);
        // Rows that just went stay a moment to slide out where they were.
        let leaving: HashSet<SharedString> = self
            .drawn
            .iter()
            .filter(|d| !shown.iter().any(|i| i.id == d.id))
            .map(|d| d.id.clone())
            .collect();
        let entries = rows_with_leaving(&self.drawn, &shown, &leaving);
        let cascade = self
            .cascade
            .get_or_insert_with(|| {
                shown
                    .iter()
                    .enumerate()
                    .map(|(ix, i)| (i.id.clone(), ix))
                    .collect()
            })
            .clone();
        // Each row's entrance, hover and focus: a row's actions show while
        // the pointer is over it or one of them has keyboard focus.
        let mut motion = Vec::with_capacity(entries.len());
        let mut gone = HashSet::new();
        // The row holding keyboard focus and its place among the drawn rows.
        let mut focused_row: Option<(SharedString, usize)> = None;
        for (item, leaving) in &entries {
            let key = |part: &str| ElementId::Name(format!("memory-{part}-{}", item.id).into());
            let sample = Presence::new(key("presence"), !leaving)
                .transition(row_transition(cascade.get(&item.id).copied(), *leaving))
                .sample(window, cx);
            if !sample.should_render() {
                gone.insert(item.id.clone());
            }
            let focus = self
                .action_focus
                .entry(item.id.clone())
                .or_insert_with(|| [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()])
                .clone();
            let focused = focus.iter().any(|h| h.is_focused(window));
            if focused && sample.should_render() {
                let place = entries
                    .iter()
                    .take_while(|(i, _)| i.id != item.id)
                    .filter(|(i, _)| !gone.contains(&i.id))
                    .count();
                focused_row = Some((item.id.clone(), place));
            }
            let hovered = hover_state(key("hovered"), window, cx);
            let lit = !leaving && (*hovered.read(cx) || focused);
            let fade = look::hover_fade(key("lit"), lit, window, cx);
            motion.push(Some((sample.progress, fade, track_hover(hovered), focus)));
        }
        if let Some(cascade) = self.cascade.as_mut() {
            // A first-paint row that leaves comes back by growing open.
            cascade.retain(|id, _| !leaving.contains(id));
        }
        self.drawn = entries
            .iter()
            .filter(|(i, _)| !gone.contains(&i.id))
            .map(|(i, _)| i.clone())
            .collect();
        // Tab onto a row scrolled out of sight brings it into view, once.
        match focused_row {
            Some((id, place)) if self.revealed.as_ref() != Some(&id) => {
                self.list_scroll.scroll_to_item(place);
                self.revealed = Some(id);
            }
            Some(_) => {}
            None => self.revealed = None,
        }
        let drawn_ids: HashSet<SharedString> = self.drawn.iter().map(|i| i.id.clone()).collect();
        self.action_focus.retain(|id, _| drawn_ids.contains(id));
        self.row_heights
            .borrow_mut()
            .retain(|id, _| drawn_ids.contains(id));
        // One stored Tab stop per scope chip (All first), so the arrow keys
        // move focus along with the pick.
        let scope_stops: Vec<FocusHandle> = (0..=scopes.len())
            .map(|ix| {
                window
                    .use_keyed_state(
                        ElementId::Name(format!("memory-scope-focus-{ix}").into()),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let (caution_fill, caution_ink) = crate::common::caution_badge(cx);
        let danger = theme.danger;
        let success = theme.success;
        let wash = look::ink::wash(cx);
        let chip_on = look::ink::wash_strong(cx);
        let held = wash.blend(look::ink::wash_strong(cx));
        let paused = self.items.iter().filter(|i| i.paused).count();
        let total = self.items.len();
        let scope_tabs = (!scopes.is_empty()).then(|| {
            let at = scope
                .as_ref()
                .and_then(|scope| scopes.iter().position(|(s, _)| s == scope))
                .map_or(0, |ix| ix + 1);
            // One chip per scope after All: the name, then its count, quieter.
            let chips: Vec<(Option<SharedString>, SharedString, usize)> =
                std::iter::once((None, SharedString::from("All"), self.items.len()))
                    .chain(
                        scopes
                            .iter()
                            .map(|(name, count)| (Some(name.clone()), name.clone(), *count)),
                    )
                    .collect();
            let last = chips.len() - 1;
            let order: Vec<Option<SharedString>> =
                chips.iter().map(|(scope, _, _)| scope.clone()).collect();
            h_flex()
                .id("memory-scopes")
                .role(Role::TabList)
                .aria_label("Scopes")
                .flex_wrap()
                .gap_1()
                .on_key_down({
                    let stops = scope_stops.clone();
                    cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        match event.keystroke.key.as_str() {
                            // Down goes from the tabs into the list, to the
                            // first row's actions.
                            "down" => {
                                let first = this
                                    .drawn
                                    .first()
                                    .and_then(|item| this.action_focus.get(&item.id));
                                if let Some([edit, _, _]) = first {
                                    edit.clone().focus(window, cx);
                                    cx.stop_propagation();
                                }
                                return;
                            }
                            // Escape on a narrowed list shows everything again.
                            "escape" if at != 0 => {
                                if let Some(stop) = stops.first() {
                                    stop.focus(window, cx);
                                }
                                this.set_scope(None, cx);
                                cx.stop_propagation();
                                return;
                            }
                            _ => {}
                        }
                        // Move from the tab with focus, which Tab can put on
                        // a tab that is not the picked one.
                        let from = stops
                            .iter()
                            .position(|stop| stop.is_focused(window))
                            .unwrap_or(at);
                        let next = match event.keystroke.key.as_str() {
                            "left" => from.checked_sub(1),
                            "right" => (from < last).then_some(from + 1),
                            "home" => Some(0),
                            "end" => Some(last),
                            _ => return,
                        };
                        cx.stop_propagation();
                        if let Some(next) = next.filter(|next| *next != from || *next != at) {
                            if let Some(stop) = stops.get(next) {
                                stop.focus(window, cx);
                            }
                            this.set_scope(order[next].clone(), cx);
                        }
                    })
                })
                .children(
                    chips
                        .into_iter()
                        .enumerate()
                        .map(|(ix, (pick, name, count))| {
                            let on = ix == at;
                            div()
                                .id(ElementId::Name(format!("memory-scope-{ix}").into()))
                                .when_some(scope_stops.get(ix), |this, stop| this.track_focus(stop))
                                .role(Role::Tab)
                                .aria_label(format!("{name} {count}"))
                                .aria_selected(on)
                                .h(px(30.))
                                .px_2p5()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .rounded(corner::md(cx))
                                .border_1()
                                .text_body_large()
                                .when(on, |this| {
                                    this.bg(chip_on)
                                        .border_color(chip_on)
                                        .text_color(ink)
                                        .press_tint_on(chip_on, cx)
                                })
                                .when(!on, |this| {
                                    this.border_color(look::ink::hairline(cx))
                                        .text_color(look::ink::subtle(cx))
                                        .press_tint(cx)
                                })
                                .key_stop(cx)
                                .pressable(true)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_scope(pick.clone(), cx);
                                }))
                                .child(name)
                                .child(div().text_body().text_color(quiet).child(count.to_string()))
                        }),
                )
        });
        let forget = scope.clone().map(|scope| {
            let count = scopes
                .iter()
                .find(|(s, _)| *s == scope)
                .map_or(0, |(_, n)| *n);
            let confirm = self.confirm_forget;
            h_flex()
                .gap_1()
                .when(confirm, |this| {
                    this.child(
                        Button::new("memory-forget-cancel")
                            .xsmall()
                            .ghost()
                            .label("Keep them")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_forget = false;
                                cx.notify();
                            })),
                    )
                })
                .child(
                    Button::new("memory-forget-scope")
                        .xsmall()
                        .when(confirm, |this| this.danger())
                        .when(!confirm, |this| this.ghost())
                        .icon(IconName::Delete)
                        .label(if confirm {
                            format!("Forget {count} for good")
                        } else {
                            format!("Forget all in {scope}")
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.forget_scope(cx))),
                )
        });

        // A heading goes above the first row of each scope.
        let mut heading_over: HashMap<SharedString, SharedString> = HashMap::new();
        if !scopes.is_empty() {
            let mut last: Option<&SharedString> = None;
            for (item, _) in entries.iter().filter(|(i, _)| !gone.contains(&i.id)) {
                if last != Some(&item.scope) {
                    let words = if item.scope.is_empty() {
                        "Everything else".into()
                    } else {
                        item.scope.clone()
                    };
                    heading_over.insert(item.id.clone(), words);
                }
                last = Some(&item.scope);
            }
        }

        let rows: Vec<_> =
            entries
                .iter()
                .enumerate()
                .filter(|(_, (item, _))| !gone.contains(&item.id))
                .map(|(ix, (item, leaving))| {
                    let leaving = *leaving;
                    let editing = self
                        .editing
                        .as_ref()
                        .filter(|(id, _)| id == &item.id)
                        .map(|(_, f)| f.clone());
                    let is_editing = editing.is_some();
                    let id = item.id.clone();
                    // `motion` is filled from the same entries, one per row, and each is taken once.
                    let (progress, fade, on_hover, focus) =
                        motion[ix].take().expect("one motion per row");
                    let first_paint = cascade.contains_key(&item.id) && !leaving;
                    let meta = h_flex()
                        .mt_0p5()
                        .flex_wrap()
                        .gap_1p5()
                        .text_body()
                        .text_color(quiet)
                        .when(item.paused, |this| {
                            this.child(pill(caution_fill, caution_ink, "Paused"))
                        })
                        .when(item.fresh, |this| {
                            this.child(pill(success.opacity(0.15), success, "New"))
                        })
                        .when(item.pinned, |this| {
                            this.child(
                                h_flex()
                                    .gap_1()
                                    .child(Icon::new(CatalogIcon::PinFilled).size(px(12.)))
                                    .child("Pinned"),
                            )
                        })
                        .when(!is_editing, |this| {
                            this.child(div().min_w_0().truncate().child(
                                if item.updated.is_empty() {
                                    item.source.to_string()
                                } else {
                                    format!("{} \u{b7} {}", item.source, item.updated)
                                },
                            ))
                        });
                    let row = h_flex()
                        .id(ElementId::Name(format!("memory-{}", item.id).into()))
                        .items_start()
                        .gap_3()
                        .px_2p5()
                        .py_2()
                        .rounded(corner::lg(cx))
                        .bg(look::mix(wash.opacity(0.), wash, fade))
                        .when(!leaving, |this| this.on_hover(on_hover))
                        // Pressing a row opens it for editing, as its Edit
                        // button does.
                        .when(!leaving && editing.is_none(), |this| {
                            let id = item.id.clone();
                            this.pressable(true)
                                .active(move |this| this.bg(held))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.start_edit(&id, window, cx)
                                }))
                        })
                        .role(Role::ListItem)
                        .aria_label(memory_words(item));
                    let [edit_focus, pause_focus, remove_focus] = focus;
                    let row =
                        match editing {
                            Some(field) => row
                                .when_some(self.edit_focus.as_ref(), |this, focus| {
                                    this.track_focus(focus)
                                })
                                // A press outside the row leaves the edit box too.
                                .on_mouse_down_out(
                                    cx.listener(|this, _, _, cx| this.cancel_edit(cx)),
                                )
                                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                    let modifiers = event.keystroke.modifiers;
                                    match edit_key_with_shift(
                                        event.keystroke.key.as_str(),
                                        modifiers.shift,
                                        modifiers.secondary(cx),
                                    ) {
                                        Some(EditKey::Cancel) => this.cancel_edit(cx),
                                        // Enter arrives from the field as a submit.
                                        _ => return,
                                    }
                                    cx.stop_propagation();
                                }))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(Textarea::new(&field).aria_label("Edit memory"))
                                        .child(
                                            meta.when(!scopes.is_empty(), |this| {
                                                let names: Vec<SharedString> =
                                                    scopes.iter().map(|(s, _)| s.clone()).collect();
                                                let at = self
                                                    .edit_scope
                                                    .as_ref()
                                                    .and_then(|s| names.iter().position(|n| n == s))
                                                    .unwrap_or(0);
                                                this.child(
                                                    TabBar::new(ElementId::Name(
                                                        format!("scope-{}", item.id).into(),
                                                    ))
                                                    .segmented()
                                                    .xsmall()
                                                    .selected_index(at)
                                                    .on_click(cx.listener(
                                                        move |this, ix: &usize, _, cx| {
                                                            this.edit_scope =
                                                                names.get(*ix).cloned();
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .children(scopes.iter().map(|(name, _)| {
                                                        Tab::new().label(name.clone())
                                                    })),
                                                )
                                            })
                                            .child(div().flex_1())
                                            .child("Enter to save \u{b7} Esc to cancel"),
                                        ),
                                ),
                            None => {
                                let (edit_id, pause_id, remove_id) = (id.clone(), id.clone(), id);
                                let was_paused = item.paused;
                                row.child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_body_large()
                                                .when(item.paused, |this| this.text_color(quiet))
                                                .child(item.text.clone()),
                                        )
                                        .child(meta),
                                )
                                .child(
                                    h_flex()
                                        .flex_none()
                                        .items_start()
                                        .gap_0p5()
                                        // Hidden at rest; shown on hover or when one
                                        // has focus, and always in the tab order.
                                        .opacity(fade)
                                        .child(
                                            Button::new(ElementId::Name(
                                                format!("edit-{}", item.id).into(),
                                            ))
                                            .small()
                                            .ghost()
                                            .icon(CatalogIcon::Edit)
                                            .accessibility_label(format!("Edit: {}", item.text))
                                            .track_focus(&edit_focus)
                                            .pressable(true)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.start_edit(&edit_id, window, cx)
                                            })),
                                        )
                                        .child(
                                            Button::new(ElementId::Name(
                                                format!("pause-{}", item.id).into(),
                                            ))
                                            .small()
                                            .ghost()
                                            .icon(if was_paused {
                                                IconName::Play
                                            } else {
                                                IconName::Pause
                                            })
                                            .accessibility_label(format!(
                                                "{}: {}",
                                                if was_paused { "Use again" } else { "Pause" },
                                                item.text
                                            ))
                                            .track_focus(&pause_focus)
                                            .pressable(true)
                                            .on_click(cx.listener(move |_, _, _, cx| {
                                                cx.stop_propagation();
                                                cx.emit(MemoryEvent::Paused {
                                                    id: pause_id.clone(),
                                                    paused: !was_paused,
                                                });
                                            })),
                                        )
                                        .child(
                                            Button::new(ElementId::Name(
                                                format!("remove-{}", item.id).into(),
                                            ))
                                            .small()
                                            .custom(
                                                ButtonCustomVariant::new(cx)
                                                    .color(danger.opacity(0.))
                                                    .foreground(look::ink::icon(cx))
                                                    .hover(danger.opacity(0.15))
                                                    .active(danger.opacity(0.22)),
                                            )
                                            .icon(IconName::Delete)
                                            .accessibility_label(format!("Forget: {}", item.text))
                                            .track_focus(&remove_focus)
                                            .pressable(true)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.remove(&remove_id, cx)
                                            })),
                                        ),
                                )
                            }
                        };
                    // First paint: the row fades and rises 6px into place. Later
                    // rows grow open; a row that goes collapses and slides 16px
                    // toward the start edge as it fades.
                    let reveal = if first_paint { 1. } else { progress };
                    let shift = 1. - progress;
                    // The row's height as laid out, kept for when it grows
                    // in or collapses out.
                    let heights = self.row_heights.clone();
                    let known = heights.borrow().get(&item.id).copied();
                    let measured_id = item.id.clone();
                    let row = div().relative().child(row).child(
                        canvas(
                            move |bounds, _, _| {
                                heights
                                    .borrow_mut()
                                    .insert(measured_id, f32::from(bounds.size.height));
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    );
                    let moved = div()
                        .relative()
                        .opacity(progress)
                        .when(first_paint, |this| this.top(px(6. * shift)))
                        .when(leaving, |this| this.left(px(-16. * shift)))
                        .child(row);
                    // Clipping drops the row's minimum height, so keep the
                    // scrolling list from squeezing it further.
                    let heading = heading_over.remove(&item.id).map(|words| {
                        div()
                            .px_2p5()
                            .pt_3()
                            .pb_1()
                            .text_badge()
                            .text_color(quiet)
                            .child(words.to_uppercase())
                    });
                    let row = div()
                        .flex_shrink_0()
                        .when(reveal < 1., |this| {
                            this.h(px(known.unwrap_or(0.) * reveal)).overflow_hidden()
                        })
                        .child(moved);
                    v_flex().flex_shrink_0().children(heading).child(row)
                })
                .collect();

        let undo = self
            .removed
            .clone()
            .filter(|gone| !self.items.iter().any(|i| i.id == gone.id));
        let filtered = !query.trim().is_empty() || scope.is_some();
        let empty = shown.is_empty().then(|| {
            v_flex()
                .items_center()
                .gap_1()
                .px_4()
                .py_6()
                .child(
                    icon_tile(
                        if filtered {
                            Icon::new(IconName::Search)
                        } else {
                            Icon::new(CatalogIcon::MachineLearning)
                        },
                        cx,
                    )
                    .mb_2(),
                )
                .child(div().text_label().child(if filtered {
                    "No memories match"
                } else {
                    "Nothing remembered yet"
                }))
                .child(div().text_caption().text_color(quiet).child(if filtered {
                    "Try another search or scope."
                } else {
                    "Memories appear as the assistant learns."
                }))
        });
        let in_use = self.in_use;
        let count = h_flex()
            .flex_none()
            .h(px(18.))
            .px_1p5()
            .rounded(corner::sm(cx))
            .bg(look::ink::wash_strong(cx))
            .text_label_small()
            .text_color(quiet)
            .child(RollingNumber::new("memory-count", total.to_string()));
        let footer = match (in_use, paused) {
            (false, _) => "Memory is off. Nothing here is being used.".to_string(),
            (true, 0) => format!(
                "{total} {}, read at the start of every run",
                count_words(total)
            ),
            (true, paused) => {
                format!("{total} {}, {paused} paused", count_words(total))
            }
        };
        let add = match self.adding.as_ref().map(|(field, _)| field.clone()) {
            Some(field) => Some(
                div()
                    .px_1()
                    .py_1()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            this.adding = None;
                            this.focus_after_adding().focus(window, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    .child(
                        Input::new(&field)
                            .id("memory-new")
                            .small()
                            .aria_label("New memory"),
                    )
                    .into_any_element(),
            ),
            None if self.show_add => Some(
                h_flex()
                    .id("memory-add")
                    .role(Role::Button)
                    .aria_label("New memory")
                    .gap_2()
                    .px_2p5()
                    .py_2()
                    .rounded(corner::lg(cx))
                    .pressable(true)
                    .press_tint(cx)
                    .key_stop_inside(cx)
                    .track_focus(&self.add_focus)
                    .text_body_large()
                    .text_color(quiet)
                    .child(Icon::new(IconName::Plus).xsmall())
                    .child("New memory")
                    .on_click(cx.listener(|this, _, window, cx| this.start_adding(window, cx)))
                    .into_any_element(),
            ),
            None => None,
        };
        let bare = self.bare;
        let switch = self.show_in_use.then(|| {
            h_flex()
                .flex_none()
                .gap_2()
                .child(
                    div()
                        .text_body_large()
                        .text_color(quiet)
                        .child("Use memory"),
                )
                .child(
                    Switch::new("memory-in-use")
                        .small()
                        .color(cx.theme().info)
                        .checked(in_use)
                        .accessibility_label("Use memory")
                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                            this.turn_in_use(*on, cx);
                        })),
                )
        });
        // The card's own head; a bare panel leaves the title to its page.
        let (head, toolbar_switch) = if bare {
            (None, switch)
        } else {
            let head = h_flex()
                .gap_2()
                .pl_4()
                .pr_3()
                .pt_3()
                .pb_2()
                .child(div().text_sheet_title().child("Memory"))
                .child(count)
                .child(div().flex_1())
                .children(switch);
            (Some(head), None)
        };
        let search_open = self.search_open || !self.search.read(cx).value().is_empty();
        let search = self.show_toolbar.then(|| {
            if search_open {
                div()
                    .flex_1()
                    .min_w(px(140.))
                    .child(
                        Input::new(&self.search)
                            .small()
                            .prefix(Icon::new(IconName::Search).xsmall().text_color(quiet))
                            .cleanable(true),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .flex_1()
                    .justify_end()
                    .child(
                        Button::new("memory-search-open")
                            .ghost()
                            .small()
                            .icon(IconName::Search)
                            .accessibility_label("Search")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.search_open = true;
                                this.search
                                    .update(cx, |search, cx| search.focus(window, cx));
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
        });
        let scope_tabs = scope_tabs.filter(|_| self.show_toolbar);
        let toolbar =
            (search.is_some() || forget.is_some() || toolbar_switch.is_some()).then(|| {
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(!bare, |this| this.px_3())
                    .when(bare || head.is_none(), |this| this.pt_3())
                    .pb_3()
                    .border_b_1()
                    .border_color(look::ink::hairline(cx))
                    .children(scope_tabs)
                    .children(search)
                    // With the search hidden, the rest keeps to the end.
                    .when(!self.show_toolbar, |this| this.child(div().flex_1()))
                    .children(forget)
                    .children(toolbar_switch)
            });
        let undo = undo.map(|gone| {
            let id = gone.id.clone();
            Button::new("memory-undo")
                .small()
                .icon(IconName::Undo2)
                .label("Undo forget")
                .accessibility_label(format!("Undo forget: {}", gone.text))
                .pressable(true)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.removed = None;
                    this._undo_timer = None;
                    cx.emit(MemoryEvent::Undo(id.clone()));
                    cx.notify();
                }))
        });
        // Undo keeps its line for a few seconds even with the footer hidden.
        let footer = (self.show_footer || undo.is_some()).then(|| {
            h_flex()
                .justify_between()
                .gap_3()
                .min_h(px(40.))
                .py_1()
                .when(!bare, |this| this.pl_4().pr_1p5())
                .when(bare, |this| this.px_2p5())
                .border_t_1()
                .border_color(look::ink::hairline(cx))
                .text_body()
                .text_color(quiet)
                .child(
                    div()
                        .min_w_0()
                        .when(self.show_footer, |this| this.child(footer)),
                )
                .children(undo)
        });
        // A bare list scrolls with its last row, so the add row goes inside.
        let (inner_add, outer_add) = if bare { (add, None) } else { (None, add) };
        let list = v_flex()
            .id("memory-list")
            .when(!bare, |this| this.px_1p5().max_h(px(400.)))
            .when(bare, |this| this.flex_1().min_h_0())
            .pb_1()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .when(!in_use, |this| this.opacity(0.5))
            .children(rows)
            .children(empty)
            .children(inner_add);

        v_flex()
            .track_focus(&self.focus)
            .escape_lets_go()
            .w_full()
            .text_color(ink)
            .text_body()
            .when(!bare, |this| {
                this.max_w(px(460.))
                    .rounded(cx.theme().radius_lg)
                    .bg(cx.theme().background)
                    .shadow(resting_shadow(cx))
            })
            .when(bare, |this| this.h_full())
            .children(head)
            .children(toolbar)
            .child(list)
            .children(outer_add.map(|add| {
                div()
                    .px_1p5()
                    .py_1()
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .child(add)
            }))
            .children(footer)
    }
}
