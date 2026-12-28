use super::*;

impl CommandState {
    pub(super) fn render_row(
        &self,
        row_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.rows.get(row_ix) {
            None => div().into_any_element(),
            Some(CommandRow::Separator) => div()
                .w_full()
                .py(px(4.))
                .child(div().h(px(1.)).w_full().bg(cx.theme().border))
                .into_any_element(),
            Some(CommandRow::Heading(heading)) => {
                self.heading_row(heading.clone(), cx).into_any_element()
            }
            Some(CommandRow::Item(matched_ix)) => self.render_item(*matched_ix, window, cx),
        }
    }

    /// Render a row the virtual list shows. When an item's keybinding hint no
    /// longer matches the one it was measured with, measure the rows again.
    pub(super) fn render_visible_row(
        &mut self,
        row_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(&CommandRow::Item(matched_ix)) = self.rows.get(row_ix) else {
            return self.render_row(row_ix, window, cx);
        };

        let binding = self.item_binding(matched_ix, window, cx);
        let measured = self
            .measured_bindings
            .get(matched_ix)
            .and_then(Option::as_ref);
        if !self.needs_measure && measured != binding.as_ref().map(KeyHint::keystroke) {
            self.measure_on_next_frame(window, cx);
        }

        self.render_item_with_binding(matched_ix, binding, window, cx)
    }

    pub(super) fn render_item(
        &self,
        matched_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let binding = self.item_binding(matched_ix, window, cx);
        self.render_item_with_binding(matched_ix, binding, window, cx)
    }

    pub(super) fn render_item_with_binding(
        &self,
        matched_ix: usize,
        binding: Option<KeyHint>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.item_at(matched_ix) else {
            return div().into_any_element();
        };

        let disabled = item.is_disabled();
        let selected = self.selected_index == Some(matched_ix) && !disabled;
        let muted_foreground = cx.theme().muted_foreground;
        let icon_color = if selected {
            cx.theme().accent_foreground
        } else {
            muted_foreground
        };
        let content = match &item.content {
            Some(render) => render(window, cx),
            None => h_flex()
                .flex_row_dir(cx)
                .flex_1()
                .gap_2()
                .items_center()
                .when_some(item.icon.clone(), |this, icon| {
                    this.child(icon.size_4().text_color(icon_color))
                })
                .when_some(item.label_text().cloned(), |this, label| {
                    this.child(crate::label::highlight_matches(
                        label,
                        self.highlighted_query(),
                        cx,
                    ))
                })
                .into_any_element(),
        };

        let matched = &self.matched[matched_ix];
        let index_path = matched.index_path;
        let group = self.row_group(matched);
        let links = self.links.clone();

        self.item_row(selected, window, cx)
            .id(index_path)
            .test_support()
            .role(Role::ListBoxOption)
            // The row's text is drawn by a child that isn't an accessibility
            // node, so the row names itself.
            .when_some(item.label_text().cloned(), |this, label| {
                this.aria_label(label)
            })
            .when_some(self.row_description(matched_ix, item), |this, text| {
                this.aria_description(text)
            })
            .aria_selected(selected)
            // Counted from zero; the platform layers add the one.
            .aria_position_in_set(matched_ix)
            // Without a search field the frame around the list holds focus,
            // and the row stands in for it.
            .when(
                selected && !self.model.searchable && self.focus_handle.is_focused(window),
                |this| this.aria_active_descendant(),
            )
            .a11y_synthetic_children(move |builder| {
                links
                    .borrow_mut()
                    .show_row(index_path, group, builder.parent_node());
            })
            .when(disabled, |this| this.text_color(muted_foreground))
            .when(!disabled, |this| {
                this.cursor_default()
                    .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                        if *hovered {
                            this.select(matched_ix, window, cx);
                        }
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.confirm(matched_ix, window, cx);
                    }))
            })
            .child(content)
            .map(|this| match binding {
                Some(binding) => this.child(binding.ms(gpui::Length::Auto, cx)),
                // The binding owns the trailing slot, so only an item without
                // one can show its check there.
                None => this.when(item.checked, |this| {
                    this.child(crate::Sizable::xsmall(
                        Icon::new(IconName::Check).ms(gpui::Length::Auto, cx),
                    ))
                }),
            })
            .into_any_element()
    }

    pub(super) fn render_empty(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(empty) = self.options.empty.as_ref() {
            return empty(self, window, cx);
        }

        let message: SharedString = t!("Command.empty").to_string().into();

        div()
            .py_6()
            .w_full()
            .text_center()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(message)
            .into_any_element()
    }
}

