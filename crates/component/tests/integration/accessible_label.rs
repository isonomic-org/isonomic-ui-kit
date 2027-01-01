// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Role, StatefulInteractiveElement as _, TestAppContext, Window, div,
};
use isonomic_ui_component::table::{
    Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow,
};

struct Invoices;

impl Render for Invoices {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Table::new()
                    .child(
                        TableHeader::new()
                            .child(TableRow::new().child(TableHead::new().child("Invoice"))),
                    )
                    .child(
                        TableBody::new()
                            .child(TableRow::new().child(TableCell::new().child("INV001"))),
                    )
                    .child(TableCaption::new().child("Recent invoices")),
            )
            .child(
                div()
                    .id("gap")
                    .role(Role::Label)
                    .aria_label("More pages")
                    .child("…"),
            )
            .child(
                div()
                    .id("count")
                    .role(Role::Label)
                    .aria_label("Count")
                    .aria_value("5 invoices")
                    .child("5"),
            )
    }
}

#[gpui::test]
fn accessible_names_and_values_reach_the_rendered_tree(cx: &mut TestAppContext) {
    cx.update(isonomic_ui_component::init);
    let handle = cx.add_window(|_, _| Invoices);
    assert!(cx.activate_accessibility(handle.into()));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();
    let tree = cx.accessibility_tree(handle.into()).expect("rendered tree");
    let contains = |role, label, value| {
        tree.nodes
            .iter()
            .any(|(_, node)| node.role() == role && node.label() == label && node.value() == value)
    };
    assert!(contains(Role::ColumnHeader, Some("Invoice"), None));
    assert!(contains(Role::Cell, Some("INV001"), None));
    assert!(contains(Role::Label, None, Some("Recent invoices")));
    assert!(contains(
        Role::Label,
        Some("More pages"),
        Some("More pages")
    ));
    assert!(contains(Role::Label, Some("Count"), Some("5 invoices")));
}
