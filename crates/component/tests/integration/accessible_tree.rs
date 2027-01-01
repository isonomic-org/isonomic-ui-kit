// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    Context, InteractiveElement as _, IntoElement, Render, Role, StatefulInteractiveElement as _,
    TestAppContext, Window, accesskit::Node, div,
};

struct Grid;

impl Render for Grid {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("row")
            .role(Role::Row)
            .a11y_synthetic_children(|builder| {
                let cell = builder.synthetic_node_id("amount");
                let mut content = Node::new(Role::Cell);
                content.set_label("Invoice total");
                assert!(builder.push_child(cell, content));
            })
    }
}

#[gpui::test]
fn the_platform_receives_synthetic_children_only_after_activation(cx: &mut TestAppContext) {
    let (_, visual) = cx.add_window_view(|_, _| Grid);
    let handle = visual.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.window_handle()
    });
    assert!(visual.accessibility_tree(handle).is_none());
    assert!(visual.activate_accessibility(handle));
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let tree = visual.accessibility_tree(handle).expect("active frame");
    let (_, row) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Row)
        .unwrap();
    let (child, cell) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Cell)
        .unwrap();
    assert_eq!(row.children(), &[*child]);
    assert_eq!(cell.label(), Some("Invoice total"));
    assert!(tree.nodes.iter().any(|(id, _)| id == &tree.focus));
}
