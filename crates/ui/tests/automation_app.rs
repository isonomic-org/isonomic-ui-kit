// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The port's calls about the application (`state`, `clock`, `seed`), and
//! the ids an application gives the controls a settings window draws.

mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::driver::{Driver, scratch};
use isonomic_ui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, IntoElement, Render, SharedString,
    TestAppContext, Window,
    automation::Port,
    clock,
    component::{
        label::Label,
        setting::{
            SettingField, SettingGroup, SettingItem, SettingPage, Settings, SettingsSelection,
        },
    },
    div,
    prelude::*,
    px, random, size,
};
use serde_json::{Value, json};

/// A row that says whether a backup is overdue, and a tip picked at random.
struct Backups {
    due: SystemTime,
    tip: SharedString,
}

const TIPS: [&str; 4] = ["Tip one", "Tip two", "Tip three", "Tip four"];

impl Render for Backups {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overdue = clock::now(cx) > self.due;
        div()
            .id("backups")
            .size_full()
            .child(Label::new(if overdue { "Overdue" } else { "On time" }))
            .child(Label::new(self.tip.clone()))
    }
}

fn pick_tip(cx: &mut App) -> SharedString {
    let mut rng = random::rng(cx);
    SharedString::from(*rng.pick(&TIPS).unwrap())
}

const DUE_MS: u64 = 1_798_020_000_000; // 2026-12-23T10:00:00Z

fn open_backups(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Backups>) {
    cx.update(isonomic_ui::init);
    let (handle, view) = common::open_window(cx, Some(size(px(480.), px(320.))), |_, cx| {
        let tip = pick_tip(cx);
        cx.new(|_| Backups {
            due: UNIX_EPOCH + Duration::from_millis(DUE_MS),
            tip,
        })
    });
    (handle.into(), view)
}

fn shows(driver: &Driver, cx: &mut TestAppContext, text: &str) -> bool {
    let found = driver.ok(cx, json!({"call": "find", "target": {"text": text}}));
    !found["found"].as_array().unwrap().is_empty()
}

#[isonomic_ui::test]
fn answers_facts_the_application_declares(cx: &mut TestAppContext) {
    let (window, view) = open_backups(cx);
    let dir = scratch("state");

    let bare = Driver::new(window, &dir.join("bare.jsonl"));
    let error = bare.error(cx, json!({"call": "state"}));
    assert!(error.contains("declares no state"), "{error}");

    let port = Port::new(window, &dir.join("port.jsonl"))
        .unwrap()
        .with_state(move |_: &mut Window, cx: &mut App| {
            json!({
                "route": "settings/backups",
                "dialog": null,
                "backup": { "tip": view.read(cx).tip.to_string() },
            })
        });
    let driver = Driver::with_port(port);
    let all = driver.ok(cx, json!({"call": "state"}));
    assert_eq!(all["facts"]["route"], json!("settings/backups"));
    let one = driver.ok(cx, json!({"call": "state", "key": "backup.tip"}));
    assert_eq!(one["key"], json!("backup.tip"));
    assert!(TIPS.contains(&one["value"].as_str().unwrap()));
    let error = driver.error(cx, json!({"call": "state", "key": "backup.size"}));
    assert!(error.contains("\"size\" is not one of [tip]"), "{error}");
}

