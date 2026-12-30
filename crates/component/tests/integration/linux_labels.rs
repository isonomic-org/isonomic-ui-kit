// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::accesskit::{self, Node, Role};

// Exercise the Linux adapter used by the default backend without a live desktop.
#[path = "../../../../vendor/gpui-pre/src/window/a11y/atspi.rs"]
mod atspi;

#[test]
fn only_named_labels_without_an_explicit_value_receive_a_fallback() {
    for (role, label, value, expected) in [
        (
            Role::Label,
            Some("Ship on Friday"),
            None,
            Some("Ship on Friday"),
        ),
        (
            Role::Label,
            Some("Title"),
            Some("Provided"),
            Some("Provided"),
        ),
        (Role::Label, Some("Title"), Some(""), Some("")),
        (Role::Label, Some(""), None, None),
        (Role::Label, None, None, None),
        (Role::Button, Some("Save"), None, None),
    ] {
        let mut node = Node::new(role);
        if let Some(label) = label {
            node.set_label(label);
        }
        if let Some(value) = value {
            node.set_value(value);
        }
        atspi::prepare_label(&mut node);
        assert_eq!(node.role(), role);
        assert_eq!(node.label(), label);
        assert_eq!(node.value(), expected);
    }
}
