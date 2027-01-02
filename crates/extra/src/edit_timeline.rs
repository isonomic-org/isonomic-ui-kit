// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edit timeline: lines added and removed over time, as a chart over the files they went to.
//!
//! A heading names who is editing and what, with the lines added and
//! removed so far and across how many files. The chart draws the running
//! totals of added and removed lines against time up to the playhead,
//! which a dotted line marks; clicking the chart or Left and Right while it
//! has focus move the playhead, and Replay, when `on_play` is set, plays
//! it from the start. Under
//! the chart, one row per file with a bar of its added and removed lines;
//! pressing a row picks out that file's edits. A legend closes it with
//! the net change.

use std::{cell::Cell, rc::Rc};

use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, fill, point,
    prelude::FluentBuilder as _, px, relative, size,
};

use crate::common::{KeyStopExt as _, Tone, dashed_line, dot_grid_mark, resting_shadow};

/// One edit to one file.
#[derive(Debug, Clone, PartialEq)]
pub struct FileEdit {
    /// Identifies it.
    pub id: SharedString,
    /// The file's id.
    pub file: SharedString,
    /// When, in seconds from the start.
    pub at: u32,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// Who made it, by an author id.
    pub by: SharedString,
    /// What it did, in a few words.
    pub summary: SharedString,
}

impl FileEdit {
    /// Create an edit.
    pub fn new(
        id: impl Into<SharedString>,
        file: impl Into<SharedString>,
        at: u32,
        by: impl Into<SharedString>,
        summary: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            file: file.into(),
            at,
            added: 0,
            removed: 0,
            by: by.into(),
            summary: summary.into(),
        }
    }

    /// Set the lines added and removed.
    pub fn lines(mut self, added: u32, removed: u32) -> Self {
        self.added = added;
        self.removed = removed;
        self
    }
}

/// The last edit at or before `at`, if any.
pub fn edit_at(edits: &[FileEdit], at: u32) -> Option<&FileEdit> {
    edits.iter().filter(|e| e.at <= at).max_by_key(|e| e.at)
}

/// Lines added and removed up to `at`.
pub fn totals_until(edits: &[FileEdit], at: u32) -> (u32, u32) {
    edits
        .iter()
        .filter(|e| e.at <= at)
        .fold((0, 0), |(a, r), e| (a + e.added, r + e.removed))
}

