// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A repository treemap that shows active work and file edits. Each tile
//! is sized by line count and grouped by folder. Markers show open files.
//! A single editor tints the tile in their colour. Multiple editors trigger
//! a conflict highlight. With no active editor, the tile takes the last
//! editor's tint only if they are still in the participant list.

use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, StyledExt as _, TextRole as _, h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas,
    div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, px,
};

use crate::common::pixel_mark;

const HEIGHT: f32 = 320.;
const NARROW_HEIGHT: f32 = 420.;
const NARROW: f32 = 480.;
const FOLDER_HEAD: f32 = 20.;
const GAP: f32 = 3.;
const MARK: f32 = 18.;

/// One change to a file.
#[derive(Clone, Debug)]
pub struct RepoEdit {
    agent: SharedString,
    added: u32,
    removed: u32,
}

impl RepoEdit {
    /// An edit by `agent` that added and removed this many lines.
    pub fn new(agent: impl Into<SharedString>, added: u32, removed: u32) -> Self {
        Self {
            agent: agent.into(),
            added,
            removed,
        }
    }
}

/// A file: its folder groups it, its lines are its area.
#[derive(Clone, Debug)]
pub struct RepoFile {
    path: SharedString,
    lines: u32,
    edits: Vec<RepoEdit>,
}

impl RepoFile {
    /// A file at `path` with this many lines.
    pub fn new(path: impl Into<SharedString>, lines: u32) -> Self {
        Self {
            path: path.into(),
            lines,
            edits: Vec::new(),
        }
    }

    /// Who changed it and how much, oldest first.
    pub fn edits(mut self, edits: impl IntoIterator<Item = RepoEdit>) -> Self {
        self.edits = edits.into_iter().collect();
        self
    }
}

/// What an agent is doing in its file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepoAction {
    #[default]
    /// Writing to it.
    Edit,
    /// Only reading it.
    Read,
}

/// A participant whose current file and edits appear on the map.
#[derive(Clone, Debug)]
pub struct RepoAgent {
    id: SharedString,
    name: SharedString,
    color: Option<Hsla>,
    file: Option<SharedString>,
    action: RepoAction,
    task: Option<SharedString>,
}

impl RepoAgent {
    /// An agent with an id that edits refer to, and a name to show.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color: None,
            file: None,
            action: RepoAction::Edit,
            task: None,
        }
    }

    /// Its colour; one from the palette by default.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// The file it is at, and what it does there.
    pub fn at(mut self, file: impl Into<SharedString>, action: RepoAction) -> Self {
        self.file = Some(file.into());
        self.action = action;
        self
    }

    /// What it is working on.
    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }
}

/// A rectangle: left, top, width, height.
pub type Rect = (f32, f32, f32, f32);

/// Lay values out as tiles that stay close to square, in order.
pub fn squarify(values: &[f32], rect: Rect) -> Vec<Rect> {
    let mut out = vec![(0., 0., 0., 0.); values.len()];
    let total: f32 = values.iter().map(|v| v.max(0.)).sum();
    if values.is_empty() || total <= 0. || rect.2 <= 0. || rect.3 <= 0. {
        return out;
    }
    let scale = rect.2 * rect.3 / total;
    let areas: Vec<f32> = values.iter().map(|v| v.max(0.) * scale).collect();
    let (mut x, mut y, mut w, mut h) = rect;
    let mut i = 0;
    while i < areas.len() {
        let side = w.min(h);
        let worst = |row: &[f32]| -> f32 {
            let sum: f32 = row.iter().sum();
            if sum <= 0. {
                return f32::MAX;
            }
            let max = row.iter().cloned().fold(0., f32::max);
            let min = row.iter().cloned().fold(f32::MAX, f32::min).max(0.0001);
            let s2 = side * side;
            (s2 * max / (sum * sum)).max(sum * sum / (s2 * min))
        };
        let mut end = i + 1;
        while end < areas.len() && worst(&areas[i..end + 1]) <= worst(&areas[i..end]) {
            end += 1;
        }
        let row = &areas[i..end];
        let sum: f32 = row.iter().sum();
        if w >= h {
            // A column along the left.
            let col_w = if h > 0. { sum / h } else { 0. };
            let mut cy = y;
            for (k, a) in row.iter().enumerate() {
                let th = if col_w > 0. { a / col_w } else { 0. };
                out[i + k] = (x, cy, col_w, th);
                cy += th;
            }
            x += col_w;
            w -= col_w;
        } else {
            let row_h = if w > 0. { sum / w } else { 0. };
            let mut cx = x;
            for (k, a) in row.iter().enumerate() {
                let tw = if row_h > 0. { a / row_h } else { 0. };
                out[i + k] = (cx, y, tw, row_h);
                cx += tw;
            }
            y += row_h;
            h -= row_h;
        }
        i = end;
    }
    out
}

