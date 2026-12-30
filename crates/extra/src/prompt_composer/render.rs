use super::*;

impl Render for PromptComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let corner_lg = corner::lg(cx);
        let corner_sm = corner::sm(cx);
        let corner_full = corner::full(cx);
        // The comfortable Send square: 9px at the default 6px radius.
        let corner_send = corner::md(cx) * 1.5;
        let theme = cx.theme();
        let fill = theme.background;
        let line = theme.border;
        let quiet = theme.muted_foreground;
        let danger = theme.danger;
        // The composer's corners are rounder than a card's.
        let radius = composer_radius(theme.radius_lg);
        let focused = self.field.focus_handle(cx).contains_focused(window, cx);

        let text = self.field.read(cx).value();
        let over = self.over_limit(&text);
        let sendable = can_send(&text, &self.attachments, over) && !self.disabled;
        let left = chars_left(&text, self.max_chars);
        let disabled = self.disabled;
        let readonly = self.readonly;
        let entity = cx.entity();

        let menu = (self.query.is_some() && !self.suggestions.is_empty()).then(|| {
            let highlight = self.highlight;
            let chip = theme.muted;
            let trigger = self.query.map(|(trigger, _)| trigger);
            v_flex()
                .id("suggestions")
                .role(Role::ListBox)
                .aria_label(match trigger {
                    Some(SuggestTrigger::Slash) => "Commands",
                    _ => "Mentions",
                })
                .mx_1()
                .p_1()
                .gap_0p5()
                .max_h(px(220.))
                .overflow_y_scroll()
                .rounded(theme.radius)
                .border_1()
                .border_color(line)
                .children(self.suggestions.iter().enumerate().map(|(ix, choice)| {
                    let on = ix == highlight;
                    h_flex()
                        .id(ElementId::Name(format!("suggestion-{ix}").into()))
                        .role(Role::ListBoxOption)
                        .aria_label(choice.menu_label())
                        .aria_selected(on)
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(theme.radius)
                        .cursor_pointer()
                        .when(!on, |this| this.press_tint(cx))
                        .when(on, |this| this.bg(chip))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.accept(ix, window, cx)),
                        )
                        .child(div().font_medium().child(choice.label.clone()))
                        .children(
                            choice
                                .note
                                .clone()
                                .map(|note| div().text_caption().text_color(quiet).child(note)),
                        )
                }))
        });

        let chips: Vec<_> = self
            .attachments
            .clone()
            .iter()
            .map(|attachment| self.chip(attachment, cx).into_any_element())
            .collect();

        let comfortable = self.comfortable;
        let square = move |button: Button| {
            if comfortable {
                button
            } else {
                button
                    .size(px(TOOL_BUTTON))
                    .rounded(corner_lg)
                    .icon_size(isonomic_ui::component::Size::Medium)
            }
        };
        let kinds = self.attach;
        let active = self.active_kinds();
        let plus = kinds.any().then(|| {
            Button::new("attach")
                .ghost()
                .small()
                .map(square)
                .icon(IconName::Plus)
                .disabled(!active.any())
                .tooltip("Add files and more")
                .accessibility_label("Add files and more")
                .dropdown_menu({
                    let entity = entity.clone();
                    move |mut menu, _, _| {
                        for kind in [AttachKind::Files, AttachKind::Images] {
                            if !kinds.allows(kind) {
                                continue;
                            }
                            let item = match kind {
                                AttachKind::Files => {
                                    PopupMenuItem::new("Add files").icon(IconName::File)
                                }
                                AttachKind::Images => {
                                    PopupMenuItem::new("Add photos and screenshots")
                                        .icon(isonomic_ui::assets::IconName::Image)
                                }
                            };
                            let entity = entity.clone();
                            menu = menu.item(item.on_click(move |_, _, cx| {
                                entity.update(cx, |this, cx| {
                                    if this.active_kinds().allows(kind) {
                                        cx.emit(PromptComposerEvent::Attach(kind));
                                    }
                                })
                            }));
                        }
                        menu
                    }
                })
        });

        let comfortable = self.comfortable;
        let below = self.apps_below;
        let folder = (!self.folders.is_empty()).then(|| {
            let current = self
                .folder
                .as_ref()
                .and_then(|id| self.folders.iter().find(|folder| &folder.id == id))
                .map(|folder| folder.label.clone())
                .unwrap_or_else(|| "No folder".into());
            let folders = self.folders.clone();
            let selected = self.folder.clone();
            let entity = entity.clone();
            Button::new("folder")
                .ghost()
                .map(|b| if comfortable { b } else { b.small() })
                .disabled(disabled)
                .icon(Icon::new(CatalogIcon::FolderFilled).text_color(cx.theme().blue))
                .map(|b| comfortable_label(b, current.clone(), comfortable))
                .accessibility_label(format!("Working folder: {current}"))
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu.label("Working folder");
                    for folder in &folders {
                        let entity = entity.clone();
                        let id = folder.id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(folder.menu_label())
                                .checked(selected.as_ref() == Some(&folder.id))
                                .on_click(move |_, _, cx| {
                                    let id = id.clone();
                                    entity.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::SelectFolder(id))
                                    })
                                }),
                        );
                    }
                    menu
                })
        });

        let apps = (!self.apps.is_empty()).then(|| {
            let on = self.apps.iter().filter(|(_, on)| *on).count();
            let apps = self.apps.clone();
            let entity = entity.clone();
            let label = format!("Apps {on}/{}", apps.len());
            // In the tray under the composer the apps read as an invitation
            // with a small mark for each app that is on.
            let marks: Vec<SharedString> = apps
                .iter()
                .filter(|(_, on)| *on)
                .map(|(app, _)| {
                    app.label
                        .chars()
                        .next()
                        .map(String::from)
                        .unwrap_or_default()
                        .into()
                })
                .collect();
            let chip = cx.theme().muted;
            let ink = cx.theme().foreground;
            Button::new("apps")
                .ghost()
                .map(|b| if comfortable { b } else { b.small() })
                .disabled(disabled)
                .map(|b| {
                    if below {
                        b.child(
                            h_flex()
                                .gap_2()
                                .child(
                                    div()
                                        .when(comfortable, |d| d.text_lead())
                                        .child("Connect apps"),
                                )
                                .child(h_flex().gap_1().children(marks.into_iter().map(|mark| {
                                    div()
                                        .size(px(16.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(corner_sm)
                                        .bg(chip)
                                        .text_size(px(10.))
                                        .font_weight(isonomic_ui::FontWeight::SEMIBOLD)
                                        .text_color(ink)
                                        .child(mark)
                                }))),
                        )
                    } else {
                        b.icon(IconName::LayoutDashboard)
                            .map(|b| comfortable_label(b, label.into(), comfortable))
                    }
                })
                .accessibility_label(format!("Apps, {on} of {} on", apps.len()))
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu.label("Apps the assistant may use");
                    for (app, is_on) in &apps {
                        let entity = entity.clone();
                        let id = app.id.clone();
                        let next = !is_on;
                        menu = menu.item(
                            PopupMenuItem::new(app.menu_label())
                                .checked(*is_on)
                                .on_click(move |_, _, cx| {
                                    let id = id.clone();
                                    entity.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::ToggleApp { id, on: next })
                                    })
                                }),
                        );
                    }
                    menu
                })
        });

        let model = (!self.models.is_empty()).then(|| {
            let current = self
                .model
                .as_ref()
                .and_then(|id| self.models.iter().find(|model| &model.id == id))
                .map(|model| model.label.clone())
                .unwrap_or_else(|| "Model".into());
            let models = self.models.clone();
            let selected = self.model.clone();
            let entity = entity.clone();
            Button::new("model")
                .ghost()
                .map(|b| if comfortable { b } else { b.small() })
                .when(!comfortable, |this| this.h(px(TOOL_BUTTON)))
                .disabled(disabled)
                .map(|b| comfortable_label(b, current.clone(), comfortable))
                .dropdown_caret(true)
                .accessibility_label(format!("Model: {current}"))
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu.label("Model");
                    for model in &models {
                        let entity = entity.clone();
                        let id = model.id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(model.menu_label())
                                .checked(selected.as_ref() == Some(&model.id))
                                .on_click(move |_, _, cx| {
                                    let id = id.clone();
                                    entity.update(cx, |_, cx| {
                                        cx.emit(PromptComposerEvent::SelectModel(id))
                                    })
                                }),
                        );
                    }
                    menu
                })
        });

        let listening = self.listening;
        let mic = self.dictation.then(|| {
            let button = Button::new("dictate")
                .small()
                .map(square)
                .icon(IconName::Mic)
                .disabled(disabled)
                .map(|this| {
                    if listening {
                        this.danger()
                    } else {
                        this.ghost()
                    }
                })
                .tooltip(if listening {
                    "Stop dictating"
                } else {
                    "Dictate"
                })
                .accessibility_label(if listening {
                    "Stop dictating"
                } else {
                    "Dictate"
                })
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(PromptComposerEvent::Dictate(!listening))
                }));
            if listening && !cx.reduce_motion() {
                div()
                    .child(button)
                    .with_animation(
                        "listening",
                        Animation::new(std::time::Duration::from_millis(1200)).repeat(),
                        |this, time| {
                            let wave = (time * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                            this.opacity(0.65 + 0.35 * wave)
                        },
                    )
                    .into_any_element()
            } else {
                button.into_any_element()
            }
        });

        let comfortable = self.comfortable;
        // 32 px squares with 9 px corners in the comfortable size; otherwise
        // 28 px squares with 8 px corners. Both carry a 16 px glyph.
        let round = move |button: Button| {
            if comfortable {
                button
                    .size(px(32.))
                    .rounded(corner_send)
                    .icon_size(isonomic_ui::component::Size::Medium)
            } else {
                button
                    .size(px(TOOL_BUTTON))
                    .rounded(corner_lg)
                    .icon_size(isonomic_ui::component::Size::Medium)
            }
        };
        let (idle_fill, idle_ink) = idle_send_colors(cx);
        let send = if self.busy {
            // A round button in ink with a small filled square, in both
            // sizes: never a white box that reads as a checkbox.
            let size = if comfortable { 32. } else { TOOL_BUTTON };
            Button::new("stop")
                .small()
                .primary()
                .icon(Icon::new(CatalogIcon::SquareSolid).size(px(10.)))
                .tooltip("Stop  Esc")
                .accessibility_label("Stop the answer")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PromptComposerEvent::Stop)))
                .size(px(size))
                .rounded(corner_full)
        } else {
            Button::new("send")
                .small()
                .map(|this| {
                    // With nothing to send it is a quiet grey square, not a
                    // faded black one. It skips the 40% disabled fade: a
                    // faded arrow falls below 3:1. Both sizes wait this way.
                    if sendable {
                        this.primary()
                    } else {
                        this.ghost().bg(idle_fill).text_color(idle_ink).opacity(1.)
                    }
                })
                .icon(IconName::ArrowUp)
                .disabled(!sendable)
                .tooltip("Send  \u{21b5}")
                .accessibility_label("Send")
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
        };
        let send = if self.busy { send } else { round(send) };
        // While busy with queueing on, a message can wait its turn.
        let queue_button = (self.busy && self.queue_while_busy && sendable).then(|| {
            Button::new("queue")
                .small()
                .ghost()
                .icon(IconName::Plus)
                .label("Queue")
                .tooltip("Send when the answer is done  \u{21b5}")
                .accessibility_label("Queue this message")
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
        });
        let modes = self.render_modes(cx);
        let tray = self.render_tray(window, cx);
        let queue = self.render_queue(cx);
        // With the pickers below, they leave the toolbar for a tray the
        // composer sits on.
        let below = self.apps_below && (folder.is_some() || apps.is_some());
        let (folder, apps, tray_row) = if below {
            let row = h_flex()
                .h(px(40.))
                .px(px(10.))
                .gap_1()
                .text_color(cx.theme().muted_foreground)
                .children(folder)
                .child(div().flex_1())
                .children(apps);
            (None, None, Some(row))
        } else {
            (folder, apps, None)
        };
        let hairline = isonomic_ui::component::look::ink::hairline(cx);
        let tray_fill = isonomic_ui::component::look::ink::tray(cx);

        let composer = v_flex()
            .id("prompt-composer")
            .key_context("PromptComposer")
            .capture_key_down(cx.listener(Self::capture_key))
            .on_key_down(cx.listener(Self::key_down))
            .when(active.any(), |this| {
                let this = this.can_drop(move |value, _, _| {
                    let Some(paths) = value.downcast_ref::<ExternalPaths>() else {
                        return false;
                    };
                    paths.paths().iter().any(|path| active.accepts(path))
                });
                let this = this.drag_over::<ExternalPaths>(|style, _, _, cx| {
                    style.border_color(cx.theme().ring)
                });
                this.on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    let kinds = this.active_kinds();
                    let files: Vec<_> = paths
                        .paths()
                        .iter()
                        .filter(|path| kinds.accepts(path))
                        .cloned()
                        .collect();
                    if !files.is_empty() {
                        cx.emit(PromptComposerEvent::DropFiles(files));
                    }
                }))
            })
            .w_full()
            // Compact: 92 px with one line. The text starts 14 px in, in line
            // with the tools under it, and its line 10 px down; 10 px at the
            // sides of the tools and below them.
            .gap(px(18.))
            .pt(px(8.))
            .px(px(10.))
            .pb(px(10.))
            .when_some(self.min_height, |this, height| this.min_h(height))
            .when(comfortable, |this| {
                this.gap(px(14.))
                    .pt(px(14.))
                    .pr(px(12.))
                    .pb(px(10.))
                    .pl(px(16.))
            })
            .rounded(radius)
            .bg(fill)
            .text_body()
            .line_height(relative(1.5))
            // The composer is a field: its ring firms while it holds the caret,
            // a full pixel unless the caller asked for a quiet focus.
            .shadow(match (focused, self.quiet_focus) {
                (true, false) => isonomic_ui::component::look::surface::field_focus(cx),
                // Quiet: barely firmer than at rest, never the hover edge.
                (true, true) => isonomic_ui::component::look::surface::resting_hover(cx),
                (false, _) => resting_shadow(cx),
            })
            // Over the pointer, an idle composer firms its edge as a field does.
            .when(!focused && !disabled, |this| {
                let firm = isonomic_ui::component::look::surface::field_hover(cx);
                this.hover(move |style| style.shadow(firm))
            })
            .when(disabled, |this| this.opacity(0.6))
            .children(self.above.clone())
            .children(queue)
            .children(tray)
            .when(!chips.is_empty(), |this| {
                this.child(h_flex().flex_wrap().gap_1p5().px_1().pt_1().children(chips))
            })
            .children(menu)
            .child(
                // In the comfortable size the field is exactly one line high
                // when empty, so the whole composer is 100 px; it grows with
                // the text as before.
                // The small field has 2 px above and below one line of text and
                // 8 px at the sides, which the wrapper takes back so the text
                // starts at the composer's own padding.
                div()
                    .flex_1()
                    .when(!comfortable, |this| this.mx(px(-4.)))
                    .when(comfortable, |this| this.mx(px(-8.)))
                    .child(
                        Textarea::new(&self.field)
                            .appearance(false)
                            // The roomier size writes larger, on a 24 px
                            // line, so the empty composer is 100 high.
                            .map(|t| {
                                if comfortable {
                                    t.text_lead()
                                } else {
                                    t.small()
                                }
                            })
                            .disabled(disabled || readonly)
                            .when(!disabled && !readonly, |field| {
                                field.on_paste(move |item, _, cx| {
                                    entity.update(cx, |this, cx| {
                                        this.paste_attachments(item.entries(), cx)
                                    })
                                })
                            })
                            .aria_label("Message"),
                    ),
            )
            .child(
                // Two groups that wrap: in a narrow column the model, the
                // microphone and Send drop to a second line instead of
                // running past the edge.
                h_flex()
                    .flex_wrap()
                    .gap_1()
                    .when(comfortable, |this| this.min_h(px(32.)))
                    .child(
                        h_flex()
                            .gap_1()
                            .children(plus)
                            .children(modes)
                            .children(self.leading.clone())
                            .children(folder)
                            .children(apps),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .ml_auto()
                            .gap_1()
                            .children(left.map(|left| {
                                div()
                                    .flex_none()
                                    .px_1()
                                    .text_caption()
                                    .text_color(if left < 0 { danger } else { quiet })
                                    .child(left.to_string())
                            }))
                            .children(self.trailing.clone())
                            .children(model)
                            .children(mic)
                            .children(queue_button)
                            .child(send),
                    ),
            );
        match tray_row {
            Some(row) => v_flex()
                .w_full()
                .rounded(radius)
                .border_1()
                .border_color(hairline)
                .bg(tray_fill)
                .child(composer)
                .child(row)
                .into_any_element(),
            None => composer.into_any_element(),
        }
    }
}
