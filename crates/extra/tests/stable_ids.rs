// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows that a scripted test of a real app has to find by a stable id.

use isonomic_ui::component::sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem};
use isonomic_ui::component::{
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use isonomic_ui::{
    AppContext as _, Bounds, Context, ElementId, Entity, IntoElement, ParentElement as _, Point,
    Render, Role, Styled as _, TestAppContext, Window, WindowBounds, WindowOptions, div, px, size,
    test::TestWindowExt as _,
};
use isonomic_ui_extra::command_palette::{CommandPalette, PaletteCommand};
use isonomic_ui_extra::media_list_row::MediaListRow;
use isonomic_ui_extra::model_picker::{self, ModelOption, ModelPicker};

struct Harness {
    palette: Entity<CommandPalette>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(
                Sidebar::new("chats").collapsible(false).w(px(240.)).child(
                    SidebarGroup::new("Chats").child(
                        SidebarMenu::new()
                            .child(SidebarMenuItem::new("New chat").id("row-new-chat"))
                            .child(
                                SidebarMenuItem::new("March close")
                                    .id("row-chat-42")
                                    .active(true),
                            ),
                    ),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .child(
                        ModelPicker::new("picker")
                            .model(ModelOption::new("small", "Small"))
                            .model(ModelOption::new("medium", "Medium").tagline("Balanced"))
                            .default_value("medium"),
                    )
                    .child(
                        Button::new("more")
                            .label("More")
                            .dropdown_menu(|menu, _, _| {
                                menu.item(PopupMenuItem::new("Rename").id("menu-rename"))
                                    .item(
                                        PopupMenuItem::new("Delete")
                                            .id("menu-delete")
                                            .destructive(),
                                    )
                            }),
                    )
                    .child(self.palette.clone()),
            )
    }
}

#[isonomic_ui::test]
fn rows_are_found_by_their_own_ids(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(900.), px(600.)),
                })),
                ..Default::default()
            },
            cx,
            |window, cx| {
                let palette = cx.new(|cx| {
                    let mut palette = CommandPalette::new(
                        vec![
                            PaletteCommand::new("new", "Actions", "New chat"),
                            PaletteCommand::new("chat-42", "Today", "March close").meta("active"),
                        ],
                        window,
                        cx,
                    );
                    // The same command shows twice: under Recent and under its group.
                    palette.set_recent(vec!["chat-42".into()], cx);
                    palette
                });
                cx.new(|_| Harness { palette })
            },
        )
        .expect("open test window")
        .0
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);

        // Sidebar rows, whatever their place in the menu.
        let row = window.find("row-chat-42");
        assert_eq!(row.role(), Some(Role::TreeItem));
        assert_eq!(row.label(), Some("March close"));
        assert_eq!(row.selected(), Some(true));
        assert_eq!(window.find("row-new-chat").selected(), Some(false));

        // Palette rows by command id, with no index; the meta text on its own.
        let command = window.find(ElementId::Name("command-chat-42".into()));
        assert_eq!(command.role(), Some(Role::ListBoxOption));
        assert_eq!(command.label(), Some("March close"));
        assert_eq!(
            window
                .find(ElementId::Name("command-chat-42-meta".into()))
                .label(),
            Some("active")
        );
        assert!(
            window
                .try_find(ElementId::Name("command-new".into()))
                .is_some()
        );
    })
    .unwrap();

    // Model picker rows by model id, once its menu is open.
    cx.update_window(window, |_, window, cx| {
        window.click(
            ElementId::NamedChild(ElementId::from("picker").into(), "trigger".into()),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let list = window.find(model_picker::list_id("picker"));
        assert_eq!(list.role(), Some(Role::ListBox));
        let medium = window.find(model_picker::row_id("picker", "medium"));
        assert_eq!(medium.label(), Some("Medium, Balanced"));
        assert_eq!(medium.selected(), Some(true));
        assert_eq!(
            window
                .find(model_picker::row_id("picker", "small"))
                .selected(),
            Some(false)
        );
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();

    // Menu items by their own ids, once the menu is open.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("more", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let delete = window.find("menu-delete");
        assert_eq!(delete.role(), Some(Role::MenuItem));
        assert_eq!(delete.label(), Some("Delete"));
        assert!(window.try_find("menu-rename").is_some());
    })
    .unwrap();
}

struct Rows;

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            MediaListRow::new("snippet-7", "Sign-off")
                .icon(isonomic_ui::assets::IconName::Mic)
                .secondary("Best, Sam")
                .picked(true),
        )
    }
}

#[isonomic_ui::test]
fn list_rows_are_found_by_id(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        isonomic_ui::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Rows))
            .expect("open test window")
            .0
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let row = window.find("snippet-7");
        assert_eq!(row.role(), Some(Role::ListItem));
        assert_eq!(row.label(), Some("Sign-off, Best, Sam, picked"));
        assert_eq!(row.selected(), Some(true));
    })
    .unwrap();
}

