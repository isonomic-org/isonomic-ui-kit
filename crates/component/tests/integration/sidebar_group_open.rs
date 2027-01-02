// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    Context, IntoElement, Modifiers, Render, Styled, TestAppContext, Window, div, prelude::*, px,
};
use isonomic_ui_component::IconName;
use isonomic_ui_component::sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem};

/// Keeps a sidebar group's open state and records each press of its label.
struct Owner {
    open: bool,
    requests: Vec<bool>,
}

impl Render for Owner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Sidebar::new("sidebar").child(
                SidebarGroup::new("Section")
                    .open(self.open)
                    .on_toggle(cx.listener(|this, open: &bool, _, cx| {
                        this.open = *open;
                        this.requests.push(*open);
                        cx.notify();
                    }))
                    .child(SidebarMenu::new().child(SidebarMenuItem::new("Item"))),
            ),
        )
    }
}

#[gpui::test]
fn a_held_group_asks_its_owner_to_fold_and_to_open(cx: &mut TestAppContext) {
    cx.update(isonomic_ui_component::init);
    let (owner, visual) = cx.add_window_view(|_, _| Owner {
        open: true,
        requests: vec![],
    });
    // The label is the first row of the content, under its 12 px padding.
    let label = gpui::point(px(40.), px(28.));
    for _ in 0..2 {
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.simulate_click(label, Modifiers::default());
        visual.run_until_parked();
    }
    owner.read_with(visual, |owner, _| {
        assert_eq!(owner.requests, vec![false, true]);
        assert!(owner.open);
    });
}

/// A group whose label leads with an icon and ends in its chevron, and a
/// group with no label over its one row.
struct Headed {
    open: bool,
    requests: Vec<bool>,
    clicks: usize,
}

impl Render for Headed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Sidebar::new("sidebar")
                .child(SidebarGroup::new("").child(SidebarMenu::new().child(
                    SidebarMenuItem::new("Home").on_click(cx.listener(|this, _, _, cx| {
                        this.clicks += 1;
                        cx.notify();
                    })),
                )))
                .child(
                    SidebarGroup::new("Section")
                        .icon(IconName::Inbox)
                        .count("1")
                        .open(self.open)
                        .on_toggle(cx.listener(|this, open: &bool, _, cx| {
                            this.open = *open;
                            this.requests.push(*open);
                            cx.notify();
                        }))
                        .child(SidebarMenu::new().child(SidebarMenuItem::new("Item"))),
                ),
        )
    }
}

/// The middle of the heading, which comes under the unlabelled row: the
/// content's 12 px padding, that 30 px row, the 16 px gap between groups,
/// then half the heading's 30.
const HEADING_Y: f32 = 73.;

#[gpui::test]
fn a_heading_folds_from_its_far_end_and_an_unlabelled_group_has_none(cx: &mut TestAppContext) {
    cx.update(isonomic_ui_component::init);
    let (owner, visual) = cx.add_window_view(|_, _| Headed {
        open: true,
        requests: vec![],
        clicks: 0,
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));
    // With no label, the group's row is the first one of the content.
    visual.simulate_click(gpui::point(px(40.), px(26.)), Modifiers::default());
    visual.run_until_parked();
    owner.read_with(visual, |owner, _| assert_eq!(owner.clicks, 1));

    // The heading spans the sidebar: a press out by its far end, where the
    // chevron sits, folds the group, and another opens it.
    let at = gpui::point(px(225.), px(HEADING_Y));
    for _ in 0..2 {
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.simulate_click(at, Modifiers::default());
        visual.run_until_parked();
    }
    owner.read_with(visual, |owner, _| {
        assert_eq!(owner.requests, vec![false, true]);
        assert!(owner.open);
    });
}

#[derive(Default)]
struct Navigation {
    presses: Vec<&'static str>,
}

impl Render for Navigation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |name: &'static str| {
            SidebarMenuItem::new(name).on_click(cx.listener(move |this, _, _, cx| {
                this.presses.push(name);
                cx.notify();
            }))
        };
        div().size_full().child(
            Sidebar::new("keyboard")
                .child(
                    SidebarGroup::new("").child(
                        SidebarMenu::new()
                            .child(row("First"))
                            .child(row("Skipped").focusable(false))
                            .child(row("Disabled").disable(true))
                            .child(row("Last")),
                    ),
                )
                .child(
                    SidebarGroup::new("More")
                        .foldable(true)
                        .child(SidebarMenu::new().child(row("Other"))),
                ),
        )
    }
}

#[gpui::test]
fn rows_take_focus_by_default_and_skip_disabled_and_opted_out_items(cx: &mut TestAppContext) {
    use gpui::{KeyDownEvent, KeyUpEvent, Keystroke};
    cx.update(isonomic_ui_component::init);
    let (owner, visual) = cx.add_window_view(|_, _| Navigation::default());
    visual.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.blur(cx);
        window.focus_next(cx);
    });
    let press = |visual: &mut gpui::VisualTestContext, key: &'static str| {
        let keystroke = Keystroke::parse(key).unwrap();
        visual.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        visual.simulate_event(KeyUpEvent { keystroke });
        visual.run_until_parked();
    };
    for key in ["enter", "down", "space", "up", "space"] {
        press(visual, key);
    }
    owner.read_with(visual, |view, _| {
        assert_eq!(view.presses, ["First", "Last", "First"])
    });

    // Tab passes over both skipped rows, then reaches the foldable heading.
    // Reverse traversal must land on Last again.
    visual.update(|window, cx| {
        window.focus_next(cx);
        window.focus_next(cx);
        window.focus_prev(cx);
    });
    press(visual, "enter");
    visual.run_until_parked();
    owner.read_with(visual, |view, _| {
        assert_eq!(view.presses, ["First", "Last", "First", "Last"]);
    });
}
