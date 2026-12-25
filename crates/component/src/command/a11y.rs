// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a palette's search field, list and rows are tied together for
//! assistive technology.
//!
//! The field keeps keyboard focus while the arrow keys move the highlight, so
//! its node names the list it controls and the highlighted row as its active
//! descendant, and a screen reader follows the highlight as if it had focus.
//!
//! Only a parent sees the ids of its children's nodes, so the ids are noted as
//! each frame's tree is built: the group around the list notes the list, and
//! the list notes its rows. The field comes before both, and uses what the
//! frame before noted. An id is a hash of the element's path, so it holds from
//! frame to frame for as long as the palette stays in the same place, which the
//! field's own key tells.

use std::{collections::HashMap, ops::Range};

use gpui::{
    SharedString,
    accesskit::{HasPopup, Live, Node, NodeId, Rect, Role},
};

use crate::IndexPath;

/// A titled group of the palette, by the position of its entry.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RowGroup {
    pub(super) entry_ix: usize,
    pub(super) heading: SharedString,
}

/// A row on screen in this frame.
struct ShownRow {
    index: IndexPath,
    group: Option<RowGroup>,
    bounds: Option<Rect>,
}

/// What the field's node was given: its list and its active row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct FieldLinks {
    list: Option<NodeId>,
    active: Option<NodeId>,
}

#[derive(Default)]
pub(super) struct CommandLinks {
    /// Tells the place in the window the ids below were noted in.
    field_key: Option<NodeId>,
    list: Option<NodeId>,
    rows: HashMap<IndexPath, NodeId>,
    shown: Vec<ShownRow>,
    /// The row to report as active, once the highlight has been moved.
    active: Option<IndexPath>,
    given: FieldLinks,
    /// Whether a field was described in this frame.
    described: bool,
    /// How many frames in a row were asked for to catch up.
    retries: usize,
}

/// Two frames settle a palette. More would only chase links that never do,
/// such as those of one palette drawn in two places.
const MAX_RETRIES: usize = 3;

impl CommandLinks {
    /// Start a frame that reports `active` as the active row.
    pub(super) fn begin_frame(&mut self, active: Option<IndexPath>) {
        self.shown.clear();
        if self.active != active {
            self.retries = 0;
        }
        self.active = active;
        self.given = FieldLinks::default();
        self.described = false;
    }

    fn wanted(&self) -> FieldLinks {
        FieldLinks {
            list: self.list,
            active: self.active.and_then(|index| self.rows.get(&index).copied()),
        }
    }

    /// Describe the field: a combo box whose popup is the list. `key` names
    /// the field's place in the window; `has_rows` is whether the list is
    /// drawn in this frame.
    pub(super) fn describe_field(&mut self, node: &mut Node, key: NodeId, has_rows: bool) {
        if self.field_key != Some(key) {
            self.field_key = Some(key);
            self.list = None;
            self.rows.clear();
        }
        self.described = true;
        node.set_has_popup(HasPopup::Listbox);
        node.set_expanded(has_rows);
        // A node may only name a list that is in the same tree.
        if !has_rows {
            self.list = None;
        }
        self.given = self.wanted();
        if let Some(list) = self.given.list {
            node.set_controls(vec![list]);
        }
        if let Some(active) = self.given.active {
            node.set_active_descendant(active);
        }
    }

    /// Note a row as its node is added to the list.
    pub(super) fn show_row(&mut self, index: IndexPath, group: Option<RowGroup>, node: &Node) {
        self.shown.push(ShownRow {
            index,
            group,
            bounds: node.bounds(),
        });
    }

