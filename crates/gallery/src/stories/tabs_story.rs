// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;
use serde::Deserialize;

use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable, Size,
    button::{Button, ButtonGroup, ButtonVariants},
    h_flex,
    tab::{Tab, TabBar, TabPanels},
    v_flex,
};

use crate::{ChangeStorySize, section, story_toolbar};

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = tabs_story, no_json)]
struct ToggleMoreMenu;

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = tabs_story, no_json)]
struct SetMaxTabWidth(usize);

/// The max tab widths to choose from in the story, `None` leaves tabs uncapped.
const MAX_WIDTHS: [Option<f32>; 5] = [None, Some(60.), Some(90.), Some(120.), Some(160.)];

pub struct TabsStory {
    focus_handle: FocusHandle,
    active_tab_ix: usize,
    dynamic_active_tab_ix: usize,
    dynamic_tabs: Vec<usize>,
    dynamic_next_tab_id: usize,
    dynamic_scroll_handle: ScrollHandle,
    size: Size,
    menu: bool,
    max_width_ix: usize,
    inbox_tab_ix: usize,
    window_tabs: Vec<&'static str>,
    window_tab_ix: usize,
}

impl super::Story for TabsStory {
    fn title() -> &'static str {
        "Tabs"
    }

    fn description() -> &'static str {
        "Switches between views that share one place, one at a time."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl TabsStory {
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }

    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            active_tab_ix: 0,
            dynamic_active_tab_ix: 0,
            dynamic_tabs: vec![0, 1, 2],
            dynamic_next_tab_id: 3,
            dynamic_scroll_handle: ScrollHandle::new(),
            window_tabs: vec!["Home", "Wallet", "Activity", "Settings"],
            window_tab_ix: 0,
            size: Size::default(),
            menu: false,
            max_width_ix: 0,
            inbox_tab_ix: 0,
        }
    }

    fn set_active_tab(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) {
        self.active_tab_ix = ix;
        cx.notify();
    }

    fn set_dynamic_active_tab(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) {
        self.dynamic_active_tab_ix = ix;
        cx.notify();
    }

    fn add_dynamic_tab(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let id = self.dynamic_next_tab_id;
        self.dynamic_next_tab_id += 1;
        self.dynamic_tabs.push(id);
        self.dynamic_active_tab_ix = self.dynamic_tabs.len() - 1;
        self.dynamic_scroll_handle
            .scroll_to_item(self.dynamic_active_tab_ix);
        cx.notify();
    }

    fn remove_last_dynamic_tab(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.dynamic_tabs.len() <= 1 {
            return;
        }

        self.dynamic_tabs.pop();
        if self.dynamic_active_tab_ix >= self.dynamic_tabs.len() {
            self.dynamic_active_tab_ix = self.dynamic_tabs.len() - 1;
        }
        cx.notify();
    }
}

impl Focusable for TabsStory {
    fn focus_handle(&self, _: &isonomic_ui::App) -> isonomic_ui::FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TabsStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let max_width = MAX_WIDTHS[self.max_width_ix].map(px);
        let max_width_label = |width: Option<f32>| match width {
            Some(width) => format!("{width:.0}px"),
            None => "Unlimited".into(),
        };

