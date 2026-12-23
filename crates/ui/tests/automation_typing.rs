// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text that comes over the automation port reaches a field its owner
//! keeps: one that is set back, when it is drawn, to the value the owner
//! has.

mod common;

use common::driver::{Driver, find_node, scratch};

use isonomic_ui::{
    AppContext as _, Context, Entity, IntoElement, Render, Subscription, TestAppContext, Window,
    component::input::{Input, InputEvent, InputState},
    div,
    prelude::*,
    px, size,
};
use serde_json::json;

struct Kept {
    field: Entity<InputState>,
    /// What the owner keeps, without the spaces around it.
    name: String,
    _changes: Subscription,
}

impl Render for Kept {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.field.read(cx).value().trim() != self.name {
            let name = self.name.clone();
            self.field
                .update(cx, |field, cx| field.set_value(name, window, cx));
        }
        div().id("kept").size_full().p_4().child(
            Input::new(&self.field)
                .id("name")
                .aria_label("Name")
                .w(px(240.)),
        )
    }
}

#[isonomic_ui::test]
fn typing_reaches_a_field_its_owner_keeps(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (window, kept) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        cx.new(|cx| {
            let field = cx.new(|cx| InputState::new(window, cx));
            let changes = cx.subscribe(&field, |this: &mut Kept, field, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.name = field.read(cx).value().trim().to_string();
                    cx.notify();
                }
            });
            Kept {
                field,
                name: String::new(),
                _changes: changes,
            }
        })
    });
    let dir = scratch("typing");
    let driver = Driver::new(window.into(), &dir.join("port.jsonl"));
    let field = json!({"role": "TextInput", "name": "Name"});

    driver.ok(
        cx,
        json!({"call": "act", "action": "click", "target": field}),
    );
    let typed = driver.ok(cx, json!({"call": "type", "text": " Ada L"}));
    assert_eq!(typed, json!({"typed": 6}));
    assert_eq!(kept.read_with(cx, |kept, _| kept.name.clone()), "Ada L");

    let pressed = driver.ok(cx, json!({"call": "key", "keys": ["backspace", "b"]}));
    assert_eq!(pressed, json!({"keys": ["backspace", "b"]}));
    assert_eq!(kept.read_with(cx, |kept, _| kept.name.clone()), "Ada b");
    let tree = driver.ok(cx, json!({"call": "tree"}));
    let shown = find_node(&tree["nodes"], "name").expect("the field is listed");
    assert_eq!(shown["value"], json!(" Ada b"));
    std::fs::remove_dir_all(dir).unwrap();
}