    /// Note the ids of the rows the list's node holds, and return the runs of
    /// rows that belong under a titled group, as ranges of `children`.
    pub(super) fn note_rows(&mut self, children: &[NodeId]) -> Vec<(Range<usize>, RowGroup, Node)> {
        // Every row adds exactly one node to the list, in order.
        if children.len() != self.shown.len() {
            return Vec::new();
        }
        let mut runs: Vec<(Range<usize>, RowGroup, Node)> = Vec::new();
        for (ix, (row, id)) in self.shown.iter().zip(children).enumerate() {
            self.rows.insert(row.index, *id);
            let Some(group) = &row.group else { continue };
            match runs.last_mut() {
                Some((range, last, node)) if range.end == ix && last == group => {
                    range.end = ix + 1;
                    if let (Some(all), Some(bounds)) = (node.bounds(), row.bounds) {
                        node.set_bounds(all.union(bounds));
                    }
                }
                _ => {
                    let mut node = Node::new(Role::Group);
                    node.set_label(group.heading.as_ref());
                    if let Some(bounds) = row.bounds {
                        node.set_bounds(bounds);
                    }
                    runs.push((ix..ix + 1, group.clone(), node));
                }
            }
        }
        for (range, _, node) in &mut runs {
            node.set_children(children[range.clone()].to_vec());
        }
        runs
    }

    /// Note the list, the first node inside the group around it.
    pub(super) fn note_list(&mut self, children: &[NodeId], has_rows: bool) {
        self.list = children.first().copied().filter(|_| has_rows);
    }

    /// Whether the field was described before the ids it needs were known, so
    /// that another frame would describe it better.
    fn is_stale(&self) -> bool {
        self.described && self.given != self.wanted()
    }

    /// Whether to draw another frame, now that this one is built.
    pub(super) fn wants_frame(&mut self) -> bool {
        if !self.is_stale() {
            self.retries = 0;
            return false;
        }
        self.retries += 1;
        self.retries <= MAX_RETRIES
    }
}

/// The list's children once each run of rows in `runs` is held by its group.
pub(super) fn regroup(
    children: &[NodeId],
    runs: impl IntoIterator<Item = (Range<usize>, NodeId)>,
) -> Vec<NodeId> {
    let mut regrouped = Vec::with_capacity(children.len());
    let mut next = 0;
    for (range, group) in runs {
        regrouped.extend_from_slice(&children[next..range.start]);
        regrouped.push(group);
        next = range.end;
    }
    regrouped.extend_from_slice(&children[next..]);
    regrouped
}

