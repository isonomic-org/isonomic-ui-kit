use super::*;

impl Render for Commands {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("workspace")
            .test_support()
            .track_focus(&self.focus)
            .size_full()
            .p_4()
            .on_action(cx.listener(|this, _: &Save, _, cx| {
                this.saved = true;
                cx.notify();
            }))
            .on_action(|_: &Unavailable, _, _| panic!("disabled command dispatched"))
            .child(
                Button::new("commands")
                    .label("Commands")
                    .dropdown_menu(|menu, window, cx| {
                        menu.menu_with_disabled("Unavailable", Box::new(Unavailable), true)
                            .menu("Save", Box::new(Save))
                            .submenu("More", window, cx, |menu, _, _| {
                                menu.menu("Save copy", Box::new(Save))
                            })
                            .item(
                                PopupMenuItem::submenu(
                                    "Unavailable submenu",
                                    PopupMenu::build(window, cx, |menu, _, _| {
                                        menu.menu("Unavailable", Box::new(Unavailable))
                                    }),
                                )
                                .disabled(true),
                            )
                            .submenu("More commands", window, cx, |menu, _, _| {
                                menu.menu_with_disabled("Unavailable", Box::new(Unavailable), true)
                                    .menu("Save copy", Box::new(Save))
                            })
                    }),
            )
            .child(div().id("result").test_support().child(if self.saved {
                div().id("saved").test_support().child("Saved")
            } else {
                div().id("unsaved").test_support().child("Unsaved")
            }))
    }
}
impl Render for Placement {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(
                Button::new("placement")
                    .label("Placement")
                    .dropdown_menu(|menu, _, _| {
                        menu.menu_with_check("Left", true, Box::new(Save))
                            .menu_with_check("Right", false, Box::new(Save))
                            .separator()
                            .menu("Reset", Box::new(Save))
                    }),
            )
    }
}
impl Render for ScrollableCommands {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("workspace")
            .test_support()
            .track_focus(&self.focus)
            .size_full()
            .p_4()
            .child(
                Button::new("commands")
                    .label("Commands")
                    .dropdown_menu(|menu, window, cx| {
                        (0..30)
                            .fold(menu.scrollable(true).max_h(px(160.)), |menu, ix| {
                                menu.menu(format!("Item {ix}"), Box::new(Save))
                            })
                            .submenu("More", window, cx, |menu, _, _| {
                                menu.menu("Save copy", Box::new(Save))
                            })
                    }),
            )
    }
}
impl Render for ScrollableOptions {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let checked = self.checked;
        div()
            .size_full()
            .p_4()
            .child(
                Button::new("options")
                    .label("Options")
                    .dropdown_menu(move |menu, _, _| {
                        (0..48).fold(menu.scrollable(true).max_h(px(160.)), |menu, ix| {
                            menu.menu_with_check(
                                format!("Option {ix}"),
                                checked == Some(ix),
                                Box::new(Save),
                            )
                        })
                    }),
            )
    }
}

impl Render for CommandsWithState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.chosen.clone();
        div()
            .size_full()
            .p_4()
            .child(
                Button::new("sort")
                    .label("Sort")
                    .dropdown_menu(move |menu, _, _| {
                        (0..=LAST_COMMAND).fold(
                            menu.scrollable(true)
                                .max_h(px(160.))
                                .open_at_first_item(true),
                            |menu, ix| {
                                if ix == 1 {
                                    return menu.separator();
                                }
                                let chosen = chosen.clone();
                                menu.item(
                                    PopupMenuItem::new(format!("Item {ix}"))
                                        .checked(ix == 30)
                                        .disabled(ix == 0 || ix == LAST_COMMAND)
                                        .on_click(move |_, _, _| chosen.borrow_mut().push(ix)),
                                )
                            },
                        )
                    }),
            )
    }
}