/// The folder a path sits in, cut to `depth` levels; "" at the root.
pub fn folder(path: &str, depth: usize) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    let dirs = &parts[..parts.len().saturating_sub(1)];
    dirs[..dirs.len().min(depth)].join("/")
}

/// Files grouped by folder, in the order folders first appear; a path given
/// twice shows once.
pub fn group(files: &[RepoFile], depth: usize) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    let mut seen: Vec<&SharedString> = Vec::new();
    for (ix, f) in files.iter().enumerate() {
        if seen.contains(&&f.path) {
            continue;
        }
        seen.push(&f.path);
        let dir = folder(&f.path, depth);
        match out.iter_mut().find(|(d, _)| *d == dir) {
            Some((_, list)) => list.push(ix),
            None => out.push((dir, vec![ix])),
        }
    }
    out
}

/// "1,204"
pub fn format_lines(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// One codebase with its agents.
#[derive(IntoElement)]
pub struct RepoMap {
    id: ElementId,
    files: Vec<RepoFile>,
    agents: Vec<RepoAgent>,
    title: Option<SharedString>,
    branch: Option<SharedString>,
    depth: usize,
    style: StyleRefinement,
}

impl RepoMap {
    /// A map of `files`, with `agents` working in them.
    pub fn new(
        id: impl Into<ElementId>,
        files: impl IntoIterator<Item = RepoFile>,
        agents: impl IntoIterator<Item = RepoAgent>,
    ) -> Self {
        Self {
            id: id.into(),
            files: files.into_iter().collect(),
            agents: agents.into_iter().collect(),
            title: None,
            branch: None,
            depth: 2,
            style: StyleRefinement::default(),
        }
    }

    /// The repo's name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The branch the agents work on.
    pub fn branch(mut self, branch: impl Into<SharedString>) -> Self {
        self.branch = Some(branch.into());
        self
    }

    /// How many folder levels group the files; 2 by default.
    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth.max(1);
        self
    }
}

impl Styled for RepoMap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct Ui {
    focused: Option<usize>,
    hovered: Option<usize>,
    pinned: Option<usize>,
    /// Each agent's last file and its hop count, to glide the mark.
    at: HashMap<SharedString, (Option<usize>, Option<(usize, usize)>)>,
}

