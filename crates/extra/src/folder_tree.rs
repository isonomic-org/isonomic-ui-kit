// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder tree: nested folders and files that open and close in a card, with counts or dates beside rows, archived rows dimmed, and a full keyboard path.
//!
//! The card has a header (a title and a quieter name beside it) and a footer
//! bar that shows the picked row's path, or a hint until one is picked.
//!
//! Up and Down move through what's showing, Home and End jump to its first
//! and last row. Right opens a folder, or steps
//! into it when it's open; Left closes it, or steps out to its parent.
//! Enter opens a file. Clicking a folder's chevron opens or closes it, and
//! clicking a row picks it. The tree reports what's picked and opened.

use isonomic_ui::assets::IconName as CatalogIcon;
use std::collections::HashSet;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, IconNamed as _, Sizable as _, StyledExt as _, h_flex, look,
    press_fills, v_flex,
};
use isonomic_ui::{
    App, Context, ElementId, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::focus_ring_shadow;

/// A folder or a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    /// Unique among all nodes.
    pub id: SharedString,
    /// What shows.
    pub label: SharedString,
    /// What's inside. A node with none is a file.
    pub children: Vec<TreeNode>,
    /// A count shown beside it, such as unread items.
    pub count: Option<usize>,
    /// A quiet note at the row's far end, such as "Today".
    pub meta: Option<SharedString>,
    /// Kept but put away: drawn dimmed, with "archived" after its name.
    pub archived: bool,
}

impl TreeNode {
    /// A file.
    pub fn file(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
            count: None,
            meta: None,
            archived: false,
        }
    }

    /// A folder holding `children`.
    pub fn folder(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        children: Vec<TreeNode>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children,
            count: None,
            meta: None,
            archived: false,
        }
    }

    /// Show a count beside it.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Show a quiet note at the row's far end, such as a date.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// Mark it archived: dimmed, with "archived" after its name.
    pub fn archived(mut self) -> Self {
        self.archived = true;
        self
    }

    fn is_folder(&self) -> bool {
        !self.children.is_empty()
    }
}

/// One row that's showing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    /// How deep it sits, from 0.
    pub depth: usize,
    /// The node's id.
    pub id: SharedString,
    /// The parent's id, if any.
    pub parent: Option<SharedString>,
    /// Whether it's a folder.
    pub folder: bool,
}

/// The rows showing when the folders in `open` are open, top to bottom.
pub fn visible_rows(nodes: &[TreeNode], open: &HashSet<SharedString>) -> Vec<TreeRow> {
    fn walk(
        nodes: &[TreeNode],
        open: &HashSet<SharedString>,
        depth: usize,
        parent: Option<&SharedString>,
        out: &mut Vec<TreeRow>,
    ) {
        for node in nodes {
            out.push(TreeRow {
                depth,
                id: node.id.clone(),
                parent: parent.cloned(),
                folder: node.is_folder(),
            });
            if node.is_folder() && open.contains(&node.id) {
                walk(&node.children, open, depth + 1, Some(&node.id), out);
            }
        }
    }
    let mut out = Vec::new();
    walk(nodes, open, 0, None, &mut out);
    out
}

/// The labels from the top of the tree down to the node `id`.
pub fn path_to(nodes: &[TreeNode], id: &str) -> Vec<SharedString> {
    for node in nodes {
        if node.id == id {
            return vec![node.label.clone()];
        }
        let below = path_to(&node.children, id);
        if !below.is_empty() {
            let mut path = vec![node.label.clone()];
            path.extend(below);
            return path;
        }
    }
    Vec::new()
}

fn find<'a>(nodes: &'a [TreeNode], id: &str) -> Option<&'a TreeNode> {
    nodes.iter().find_map(|node| {
        if node.id == id {
            Some(node)
        } else {
            find(&node.children, id)
        }
    })
}

/// What the tree reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEvent {
    /// A row was picked.
    Pick(SharedString),
    /// A file was opened.
    Open(SharedString),
}