impl Render for MenuWithControl {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (control, heard) = (self.control.clone(), self.heard.clone());
        div()
            .size_full()
            .p_4()
            .child(
                Button::new("view")
                    .label("View")
                    .dropdown_menu(move |menu, _, _| {
                        let (control, heard) = (control.clone(), heard.clone());
                        menu.item(PopupMenuItem::new("First"))
                            .item(PopupMenuItem::element(move |_, _| {
                                let heard = heard.clone();
                                div()
                                    .id("control")
                                    .test_support()
                                    .track_focus(&control)
                                    .size(px(20.))
                                    .on_key_down(move |event, _, _| {
                                        heard.borrow_mut().push(event.keystroke.key.clone())
                                    })
                            }))
                    }),
            )
    }
}

impl Render for ContextMenuInputs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let action_target = self.action_target.clone();
        div()
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("source-menu")
                    .w(px(320.))
                    .child(Textarea::new(&self.source).h(px(120.)))
                    .context_menu(move |menu, window, cx| {
                        menu.when_some(action_target.clone(), |menu, target| {
                            menu.action_context(target)
                        })
                        .menu("Copy", Box::new(Copy))
                        .submenu("More", window, cx, |menu, _, _| {
                            menu.menu("Copy", Box::new(Copy))
                                .menu("Select all", Box::new(SelectAll))
                        })
                    }),
            )
            .child(Input::new(&self.other).id("other-input").w(px(320.)))
            .child(
                div()
                    .id("unrelated-menu")
                    .test_support()
                    .w(px(120.))
                    .h(px(40.))
                    .child("Other commands")
                    .context_menu(|menu, _, _| {
                        menu.item(PopupMenuItem::new("Other").on_click(|_, _, _| {}))
                    }),
            )
    }
}

impl Render for LongPressMenus {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("row")
                    .test_support()
                    .w(px(320.))
                    .h(px(40.))
                    .child("Long press me")
                    .context_menu(|menu, _, _| menu.menu("Copy", Box::new(Copy))),
            )
            .child(
                div()
                    .w(px(320.))
                    .child(Input::new(&self.input).id("row-input"))
                    .context_menu(|menu, _, _| menu.menu("Copy", Box::new(Copy))),
            )
            .child(
                div()
                    .id("text-row")
                    .test_support()
                    .w(px(320.))
                    .h(px(80.))
                    .child(TextView::new(&self.text).selectable(true))
                    .context_menu(|menu, _, _| menu.menu("Copy", Box::new(Copy))),
            )
    }
}

impl Render for NestedContextMenus {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let inner_chosen = self.inner_chosen.clone();
        let outer_chosen = self.outer_chosen.clone();
        div().size_full().p_4().child(
            div()
                .id("card")
                .flex()
                .flex_col()
                .gap_4()
                .w(px(320.))
                .child(
                    div()
                        .id("card-title")
                        .test_support()
                        .h(px(40.))
                        .child("Card"),
                )
                .child(
                    Button::new("share")
                        .label("Share")
                        .context_menu(move |menu, _, _| {
                            let chosen = inner_chosen.clone();
                            menu.item(PopupMenuItem::new("Copy link").on_click(move |_, _, _| {
                                chosen.set(chosen.get() + 1);
                            }))
                        }),
                )
                .context_menu(move |menu, _, _| {
                    let chosen = outer_chosen.clone();
                    menu.item(PopupMenuItem::new("Remove card").on_click(move |_, _, _| {
                        chosen.set(chosen.get() + 1);
                    }))
                }),
        )
    }
}
impl Render for WindowMenu {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let parent_width = self.parent_width;
        let submenu_width = self.submenu_width;
        div()
            .id("window-menu")
            .test_support()
            .size_full()
            .context_menu(move |menu, window, cx| {
                menu.min_w(px(parent_width))
                    .submenu("More", window, cx, move |menu, _, _| {
                        menu.min_w(px(submenu_width))
                            .menu("Save copy", Box::new(Save))
                    })
            })
    }
}
