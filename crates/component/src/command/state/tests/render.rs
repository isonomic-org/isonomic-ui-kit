use super::*;

impl Render for CommandActionsHarness {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let action_events = self.events.clone();
        let propagated_cancel_events = self.events.clone();
        let query_events = self.events.clone();
        let select_events = self.events.clone();
        let confirm_events = self.events.clone();
        let cancel_events = self.events.clone();

        div()
            .size_full()
            .on_action(move |_: &OpenTestItem, _, _| {
                action_events.borrow_mut().push("action".into());
            })
            .on_action(move |_: &Cancel, _, _| {
                propagated_cancel_events
                    .borrow_mut()
                    .push("propagated_cancel".into());
            })
            .child(
                Command::new(&self.state)
                    .item(
                        CommandItem::new()
                            .label("Item")
                            .keywords(["needle"])
                            .action(Box::new(OpenTestItem)),
                    )
                    .item(CommandItem::new().label("Item"))
                    .item(
                        CommandItem::new()
                            .label("Item")
                            .action(Box::new(GlobalTestItem)),
                    )
                    .on_query(move |query, _, _| {
                        query_events.borrow_mut().push(format!("query:{query}"));
                    })
                    .on_select(move |index, _, _| {
                        select_events
                            .borrow_mut()
                            .push(format!("select:{}:{}", index.section, index.row));
                    })
                    .on_confirm(move |index, _, _| {
                        confirm_events
                            .borrow_mut()
                            .push(format!("confirm:{}:{}", index.section, index.row));
                    })
                    .on_cancel(move |_, _| {
                        cancel_events.borrow_mut().push("cancel".into());
                    }),
            )
    }
}

impl Render for ReentrantCallbackHarness {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let select_owner = cx.weak_entity();
        let query_owner = cx.weak_entity();
        let confirm_owner = cx.weak_entity();

        Command::new(&self.state)
            .item(CommandItem::new().label("alpha"))
            .item(CommandItem::new().label("beta"))
            .on_select(move |index, _, cx| {
                _ = select_owner.update(cx, |harness, cx| {
                    assert_eq!(harness.state.read(cx).selected_index(), Some(index));
                    harness
                        .events
                        .push(format!("select:{}:{}", index.section, index.row));
                });
            })
            .on_query(move |query, _, cx| {
                _ = query_owner.update(cx, |harness, cx| {
                    assert_eq!(harness.state.read(cx).query(cx).as_ref(), query);
                    harness.events.push(format!("query:{query}"));
                });
            })
            .on_confirm(move |index, _, cx| {
                _ = confirm_owner.update(cx, |harness, cx| {
                    assert_eq!(harness.state.read(cx).selected_index(), Some(index));
                    harness
                        .events
                        .push(format!("confirm:{}:{}", index.section, index.row));
                });
            })
    }
}

impl Render for CommandItemWidthHarness {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let width = self.width.clone();
        let item = self.state.update(cx, |state, cx| {
            state.render_item(self.matched_ix, window, cx)
        });

        div()
            .on_children_prepainted(move |bounds, _, _| width.set(Some(bounds[0].size.width)))
            .child(item)
    }
}

impl Render for CommandOwnedEntriesHarness {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        Command::new(&self.state)
            .searchable(false)
            .item(CommandItem::new().label("alpha"))
            .group(
                CommandGroup::new()
                    .label("Settings")
                    .item(CommandItem::new().label("beta")),
            )
            .separator()
            .item(
                CommandItem::new()
                    .label("custom")
                    .child(|_, _| div().h(px(72.)).child("Custom")),
            )
    }
}

impl Render for CheckIconWidthHarness {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let width = self.width.clone();
        let item = self.state.update(cx, |state, cx| {
            state.update_matches(cx);
            state.render_item(0, window, cx)
        });

        div()
            .on_children_prepainted(move |bounds, _, _| width.set(Some(bounds[0].size.width)))
            .child(item)
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child((self.command)(&self.state).max_h(px(200.)))
    }
}

impl Render for HeaderFooterHarness {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let header_calls = self.header_calls.clone();
        let header_matched_count = self.header_matched_count.clone();
        let footer_calls = self.footer_calls.clone();
        let footer_matched_count = self.footer_matched_count.clone();

        div().size_full().child(
            Command::new(&self.state)
                .items([
                    CommandItem::new().label("Calendar"),
                    CommandItem::new().label("Calculator"),
                ])
                .max_h(px(200.))
                .header(move |state, _, _| {
                    header_calls.set(header_calls.get() + 1);
                    header_matched_count.set(Some(state.matched_count()));
                    div()
                })
                .footer(move |state, _, _| {
                    footer_calls.set(footer_calls.get() + 1);
                    footer_matched_count.set(Some(state.matched_count()));
                    div()
                }),
        )
    }
}

impl Render for PaddedHarness {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Command::new(&self.state)
                .item(
                    CommandItem::new()
                        .label("fixed")
                        .child(|_, _| div().h(px(32.))),
                )
                .max_h(px(200.))
                .p_4(),
        )
    }
}

impl Render for WrappingHarness {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div().size_full().child(
            div().w(self.width).child(
                Command::new(&self.state)
                    .item(CommandItem::new().label("wrapped").child(|_, _| {
                        div()
                            .w_full()
                            .child("A command row whose content wraps at narrow list widths")
                    }))
                    .max_h(px(200.))
                    .when(self.no_wrap, |this| this.whitespace_nowrap()),
            ),
        )
    }
}
