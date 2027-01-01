// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deep research progress: an agent researching a question.
//!
//! The sources it finds fill a list on the left; the report takes shape
//! section by section on the right. While it reads a source a line runs from
//! that source to the section it feeds, with a light running along it. When a
//! source is read its mark joins the section's citations. A footer adds up
//! sources, citations and words, with a ring for the sections written.
//!
//! The source list is one Tab stop: Up and Down move through it and show the
//! source's card, Home and End jump to the ends, Enter or Space keeps the card
//! open and Escape closes it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::Presence;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::rolling_number::RollingNumber;
use isonomic_ui::component::shimmer::ShimmerText;
use isonomic_ui::component::spinner::Spinner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, PressTintExt as _, Sizable as _, ThemeStyled as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, ClickEvent, Context,
    ElementId, EventEmitter, FocusHandle, Focusable, FontWeight, HighlightStyle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledText, TestSupportExt as _, Toggled, Window, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{
    ease, ease_out, over, pixel_mark, round_corners, wire_light, wire_port, wire_stroke,
};

/// Narrower than this, the report goes under the sources.
pub const STACK_BELOW: f32 = 560.;
/// Height of a source's row.
const ROW_H: f32 = 36.;
/// Most citation marks shown beside a section before a count.
const CITES: usize = 3;
/// How long the light takes to run the line.
const LIGHT: Duration = Duration::from_millis(1400);

/// How far a source has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceStatus {
    /// Found, not read yet.
    #[default]
    Queued,
    /// Being read now.
    Reading,
    /// Read.
    Read,
    /// Looked at and left out.
    Skipped,
}

/// A source the agent found.
#[derive(Debug, Clone)]
pub struct ResearchSource {
    id: SharedString,
    title: SharedString,
    domain: SharedString,
    icon: Option<AssetIcon>,
    color: Option<Hsla>,
    status: SourceStatus,
    quote: Option<SharedString>,
    mark: Option<SharedString>,
    sections: Vec<SharedString>,
}

/// How far a section of the report has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionStatus {
    /// Waiting for sources.
    #[default]
    Queued,
    /// Being written now.
    Writing,
    /// Written.
    Done,
}

/// A section of the report.
#[derive(Debug, Clone)]
pub struct ResearchSection {
    id: SharedString,
    title: SharedString,
    status: SectionStatus,
    summary: Option<SharedString>,
    words: u64,
    cites: Vec<SharedString>,
    deeper: bool,
}

/// Where the research stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResearchStatus {
    /// Still going.
    #[default]
    Running,
    /// The report is ready.
    Done,
    /// Stopped before it finished.
    Stopped,
}

/// What the research view tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum ResearchEvent {
    /// Stop was pressed.
    Stop,
    /// Dig deeper was pressed on this section.
    Deeper(SharedString),
    /// Open report was pressed.
    Open,
}

/// "1:05" for 65 seconds.
pub fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// "1,100" for 1100.
pub fn grouped(n: u64) -> String {
    isonomic_ui::component::rolling_number::group_thousands(n)
}

/// The source read now, if any.
pub fn reading(sources: &[ResearchSource]) -> Option<usize> {
    sources
        .iter()
        .position(|s| s.status == SourceStatus::Reading)
}

/// The section the source being read feeds now: the first of its sections
/// that isn't written.
pub fn fed_section(sources: &[ResearchSource], sections: &[ResearchSection]) -> Option<usize> {
    let source = &sources[reading(sources)?];
    source.sections.iter().find_map(|id| {
        sections
            .iter()
            .position(|s| &s.id == id && s.status != SectionStatus::Done)
    })
}

/// The footer's numbers: sources read, sources found, citations, words,
/// sections written.
pub fn tally(sources: &[ResearchSource], sections: &[ResearchSection]) -> [u64; 5] {
    [
        sources
            .iter()
            .filter(|s| s.status == SourceStatus::Read)
            .count() as u64,
        sources.len() as u64,
        sections.iter().map(|s| s.cites.len() as u64).sum(),
        sections.iter().map(|s| s.words).sum(),
        sections
            .iter()
            .filter(|s| s.status == SectionStatus::Done)
            .count() as u64,
    ]
}

/// What the live region says now.
pub fn now_line(
    sources: &[ResearchSource],
    sections: &[ResearchSection],
    status: ResearchStatus,
) -> Option<String> {
    match status {
        ResearchStatus::Done => return Some("The report is ready".into()),
        ResearchStatus::Stopped => return Some("Research stopped".into()),
        ResearchStatus::Running => {}
    }
    if let Some(ix) = reading(sources) {
        return Some(format!("Reading {}", sources[ix].title));
    }
    sections
        .iter()
        .find(|s| s.status == SectionStatus::Writing)
        .map(|s| format!("Writing {}", s.title))
}