impl RenderOnce for RepoMap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui::default());
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();
        let width = area.get().size.width.to_f64() as f32;
        let width = if width > 0. { width } else { 800. };
        let narrow = width < NARROW;
        let height = if narrow { NARROW_HEIGHT } else { HEIGHT };
        let still = cx.reduce_motion();

        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let card_bg = theme.background;
        let orange = theme.yellow;
        let blue = theme.blue;
        let palette = [
            theme.blue,
            theme.magenta,
            theme.green,
            theme.cyan,
            theme.red,
            theme.yellow,
        ];
        let colors: Vec<Hsla> = self
            .agents
            .iter()
            .enumerate()
            .map(|(n, a)| a.color.unwrap_or(palette[n % palette.len()]))
            .collect();
        let agent_ix = |id: &SharedString| self.agents.iter().position(|a| &a.id == id);

        // Folders first, then the files inside each.
        let groups = group(&self.files, self.depth);
        let folder_lines: Vec<f32> = groups
            .iter()
            .map(|(_, list)| {
                list.iter()
                    .map(|ix| self.files[*ix].lines.max(1) as f32)
                    .sum()
            })
            .collect();
        let folder_rects = squarify(&folder_lines, (0., 0., width, height));
        let mut tiles: Vec<(usize, Rect)> = Vec::new();
        let mut heads: Vec<(String, Rect)> = Vec::new();
        for ((name, list), r) in groups.iter().zip(&folder_rects) {
            let head = if r.3 > FOLDER_HEAD * 2.5 && r.2 > 60. {
                FOLDER_HEAD
            } else {
                0.
            };
            heads.push((name.clone(), *r));
            let inner = (
                r.0 + GAP,
                r.1 + GAP + head,
                (r.2 - GAP * 2.).max(0.),
                (r.3 - GAP * 2. - head).max(0.),
            );
            let values: Vec<f32> = list
                .iter()
                .map(|ix| self.files[*ix].lines.max(1) as f32)
                .collect();
            for (ix, t) in list.iter().zip(squarify(&values, inner)) {
                tiles.push((*ix, t));
            }
        }
        let count = tiles.len();

        // Where each agent is, and whether two agents edit one file.
        let at: Vec<Option<usize>> = self
            .agents
            .iter()
            .map(|a| {
                a.file
                    .as_ref()
                    .and_then(|f| tiles.iter().position(|(ix, _)| &self.files[*ix].path == f))
            })
            .collect();
        for (n, agent) in self.agents.iter().enumerate() {
            let before = ui.read(cx).at.get(&agent.id).cloned();
            match before {
                Some((last, _)) if last == at[n] => {}
                Some((last, hop)) => {
                    let k = hop.map_or(1, |(_, k)| k + 1);
                    let next = last.map(|from| (from, k));
                    let id = agent.id.clone();
                    let now = at[n];
                    ui.update(cx, |ui, _| {
                        ui.at.insert(id, (now, next.or(hop)));
                    });
                }
                None => {
                    let id = agent.id.clone();
                    let now = at[n];
                    ui.update(cx, |ui, _| {
                        ui.at.insert(id, (now, None));
                    });
                }
            }
        }
        let editors = |t: usize| -> Vec<usize> {
            (0..self.agents.len())
                .filter(|n| at[*n] == Some(t) && self.agents[*n].action == RepoAction::Edit)
                .collect()
        };
        let readers = |t: usize| -> Vec<usize> {
            (0..self.agents.len())
                .filter(|n| at[*n] == Some(t) && self.agents[*n].action == RepoAction::Read)
                .collect()
        };
        let touched = |n: usize| -> usize {
            let id = &self.agents[n].id;
            tiles
                .iter()
                .enumerate()
                .filter(|(t, (ix, _))| {
                    self.files[*ix].edits.iter().any(|e| &e.agent == id) || at[n] == Some(*t)
                })
                .count()
        };

        let state = ui.read(cx);
        let focused = state.focused.filter(|t| *t < count);
        let hovered = state.hovered.filter(|t| *t < count);
        let pinned = state.pinned.filter(|n| *n < self.agents.len());
        let shown = hovered.or(focused);

        let describe = |t: usize| -> String {
            let file = &self.files[tiles[t].0];
            let mut words = format!("{}, {} lines", file.path, format_lines(file.lines));
            let eds = editors(t);
            let names = |list: &[usize]| {
                list.iter()
                    .map(|n| self.agents[*n].name.to_string())
                    .collect::<Vec<_>>()
                    .join(" and ")
            };
            if eds.len() > 1 {
                words.push_str(&format!(", conflict, {} editing", names(&eds)));
            } else if !eds.is_empty() {
                words.push_str(&format!(", {} editing", names(&eds)));
            }
            let rds = readers(t);
            if !rds.is_empty() {
                words.push_str(&format!(", {} reading", names(&rds)));
            }
            for e in &file.edits {
                let who = agent_ix(&e.agent)
                    .map(|n| self.agents[n].name.to_string())
                    .unwrap_or(e.agent.to_string());
                words.push_str(&format!(", {who} changed +{} −{}", e.added, e.removed));
            }
            words
        };

        let tile_els: Vec<AnyElement> = tiles
            .iter()
            .enumerate()
            .map(|(t, (ix, (x, y, w, h)))| {
                let file = &self.files[*ix];
                let eds = editors(t);
                let rds = readers(t);
                let conflict = eds.len() > 1;
                let last = file.edits.last().and_then(|e| agent_ix(&e.agent));
                let tint = eds.first().copied().or(last).map(|n| colors[n]);
                let faded = pinned.is_some_and(|n| {
                    let id = &self.agents[n].id;
                    at[n] != Some(t) && !file.edits.iter().any(|e| &e.agent == id)
                });
                let here = focused == Some(t);
                let added: u32 = file.edits.iter().map(|e| e.added).sum();
                let removed: u32 = file.edits.iter().map(|e| e.removed).sum();
                let lines = file.lines;
                let name = file.path.rsplit('/').next().unwrap_or("").to_string();
                let roomy = *w > 64. && *h > 28.;
                let fill = match (tint, eds.is_empty()) {
                    (Some(c), false) => c.opacity(0.16),
                    (Some(c), true) => c.opacity(0.08),
                    (None, _) => ink.opacity(0.04),
                };
                let ui_hover = ui.clone();
                let ui_click = ui.clone();
                let tile = div()
                    .id(part(format!("file-{t}")))
                    .absolute()
                    .left(px(*x))
                    .top(px(*y))
                    .w(px((*w - GAP).max(1.)))
                    .h(px((*h - GAP).max(1.)))
                    .overflow_hidden()
                    .rounded(corner::sm(cx))
                    .bg(fill)
                    .border_1()
                    .border_color(if here {
                        blue
                    } else if !rds.is_empty() {
                        colors[rds[0]].opacity(0.45)
                    } else {
                        ink.opacity(0.08)
                    })
                    .when(!rds.is_empty() && !here, |this| this.border_dashed())
                    .when(here, |this| this.border_2())
                    .opacity(if faded { 0.3 } else { 1. })
                    .cursor_pointer()
                    .hover(|this| this.border_color(ink.opacity(0.35)))
                    .on_hover(move |inside, _, cx| {
                        let inside = *inside;
                        ui_hover.update(cx, |ui, cx| {
                            if inside {
                                ui.hovered = Some(t);
                            } else if ui.hovered == Some(t) {
                                ui.hovered = None;
                            }
                            cx.notify();
                        })
                    })
                    .on_click(move |_, _, cx| {
                        ui_click.update(cx, |ui, cx| {
                            ui.focused = if ui.focused == Some(t) { None } else { Some(t) };
                            cx.notify();
                        })
                    })
                    .when(roomy, |this| {
                        this.child(
                            v_flex()
                                .absolute()
                                .left(px(7.))
                                .right(px(6.))
                                .top(px(5.))
                                .child(
                                    div()
                                        .truncate()
                                        .text_label()
                                        .text_color(ink)
                                        .child(name.clone()),
                                )
                                .when(added + removed == 0 && *h > 48., |this| {
                                    this.child(
                                        div()
                                            .truncate()
                                            .text_caption()
                                            .text_color(crate::common::control_label(
                                                theme.muted_foreground,
                                                cx,
                                            ))
                                            .child(format!("{} lines", format_lines(lines))),
                                    )
                                })
                                .when(added + removed > 0 && *h > 48., |this| {
                                    // Keep the counts readable at the peak of the conflict pulse.
                                    let tile_fill = if conflict {
                                        orange.opacity(if still { 0.28 } else { 0.36 })
                                    } else {
                                        fill
                                    };
                                    let surface =
                                        card_bg.blend(ink.opacity(0.025)).blend(tile_fill);
                                    this.child(
                                        h_flex()
                                            .gap_1()
                                            .text_caption()
                                            .child(
                                                div()
                                                    .text_color(crate::common::readable(
                                                        theme.green,
                                                        surface,
                                                        cx,
                                                    ))
                                                    .child(format!("+{added}")),
                                            )
                                            .child(
                                                div()
                                                    .text_color(crate::common::readable(
                                                        theme.red, surface, cx,
                                                    ))
                                                    .child(format!("−{removed}")),
                                            ),
                                    )
                                }),
                        )
                    });
                let tile = match (eds.first(), still) {
                    (Some(n), false) if !conflict => {
                        let color = colors[*n];
                        let w = *w;
                        tile.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .w(px(w * 0.6))
                                .with_animation(
                                    part(format!("sheen-{t}")),
                                    Animation::new(Duration::from_millis(1_800)).repeat(),
                                    move |this, p| {
                                        this.left(px(-w * 0.6 + p * w * 1.6)).bg(linear_gradient(
                                            90.,
                                            linear_color_stop(color.opacity(0.), 0.),
                                            linear_color_stop(color.opacity(0.16), 1.),
                                        ))
                                    },
                                ),
                        )
                        .into_any_element()
                    }
                    _ if conflict && !still => tile
                        .with_animation(
                            part(format!("blink-{t}")),
                            Animation::new(Duration::from_millis(900)).repeat(),
                            move |this, p| {
                                let on = 0.5 + 0.5 * (p * std::f32::consts::TAU).cos();
                                this.bg(orange.opacity(0.12 + 0.24 * on))
                                    .border_color(orange.opacity(0.6))
                            },
                        )
                        .into_any_element(),
                    _ if conflict => tile.bg(orange.opacity(0.28)).into_any_element(),
                    _ => tile.into_any_element(),
                };
                tile
            })
            .collect();

        let folder_els: Vec<AnyElement> = heads
            .iter()
            .map(|(name, (x, y, w, h))| {
                div()
                    .absolute()
                    .left(px(*x))
                    .top(px(*y))
                    .w(px(*w - 1.))
                    .h(px(*h - 1.))
                    .rounded(corner::md(cx))
                    .bg(ink.opacity(0.025))
                    .child(
                        div()
                            .px(px(GAP + 2.))
                            .h(px(FOLDER_HEAD))
                            .pt(px(1.))
                            .truncate()
                            .text_caption()
                            .text_color(quiet)
                            .child(if name.is_empty() {
                                "/".to_string()
                            } else {
                                format!("{name}/")
                            }),
                    )
                    .into_any_element()
            })
            .collect();

        // Each agent's mark sits at the top right of its file; several in one
        // file line up. A mark that moved hops from the old file.
        let corner = |t: usize, k: usize| -> (f32, f32) {
            let (_, (x, y, w, h)) = tiles[t];
            let left = (x + w - GAP - MARK - 3. - k as f32 * (MARK + 2.)).max(x + 2.);
            let top = y + (h - GAP - MARK).clamp(0., 3.);
            (left, top)
        };
        let marks: Vec<AnyElement> = self
            .agents
            .iter()
            .enumerate()
            .filter_map(|(n, agent)| {
                let t = at[n]?;
                let k = (0..n).filter(|m| at[*m] == Some(t)).count();
                let spot = corner(t, k);
                let writing = agent.action == RepoAction::Edit;
                let faded = pinned.is_some_and(|p| p != n);
                let mark = div()
                    .absolute()
                    .size(px(MARK))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner::sm(cx))
                    .bg(card_bg)
                    .border_1()
                    .border_color(colors[n].opacity(0.5))
                    .shadow_sm()
                    .opacity(if faded { 0.3 } else { 1. })
                    .child(pixel_mark(
                        part(format!("mark-{n}")),
                        &agent.id,
                        colors[n],
                        writing,
                        still,
                        3.,
                    ));
                let hop = ui
                    .read(cx)
                    .at
                    .get(&agent.id)
                    .and_then(|(_, h)| *h)
                    .filter(|(from, _)| *from < count);
                Some(match hop {
                    Some((from, k_hop)) if !still => {
                        let start = corner(from, 0);
                        mark.with_animation(
                            part(format!("hop-{n}-{k_hop}")),
                            Animation::new(Duration::from_millis(520)),
                            move |this, p| {
                                let e = 1. - (1. - p).powi(3);
                                let lift = (p * std::f32::consts::PI).sin() * 14.;
                                this.left(px(start.0 + (spot.0 - start.0) * e))
                                    .top(px(start.1 + (spot.1 - start.1) * e - lift))
                            },
                        )
                        .into_any_element()
                    }
                    _ => mark.left(px(spot.0)).top(px(spot.1)).into_any_element(),
                })
            })
            .collect();

        let measure = canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0();

        let map = {
            let ui = ui.clone();
            div()
                .id(part("map".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!(
                    "{} files",
                    self.title.clone().unwrap_or("Repository".into())
                ))
                .when_some(focused.map(describe), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(height))
                .rounded(corner::lg(cx))
                .focus_visible(|this| this.bg(ink.opacity(0.02)))
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let key = event.keystroke.key.as_str();
                    if count == 0 {
                        return;
                    }
                    let now = ui.read(cx).focused;
                    let next = match (key, now) {
                        ("escape", _) => None,
                        ("home", _) | ("right" | "down" | "left" | "up", None) => Some(0),
                        ("end", _) => Some(count - 1),
                        ("right" | "down", Some(t)) => Some((t + 1).min(count - 1)),
                        ("left" | "up", Some(t)) => Some(t.saturating_sub(1)),
                        _ => return,
                    };
                    ui.update(cx, |ui, cx| {
                        if key == "escape" && ui.focused.is_none() {
                            ui.pinned = None;
                        }
                        ui.focused = next;
                        cx.notify();
                    });
                    cx.stop_propagation();
                })
                .child(measure)
                .children(folder_els)
                .children(tile_els)
                .children(marks)
        };

        // The agents in the bar, as toggles that keep their files clear.
        let chips = h_flex()
            .flex_wrap()
            .gap_1p5()
            .children(self.agents.iter().enumerate().map(|(n, agent)| {
                let pressed = pinned == Some(n);
                let files = touched(n);
                let ui = ui.clone();
                h_flex()
                    .id(part(format!("agent-{n}")))
                    .tab_index(0)
                    .gap_1p5()
                    .h(px(24.))
                    .px_1p5()
                    .rounded(corner::md(cx))
                    .border_1()
                    .border_color(if pressed {
                        colors[n]
                    } else {
                        ink.opacity(0.12)
                    })
                    .when(pressed, |this| this.bg(colors[n].opacity(0.1)))
                    .cursor_pointer()
                    .hover(|this| this.bg(ink.opacity(0.04)))
                    .active(|this| this.bg(ink.opacity(0.08)))
                    .focus_visible(|this| this.border_2().border_color(blue))
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {} {}",
                        agent.name,
                        files,
                        if files == 1 { "file" } else { "files" }
                    ))
                    .aria_toggled(if pressed {
                        isonomic_ui::accesskit::Toggled::True
                    } else {
                        isonomic_ui::accesskit::Toggled::False
                    })
                    .on_click(move |_, _, cx| {
                        ui.update(cx, |ui, cx| {
                            ui.pinned = if ui.pinned == Some(n) { None } else { Some(n) };
                            cx.notify();
                        })
                    })
                    .child(pixel_mark(
                        part(format!("chip-mark-{n}")),
                        &agent.id,
                        colors[n],
                        false,
                        true,
                        2.,
                    ))
                    .child(
                        div()
                            .text_caption()
                            .text_color(ink)
                            .child(agent.name.clone()),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(quiet)
                            .child(files.to_string()),
                    )
            }));

        let card = shown.map(|t| {
            let file = &self.files[tiles[t].0];
            let eds = editors(t);
            let rds = readers(t);
            let mut rows: Vec<AnyElement> = Vec::new();
            for n in eds.iter().chain(&rds) {
                let a = &self.agents[*n];
                let verb = if a.action == RepoAction::Edit {
                    "editing"
                } else {
                    "reading"
                };
                rows.push(
                    h_flex()
                        .gap_1p5()
                        .child(div().size(px(8.)).rounded_full_style(cx).bg(colors[*n]))
                        .child(
                            div()
                                .text_caption()
                                .text_color(ink)
                                .child(format!("{} {verb}", a.name)),
                        )
                        .children(a.task.clone().map(|task| {
                            div()
                                .truncate()
                                .text_caption()
                                .text_color(quiet)
                                .child(task)
                        }))
                        .into_any_element(),
                );
            }
            for e in &file.edits {
                let n = agent_ix(&e.agent);
                rows.push(
                    h_flex()
                        .gap_1p5()
                        .child(
                            div()
                                .size(px(8.))
                                .rounded(corner::xs(cx))
                                .bg(n.map_or(quiet, |n| colors[n])),
                        )
                        .child(
                            div().text_caption().text_color(ink).child(
                                n.map(|n| self.agents[n].name.clone())
                                    .unwrap_or(e.agent.clone()),
                            ),
                        )
                        .child(
                            div()
                                .text_caption()
                                .text_color(crate::common::readable(
                                    theme.green,
                                    card_bg.blend(ink.opacity(0.04)),
                                    cx,
                                ))
                                .child(format!("+{}", e.added)),
                        )
                        .child(
                            div()
                                .text_caption()
                                .text_color(crate::common::readable(
                                    theme.red,
                                    card_bg.blend(ink.opacity(0.04)),
                                    cx,
                                ))
                                .child(format!("−{}", e.removed)),
                        )
                        .into_any_element(),
                );
            }
            v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_label()
                                .text_color(ink)
                                .child(file.path.clone()),
                        )
                        .when(eds.len() > 1, |this| {
                            this.child(div().text_caption().text_color(orange).child("Conflict"))
                        })
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .text_color(quiet)
                                .child(format!("{} lines", format_lines(file.lines))),
                        ),
                )
                .children(rows)
        });

        let moved = self
            .agents
            .iter()
            .enumerate()
            .filter_map(|(n, a)| {
                let t = at[n]?;
                Some(format!(
                    "{} at {}",
                    a.name,
                    self.files[tiles[t].0].path.rsplit('/').next().unwrap_or("")
                ))
            })
            .collect::<Vec<_>>()
            .join(", ");
        let changed = self.files.iter().filter(|f| !f.edits.is_empty()).count();
        let quiet = theme.muted_foreground;
        // The name, the branch on a soft chip, and how many files changed.
        let head = h_flex()
            .gap_2()
            .child(
                Icon::new(CatalogIcon::Folder)
                    .size(px(15.))
                    .text_color(quiet),
            )
            .child(
                div()
                    .text_body_large()
                    .font_medium()
                    .child(self.title.clone().unwrap_or("Repository".into())),
            )
            .children(self.branch.clone().map(|b| {
                h_flex()
                    .gap_1()
                    .px_1p5()
                    .rounded(corner::sm(cx))
                    .bg(theme.muted)
                    .text_body()
                    .text_color(quiet)
                    .child(Icon::new(CatalogIcon::Branch).size(px(12.)))
                    .child(b)
            }))
            .child(div().flex_1())
            .child(
                h_flex()
                    .gap_1()
                    .text_body()
                    .text_color(quiet)
                    .when(changed > 0, |this| {
                        this.child(
                            div()
                                .font_medium()
                                .text_color(theme.foreground)
                                .child(changed.to_string()),
                        )
                        .child(format!("of {count} files changed"))
                    })
                    .when(changed == 0, |this| this.child(format!("{count} files"))),
            );

        v_flex()
            .id(self.id.clone())
            .w_full()
            .gap_3()
            .child(head)
            .when(!self.agents.is_empty(), |this| this.child(chips))
            // The map sits in a white frame with a hairline edge.
            .child(
                div()
                    .w_full()
                    .p(px(5.))
                    .rounded(corner::xl(cx))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .child(map),
            )
            .children(card)
            .child(
                div()
                    .id(part("said".into()))
                    .role(Role::Status)
                    .aria_label(moved)
                    .h(px(1.))
                    .overflow_hidden(),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fill_the_rect_in_proportion() {
        let tiles = squarify(&[6., 6., 4., 3., 2., 2., 1.], (0., 0., 600., 400.));
        let area: f32 = tiles.iter().map(|t| t.2 * t.3).sum();
        assert!((area - 240_000.).abs() < 1.);
        assert!((tiles[0].2 * tiles[0].3 - 60_000.).abs() < 1.);
        for t in &tiles {
            assert!(t.0 >= -0.01 && t.1 >= -0.01);
            assert!(t.0 + t.2 <= 600.01 && t.1 + t.3 <= 400.01);
        }
        assert!(
            squarify(&[0., 0.], (0., 0., 10., 10.))
                .iter()
                .all(|t| t.2 == 0.)
        );
    }

    #[test]
    fn files_group_by_folder() {
        assert_eq!(folder("src/lib/auth/token.ts", 2), "src/lib");
        assert_eq!(folder("README.md", 2), "");
        let files = [
            RepoFile::new("src/lib/a.ts", 10),
            RepoFile::new("tests/a.ts", 10),
            RepoFile::new("src/lib/b.ts", 10),
            RepoFile::new("src/lib/a.ts", 99),
        ];
        let groups = group(&files, 2);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0], ("src/lib".to_string(), vec![0, 2]));
        assert_eq!(format_lines(1204), "1,204");
    }
}