        v_flex()
            .w_full()
            .min_w_0()
            .gap_3()
            .on_action(cx.listener(|this, action: &ChangeStorySize, _, cx| {
                this.size = action.0;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleMoreMenu, _, cx| {
                this.menu = !this.menu;
                cx.notify();
            }))
            .on_action(cx.listener(|this, action: &SetMaxTabWidth, _, cx| {
                this.max_width_ix = action.0;
                cx.notify();
            }))
            .child(
                story_toolbar(self.size)
                    .dropdown_child(
                        Button::new("tabs-max-width").label(format!(
                            "Max width: {}",
                            max_width_label(MAX_WIDTHS[self.max_width_ix])
                        )),
                        {
                            let max_width_ix = self.max_width_ix;
                            move |menu, _, _| {
                                MAX_WIDTHS
                                    .iter()
                                    .enumerate()
                                    .fold(menu, |menu, (ix, width)| {
                                        menu.menu_with_check(
                                            max_width_label(*width),
                                            ix == max_width_ix,
                                            Box::new(SetMaxTabWidth(ix)),
                                        )
                                    })
                            }
                        },
                    )
                    .dropdown_child(Button::new("tabs-options").label("Options"), {
                        let menu = self.menu;
                        move |popup, _, _| {
                            popup.menu_with_check("More menu", menu, Box::new(ToggleMoreMenu))
                        }
                    }),
            )
            .child(
                section("Tabs").w_full().child(
                    TabBar::new("tabs")
                        .min_w_0()
                        .w_full()
                        .with_size(self.size)
                        .menu(self.menu)
                        .when_some(max_width, |this, max_width| this.max_width(max_width))
                        .selected_index(self.active_tab_ix)
                        .on_click(cx.listener(|this, ix: &usize, window, cx| {
                            this.set_active_tab(*ix, window, cx);
                        }))
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .prefix(
                            h_flex()
                                .mx_1()
                                .child(
                                    Button::new("back")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ArrowLeft),
                                )
                                .child(
                                    Button::new("forward")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ArrowRight),
                                ),
                        )
                        .child(
                            Tab::new()
                                .label("Account")
                                .when(cfg!(test), |this| {
                                    this.debug_selector(|| "tabs-account".into())
                                }),
                        )
                        .child(Tab::new().label("Profile").disabled(true))
                        .child(Tab::new().label("Documents"))
                        .child(Tab::new().label("Mail"))
                        .child(Tab::new().label("Appearance"))
                        .child(Tab::new().label("Settings"))
                        .child(Tab::new().label("About"))
                        .child(Tab::new().label("License"))
                        .suffix(
                            h_flex()
                                .when(cfg!(test), |this| {
                                    this.debug_selector(|| "tabs-suffix".into())
                                })
                                .mx_1()
                                .child(Button::new("inbox").ghost().xsmall().icon(IconName::Inbox))
                                .child(
                                    Button::new("more")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Ellipsis),
                                ),
                        ),
                ),
            )
            .child(
                section("Underline Tabs").w_full().child(
                    TabBar::new("underline")
                        .min_w_0()
                        .w_full()
                        .underline()
                        .with_size(self.size)
                        .menu(self.menu)
                        .when_some(max_width, |this, max_width| this.max_width(max_width))
                        .selected_index(self.active_tab_ix)
                        .on_click(cx.listener(|this, ix: &usize, window, cx| {
                            this.set_active_tab(*ix, window, cx);
                        }))
                        .child("Account")
                        .child("Profile")
                        .child("Documents")
                        .child("Mail")
                        .child("Appearance")
                        .child("Settings")
                        .child("About")
                        .child("License"),
                ),
            )
            .child(
                section("Pill Tabs").w_full().child(
                    TabBar::new("pill")
                        .min_w_0()
                        .w_full()
                        .pill()
                        .with_size(self.size)
                        .menu(self.menu)
                        .when_some(max_width, |this, max_width| this.max_width(max_width))
                        .selected_index(self.active_tab_ix)
                        .on_click(cx.listener(|this, ix: &usize, window, cx| {
                            this.set_active_tab(*ix, window, cx);
                        }))
                        .child(Tab::new().label("Account"))
                        .child(Tab::new().label("Profile").disabled(true))
                        .child(Tab::new().label("Documents & Files"))
                        .child(Tab::new().label("Mail"))
                        .child(Tab::new().label("Appearance"))
                        .child(Tab::new().label("Settings"))
                        .child(Tab::new().label("About"))
                        .child(Tab::new().label("License")),
                ),
            )
            .child(
                section("Outline Tabs").w_full().child(
                    TabBar::new("outline")
                        .min_w_0()
                        .w_full()
                        .outline()
                        .with_size(self.size)
                        .menu(self.menu)
                        .when_some(max_width, |this, max_width| this.max_width(max_width))
                        .selected_index(self.active_tab_ix)
                        .on_click(cx.listener(|this, ix: &usize, window, cx| {
                            this.set_active_tab(*ix, window, cx);
                        }))
                        .child(Tab::new().label("Account"))
                        .child(Tab::new().label("Profile").disabled(true))
                        .child(Tab::new().label("Documents & Files"))
                        .child(Tab::new().label("Mail"))
                        .child(Tab::new().label("Appearance"))
                        .child(Tab::new().label("Settings"))
                        .child(Tab::new().label("About"))
                        .child(Tab::new().label("License")),
                ),
            )
            .child(
                section("Segmented Tabs").w_full().child(
                    TabBar::new("segmented")
                        .min_w_0()
                        .w_full()
                        .segmented()
                        .with_size(self.size)
                        .menu(self.menu)
                        .when_some(max_width, |this, max_width| this.max_width(max_width))
                        .selected_index(self.active_tab_ix)
                        .on_click(cx.listener(|this, ix: &usize, window, cx| {
                            this.set_active_tab(*ix, window, cx);
                        }))
                        .child(Tab::from(IconName::Bot).aria_label("Assistant"))
                        .child(Tab::from(IconName::Calendar).aria_label("Calendar"))
                        .child(Tab::from(IconName::Map).aria_label("Map"))
                        .children(vec!["Appearance", "Settings", "About", "License"]),
                ),
            )
            .child(
                section("Segmented Tabs, outlined").w_full().child(
                    TabBar::new("segmented-outlined")
                        .min_w_0()
                        .w_full()
                        .segmented_outlined()
                        .with_size(self.size)
                        .selected_index(self.active_tab_ix)
                        .on_click(cx.listener(|this, ix: &usize, window, cx| {
                            this.set_active_tab(*ix, window, cx);
                        }))
                        .children(vec!["Account", "Workspace", "Billing", "Members"]),
                ),
            )
            .child(
                section("Window Tabs").w_full().child(
                    v_flex()
                        .w_full()
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded(cx.theme().radius_lg)
                        .overflow_hidden()
                        .child(
                            TabBar::new("window-tabs")
                                .min_w_0()
                                .w_full()
                                .window()
                                .px_2()
                                .py(px(6.))
                                .bg(cx.theme().title_bar)
                                .with_size(self.size)
                                .selected_index(self.window_tab_ix)
                                .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                    this.window_tab_ix = *ix;
                                    cx.notify();
                                }))
                                .on_close(cx.listener(|this, ix: &usize, _, cx| {
                                    if this.window_tabs.len() > 1 {
                                        this.window_tabs.remove(*ix);
                                        if this.window_tab_ix >= this.window_tabs.len()
                                            || this.window_tab_ix > *ix
                                        {
                                            this.window_tab_ix =
                                                this.window_tab_ix.saturating_sub(1);
                                        }
                                        cx.notify();
                                    }
                                }))
                                .children(self.window_tabs.iter().map(|label| Tab::new().label(*label))),
                        )
                        .child(
                            div()
                                .h(px(96.))
                                .p_4()
                                .bg(cx.theme().background)
                                .child(self.window_tabs[self.window_tab_ix]),
                        ),
                ),
            )
            .child(
                section("Folder Tabs").w_full().child(
                    v_flex()
                        .w_full()
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded(cx.theme().radius_lg)
                        .overflow_hidden()
                        .child(
                            TabBar::new("folder")
                                .min_w_0()
                                .w_full()
                                .folder()
                                .with_size(self.size)
                                .menu(self.menu)
                                .when_some(max_width, |this, max_width| this.max_width(max_width))
                                .selected_index(self.active_tab_ix)
                                .on_click(cx.listener(|this, ix: &usize, window, cx| {
                                    this.set_active_tab(*ix, window, cx);
                                }))
                                .children(
                                    [
                                        "Account",
                                        "Profile",
                                        "Documents",
                                        "Mail",
                                        "Appearance",
                                        "Settings",
                                        "About",
                                        "License",
                                    ]
                                    .into_iter()
                                    .map(|label| {
                                        Tab::new().label(label).suffix(
                                            Button::new(format!("folder-tab-close-{label}"))
                                                .ghost()
                                                .xsmall()
                                                .icon(IconName::Close),
                                        )
                                    }),
                                )
                                .suffix(
                                    Button::new("folder-new-tab")
                                        .ghost()
                                        .xsmall()
                                        .mx_1()
                                        .icon(IconName::Plus),
                                ),
                        )
                        .child(div().h_20().bg(cx.theme().tab_active)),
                ),
            )
            .child(
                section("Dynamic Tabs")
                    .description(
                        "Tabs can be added, removed, and composed with prefix and suffix content.",
                    )
                    .w_full()
                    .child(
                        ButtonGroup::new("dynamic-tab-actions")
                            .outline()
                            .compact()
                            .child(
                                Button::new("add-tab")
                                    .label("Add Tab")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.add_dynamic_tab(window, cx);
                                    })),
                            )
                            .child(Button::new("remove-tab").label("Remove Last").on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.remove_last_dynamic_tab(window, cx);
                                }),
                            )),
                    )
                    .child(
                        TabBar::new("segmented-dynamic")
                            .min_w_0()
                            .track_scroll(&self.dynamic_scroll_handle)
                            .w_full()
                            .segmented()
                            .with_size(self.size)
                            .when_some(max_width, |this, max_width| this.max_width(max_width))
                            .selected_index(self.dynamic_active_tab_ix)
                            .on_click(cx.listener(|this, ix: &usize, window, cx| {
                                this.set_dynamic_active_tab(*ix, window, cx);
                            }))
                            .children(self.dynamic_tabs.iter().enumerate().map(|(ix, id)| {
                                let label = format!("Tab {id}");
                                Tab::new()
                                    .px_2()
                                    .prefix(Icon::new(IconName::BookOpen))
                                    .label(label)
                                    .suffix(
                                        Button::new(format!("dynamic-tab-close-{id}"))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Close),
                                    )
                                    .selected(self.dynamic_active_tab_ix == ix)
                            })),
                    ),
            )
            .child(
                section("Counts and panels")
                    .description(
                        "Counts ride inside the tab and the sliding indicator; only the selected \
                         panel is built, and a switch fades the new one in.",
                    )
                    .w_full()
                    .child(
                        v_flex()
                            .w_full()
                            .gap_3()
                            .child(
                                TabBar::new("inbox-tabs")
                                    .min_w_0()
                                    .underline()
                                    .with_size(self.size)
                                    .selected_index(self.inbox_tab_ix)
                                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                        this.inbox_tab_ix = *ix;
                                        cx.notify();
                                    }))
                                    .child(Tab::new().label("To review").count(12))
                                    .child(Tab::new().label("Waiting").count(3))
                                    .child(Tab::new().label("Archived").count(1280))
                                    .child(Tab::new().label("Drafts")),
                            )
                            .child(
                                TabBar::new("inbox-tabs-segmented")
                                    .min_w_0()
                                    .segmented()
                                    .with_size(self.size)
                                    .selected_index(self.inbox_tab_ix)
                                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                        this.inbox_tab_ix = *ix;
                                        cx.notify();
                                    }))
                                    .child(Tab::new().label("To review").count(12))
                                    .child(Tab::new().label("Waiting").count(3))
                                    .child(Tab::new().label("Archived").count(1280))
                                    .child(Tab::new().label("Drafts")),
                            )
                            .child(
                                TabPanels::new("inbox-panels")
                                    .selected_index(self.inbox_tab_ix)
                                    .keep_mounted(true)
                                    .w_full()
                                    .p_3()
                                    .rounded(cx.theme().radius_lg)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .panel("To review", |_, _| {
                                        "Twelve expense reports wait for your approval, the \
                                         oldest from Monday."
                                    })
                                    .panel("Waiting", |_, _| {
                                        "Three reports are back with their owners for receipts."
                                    })
                                    .panel("Archived", |_, _| {
                                        "1,280 reports are archived. Counts over 99 read as 99+."
                                    })
                                    .panel("Drafts", |_, _| "No drafts."),
                            ),
                    ),
            )
            .child(
                section("Filling Space")
                    .description("Segmented tabs can share the available width equally.")
                    .w_full()
                    .child(
                        TabBar::new("flex tabs")
                            .min_w_0()
                            .w_full()
                            .segmented()
                            .with_size(self.size)
                            .when_some(max_width, |this, max_width| this.max_width(max_width))
                            .selected_index(self.active_tab_ix)
                            .on_click(cx.listener(|this, ix: &usize, window, cx| {
                                this.set_active_tab(*ix, window, cx);
                            }))
                            .child(Tab::new().flex_1().label("About"))
                            .child(Tab::new().flex_1().label("Profile")),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::TabsStory;
    use isonomic_ui::{
        Context, Entity, IntoElement, KeyUpEvent, Keystroke, Modifiers, ParentElement as _, Render,
        Styled as _, TestAppContext, Window, div, px,
    };

    struct Panel(Entity<TabsStory>);

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(454.)).child(self.0.clone())
        }
    }

    #[test]
    fn narrow_panel_keeps_one_keyboard_sequence() {
        crate::stories::in_app(check_keyboard_sequence);
    }

    fn check_keyboard_sequence(cx: &mut TestAppContext) {
        let (panel, cx) = cx.add_window_view(|window, cx| Panel(TabsStory::view(window, cx)));
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let account = cx.debug_bounds("tabs-account").unwrap();
        let suffix = cx.debug_bounds("tabs-suffix").unwrap();
        assert!(suffix.right() <= px(454.));
        assert!(suffix.top() < account.bottom() && suffix.bottom() > account.top());
        cx.simulate_click(account.center(), Modifiers::default());

        // Profile is disabled. Arrows move focus and Enter commits the selection.
        for (key, expected) in [("right", 2), ("end", 7), ("home", 0)] {
            cx.simulate_keystrokes(key);
            cx.simulate_keystrokes("enter");
            cx.simulate_event(KeyUpEvent {
                keystroke: Keystroke::parse("enter").unwrap(),
            });
            cx.run_until_parked();
            let selected = panel.read_with(cx, |panel, cx| panel.0.read(cx).active_tab_ix);
            assert_eq!(selected, expected, "after {key}");
        }
    }
}