struct LongPalette(Entity<CommandPalette>);

impl Render for LongPalette {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

#[isonomic_ui::test]
fn arrow_keys_keep_the_selected_command_in_view(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        isonomic_ui::open_window(WindowOptions::default(), cx, |window, cx| {
            let palette = cx.new(|cx| {
                let commands = (0..40)
                    .map(|ix| {
                        PaletteCommand::new(format!("c{ix}"), "Actions", format!("Command {ix}"))
                    })
                    .collect();
                CommandPalette::new(commands, window, cx)
            });
            isonomic_ui::Focusable::focus_handle(palette.read(cx), cx).focus(window, cx);
            cx.new(|_| LongPalette(palette))
        })
        .expect("open test window")
        .0
    });
    cx.run_until_parked();
    let in_view = |id: &'static str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let list = window.find("palette-list").bounds();
            let row = window.find(ElementId::Name(id.into())).bounds();
            row.top() >= list.top() && row.bottom() <= list.bottom()
        })
        .unwrap()
    };
    let press = |key: &'static str, times: usize, cx: &mut TestAppContext| {
        for _ in 0..times {
            cx.update_window(window, |_, window, cx| window.press(key, cx))
                .unwrap();
            cx.run_until_parked();
        }
    };

    assert!(!in_view("command-c20", cx));
    press("down", 20, cx);
    assert!(in_view("command-c20", cx));
    // Up from the first row wraps to the last, and down comes back.
    press("up", 21, cx);
    assert!(in_view("command-c39", cx));
    press("down", 1, cx);
    assert!(in_view("command-c0", cx));
}

struct StatusRows(Entity<isonomic_ui_extra::model_router::ModelRouter>);

impl Render for StatusRows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use isonomic_ui_extra::thinking_indicator::{OrbState, ThinkingIndicator};

        div()
            .size_full()
            .child(ThinkingIndicator::new("thinking", OrbState::Reasoning).elapsed("2s"))
            .child(ThinkingIndicator::new("waiting", OrbState::Waiting))
            .child(ThinkingIndicator::new("rolling", OrbState::Searching).words(["Reading"], 500))
            .child(self.0.clone())
    }
}

#[isonomic_ui::test]
fn live_status_rows_expose_their_names_and_displayed_words(cx: &mut TestAppContext) {
    use isonomic_ui::base::test_support::texts;
    use isonomic_ui_extra::model_router::ModelRouter;

    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        isonomic_ui::open_window(WindowOptions::default(), cx, |window, cx| {
            let router = cx.new(|cx| ModelRouter::new("empty", "Gateway", window, cx));
            cx.new(|_| StatusRows(router))
        })
        .expect("open test window")
        .0
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for (id, name) in [
            ("thinking", "Thinking…, 2s"),
            ("waiting", "Waiting for you"),
            ("mr-empty-cost", "Blended cost $0.0000 per 1K tokens"),
        ] {
            let row = window.find(id);
            assert_eq!(row.role(), Some(Role::Status));
            assert_eq!(row.label(), Some(name));
        }
        let painted = texts(window);
        for word in ["Thinking…", "Waiting for you", "Reading…"] {
            assert!(painted.iter().any(|text| text.text() == word), "{word}");
        }
    })
    .unwrap();
}

struct LongPicker {
    more: bool,
    settings: bool,
}

impl Render for LongPicker {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut picker = ModelPicker::new("long")
            .header("Models")
            .footer(true)
            .default_value("model-99");
        if self.more {
            picker = picker.more_models("Get more models", |_, _| {});
        }
        if self.settings {
            picker = picker.searchable("Filter models");
            for ix in 0..3 {
                picker = picker.setting(
                    model_picker::PickerSetting::new(
                        format!("setting-{ix}"),
                        format!("Setting {ix}"),
                    )
                    .default_on(true)
                    .levels(["Low", "High"]),
                );
            }
        }
        for ix in 0..100 {
            picker = picker.model(
                ModelOption::new(format!("model-{ix}"), format!("Model {ix}"))
                    .provider(format!("Group {}", ix / 5))
                    .tagline("Balanced"),
            );
        }
        div().size_full().child(picker)
    }
}

fn open_long_picker(cx: &mut TestAppContext, settings: bool) -> isonomic_ui::AnyWindowHandle {
    open_long_picker_with_options(cx, settings, false)
}

fn open_long_picker_with_options(
    cx: &mut TestAppContext,
    settings: bool,
    more: bool,
) -> isonomic_ui::AnyWindowHandle {
    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(640.), px(320.)),
                })),
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| LongPicker { settings, more }),
        )
        .expect("open test window")
        .0
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(
            ElementId::NamedChild(ElementId::from("long").into(), "trigger".into()),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    window
}