/// How a source reads in the list.
pub fn spoken_source(source: &ResearchSource) -> String {
    format!(
        "{}, {}, {}",
        source.title,
        source.domain,
        source.status.word()
    )
}

/// The first letter of a site, for a tile without an icon.
pub fn letter(domain: &str) -> String {
    domain
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

#[derive(Default)]
struct Spots {
    rows: Vec<Option<Bounds<Pixels>>>,
    sections: Vec<Option<Bounds<Pixels>>>,
    list: Option<Bounds<Pixels>>,
}

#[derive(Clone, Copy)]
enum Slot {
    Row(usize),
    Section(usize),
    List,
}

fn note(spots: &Rc<RefCell<Spots>>, slot: Slot) -> impl IntoElement {
    let spots = spots.clone();
    canvas(
        move |bounds, _, _| {
            let mut spots = spots.borrow_mut();
            let put = |list: &mut Vec<Option<Bounds<Pixels>>>, ix: usize| {
                if list.len() <= ix {
                    list.resize(ix + 1, None);
                }
                list[ix] = Some(bounds);
            };
            match slot {
                Slot::Row(ix) => put(&mut spots.rows, ix),
                Slot::Section(ix) => put(&mut spots.sections, ix),
                Slot::List => spots.list = Some(bounds),
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// An agent researching a question, its sources and its report.
pub struct DeepResearchProgress {
    question: SharedString,
    agent_id: SharedString,
    agent_name: SharedString,
    model: Option<SharedString>,
    sources: Vec<ResearchSource>,
    sections: Vec<ResearchSection>,
    elapsed: u64,
    status: ResearchStatus,
    stoppable: bool,
    digging: bool,
    openable: bool,
    rows: usize,
    cursor: usize,
    /// The source whose card shows, and whether it was pinned open.
    card: Option<(usize, bool)>,
    focus: FocusHandle,
    deeper_focus: Vec<(SharedString, FocusHandle)>,
    /// The section pressed to light the sources it draws on.
    picked: Option<SharedString>,
    section_focus: Vec<(SharedString, FocusHandle)>,
    scroll: ScrollHandle,
    width: Rc<Cell<f32>>,
    spots: Rc<RefCell<Spots>>,
}

/// A source's tile: its icon on a light tile, or its site's letter.
fn tile(source: &ResearchSource, size: f32, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let small = size < 20.;
    let base = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(if small { 5. } else { 7. }))
        .shadow(look::surface::resting(cx));
    match (source.icon, source.color) {
        (Some(icon), color) => base
            .bg(theme.popover)
            .child(
                Icon::new(icon)
                    .size(px(if small { 11. } else { 14. }))
                    .text_color(color.unwrap_or(look::ink::icon(cx))),
            )
            .into_any_element(),
        (None, Some(color)) => base
            .bg(color)
            .text_color(crate::common::readable(theme.background, color, cx))
            .text_size(px(if small { 9. } else { 11. }))
            .font_weight(FontWeight::BOLD)
            .child(letter(&source.domain))
            .into_any_element(),
        (None, None) => base
            .bg(theme.popover)
            .text_color(look::ink::muted(cx))
            .text_size(px(if small { 9. } else { 11. }))
            .font_weight(FontWeight::SEMIBOLD)
            .child(letter(&source.domain))
            .into_any_element(),
    }
}

/// The ring for the sections written.
fn ring(share: f32, track: Hsla, fill: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            use std::f32::consts::{FRAC_PI_2, TAU};
            let c = bounds.center();
            let r = f32::from(bounds.size.width) / 2. - 1.;
            let arc = |to: f32, color: Hsla, window: &mut Window| {
                let steps = ((to * 48.).ceil() as usize).max(1);
                let mut path = PathBuilder::stroke(px(2.));
                for s in 0..=steps {
                    let a = -FRAC_PI_2 + TAU * to * s as f32 / steps as f32;
                    let p = point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
                    if s == 0 {
                        path.move_to(p);
                    } else {
                        path.line_to(p);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            arc(1., track, window);
            if share > 0. {
                arc(share.min(1.), fill, window);
            }
        },
    )
    .size(px(16.))
    .flex_none()
}

/// A dashed circle for a section that waits.
fn dashed(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            use std::f32::consts::TAU;
            let c = bounds.center();
            let r = f32::from(bounds.size.width) / 2. - 0.75;
            for dash in 0..8 {
                let a0 = TAU * dash as f32 / 8.;
                let a1 = a0 + TAU / 16.;
                let mut path = PathBuilder::stroke(px(1.25));
                for s in 0..=4 {
                    let a = a0 + (a1 - a0) * s as f32 / 4.;
                    let p = point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
                    if s == 0 {
                        path.move_to(p);
                    } else {
                        path.line_to(p);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size(px(12.))
    .flex_none()
}

mod render;
mod render_sections;
mod render_sources;
mod state;

#[cfg(test)]
mod tests;
