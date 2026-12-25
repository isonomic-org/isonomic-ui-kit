// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::assets::IconName;
use isonomic_ui::component::{
    Sizable as _,
    app_rail::{AppRail, AppRailLook, AppRailTab},
    avatar::Avatar,
    h_flex,
};
use isonomic_ui::*;

use crate::section;

const APPS: [(&str, IconName, &str); 4] = [
    ("chat", IconName::Chat, "Chat"),
    ("agent", IconName::Bot, "Agent"),
    ("inbox", IconName::Inbox, "Inbox"),
    ("search", IconName::Search, "Search"),
];

pub struct AppRailStory {
    selected: usize,
}

impl super::Story for AppRailStory {
    fn title() -> &'static str {
        "App Rail"
    }

    fn description() -> &'static str {
        "The app switcher down the left edge of a desktop window."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self { selected: 0 })
    }
}

impl AppRailStory {
    fn rail(&self, id: &'static str, look: AppRailLook, cx: &mut Context<Self>) -> AppRail {
        let tabs = APPS.iter().enumerate().map(|(ix, (app, icon, label))| {
            let tab = AppRailTab::new(*app, *icon, *label)
                .selected(ix == self.selected)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = ix;
                    cx.notify();
                }));
            match ix {
                1 => tab.dot(),
                2 => tab.count(4),
                _ => tab,
            }
        });
        AppRail::new(id)
            .look(look)
            .tabs(tabs)
            .tab(AppRailTab::new("settings", IconName::Settings, "Settings").disabled(true))
            .footer(Avatar::new().name("Ada Moreno").small())
            .h(px(360.))
    }
}

impl Render for AppRailStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_6()
            .items_start()
            .child(
                section("Labelled")
                    .description("The chosen app sits on a raised card. Settings is disabled.")
                    .child(self.rail("labelled", AppRailLook::Labelled, cx)),
            )
            .child(
                section("Compact")
                    .description("Icons only; the name shows on hover.")
                    .child(self.rail("compact", AppRailLook::Compact, cx)),
            )
    }
}
