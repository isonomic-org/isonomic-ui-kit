use super::*;

impl ModelOption {
    /// An icon in place of a maker's mark, for a model that is not one
    /// maker's, such as a router. It is drawn bare, 24 px on its row and
    /// 16 px on the trigger. Without an icon, a logo or a mark, the model
    /// shows the kit's [`MakerMark`] monogram: its first letter on a tint
    /// picked from its id.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl PickerSetting {
    /// An icon in front of the label. It also shows on the trigger while the
    /// setting is on.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Styles the menu surface.
impl Styled for ModelPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            header: None,
            tile: true,
            caret: true,
            trailing_check: false,
            chosen_fill: false,
            row_padding: None,
            row_gap: None,
            footer: true,
            footer_asked: false,
            meter_style: MeterStyle::Steps,
            context_column: None,
        }
    }
}

impl RenderOnce for ModelPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let quiet = cx.theme().muted_foreground;

        let placeholder = self.search.clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let search = cx
                .new(|cx| InputState::new(window, cx).placeholder(placeholder.unwrap_or_default()));
            let enter: Rc<RefCell<Option<Rc<dyn Fn(&mut Window, &mut App)>>>> = Rc::default();
            let search_events = cx.subscribe_in(&search, window, {
                let enter = enter.clone();
                move |state: &mut PickerState, _, event, window, cx| match event {
                    InputEvent::Change => {
                        // A new search starts at the top of what is left.
                        state.active = None;
                        state.reveal.set(true);
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => {
                        let enter = enter.borrow().clone();
                        if let Some(enter) = enter {
                            enter(window, cx);
                        }
                    }
                    _ => {}
                }
            });
            PickerState {
                value: self
                    .default_value
                    .clone()
                    .or_else(|| self.models.first().map(|model| model.id.clone())),
                active: None,
                scroll: ScrollHandle::new(),
                panel_scroll: ScrollHandle::new(),
                reveal: Cell::new(false),
                settings: Vec::new(),
                open: false,
                focus: cx.focus_handle(),
                search,
                enter,
                _search_events: search_events,
            }
        });
        let (kept_value, active, kept_settings, focus, search) = state.update(cx, |state, _| {
            // Settings added since the last draw start from their defaults.
            for setting in self.settings.iter().skip(state.settings.len()) {
                state
                    .settings
                    .push((setting.default_on, setting.default_level));
            }
            (
                state.value.clone(),
                state.active,
                state.settings.clone(),
                state.focus.clone(),
                state.search.clone(),
            )
        });
        let search = self.search.is_some().then_some(search);
        let value = self.value.clone().or(kept_value);
        let chosen = self
            .models
            .iter()
            .position(|model| Some(&model.id) == value.as_ref());
        let switched: Vec<(bool, usize)> = self
            .settings
            .iter()
            .zip(kept_settings)
            .map(|(setting, (on, level))| {
                (
                    setting_on(setting, on),
                    setting
                        .level
                        .unwrap_or(level)
                        .min(setting.levels.len().saturating_sub(1)),
                )
            })
            .collect();

        let pick: ChangeHandler = {
            let state = state.clone();
            let on_change = self.on_change.clone();
            Rc::new(move |id, window, cx| {
                if value.as_ref() == Some(id) {
                    return;
                }
                state.update(cx, |state, cx| {
                    state.value = Some(id.clone());
                    cx.notify();
                });
                if let Some(handler) = &on_change {
                    handler(id, window, cx);
                }
            })
        };
        let set: SetHandler = {
            let state = state.clone();
            let on_setting_change = self.on_setting_change.clone();
            let ids: Vec<SharedString> = self
                .settings
                .iter()
                .map(|setting| setting.id.clone())
                .collect();
            Rc::new(move |ix, change, window, cx| {
                state.update(cx, |state, cx| {
                    if let Some(kept) = state.settings.get_mut(ix) {
                        match change {
                            SettingChange::Switched(on) => kept.0 = on,
                            SettingChange::Level(level) => kept.1 = level,
                        }
                    }
                    cx.notify();
                });
                if let (Some(handler), Some(id)) = (&on_setting_change, ids.get(ix)) {
                    handler(id, change, window, cx);
                }
            })
        };

        // The caret points the way the menu lies: up while it is open.
        let caret = if state.read(cx).open {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        };
        let trigger = Button::new((self.id.clone(), "trigger"))
            .ghost()
            .small()
            .map(|this| match chosen.and_then(|ix| self.models.get(ix)) {
                Some(model) => this
                    .accessibility_label(format!("Model: {}", model.name))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .when(self.look.tile, |this| {
                                this.child(tile(model, TRIGGER_MARK, cx))
                            })
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .child(model.name.clone()),
                            )
                            .children(self.settings.iter().zip(&switched).filter_map(
                                |(setting, (on, _))| {
                                    let icon = setting.icon.clone().filter(|_| *on)?;
                                    Some(Icon::new(icon).xsmall().text_color(quiet))
                                },
                            ))
                            .when(self.look.caret, |this| {
                                this.child(Icon::new(caret).xsmall().text_color(quiet))
                            }),
                    ),
                None => this.label("Choose a model"),
            });

        // The context column widens the menu rather than squeezing names.
        let width = if self.look.context_column.is_some() {
            320. + CONTEXT_COLUMN
        } else {
            320.
        };
        let menu = Rc::new(Menu {
            id: self.id.clone(),
            look: self.look,
            models: self.models,
            columns: self.columns,
            settings: self.settings,
            switched,
            chosen,
            active,
            state: state.clone(),
            focus: focus.clone(),
            search: search.clone(),
            pick,
            set,
            more: self.more,
        });

        let is_open = state.read(cx).open;
        let search_for_arrow = search.clone();
        let menu_focus = match &search {
            Some(search) => search.focus_handle(cx),
            None => focus.clone(),
        };
        let open_menu: Rc<dyn Fn(&mut Window, &mut App)> = {
            let state = state.clone();
            Rc::new(move |window, cx| {
                // Start on the chosen model, with the keyboard on the list or
                // in the search, which starts empty.
                state.update(cx, |state, cx| {
                    state.open = true;
                    state.active = chosen;
                    state.reveal.set(true);
                    cx.notify();
                });
                match &search {
                    Some(search) => {
                        search.update(cx, |search, cx| search.set_value("", window, cx));
                        search.focus_handle(cx).focus(window, cx);
                    }
                    None => focus.focus(window, cx),
                }
            })
        };
        // The arrow path only opens: the popover then keeps the trigger as
        // the place to return to and moves the keyboard to the tracked
        // list or search itself.
        let open_on_arrow = {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.open = true;
                    state.active = chosen;
                    state.reveal.set(true);
                    cx.notify();
                });
                if let Some(search) = &search_for_arrow {
                    search.update(cx, |search, cx| search.set_value("", window, cx));
                }
            }
        };
        let close_state = state.clone();
        let popover = Popover::new((self.id.clone(), "menu"))
            .anchor(menu_anchor(self.above, self.align_end))
            .trigger(trigger)
            .open(is_open)
            .track_focus(&menu_focus)
            .on_open_change(move |open, window, cx| {
                if *open {
                    open_menu(window, cx);
                } else {
                    close_state.update(cx, |state, cx| {
                        state.open = false;
                        cx.notify();
                    });
                }
            })
            .content(move |_, window, cx| menu.render(window, cx))
            .p_0()
            .w(px(width))
            .refine_style(&self.style);
        // Down or Up on the closed trigger opens the menu, the way a select
        // does. While the menu is open its own list takes the arrows.
        div()
            .id((self.id, "picker"))
            .on_key_down(move |event, window, cx| {
                if is_open || event.keystroke.modifiers.modified() {
                    return;
                }
                if matches!(event.keystroke.key.as_str(), "down" | "up") {
                    open_on_arrow(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(popover)
    }
}