/// A line read out when it changes, such as how many rows a query found. A
/// label takes its name from its value, and platforms differ in which of the
/// two they announce.
pub(super) fn status_node(status: &str) -> Node {
    let mut node = Node::new(Role::Label);
    node.set_live(Live::Polite);
    node.set_value(status);
    node
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELD: NodeId = NodeId(1);
    const LIST: NodeId = NodeId(2);

    fn group(entry_ix: usize, heading: &'static str) -> Option<RowGroup> {
        Some(RowGroup {
            entry_ix,
            heading: heading.into(),
        })
    }

    fn row(y: f64) -> Node {
        let mut node = Node::new(Role::ListBoxOption);
        node.set_bounds(Rect::new(0., y, 100., y + 20.));
        node
    }

    /// Build one frame the way the palette does, and return the field's node.
    fn frame(
        links: &mut CommandLinks,
        key: NodeId,
        rows: &[(usize, NodeId)],
        active: Option<usize>,
    ) -> Node {
        links.begin_frame(active.map(IndexPath::new));
        let mut field = Node::new(Role::EditableComboBox);
        links.describe_field(&mut field, key, !rows.is_empty());
        for (ix, _) in rows {
            links.show_row(IndexPath::new(*ix), None, &row(0.));
        }
        let ids = rows.iter().map(|(_, id)| *id).collect::<Vec<_>>();
        links.note_rows(&ids);
        links.note_list(&[LIST], !rows.is_empty());
        field
    }

    #[test]
    fn the_field_names_its_list_and_active_row_from_the_second_frame() {
        let mut links = CommandLinks::default();
        let rows = [(0, NodeId(10)), (1, NodeId(11))];

        let field = frame(&mut links, FIELD, &rows, None);
        assert_eq!(field.has_popup(), Some(HasPopup::Listbox));
        assert_eq!(field.is_expanded(), Some(true));
        assert!(field.controls().is_empty());
        assert!(links.is_stale());

        let field = frame(&mut links, FIELD, &rows, None);
        assert_eq!(field.controls(), [LIST]);
        assert_eq!(field.active_descendant(), None);
        assert!(!links.is_stale());

        // A row that was on screen before is known at once.
        let field = frame(&mut links, FIELD, &rows, Some(1));
        assert_eq!(field.active_descendant(), Some(NodeId(11)));
        assert!(!links.is_stale());
    }

    #[test]
    fn a_row_scrolled_into_view_is_named_one_frame_later() {
        let mut links = CommandLinks::default();
        frame(&mut links, FIELD, &[(0, NodeId(10))], None);

        let scrolled = [(5, NodeId(15))];
        let field = frame(&mut links, FIELD, &scrolled, Some(5));
        assert_eq!(field.active_descendant(), None);
        assert!(links.is_stale());
        let field = frame(&mut links, FIELD, &scrolled, Some(5));
        assert_eq!(field.active_descendant(), Some(NodeId(15)));
        assert!(!links.is_stale());
    }

    /// Naming a list that is not in the tree would stop the platform layer.
    #[test]
    fn a_list_that_is_gone_or_was_elsewhere_is_never_named() {
        let mut links = CommandLinks::default();
        let rows = [(0, NodeId(10))];
        frame(&mut links, FIELD, &rows, Some(0));

        let field = frame(&mut links, FIELD, &[], None);
        assert_eq!(field.is_expanded(), Some(false));
        assert!(field.controls().is_empty());
        assert!(!links.is_stale());

        frame(&mut links, FIELD, &rows, Some(0));
        // The same palette drawn somewhere else has other ids.
        let field = frame(&mut links, NodeId(7), &rows, Some(0));
        assert!(field.controls().is_empty());
        assert_eq!(field.active_descendant(), None);
        assert!(links.is_stale());
    }

    #[test]
    fn a_palette_without_a_field_asks_for_no_frames() {
        let mut links = CommandLinks::default();
        let rows = [(0, NodeId(10))];
        frame(&mut links, FIELD, &rows, None);
        frame(&mut links, FIELD, &rows, None);

        // The field was switched off; the list is still drawn.
        links.begin_frame(Some(IndexPath::new(0)));
        links.note_list(&[LIST], true);
        assert!(!links.wants_frame());
    }

    #[test]
    fn a_palette_drawn_in_two_places_stops_asking_for_frames() {
        let mut links = CommandLinks::default();
        let rows = [(0, NodeId(10))];
        let asked = (0..20)
            .filter(|ix| {
                frame(&mut links, NodeId(ix % 2), &rows, None);
                links.wants_frame()
            })
            .count();
        assert_eq!(asked, MAX_RETRIES);
    }

    #[test]
    fn a_held_arrow_key_still_ends_on_a_named_row() {
        let mut links = CommandLinks::default();
        for ix in 0..10 {
            frame(&mut links, FIELD, &[(ix, NodeId(10 + ix as u64))], Some(ix));
            assert!(links.wants_frame());
        }
    }

    #[test]
    fn rows_are_held_by_their_named_group() {
        let mut links = CommandLinks::default();
        links.begin_frame(None);
        links.show_row(IndexPath::new(0), None, &row(0.));
        links.show_row(IndexPath::new(0).section(1), group(1, "Notes"), &row(40.));
        links.show_row(IndexPath::new(1).section(1), group(1, "Notes"), &row(60.));
        links.show_row(IndexPath::new(0).section(2), group(2, "Notes"), &row(100.));
        let ids = [NodeId(10), NodeId(11), NodeId(12), NodeId(13)];

        let runs = links.note_rows(&ids);
        // Two groups may share a heading and stay two groups.
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].0, 1..3);
        assert_eq!(runs[0].2.label(), Some("Notes"));
        assert_eq!(runs[0].2.children(), [NodeId(11), NodeId(12)]);
        assert_eq!(runs[0].2.bounds(), Some(Rect::new(0., 40., 100., 80.)));
        assert_eq!(runs[1].2.children(), [NodeId(13)]);

        let held = regroup(&ids, [(1..3, NodeId(20)), (3..4, NodeId(21))]);
        assert_eq!(held, [NodeId(10), NodeId(20), NodeId(21)]);
    }
}