fn assert_visible(window: &Window, id: &str) {
    let list = window.find(model_picker::list_id("long")).bounds();
    let row = window.find(model_picker::row_id("long", id)).bounds();
    let panel = window.find(long_panel_id()).bounds();
    assert!(
        row.top() >= panel.top() && row.bottom() <= panel.bottom(),
        "{id}: {row:?} in panel {panel:?}"
    );
    assert!(list.top() >= px(0.) && list.bottom() <= window.viewport_size().height);
    assert!(row.size.height >= px(48.));
    assert!(
        row.top() >= list.top() && row.bottom() <= list.bottom(),
        "{id}: {row:?} in {list:?}"
    );
}

#[isonomic_ui::test]
fn long_picker_reveals_selection_and_keyboard_targets(cx: &mut TestAppContext) {
    let window = open_long_picker(cx, false);
    for (id, next) in [
        ("model-99", "home"),
        ("model-0", "end"),
        ("model-99", "escape"),
    ] {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_visible(window, id);
            window.press(next, cx);
        })
        .unwrap();
    }
}

#[isonomic_ui::test]
fn expanded_picker_keeps_a_row_on_resize_and_tracks_filtered_arrows(cx: &mut TestAppContext) {
    let window = open_long_picker(cx, true);
    let settings = || ElementId::NamedChild(ElementId::from("long").into(), "settings".into());
    for height in [560., 220.] {
        cx.simulate_window_resize(window, size(px(640.), px(height)));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_visible(window, "model-99");
            let list = window.find(model_picker::list_id("long")).bounds();
            let controls = window.find(settings()).bounds();
            assert!(controls.top() >= list.bottom() && controls.bottom() <= px(height));
            assert!(controls.size.height >= px(32.));
            if height > 500. {
                assert!(controls.size.height >= px(192.));
            }
        })
        .unwrap();
    }
    cx.simulate_input(window, "7");
    for (id, key) in [
        ("model-7", "down"),
        ("model-7", "down"),
        ("model-17", "up"),
        ("model-7", "escape"),
    ] {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window
                    .find_all(model_picker::row_id("long", "model-99"))
                    .is_empty()
            );
            assert_visible(window, id);
            window.press(key, cx);
        })
        .unwrap();
    }
}

#[isonomic_ui::test]
fn long_picker_leaves_wheel_scroll_in_place(cx: &mut TestAppContext) {
    let window = open_long_picker(cx, false);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_visible(window, "model-99");
        window.scroll(
            model_picker::list_id("long"),
            isonomic_ui::ScrollDelta::Pixels(isonomic_ui::point(px(0.), px(10000.))),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_visible(window, "model-0");
    })
    .unwrap();
}

fn long_panel_id() -> ElementId {
    ElementId::NamedChild(ElementId::from("long").into(), "panel".into())
}

#[isonomic_ui::test]
fn compact_picker_reveals_list_after_scrolling_to_settings(cx: &mut TestAppContext) {
    let window = open_long_picker(cx, true);
    cx.simulate_window_resize(window, size(px(640.), px(120.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_visible(window, "model-99");
        window.scroll(
            long_panel_id(),
            isonomic_ui::ScrollDelta::Pixels(isonomic_ui::point(px(0.), px(-10000.))),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let panel = window.find(long_panel_id()).bounds();
        let list = window.find(model_picker::list_id("long")).bounds();
        let row = window
            .find(model_picker::row_id("long", "model-99"))
            .bounds();
        assert!(list.top() < panel.top() && row.top() < panel.top());
        let settings = window
            .find(ElementId::NamedChild(
                ElementId::from("long").into(),
                "settings".into(),
            ))
            .bounds();
        assert!(settings.top() >= panel.top() && settings.bottom() <= panel.bottom());
        window.press("up", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_visible(window, "model-98");
    })
    .unwrap();
}

#[isonomic_ui::test]
fn compact_picker_reveals_more_and_returns_to_last_model(cx: &mut TestAppContext) {
    let window = open_long_picker_with_options(cx, true, true);
    let focus = cx
        .update_window(window, |_, window, cx| {
            window.focused(cx).expect("search has focus")
        })
        .unwrap();
    cx.simulate_window_resize(window, size(px(640.), px(120.)));
    let more = ElementId::NamedChild(ElementId::from("long").into(), "more".into());
    for (on_more, next) in [(false, "down"), (true, "up"), (false, "escape")] {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(focus.is_focused(window));
            let panel = window.find(long_panel_id()).bounds();
            let action = window.find(more.clone()).bounds();
            if on_more {
                assert!(action.size.height >= px(32.));
                assert!(action.top() >= panel.top() && action.bottom() <= panel.bottom());
            } else {
                assert_visible(window, "model-99");
                assert!(action.bottom() > panel.bottom());
            }
            window.press(next, cx);
        })
        .unwrap();
    }
}