/// Nested folders and files.
pub struct FolderTree {
    nodes: Vec<TreeNode>,
    open: HashSet<SharedString>,
    picked: Option<SharedString>,
    label: SharedString,
    title: Option<SharedString>,
    subtitle: Option<SharedString>,
    hint: SharedString,
    focus: FocusHandle,
}

impl EventEmitter<TreeEvent> for FolderTree {}

impl Focusable for FolderTree {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FolderTree {
    /// Create a tree with nothing open.
    pub fn new(
        label: impl Into<SharedString>,
        nodes: Vec<TreeNode>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            nodes,
            open: HashSet::new(),
            picked: None,
            label: label.into(),
            title: None,
            subtitle: None,
            hint: "Pick a file".into(),
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// Open these folders to start.
    pub fn opened(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.open.extend(ids.into_iter().map(Into::into));
        self
    }

    /// A title in the card's header, with a quieter name beside it.
    pub fn title(
        mut self,
        title: impl Into<SharedString>,
        subtitle: Option<impl Into<SharedString>>,
    ) -> Self {
        self.title = Some(title.into());
        self.subtitle = subtitle.map(Into::into);
        self
    }

    /// What the footer says until a row is picked. "Pick a file" by default.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = hint.into();
        self
    }

    /// The picked row's id.
    pub fn picked(&self) -> Option<&SharedString> {
        self.picked.as_ref()
    }

    fn pick(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if self.picked.as_ref() != Some(&id) {
            self.picked = Some(id.clone());
            cx.emit(TreeEvent::Pick(id));
        }
        cx.notify();
    }