fn mmss(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// A round top for the line axis, at least `peak`, and its step.
fn axis(peak: u32) -> (u32, u32) {
    let peak = peak.max(4);
    let raw = peak.div_ceil(4);
    let magnitude = 10u32.pow(raw.max(1).ilog10());
    let step = [1, 2, 5, 10]
        .into_iter()
        .map(|m| m * magnitude)
        .find(|s| *s >= raw)
        .unwrap_or(raw);
    (step * peak.div_ceil(step), step)
}

/// The running totals of added and removed lines at each edit up to `until`,
/// as (time, added, removed), starting from zero at the start.
fn running(edits: &[FileEdit], file: Option<&SharedString>, until: u32) -> Vec<(u32, u32, u32)> {
    let mut sorted: Vec<&FileEdit> = edits
        .iter()
        .filter(|e| e.at <= until && file.is_none_or(|f| &e.file == f))
        .collect();
    sorted.sort_by_key(|e| e.at);
    let mut out = vec![(0, 0, 0)];
    let (mut added, mut removed) = (0, 0);
    for edit in sorted {
        added += edit.added;
        removed += edit.removed;
        out.push((edit.at, added, removed));
    }
    out
}

type SeekHandler = Rc<dyn Fn(u32, &mut Window, &mut App)>;
type PlayHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type EditHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Lines added and removed over time, by file.
#[derive(IntoElement)]
pub struct EditTimeline {
    id: ElementId,
    style: StyleRefinement,
    title: Option<SharedString>,
    context: Option<SharedString>,
    files: Vec<(SharedString, SharedString)>,
    authors: Vec<(SharedString, SharedString)>,
    edits: Vec<FileEdit>,
    length: u32,
    playhead: u32,
    playing: bool,
    selected: Option<SharedString>,
    on_seek: Option<SeekHandler>,
    on_play: Option<PlayHandler>,
    on_select: Option<EditHandler>,
}

impl EditTimeline {
    /// Create a timeline for files and authors, each given as id and name.
    pub fn new(
        id: impl Into<ElementId>,
        files: Vec<(SharedString, SharedString)>,
        authors: Vec<(SharedString, SharedString)>,
        edits: Vec<FileEdit>,
    ) -> Self {
        let length = edits.iter().map(|e| e.at).max().unwrap_or(0).max(1);
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: None,
            context: None,
            files,
            authors,
            edits,
            length,
            playhead: length,
            playing: false,
            selected: None,
            on_seek: None,
            on_play: None,
            on_select: None,
        }
    }

    /// The heading, such as who edits. The latest editor's name by default.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A quiet note after the heading, such as the change request it is for.
    pub fn context(mut self, context: impl Into<SharedString>) -> Self {
        self.context = Some(context.into());
        self
    }

    /// How long the axis runs, in seconds, when it should reach past the last edit.
    pub fn length(mut self, secs: u32) -> Self {
        self.length = secs.max(self.length).max(1);
        self.playhead = self.playhead.min(self.length);
        self
    }

    /// Where the playhead is, in seconds.
    pub fn playhead(mut self, at: u32) -> Self {
        self.playhead = at.min(self.length);
        self
    }

    /// Whether it's replaying.
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    /// The selected edit. Its file is picked out.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Run when the chart is clicked or stepped, with the time picked.
    pub fn on_seek(mut self, handler: impl Fn(u32, &mut Window, &mut App) + 'static) -> Self {
        self.on_seek = Some(Rc::new(handler));
        self
    }

    /// Run when Replay or Pause is clicked, with whether to play. Without
    /// it the legend has no Replay button.
    pub fn on_play(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_play = Some(Rc::new(handler));
        self
    }

    /// Run when a file's row is pressed, with that file's latest edit.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for EditTimeline {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Split a path into its folder and its name.
fn split_path(path: &str) -> (String, String) {
    match path.rfind('/') {
        Some(at) => (path[..=at].to_string(), path[at + 1..].to_string()),
        None => (String::new(), path.to_string()),
    }
}

impl RenderOnce for EditTimeline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state((self.id.clone(), "chart-focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let ring = focus.is_focused(window) && window.last_input_was_keyboard();
        let area = window
            .use_keyed_state((self.id.clone(), "chart-area"), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill_color = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let added_color = Tone::Success.color(cx);
        let removed_color = Tone::Danger.color(cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let playhead = self.playhead;
        let length = self.length;
        let picked_file = self
            .selected
            .as_ref()
            .and_then(|id| self.edits.iter().find(|e| &e.id == id))
            .map(|e| e.file.clone());
        let (added, removed) = totals_until(&self.edits, playhead);
        let touched = self
            .files
            .iter()
            .filter(|(id, _)| self.edits.iter().any(|e| &e.file == id && e.at <= playhead))
            .count();
        let latest = edit_at(&self.edits, playhead);
        let file_name = |id: &SharedString| {
            self.files
                .iter()
                .find(|(f, _)| f == id)
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| id.clone())
        };
        let title = self.title.clone().unwrap_or_else(|| {
            latest
                .and_then(|e| self.authors.iter().find(|(a, _)| a == &e.by))
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| "Edits".into())
        });
        let editing = latest.map(|e| split_path(&file_name(&e.file)));

        let tag = |text: String, color: Hsla| {
            div()
                .px_1p5()
                .rounded(corner::sm(cx))
                .bg(color.opacity(0.12))
                .text_color(color)
                .child(text)
        };
        let header = h_flex()
            .items_start()
            .gap_2p5()
            .child(
                div()
                    .mt(px(2.))
                    .child(dot_grid_mark(cx.theme().info, 3., cx)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(div().font_medium().child(title))
                            .children(
                                self.context
                                    .clone()
                                    .map(|c| div().text_color(quiet).child(format!("\u{b7} {c}"))),
                            ),
                    )
                    .children(editing.map(|(folder, name)| {
                        h_flex()
                            .text_caption()
                            .text_color(quiet)
                            .child(if self.playing {
                                "Editing\u{a0}"
                            } else {
                                "Last edited\u{a0}"
                            })
                            .child(folder)
                            .child(div().text_color(ink).child(name))
                    })),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_1p5()
                    .child(tag(format!("+{added}"), added_color))
                    .child(tag(format!("\u{2212}{removed}"), removed_color))
                    .child(div().text_color(quiet).child(format!(
                        "across {touched} file{}",
                        if touched == 1 { "" } else { "s" }
                    ))),
            );

        // The chart.
        let run = running(&self.edits, picked_file.as_ref(), playhead);
        let peak = self
            .edits
            .iter()
            .filter(|e| picked_file.as_ref().is_none_or(|f| &e.file == f))
            .fold((0, 0), |(a, r), e| (a + e.added, r + e.removed));
        let (top, step) = axis(peak.0.max(peak.1));
        let ticks: Vec<u32> = (0..=4).map(|i| length * i / 4).collect();
        let measure = {
            let area = area.clone();
            canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0()
        };
        let plot = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                let origin = bounds.origin;
                let x = |t: u32| t as f32 / length as f32 * w;
                let y = |v: u32| h - v as f32 / top as f32 * h;
                let mut v = 0;
                while v <= top {
                    if v > 0 {
                        dashed_line(origin, (0., y(v)), (w, y(v)), line, window);
                    }
                    v += step;
                }
                let mut base = PathBuilder::stroke(px(1.));
                base.move_to(origin + point(px(0.), px(h)));
                base.line_to(origin + point(px(w), px(h)));
                if let Ok(path) = base.build() {
                    window.paint_path(path, line);
                }
                dashed_line(origin, (x(playhead), 0.), (x(playhead), h), quiet, window);
                let series = |pick: fn(&(u32, u32, u32)) -> u32| -> Vec<(f32, f32)> {
                    let mut pts = Vec::new();
                    for (i, p) in run.iter().enumerate() {
                        if i > 0 {
                            // Hold the total flat until the next edit.
                            pts.push((x(p.0), y(pick(&run[i - 1]))));
                        }
                        pts.push((x(p.0), y(pick(p))));
                    }
                    pts.push((x(playhead), y(pick(run.last().unwrap_or(&(0, 0, 0))))));
                    pts
                };
                for (pts, color) in [
                    (series(|p| p.1), added_color.opacity(0.7)),
                    (series(|p| p.2), removed_color.opacity(0.7)),
                ] {
                    let mut edge = PathBuilder::stroke(px(1.5));
                    edge.move_to(origin + point(px(pts[0].0), px(pts[0].1)));
                    for p in &pts[1..] {
                        edge.line_to(origin + point(px(p.0), px(p.1)));
                    }
                    if let Ok(path) = edge.build() {
                        window.paint_path(path, color);
                    }
                    if let Some(end) = pts.last() {
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    origin + point(px(end.0 - 3.5), px(end.1 - 3.5)),
                                    size(px(7.), px(7.)),
                                ),
                                color,
                            )
                            .corner_radii(px(3.5)),
                        );
                    }
                }
            },
        )
        .absolute()
        .inset_0();
        let chart = {
            let on_seek = self.on_seek.clone();
            let click_seek = self.on_seek.clone();
            let key_focus = focus.clone();
            let nudge = (length / 20).max(1);
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    v_flex()
                        .w(px(28.))
                        .h(px(160.))
                        .flex_none()
                        .justify_between()
                        .items_end()
                        .text_caption()
                        .text_color(look::ink::faint(cx))
                        .children(
                            (0..=top / step)
                                .rev()
                                .map(|i| div().mt(px(-7.)).child((i * step).to_string())),
                        ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .id(child_id("chart".into()))
                                .track_focus(&focus)
                                .role(Role::Slider)
                                .aria_label(format!(
                                    "Lines over time: {added} added, {removed} removed by {}",
                                    mmss(playhead)
                                ))
                                .relative()
                                .h(px(160.))
                                .cursor_pointer()
                                .when(ring, |this| this.focus_ring_style(window, cx))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    move |event: &MouseDownEvent, window, cx| {
                                        let bounds = area.get();
                                        let w = f32::from(bounds.size.width);
                                        if w <= 0. {
                                            return;
                                        }
                                        let rel = (f32::from(event.position.x - bounds.left()) / w)
                                            .clamp(0., 1.);
                                        if let Some(handler) = &click_seek {
                                            handler(
                                                (rel * length as f32).round() as u32,
                                                window,
                                                cx,
                                            );
                                        }
                                    },
                                )
                                .on_key_down(move |event, window, cx| {
                                    if !key_focus.is_focused(window) {
                                        return;
                                    }
                                    if event.keystroke.modifiers.modified() {
                                        return;
                                    }
                                    // Escape leaves the replay and goes back
                                    // to the latest edit, as End does.
                                    let next = match event.keystroke.key.as_str() {
                                        "left" => playhead.saturating_sub(nudge),
                                        "right" => (playhead + nudge).min(length),
                                        "home" => 0,
                                        "end" | "escape" => length,
                                        _ => return,
                                    };
                                    if next != playhead {
                                        if let Some(handler) = &on_seek {
                                            handler(next, window, cx);
                                        }
                                        cx.stop_propagation();
                                    }
                                })
                                .child(measure)
                                .child(plot),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .text_caption()
                                .text_color(look::ink::faint(cx))
                                .children(ticks.iter().map(|t| div().child(mmss(*t)))),
                        ),
                )
        };

        // One row per file.
        let widest = self
            .files
            .iter()
            .map(|(id, _)| totals_for(&self.edits, id, playhead))
            .map(|(a, r)| a + r)
            .max()
            .unwrap_or(0)
            .max(1);
        let rows = v_flex()
            .gap_1()
            .children(self.files.iter().map(|(id, name)| {
                let (a, r) = totals_for(&self.edits, id, playhead);
                let (folder, base) = split_path(name);
                let is_picked = picked_file.as_ref() == Some(id);
                // With nothing picked, the file being edited stands out.
                let is_active =
                    is_picked || (picked_file.is_none() && latest.is_some_and(|e| &e.file == id));
                let last = self
                    .edits
                    .iter()
                    .filter(|e| &e.file == id)
                    .max_by_key(|e| e.at)
                    .map(|e| e.id.clone());
                let on_select = self.on_select.clone();
                h_flex()
                    .id(child_id(format!("file-{id}")))
                    .gap_2()
                    .h(px(30.))
                    .px_2()
                    .rounded(radius)
                    .pressable(true)
                    .when(is_active, |this| this.bg(chip).press_tint_on(chip, cx))
                    .when(!is_active, |this| this.press_tint(cx))
                    .key_stop_inside(cx)
                    .role(Role::Button)
                    .aria_label(format!("{name}: {a} added, {r} removed"))
                    .aria_selected(is_picked)
                    .on_click(move |_, window, cx| {
                        if let (Some(handler), Some(last)) = (&on_select, &last) {
                            handler(last, window, cx);
                        }
                    })
                    .child(Icon::new(IconName::File).xsmall().text_color(if is_active {
                        cx.theme().info
                    } else {
                        quiet
                    }))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_color(crate::common::control_label(quiet, cx))
                                    .child(folder),
                            )
                            .child(div().truncate().child(base)),
                    )
                    .child(
                        h_flex()
                            .w(px(120.))
                            .flex_none()
                            .h(px(5.))
                            .rounded_full_style(cx)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(a as f32 / widest as f32))
                                    .bg(added_color.opacity(0.7)),
                            )
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(r as f32 / widest as f32))
                                    .bg(removed_color.opacity(0.7)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(44.))
                            .flex_none()
                            .text_right()
                            .text_color(added_color)
                            .child(format!("+{a}")),
                    )
                    .child(
                        div()
                            .w(px(40.))
                            .flex_none()
                            .text_color(crate::common::control_label(quiet, cx))
                            .child(format!("\u{2212}{r}")),
                    )
            }));

        // Replay shows only when the caller can play the timeline back.
        let play = self.on_play.clone().map(|on_play| {
            let playing = self.playing;
            Button::new(child_id("play".into()))
                .ghost()
                .xsmall()
                .icon(if playing {
                    IconName::Pause
                } else {
                    IconName::Play
                })
                .label(if playing { "Pause" } else { "Replay" })
                .accessibility_label(if playing {
                    "Pause the replay"
                } else {
                    "Replay the edits"
                })
                .on_click(move |_, window, cx| on_play(!playing, window, cx))
        });
        let key = |color: Hsla, word: &'static str| {
            h_flex()
                .gap_1p5()
                .child(div().w(px(12.)).h(px(2.)).bg(color))
                .child(word)
        };
        let net = added as i64 - removed as i64;
        let legend = h_flex()
            .gap_4()
            .text_color(quiet)
            .child(key(added_color, "Added"))
            .child(key(removed_color, "Removed"))
            .child(h_flex().gap_1p5().child("--").child("Net").child(
                div().text_color(ink).font_medium().child(if net >= 0 {
                    format!("+{net}")
                } else {
                    format!("\u{2212}{}", -net)
                }),
            ))
            .child(div().flex_1())
            .children(play);

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(600.))
            .gap_4()
            .p_4()
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill_color)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .child(header)
            .child(chart)
            .child(rows)
            .child(legend)
            .refine_style(&self.style)
    }
}

