// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the task cell grid.

use std::time::Duration;

use crate::Story;
use isonomic_ui::base::ElementExt as _;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    SharedString, Styled as _, Window, div, px,
};
use isonomic_ui_extra::task_cell_grid::{CellStatus, GridTask, TaskCellGrid};

const JOB: &str = "Match 180 receipts to payments";
const WIDE_COLUMNS: usize = 34;
const MAX_WIDTH: Pixels = px(620.);

#[derive(Clone, Copy, PartialEq)]
struct Measurement {
    viewport: Pixels,
    width: Pixels,
}

fn story_width(viewport: Pixels, measured: Option<Measurement>) -> Pixels {
    // Before layout, the standalone story has the padded viewport. A narrower
    // panel's measurement is valid only at the viewport that produced it.
    measured
        .filter(|previous| previous.viewport == viewport)
        .map(|previous| previous.width)
        .unwrap_or_else(|| (viewport - TaskCellGridStory::paddings() * 2.).min(MAX_WIDTH))
}

fn columns_for(width: Pixels, rem: Pixels) -> usize {
    // The card and grid inset each side by 0.75 and 0.25 rem.
    // Each 14 px cell needs a 3 px gap except the last in a row.
    let available = width - rem * 2.;
    ((available + px(3.)) / px(17.))
        .floor()
        .clamp(1., WIDE_COLUMNS as f32) as usize
}

/// Shows 180 receipts being matched to payments, part way through.
pub struct TaskCellGridStory {
    measured: Option<Measurement>,
    last: SharedString,
}

impl TaskCellGridStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            measured: None,
            last: "Nothing picked yet".into(),
        })
    }
}

/// Where task `n` of the sample job stands.
fn sample(n: usize) -> GridTask {
    let label = format!("Receipt {}", 4100 + n);
    let task = GridTask::new(format!("r{n}"), label).worker(format!("Matcher {}", n % 8 + 1));
    let start = Duration::from_millis(n as u64 * 90);
    match n {
        37 | 92 => task
            .status(CellStatus::Failed)
            .span(start, Some(start + Duration::from_millis(2600)))
            .attempts(3)
            .cost(0.012)
            .outcome("No payment within 30 days of the receipt"),
        64 => task
            .status(CellStatus::Retrying)
            .span(start, None)
            .attempts(2)
            .cost(0.004),
        n if n < 110 => task
            .status(CellStatus::Done)
            .span(
                start,
                Some(start + Duration::from_millis(900 + (n as u64 * 37) % 700)),
            )
            .cost(0.006)
            .outcome("Matched to a card payment"),
        n if n < 122 => task
            .status(CellStatus::Running)
            .span(start, None)
            .cost(0.002),
        _ => task,
    }
}

impl Story for TaskCellGridStory {
    fn title() -> &'static str {
        "Task cell grid"
    }

    fn description() -> &'static str {
        "One large job split across many workers."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for TaskCellGridStory {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picks = cx.entity();
        let retries = picks.clone();
        let story = picks.clone();
        let viewport = window.viewport_size().width;
        let measured = self.measured;
        let rem = window.rem_size();
        let columns = columns_for(story_width(viewport, measured), rem);
        let grid = TaskCellGrid::new("matching", "Matching");
        let grid = if columns == WIDE_COLUMNS {
            grid.job(JOB)
        } else {
            grid
        };

        v_flex()
            .gap_3()
            .w_full()
            .max_w(MAX_WIDTH)
            .on_prepaint(move |bounds, window, cx| {
                let next = Measurement {
                    viewport,
                    width: bounds.size.width,
                };
                if measured != Some(next) {
                    story.update(cx, |story, _| story.measured = Some(next));
                    // Prepaint is too late to change this frame's rows. Schedule
                    // a redraw only if the panel needs a different layout.
                    if columns_for(next.width, rem) != columns {
                        window.request_animation_frame();
                    }
                }
            })
            .child(
                grid.tasks((0..180).map(sample))
                    .workers(12)
                    .columns(columns)
                    .now(Duration::from_secs(14))
                    .on_select(move |id, _, cx| {
                        let line = match id {
                            Some(id) => format!("Kept {id} open"),
                            None => "Let go".to_string(),
                        };
                        picks.update(cx, |this, cx| {
                            this.last = line.into();
                            cx.notify();
                        })
                    })
                    .on_retry(move |ids, _, cx| {
                        let line = format!("Retry asked for {} tasks", ids.len());
                        retries.update(cx, |this, cx| {
                            this.last = line.into();
                            cx.notify();
                        })
                    }),
            )
            .children(
                (columns < WIDE_COLUMNS)
                    .then(|| div().text_color(cx.theme().muted_foreground).child(JOB)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_and_resizes_use_the_current_viewport() {
        let mut measured = None;
        for (viewport, width, expected) in [(360., 328., 17), (960., 620., 34), (360., 328., 17)] {
            let viewport = px(viewport);
            let first = story_width(viewport, measured);
            assert_eq!(first, px(width));
            assert_eq!(columns_for(first, px(16.)), expected);
            measured = Some(Measurement {
                viewport,
                width: first,
            });
        }
    }

    #[test]
    fn a_narrow_panel_keeps_its_own_width_in_a_wide_window() {
        let viewport = px(960.);
        let measured = Some(Measurement {
            viewport,
            width: px(328.),
        });
        assert_eq!(columns_for(story_width(viewport, measured), px(16.)), 17);
    }

    #[test]
    fn columns_fit_whole_cells_inside_the_story() {
        // A 360 px host with 16 px margins leaves 328 px for the story.
        assert_eq!(columns_for(px(328.), px(16.)), 17);
        assert_eq!(columns_for(px(606.), px(16.)), 33);
        assert_eq!(columns_for(px(607.), px(16.)), 34);
        assert_eq!(columns_for(px(620.), px(16.)), 34);
        assert_eq!(columns_for(px(0.), px(16.)), 1);
    }
}