#[isonomic_ui::test]
fn moves_the_application_clock(cx: &mut TestAppContext) {
    let (window, _) = open_backups(cx);
    let driver = Driver::new(window, &scratch("clock").join("port.jsonl"));

    let now = driver.ok(cx, json!({"call": "clock"}));
    assert_eq!(now["pinned"], json!(false));

    let set = driver.ok(cx, json!({"call": "clock", "set": "2026-12-23T09:00:00Z"}));
    assert_eq!(set["pinned"], json!(true));
    assert_eq!(set["utc"], json!("2026-12-23T09:00:00.000Z"));
    assert_eq!(set["ms"], json!(DUE_MS - 3_600_000));
    assert!(shows(&driver, cx, "On time"));

    // Two hours later, without waiting: the row reads the moved clock.
    let later = driver.ok(cx, json!({"call": "clock", "advance": 7_200_000}));
    assert_eq!(later["utc"], json!("2026-12-23T11:00:00.000Z"));
    assert!(shows(&driver, cx, "Overdue"));
    assert!(!shows(&driver, cx, "On time"));

    let by_ms = driver.ok(cx, json!({"call": "clock", "set": DUE_MS - 1}));
    assert_eq!(by_ms["utc"], json!("2026-12-23T09:59:59.999Z"));
    assert!(shows(&driver, cx, "On time"));

    for (bad, says) in [
        (json!({"call": "clock", "set": "tomorrow"}), "bad time"),
        (json!({"call": "clock", "set": true}), "UTC time"),
        (json!({"call": "clock", "advance": -5}), "whole number"),
        (json!({"call": "clock", "advance": u64::MAX}), "at most"),
        (
            json!({"call": "clock", "set": "9999999999999999-01-01T00:00:00Z"}),
            "bad time",
        ),
        (
            json!({"call": "clock", "release": true, "advance": 5}),
            "goes alone",
        ),
    ] {
        let error = driver.error(cx, bad);
        assert!(error.contains(says), "{error}");
    }

    let released = driver.ok(cx, json!({"call": "clock", "release": true}));
    assert_eq!(released["pinned"], json!(false));
    cx.update(|cx| assert!(!clock::is_pinned(cx)));
}

#[isonomic_ui::test]
fn fixes_the_application_random_choices(cx: &mut TestAppContext) {
    let (window, _) = open_backups(cx);
    let driver = Driver::new(window, &scratch("seed").join("port.jsonl"));

    assert_eq!(driver.ok(cx, json!({"call": "seed"}))["seed"], json!(null));
    let set = driver.ok(cx, json!({"call": "seed", "value": 7}));
    assert_eq!(set["seed"], json!(7));
    let first: Vec<SharedString> = cx.update(|cx| (0..5).map(|_| pick_tip(cx)).collect());
    driver.ok(cx, json!({"call": "seed", "value": 7}));
    let again: Vec<SharedString> = cx.update(|cx| (0..5).map(|_| pick_tip(cx)).collect());
    assert_eq!(first, again, "the same seed makes the same choices");

    let error = driver.error(cx, json!({"call": "seed", "value": "seven"}));
    assert!(error.contains("whole number"), "{error}");
    let released = driver.ok(cx, json!({"call": "seed", "release": true}));
    assert_eq!(released["seed"], json!(null));
}

/// A settings window whose kit-drawn controls carry the application's ids.
struct Prefs {
    selection: Entity<SettingsSelection>,
    ids: bool,
}

impl Render for Prefs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let ids = self.ids;
        let named = |item: SettingItem, id: &'static str| if ids { item.id(id) } else { item };
        let selection = self.selection.clone();
        let mut licences = SettingPage::new("Licences").key("licences");
        if ids {
            licences = licences.back_id("settings.about.licences.back");
        }
        let mut general = SettingPage::new("General")
            .default_open(true)
            .tabs(["Window", "Startup"])
            .group(SettingGroup::new().title("Window").items([
                named(
                    SettingItem::new(
                        "Keep running",
                        SettingField::switch(|_: &App| false, |_: bool, _: &mut App| {}),
                    ),
                    "settings.general.keep-running",
                ),
                named(
                    SettingItem::new(
                        "Language",
                        SettingField::dropdown(
                            vec![("en".into(), "English".into())],
                            |_: &App| SharedString::from("en"),
                            |_: SharedString, _: &mut App| {},
                        ),
                    ),
                    "settings.general.language",
                ),
                named(
                    SettingItem::new(
                        "Name",
                        SettingField::input(
                            |_: &App| SharedString::from("Ada"),
                            |_: SharedString, _: &mut App| {},
                        ),
                    ),
                    "settings.general.name",
                ),
                named(
                    SettingItem::link("Licences", move |_, cx| {
                        selection
                            .update(cx, |selection, cx| selection.open_sub_page("licences", cx))
                    }),
                    "settings.about.licences",
                ),
            ]))
            .group(
                SettingGroup::new()
                    .title("Startup")
                    .tab(1)
                    .item(SettingItem::new(
                        "Open at login",
                        SettingField::checkbox(|_: &App| false, |_: bool, _: &mut App| {}),
                    )),
            )
            .sub_page(licences.group(SettingGroup::new().item(SettingItem::new(
                "Show all",
                SettingField::switch(|_: &App| true, |_: bool, _: &mut App| {}),
            ))));
        if ids {
            general = general.sidebar_id("settings.sidebar.general").tab_ids([
                "settings.general#tab:window",
                "settings.general#tab:startup",
            ]);
        }
        div().size_full().child(
            Settings::new("settings")
                .selection(&self.selection)
                .when(ids, |settings| {
                    settings.search_id("settings.sidebar.search")
                })
                .pages(vec![general, SettingPage::new("Privacy")]),
        )
    }
}

