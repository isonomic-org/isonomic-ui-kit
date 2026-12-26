// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the app directory.

use std::time::Duration;

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::app_directory::{
    AppCategory, AppDirectory, AppDirectoryEvent, AppTile, ConnectState, DirectoryApp,
};

/// A workspace's directory at full width with the side list, and the same
/// directory at phone width.
pub struct AppDirectoryStory {
    wide: Entity<AppDirectory>,
    narrow: Entity<AppDirectory>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn categories() -> Vec<AppCategory> {
    vec![
        AppCategory::new("analytics", "Analytics", AssetIcon::ChartLine),
        AppCategory::new("automation", "Automation", AssetIcon::Flow),
        AppCategory::new("billing", "Billing", AssetIcon::Money),
        AppCategory::new("chat", "Communication", AssetIcon::Chat),
        AppCategory::new("crm", "Customers", AssetIcon::UserMultiple),
        AppCategory::new("design", "Design", AssetIcon::Pen),
        AppCategory::new("dev", "Development", AssetIcon::Code),
        AppCategory::new("docs", "Docs", AssetIcon::Document),
        AppCategory::new("calendar", "Scheduling", AssetIcon::Calendar),
        AppCategory::new("files", "Storage", AssetIcon::Folder),
    ]
}

fn apps(cx: &App) -> Vec<DirectoryApp> {
    let theme = cx.theme();
    vec![
        DirectoryApp::new(
            "relay",
            "Relay",
            "Relay Labs",
            "Post alerts to a channel and answer them without leaving the thread.",
            "chat",
        )
        .essential(true)
        .verified(true)
        .tile(AppTile::Filled(AssetIcon::Chat, theme.chart_2))
        .state(ConnectState::On),
        DirectoryApp::new(
            "pagewise",
            "Pagewise",
            "Pagewise",
            "Turn records into pages and keep team docs in step both ways.",
            "docs",
        )
        .essential(true)
        .verified(true)
        .tile(AppTile::Icon(AssetIcon::Document)),
        DirectoryApp::new(
            "trackline",
            "Trackline",
            "Trackline",
            "Open issues from customer notes and follow them to release.",
            "dev",
        )
        .essential(true)
        .verified(true)
        .tile(AppTile::Filled(AssetIcon::Flow, theme.chart_4)),
        DirectoryApp::new(
            "sketchpad",
            "Sketchpad",
            "Sketchpad Studio",
            "See designs inline and link frames to the work they belong to.",
            "design",
        )
        .essential(true)
        .verified(true)
        .tile(AppTile::Filled(AssetIcon::Pen, theme.chart_5)),
        DirectoryApp::new(
            "forge",
            "Forge",
            "Forge",
            "Link changes to tasks and see each deploy next to its work.",
            "dev",
        )
        .essential(true)
        .verified(true)
        .tile(AppTile::Icon(AssetIcon::Code)),
        DirectoryApp::new(
            "ledgerly",
            "Ledgerly",
            "Ledgerly",
            "Keep customers, invoices and plans in step as they change.",
            "billing",
        )
        .essential(true)
        .verified(true)
        .tile(AppTile::Filled(AssetIcon::Money, theme.info)),
        DirectoryApp::new(
            "chain",
            "Chainwork",
            "Chainwork",
            "Join thousands of apps with steps you set up without code.",
            "automation",
        )
        .essential(true)
        .tile(AppTile::Filled(AssetIcon::Flow, theme.warning)),
        DirectoryApp::new(
            "roster",
            "Roster",
            "Roster CRM",
            "Keep contacts, companies and deals matched across both tools.",
            "crm",
        )
        .essential(true)
        .verified(true)
        .tile(AppTile::Initial("R".into(), Some(theme.danger))),
        DirectoryApp::new(
            "tally",
            "Tally",
            "Tally Co",
            "Count what visitors do and send the trends to a weekly note.",
            "analytics",
        )
        .verified(true)
        .tile(AppTile::Filled(AssetIcon::ChartLine, theme.chart_1)),
        DirectoryApp::new(
            "slotted",
            "Slotted",
            "Slotted",
            "Let customers book a time that is free for everyone.",
            "calendar",
        )
        .tile(AppTile::Filled(AssetIcon::Calendar, theme.chart_3)),
        DirectoryApp::new(
            "boxroom",
            "Boxroom",
            "Boxroom",
            "Attach files from shared folders and keep one copy of each.",
            "files",
        )
        .tile(AppTile::Initial("B".into(), None)),
    ]
}

impl AppDirectoryStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let build =
                |id: &str, view: &str, window: &mut Window, cx: &mut Context<AppDirectory>| {
                    let apps = apps(cx);
                    AppDirectory::new(id.to_string(), window, cx)
                        .subtitle("Connect the tools your team already works in.")
                        .learn_more("Learn more")
                        .categories(categories())
                        .apps(apps)
                        .view(view.to_string())
                };
            let wide = cx.new(|cx| build("wide", "essentials", window, cx));
            let narrow = cx.new(|cx| build("narrow", "essentials", window, cx));
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, directory, event: &AppDirectoryEvent, _, cx| {
                            this.last = match event {
                                AppDirectoryEvent::Connect(id) => {
                                    // Pretend the sign-in takes a moment.
                                    let id = id.clone();
                                    let target = directory.downgrade();
                                    cx.spawn(async move |_, cx| {
                                        cx.background_executor()
                                            .timer(Duration::from_millis(900))
                                            .await;
                                        _ = target.update(cx, |d, cx| {
                                            d.set_state(&id, ConnectState::On, cx)
                                        });
                                    })
                                    .detach();
                                    "Connecting…".into()
                                }
                                AppDirectoryEvent::Disconnect(id) => format!("Disconnected {id}"),
                                AppDirectoryEvent::LearnMore => "Learn more pressed".into(),
                            }
                            .into();
                            cx.notify();
                        },
                    )
                })
                .collect();
            Self {
                wide,
                narrow,
                last: "Connect an app, then point at Connected to disconnect it.".into(),
                _events: events,
            }
        })
    }
}

impl Story for AppDirectoryStory {
    fn title() -> &'static str {
        "App directory"
    }

    fn description() -> &'static str {
        "Browse the apps a workspace can connect, by category, and connect each one."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AppDirectoryStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(48.))
            .pb(px(160.))
            .child(div().max_w(px(1000.)).child(self.wide.clone()))
            .child(div().w(px(360.)).child(self.narrow.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