/// Lines added and removed in one file up to `at`.
fn totals_for(edits: &[FileEdit], file: &SharedString, at: u32) -> (u32, u32) {
    edits
        .iter()
        .filter(|e| &e.file == file && e.at <= at)
        .fold((0, 0), |(a, r), e| (a + e.added, r + e.removed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edits() -> Vec<FileEdit> {
        vec![
            FileEdit::new("a", "f1", 10, "x", "one").lines(5, 1),
            FileEdit::new("b", "f2", 30, "y", "two").lines(2, 0),
            FileEdit::new("c", "f1", 50, "x", "three").lines(0, 4),
        ]
    }

    #[test]
    fn the_playhead_picks_the_last_edit_before_it() {
        assert_eq!(edit_at(&edits(), 35).map(|e| e.id.as_ref()), Some("b"));
        assert!(edit_at(&edits(), 5).is_none());
    }

    #[test]
    fn totals_count_only_what_has_happened() {
        assert_eq!(totals_until(&edits(), 30), (7, 1));
        assert_eq!(totals_until(&edits(), 60), (7, 5));
    }

    #[test]
    fn running_totals_climb_edit_by_edit_and_the_axis_rounds_up() {
        let run = running(&edits(), None, 40);
        assert_eq!(run, vec![(0, 0, 0), (10, 5, 1), (30, 7, 1)]);
        let f1 = running(&edits(), Some(&"f1".into()), 60);
        assert_eq!(f1.last(), Some(&(50, 5, 5)));
        assert_eq!(axis(22), (30, 10));
        assert_eq!(axis(320), (400, 100));
        let (top, step) = axis(320);
        assert!(top >= 320 && top % step == 0);
        assert_eq!(split_path("app/page.rs"), ("app/".into(), "page.rs".into()));
    }
}