fn open_prefs(cx: &mut TestAppContext, ids: bool) -> AnyWindowHandle {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(900.), px(640.))), |_, cx| {
        let selection = cx.new(|_| SettingsSelection::new());
        cx.new(|_| Prefs { selection, ids })
    });
    handle.into()
}

fn one(driver: &Driver, cx: &mut TestAppContext, id: &str) -> Value {
    let found = driver.ok(cx, json!({"call": "find", "target": id}));
    let found = found["found"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{id} names one element: {found:?}");
    found[0].clone()
}

#[isonomic_ui::test]
fn settings_controls_take_the_application_ids(cx: &mut TestAppContext) {
    let window = open_prefs(cx, true);
    let driver = Driver::new(window, &scratch("settings-ids").join("port.jsonl"));

    for (id, role) in [
        ("settings.sidebar.search", "TextInput"),
        ("settings.sidebar.general", "TreeItem"),
        ("settings.general#tab:window", "Tab"),
        ("settings.general#tab:startup", "Tab"),
        ("settings.general.keep-running", "Switch"),
        ("settings.general.language", "Button"),
        ("settings.general.name", "TextInput"),
        ("settings.about.licences", "Link"),
    ] {
        let node = one(&driver, cx, id);
        assert_eq!(node["role"], json!(role), "{id}: {node}");
        assert!(node["path"].as_str().unwrap().ends_with(id), "{node}");
    }

    // The ids drive the controls.
    driver.ok(
        cx,
        json!({"call": "act", "target": "settings.general#tab:startup", "action": "click"}),
    );
    driver.ok(
        cx,
        json!({"call": "wait", "until": "present", "target": {"role": "CheckBox", "name": "Open at login"}}),
    );
    driver.ok(
        cx,
        json!({"call": "act", "target": "settings.general#tab:window", "action": "click"}),
    );
    driver.ok(
        cx,
        json!({"call": "act", "target": "settings.about.licences", "action": "click"}),
    );
    driver.ok(
        cx,
        json!({"call": "wait", "until": "present", "target": "settings.about.licences.back"}),
    );
    driver.ok(
        cx,
        json!({"call": "act", "target": "settings.about.licences.back", "action": "click"}),
    );
    driver.ok(
        cx,
        json!({"call": "wait", "until": "absent", "target": "settings.about.licences.back"}),
    );
    one(&driver, cx, "settings.general.keep-running");
}

#[isonomic_ui::test]
fn settings_controls_keep_their_own_ids_without_ours(cx: &mut TestAppContext) {
    let window = open_prefs(cx, false);
    let driver = Driver::new(window, &scratch("settings-plain").join("port.jsonl"));
    let switch = one(&driver, cx, "check");
    assert_eq!(switch["role"], json!("Switch"));
    one(&driver, cx, "btn");
    one(&driver, cx, "link");
    assert_eq!(one(&driver, cx, "item")["role"], json!("TreeItem"));
}
