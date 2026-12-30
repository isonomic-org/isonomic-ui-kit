// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;
use serde::Deserialize;

use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable, Size,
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

fn tab_columns(width: Pixels) -> usize {
    if width < px(720.) { 2 } else { usize::MAX }
}

// Keep each row a complete tab bar. Its local indices map back to the
// original list so resizing does not change the selection.
fn tab_rows(
    id: &'static str,
    tabs: Vec<Tab>,
    selected: usize,
    columns: usize,
) -> impl Iterator<Item = (usize, TabBar)> {
    let count = tabs.len();
    let columns = columns.min(count.max(1));
    let mut tabs = tabs.into_iter();
    (0..count).step_by(columns).map(move |start| {
        let bar = if count <= columns {
            TabBar::new(id)
        } else {
            TabBar::new((id, start))
        };
        let mut bar = bar.children(tabs.by_ref().take(columns));
        if (start..(start + columns).min(count)).contains(&selected) {
            bar = bar.selected_index(selected - start);
        }
        (start, bar)
    })
}

const LABELS: [&str; 8] = [
    "Account",
    "Profile",
    "Documents",
    "Mail",
    "Appearance",
    "Settings",
    "About",
    "License",
];

fn text_tabs(long_title: bool) -> Vec<Tab> {
    LABELS
        .into_iter()
        .enumerate()
        .map(|(ix, label)| {
            let title = if long_title && ix == 2 {
                "Documents & Files"
            } else {
                label
            };
            Tab::new().label(title).disabled(ix == 1)
        })
        .collect()
}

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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let max_width = MAX_WIDTHS[self.max_width_ix].map(px);
        let columns = tab_columns(window.viewport_size().width);
        let size = self.size;
        let menu = self.menu;
        let cx = &*cx;
        let rows = |id, tabs, configurable: bool| {
            tab_rows(id, tabs, self.active_tab_ix, columns).map(move |(start, bar)| {
                let bar = bar
                    .w_full()
                    .with_size(size)
                    .when(configurable, |bar| {
                        bar.menu(menu)
                            .when_some(max_width, |bar, width| bar.max_width(width))
                    })
                    .on_click(cx.listener(move |this, ix: &usize, window, cx| {
                        this.set_active_tab(start + *ix, window, cx);
                    }));
                (start, bar)
            })
        };

        let inbox_rows = |id| {
            tab_rows(
                id,
                vec![
                    Tab::new().label("To review").count(12),
                    Tab::new().label("Waiting").count(3),
                    Tab::new().label("Archived").count(1280),
                    Tab::new().label("Drafts"),
                ],
                self.inbox_tab_ix,
                columns,
            )
            .map(|(start, bar)| {
                bar.with_size(size)
                    .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                        this.inbox_tab_ix = start + *ix;
                        cx.notify();
                    }))
            })
        };
        let max_width_label = |width: Option<f32>| match width {
            Some(width) => format!("{width:.0}px"),
            None => "Unlimited".into(),
        };

        let standard = section("Tabs")
            .w_full()
            .children(rows("tabs", text_tabs(false), true).map(|(start, bar)| {
                bar.border_t_1()
                    .border_color(cx.theme().border)
                    .when(start == 0, |bar| {
                        bar.prefix(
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
                    })
                    .when(start + columns >= LABELS.len(), |bar| {
                        bar.suffix(
                            h_flex()
                                .mx_1()
                                .child(Button::new("inbox").ghost().xsmall().icon(IconName::Inbox))
                                .child(
                                    Button::new("more")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Ellipsis),
                                ),
                        )
                    })
            }));
        let underline = section("Underline Tabs").w_full().children(
            rows(
                "underline",
                LABELS.into_iter().map(Tab::from).collect(),
                true,
            )
            .map(|(_, bar)| bar.underline()),
        );
        let pill = section("Pill Tabs")
            .w_full()
            .children(rows("pill", text_tabs(true), true).map(|(_, bar)| bar.pill()));
        let outline = section("Outline Tabs")
            .w_full()
            .children(rows("outline", text_tabs(true), true).map(|(_, bar)| bar.outline()));
        let segmented = section("Segmented Tabs").w_full().children(
            rows(
                "segmented",
                vec![
                    Tab::from(IconName::Bot).aria_label("Assistant"),
                    Tab::from(IconName::Calendar).aria_label("Calendar"),
                    Tab::from(IconName::Map).aria_label("Map"),
                    Tab::from("Appearance"),
                    Tab::from("Settings"),
                    Tab::from("About"),
                    Tab::from("License"),
                ],
                true,
            )
            .map(|(_, bar)| bar.segmented()),
        );
        let outlined = section("Segmented Tabs, outlined").w_full().children(
            rows(
                "segmented-outlined",
                ["Account", "Workspace", "Billing", "Members"]
                    .into_iter()
                    .map(Tab::from)
                    .collect(),
                false,
            )
            .map(|(_, bar)| bar.segmented_outlined()),
        );
        let window_tabs = section("Window Tabs").w_full().child(
            v_flex()
                .w_full()
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius_lg)
                .overflow_hidden()
                .children(
                    tab_rows(
                        "window-tabs",
                        self.window_tabs.iter().copied().map(Tab::from).collect(),
                        self.window_tab_ix,
                        columns,
                    )
                    .map(|(start, bar)| {
                        bar.w_full()
                            .window()
                            .px_2()
                            .py(px(6.))
                            .bg(cx.theme().title_bar)
                            .with_size(self.size)
                            .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                                this.window_tab_ix = start + *ix;
                                cx.notify();
                            }))
                            .on_close(cx.listener(move |this, ix: &usize, _, cx| {
                                if this.window_tabs.len() > 1 {
                                    this.window_tabs.remove(start + *ix);
                                    if this.window_tab_ix >= this.window_tabs.len()
                                        || this.window_tab_ix > start + *ix
                                    {
                                        this.window_tab_ix = this.window_tab_ix.saturating_sub(1);
                                    }
                                    cx.notify();
                                }
                            }))
                    }),
                )
                .child(
                    div()
                        .h(px(96.))
                        .p_4()
                        .bg(cx.theme().background)
                        .child(self.window_tabs[self.window_tab_ix]),
                ),
        );
        let folder = section("Folder Tabs").w_full().child(
            v_flex()
                .w_full()
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius_lg)
                .overflow_hidden()
                .children(
                    rows(
                        "folder",
                        LABELS
                            .into_iter()
                            .map(|label| {
                                Tab::new().label(label).suffix(
                                    Button::new(format!("folder-tab-close-{label}"))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Close),
                                )
                            })
                            .collect(),
                        true,
                    )
                    .map(|(start, bar)| {
                        bar.folder().when(start + columns >= LABELS.len(), |bar| {
                            bar.suffix(
                                Button::new("folder-new-tab")
                                    .ghost()
                                    .xsmall()
                                    .mx_1()
                                    .icon(IconName::Plus),
                            )
                        })
                    }),
                )
                .child(div().h_20().bg(cx.theme().tab_active)),
        );
        let dynamic = section("Dynamic Tabs")
            .description("Tabs can be added, removed, and composed with prefix and suffix content.")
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
                    .child(
                        Button::new("remove-tab")
                            .label("Remove Last")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.remove_last_dynamic_tab(window, cx);
                            })),
                    ),
            )
            .children(
                tab_rows(
                    "segmented-dynamic",
                    self.dynamic_tabs
                        .iter()
                        .map(|id| {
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
                        })
                        .collect(),
                    self.dynamic_active_tab_ix,
                    columns,
                )
                .map(|(start, bar)| {
                    bar.when(self.dynamic_tabs.len() <= columns, |bar| {
                        bar.track_scroll(&self.dynamic_scroll_handle)
                    })
                    .w_full()
                    .segmented()
                    .with_size(self.size)
                    .when_some(max_width, |this, max_width| this.max_width(max_width))
                    .on_click(cx.listener(
                        move |this, ix: &usize, window, cx| {
                            this.set_dynamic_active_tab(start + *ix, window, cx);
                        },
                    ))
                }),
            );
        v_flex()
            .w_full()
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
            .child(standard)
            .child(underline)
            .child(pill)
            .child(outline)
            .child(segmented)
            .child(outlined)
            .child(window_tabs)
            .child(folder)
            .child(dynamic)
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
                            .children(inbox_rows("inbox-tabs").map(TabBar::underline))
                            .children(inbox_rows("inbox-tabs-segmented").map(TabBar::segmented))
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
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn narrow_rows_cover_every_pair_and_desktop_keeps_one_row() {
        let rows = |width| {
            tab_rows("tabs", text_tabs(false), 3, tab_columns(px(width)))
                .map(|(start, _)| start)
                .collect::<Vec<_>>()
        };
        assert_eq!(rows(360.), vec![0, 2, 4, 6]);
        assert_eq!(rows(960.), vec![0]);
        assert_eq!(rows(1440.), vec![0]);
    }
}