    fn toggle(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if !self.open.remove(id) {
            self.open.insert(id.clone());
        }
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let rows = visible_rows(&self.nodes, &self.open);
        if rows.is_empty() {
            return;
        }
        let at = self
            .picked
            .as_ref()
            .and_then(|id| rows.iter().position(|r| &r.id == id));
        let row = at.map(|ix| rows[ix].clone());
        match event.keystroke.key.as_str() {
            "down" => {
                let next = at.map_or(0, |ix| (ix + 1).min(rows.len() - 1));
                self.pick(rows[next].id.clone(), cx);
            }
            "up" => {
                let next = at.map_or(0, |ix| ix.saturating_sub(1));
                self.pick(rows[next].id.clone(), cx);
            }
            "home" if at != Some(0) => self.pick(rows[0].id.clone(), cx),
            "end" if at != Some(rows.len() - 1) => {
                self.pick(rows[rows.len() - 1].id.clone(), cx);
            }
            "right" => {
                if let Some(row) = row.filter(|r| r.folder) {
                    if self.open.contains(&row.id) {
                        if let Some(child) = rows.get(at.unwrap_or(0) + 1) {
                            self.pick(child.id.clone(), cx);
                        }
                    } else {
                        self.toggle(&row.id, cx);
                    }
                }
            }
            "left" => match row {
                Some(row) if row.folder && self.open.contains(&row.id) => self.toggle(&row.id, cx),
                Some(TreeRow {
                    parent: Some(parent),
                    ..
                }) => self.pick(parent, cx),
                _ => {}
            },
            "enter" => match row {
                Some(row) if row.folder => self.toggle(&row.id, cx),
                Some(row) => cx.emit(TreeEvent::Open(row.id)),
                None => {}
            },
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for FolderTree {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let ink = theme.foreground;
        let hairline = look::ink::hairline(cx);
        let card_bg = theme.background;
        let radius = theme.radius_lg;
        let resting = look::surface::resting(cx);
        let picked_bg = theme.accent;
        let hover = look::ink::wash_strong(cx);
        let (_, held) = press_fills(isonomic_ui::transparent_black(), cx);
        let ring = theme.ring;
        let focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let rows = visible_rows(&self.nodes, &self.open);
        let hovers: Vec<_> = rows
            .iter()
            .map(|row| {
                look::tracked_hover(
                    ElementId::Name(format!("tree-row-hover-{}", row.id).into()),
                    true,
                    window,
                    cx,
                )
            })
            .collect();

        let items = rows.into_iter().zip(hovers).map(|(row, (fade, on_hover))| {
            let node = find(&self.nodes, &row.id).cloned();
            let open = self.open.contains(&row.id);
            let picked = self.picked.as_ref() == Some(&row.id);
            let id = row.id.clone();
            let toggle_id = row.id.clone();
            let label = node.as_ref().map(|n| n.label.clone()).unwrap_or_default();
            let count = node.as_ref().and_then(|n| n.count);
            let meta = node.as_ref().and_then(|n| n.meta.clone());
            let archived = node.as_ref().is_some_and(|n| n.archived);
            let lettered = label.ends_with(".md") || label.ends_with(".txt");
            h_flex()
                .id(ElementId::Name(format!("tree-row-{}", row.id).into()))
                .h(px(28.))
                .pl_1()
                .pr_2()
                .rounded(corner::md(cx))
                .text_body_large()
                .text_color(ink)
                .cursor_pointer()
                .when(picked, |this| this.bg(picked_bg))
                .when(picked && focused, |this| this.border_1().border_color(ring))
                .when(!picked, |this| {
                    this.bg(crate::common::faded(hover, fade))
                        .active(move |style| style.bg(held))
                })
                .on_hover(on_hover)
                .role(Role::TreeItem)
                .aria_level(row.depth + 1)
                .when(row.folder, |this| this.aria_expanded(open))
                .aria_label({
                    let mut spoken = match (row.folder, open) {
                        (true, true) => format!("{label}, folder, open"),
                        (true, false) => format!("{label}, folder, closed"),
                        _ => label.to_string(),
                    };
                    if archived {
                        spoken.push_str(", archived");
                    }
                    if let Some(meta) = &meta {
                        spoken.push_str(&format!(", {meta}"));
                    }
                    spoken
                })
                .aria_selected(picked)
                .on_click(
                    cx.listener(move |this, event: &isonomic_ui::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.pick(id.clone(), cx);
                        if event.click_count() >= 2 {
                            let is_folder = find(&this.nodes, &id).is_some_and(TreeNode::is_folder);
                            if is_folder {
                                this.toggle(&id, cx);
                            } else {
                                cx.emit(TreeEvent::Open(id.clone()));
                            }
                        }
                    }),
                )
                // A guide line under each open folder this row sits in.
                .children((0..row.depth).map(|_| {
                    div().flex_none().relative().w(px(16.)).h_full().child(
                        div()
                            .absolute()
                            .top(px(-1.))
                            .bottom_0()
                            .left(px(7.5))
                            .w(px(1.))
                            .bg(hairline),
                    )
                }))
                .child(
                    div()
                        .id(ElementId::Name(format!("tree-chevron-{}", row.id).into()))
                        .w(px(16.))
                        .mr_1()
                        .flex()
                        .justify_center()
                        .when(archived, |this| this.opacity(0.5))
                        .when(row.folder, |this| {
                            this.child(
                                Icon::new(if open {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .xsmall()
                                .text_color(quiet),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle(&toggle_id, cx);
                                },
                            ))
                        }),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .when(archived, |this| this.opacity(0.45))
                        .child(
                            Icon::default()
                                .path(match (row.folder, open) {
                                    (true, true) => CatalogIcon::FolderOpened.path(),
                                    (true, false) => IconName::Folder.path(),
                                    _ if lettered => IconName::FileText.path(),
                                    _ => IconName::File.path(),
                                })
                                .with_size(px(16.))
                                .flex_none()
                                .text_color(quiet),
                        )
                        .child(div().flex_1().min_w_0().truncate().child(if archived {
                            format!("{label} \u{00b7} archived").into()
                        } else {
                            label
                        })),
                )
                .when_some(meta.filter(|_| !archived), |this, meta| {
                    this.child(div().flex_none().text_body().text_color(quiet).child(meta))
                })
                .when_some(count, |this, count| {
                    this.child(
                        div()
                            .flex_none()
                            .text_body()
                            .text_color(quiet)
                            .child(count.to_string()),
                    )
                })
        });

        let footer: SharedString = match &self.picked {
            Some(id) => path_to(&self.nodes, id)
                .iter()
                .map(|label| label.as_ref())
                .collect::<Vec<_>>()
                .join(" / ")
                .into(),
            None => self.hint.clone(),
        };

        let tree = v_flex()
            .id("folder-tree")
            .track_focus(&self.focus)
            // Until a row is picked the ring is the tree's own.
            .when(self.picked.is_none(), |this| {
                let ring = focus_ring_shadow(true, cx);
                this.rounded(corner::md(cx))
                    .focus_visible(move |style| style.shadow(vec![ring]))
            })
            .gap_px()
            .role(Role::Tree)
            .aria_label(self.label.clone())
            .on_key_down(cx.listener(Self::key_down))
            .children(items);

        v_flex()
            .w_full()
            .min_w(px(280.))
            .rounded(radius)
            .border_1()
            .border_color(hairline)
            .bg(card_bg)
            .shadow(resting)
            .overflow_hidden()
            .when_some(self.title.clone(), |this, title| {
                this.child(
                    h_flex()
                        .gap_2()
                        .px_3p5()
                        .pt_3p5()
                        .pb_2()
                        .child(
                            div()
                                .text_title()
                                .font_medium()
                                .text_color(ink)
                                .child(title),
                        )
                        .when_some(self.subtitle.clone(), |this, subtitle| {
                            this.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_body()
                                    .text_color(quiet)
                                    .child(subtitle),
                            )
                        }),
                )
            })
            .child(div().px_2().pb(px(28.)).child(tree))
            .child(
                div()
                    .px_3p5()
                    .py_2p5()
                    .border_t_1()
                    .border_color(hairline)
                    .text_body()
                    .text_color(quiet)
                    .truncate()
                    .child(footer),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<TreeNode> {
        vec![
            TreeNode::folder(
                "clients",
                "Clients",
                vec![
                    TreeNode::folder(
                        "harbor",
                        "Harbor Dental",
                        vec![TreeNode::file("harbor-q3", "Q3 report.pdf")],
                    ),
                    TreeNode::file("brightline", "Brightline notes.txt"),
                ],
            ),
            TreeNode::file("readme", "Read me.txt"),
        ]
    }

    #[test]
    fn rows_follow_open_folders() {
        let nodes = sample();
        let closed = visible_rows(&nodes, &HashSet::new());
        assert_eq!(
            closed.iter().map(|r| r.id.as_ref()).collect::<Vec<_>>(),
            ["clients", "readme"]
        );
        let open: HashSet<SharedString> = ["clients".into(), "harbor".into()].into_iter().collect();
        let rows = visible_rows(&nodes, &open);
        assert_eq!(
            rows.iter().map(|r| r.id.as_ref()).collect::<Vec<_>>(),
            ["clients", "harbor", "harbor-q3", "brightline", "readme"]
        );
        assert_eq!(rows[2].depth, 2);
        assert_eq!(rows[2].parent.as_deref(), Some("harbor"));
        assert!(rows[1].folder && !rows[2].folder);
        assert_eq!(
            find(&nodes, "harbor-q3").map(|n| n.label.as_ref()),
            Some("Q3 report.pdf")
        );
        assert_eq!(TreeNode::file("a", "A").count(3).count, Some(3));
        assert_eq!(
            path_to(&nodes, "harbor-q3"),
            ["Clients", "Harbor Dental", "Q3 report.pdf"]
        );
        assert!(path_to(&nodes, "nope").is_empty());
        let old = TreeNode::file("a", "A").archived().meta("Today");
        assert!(old.archived);
        assert_eq!(old.meta.as_deref(), Some("Today"));
    }
}