impl Render for CommandState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_placeholder(window, cx);

        if self.needs_measure {
            self.needs_measure = false;
            self.measure_rows(window, cx);
        }

        if let Some(row_ix) = self.pending_scroll.take() {
            self.scroll_handle
                .scroll_to_item(row_ix, ScrollStrategy::Nearest);
        }

        let rows_count = self.rows.len();
        let row_sizes = self.row_sizes.clone();
        let has_rows = rows_count > 0;
        let command_state = cx.entity();
        let links = self.links.clone();
        links
            .borrow_mut()
            .begin_frame(self.navigated.then(|| self.selected_index()).flatten());
        let status = self.status();

        v_flex()
            .id("command")
            .test_support()
            .when(!self.model.searchable, |this| this.role(Role::Group))
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_action_select_up))
            .on_action(cx.listener(Self::on_action_select_down))
            .on_action(cx.listener(Self::on_action_confirm))
            .on_action(cx.listener(Self::on_action_cancel))
            .w_full()
            .overflow_hidden()
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .when(self.options.bordered, |this| {
                this.rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
            })
            .refine_style(&self.options.style)
            .when_some(self.options.header.as_ref(), |this, header| {
                this.child(header(self, window, cx))
            })
            .when(self.model.searchable, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_3()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            Input::new(&self.query_input)
                                .prefix(
                                    Icon::new(IconName::Search)
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .role(Role::EditableComboBox)
                                .a11y_node({
                                    let links = links.clone();
                                    move |builder| {
                                        let key = builder.synthetic_node_id("command-field");
                                        links.borrow_mut().describe_field(
                                            builder.parent_node(),
                                            key,
                                            has_rows,
                                        );
                                    }
                                })
                                .appearance(false)
                                .p_0(),
                        ),
                )
            })
            .child(
                v_flex()
                    .id("command-list-container")
                    .role(Role::Group)
                    .a11y_synthetic_children({
                        let links = links.clone();
                        move |builder| {
                            links
                                .borrow_mut()
                                .note_list(builder.parent_node().children(), has_rows);
                            if let Some(status) = status {
                                let id = builder.synthetic_node_id("command-status");
                                builder.push_child(id, status_node(&status));
                            }
                        }
                    })
                    .relative()
                    .flex_1()
                    // The rows carry their inset on the virtual list itself so
                    // that a mid-scroll clip edge sits flush against the
                    // surrounding dividers; only the empty slot needs the
                    // container padding, and only while it is shown, so a
                    // loading list leaves no blank strip under the query.
                    .when(rows_count == 0 && !self.loading, |this| this.p_1())
                    .on_prepaint({
                        let measure_state = command_state.clone();
                        move |bounds, window, cx| {
                            measure_state.update(cx, |state, cx| {
                                // The list's `p_1` is one quarter rem on each
                                // side. Its rem-dependent padding and inherited
                                // layout-relevant text style participate in
                                // the row-size cache key.
                                let text_style = window.text_style();
                                state.set_list_measurement_key(
                                    ListMeasurementKey {
                                        content_width: (bounds.size.width
                                            - window.rem_size() * 0.5)
                                            .max(px(0.)),
                                        rem_size: window.rem_size(),
                                        line_height: window.line_height(),
                                        text_shape: TextShapeKey {
                                            font_family: text_style.font_family,
                                            font_features: text_style.font_features,
                                            font_fallbacks: text_style.font_fallbacks,
                                            font_size: text_style.font_size,
                                            font_weight: text_style.font_weight,
                                            font_style: text_style.font_style,
                                            white_space: text_style.white_space,
                                            text_overflow: text_style.text_overflow,
                                            line_clamp: text_style.line_clamp,
                                        },
                                    },
                                    window,
                                    cx,
                                )
                            })
                        }
                    })
                    .max_h(self.options.max_h)
                    .overflow_hidden()
                    // While a search is in flight the list is empty because the
                    // answer has not arrived, which is not the same as no match.
                    .when(rows_count == 0 && !self.loading, |this| {
                        this.child(self.render_empty(window, cx))
                    })
                    .when(rows_count > 0, |this| {
                        this.child(
                            v_virtual_list(
                                command_state.clone(),
                                "command-list",
                                row_sizes,
                                move |this, visible_range, window, cx| {
                                    visible_range
                                        .map(|row_ix| this.render_visible_row(row_ix, window, cx))
                                        .collect::<Vec<_>>()
                                },
                            )
                            // Padding on the virtual list acts like CSS
                            // scroll-padding: the scroll ends keep their inset
                            // while scrolled-under rows paint and clip at the
                            // list edge.
                            .p_1()
                            .with_sizing_behavior(ListSizingBehavior::Infer)
                            .track_scroll(&self.scroll_handle)
                            .accessibility(|list| {
                                let links = links.clone();
                                list.role(Role::ListBox)
                                    .aria_size_of_set(self.matched.len())
                                    .a11y_synthetic_children(move |builder| {
                                        let rows = builder.parent_node().children().to_vec();
                                        let runs = links.borrow_mut().note_rows(&rows);
                                        let mut held = Vec::new();
                                        for (range, group, node) in runs {
                                            let id = builder.synthetic_node_id((
                                                "command-group",
                                                group.entry_ix,
                                            ));
                                            if builder.push_child(id, node) {
                                                held.push((range, id));
                                            }
                                        }
                                        builder.parent_node().set_children(regroup(&rows, held));
                                    })
                            })
                            .map(|list| {
                                isonomic_ui_base::ScrollBounce::new(
                                    "command-scroll-bounce",
                                    &self.scroll_handle,
                                    list,
                                )
                                .when_some(self.options.scroll_bounce, |bounce, on| {
                                    bounce.enabled(on)
                                })
                            }),
                        )
                        .child(Scrollbar::vertical(&self.scroll_handle))
                    }),
            )
            .when_some(self.options.footer.as_ref(), |this, footer| {
                this.child(footer(self, window, cx))
            })
            .when(window.is_a11y_active(), |this| {
                // Prepainted last, once this frame's rows are known.
                this.on_prepaint(move |_, window, _| {
                    if links.borrow_mut().wants_frame() {
                        let entity_id = command_state.entity_id();
                        window.on_next_frame(move |_, cx| cx.notify(entity_id));
                    }
                })
            })
    }
}
