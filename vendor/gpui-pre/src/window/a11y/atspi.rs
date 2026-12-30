// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: Apache-2.0

use super::accesskit::{Node, Role};

// AT-SPI reads a label's name from its value. Only the outgoing node changes.
pub(super) fn prepare_label(node: &mut Node) {
    if node.role() != Role::Label || node.value().is_some() {
        return;
    }
    if let Some(label) = node.label().filter(|label| !label.is_empty()) {
        node.set_value(label.to_owned());
    }
}
