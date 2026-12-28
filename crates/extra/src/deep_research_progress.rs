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

impl SourceStatus {
    /// The status in words.
    pub fn word(self) -> &'static str {
        match self {
            SourceStatus::Queued => "queued",
            SourceStatus::Reading => "reading",
            SourceStatus::Read => "read",
            SourceStatus::Skipped => "skipped",
        }
    }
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

impl ResearchSource {
    /// A source with its id, title and site.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        domain: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            domain: domain.into(),
            icon: None,
            color: None,
            status: SourceStatus::Queued,
            quote: None,
            mark: None,
            sections: Vec::new(),
        }
    }

    /// An icon for its tile; without one the site's first letter shows.
    pub fn icon(mut self, icon: AssetIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The tile's color: the icon's, or behind the letter.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// How far it has got.
    pub fn status(mut self, status: SourceStatus) -> Self {
        self.status = status;
        self
    }

    /// A passage from it, with the words that matter marked.
    pub fn quote(mut self, quote: impl Into<SharedString>, mark: Option<&str>) -> Self {
        self.quote = Some(quote.into());
        self.mark = mark.map(|m| SharedString::from(m.to_string()));
        self
    }

    /// The ids of the sections it feeds.
    pub fn feeds(mut self, sections: &[&str]) -> Self {
        self.sections = sections
            .iter()
            .map(|s| SharedString::from(s.to_string()))
            .collect();
        self
    }

    /// The source's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// How far it has got.
    pub fn progress(&self) -> SourceStatus {
        self.status
    }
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

impl ResearchSection {
    /// A section with its id and title.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status: SectionStatus::Queued,
            summary: None,
            words: 0,
            cites: Vec::new(),
            deeper: false,
        }
    }

    /// How far it has got.
    pub fn status(mut self, status: SectionStatus) -> Self {
        self.status = status;
        self
    }

    /// Its gist so far.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// Words written.
    pub fn words(mut self, words: u64) -> Self {
        self.words = words;
        self
    }

    /// The ids of the sources it cites.
    pub fn cites(mut self, cites: &[&str]) -> Self {
        self.cites = cites
            .iter()
            .map(|s| SharedString::from(s.to_string()))
            .collect();
        self
    }

    /// Marked to be looked into further.
    pub fn deeper(mut self, deeper: bool) -> Self {
        self.deeper = deeper;
        self
    }

    /// The section's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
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

impl EventEmitter<ResearchEvent> for DeepResearchProgress {}

impl Focusable for DeepResearchProgress {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DeepResearchProgress {
    /// Research on this question by this agent; its pixel mark comes from
    /// `agent_id`.
    pub fn new(
        question: impl Into<SharedString>,
        agent_id: impl Into<SharedString>,
        agent_name: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            question: question.into(),
            agent_id: agent_id.into(),
            agent_name: agent_name.into(),
            model: None,
            sources: Vec::new(),
            sections: Vec::new(),
            elapsed: 0,
            status: ResearchStatus::Running,
            stoppable: false,
            digging: false,
            openable: false,
            rows: 4,
            cursor: 0,
            card: None,
            focus: cx.focus_handle().tab_stop(true),
            deeper_focus: Vec::new(),
            picked: None,
            section_focus: Vec::new(),
            scroll: ScrollHandle::new(),
            width: Rc::new(Cell::new(0.)),
            spots: Rc::default(),
        }
    }

    /// The model it runs on, shown as a tag.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// What it found, in order.
    pub fn sources(mut self, sources: Vec<ResearchSource>) -> Self {
        self.sources = sources;
        self
    }

    /// The report, in order.
    pub fn sections(mut self, sections: Vec<ResearchSection>) -> Self {
        self.sections = sections;
        self
    }

    /// Where it stands.
    pub fn status(mut self, status: ResearchStatus) -> Self {
        self.status = status;
        self
    }

    /// Seconds since it started.
    pub fn elapsed(mut self, seconds: u64) -> Self {
        self.elapsed = seconds;
        self
    }

    /// Show Stop while it runs.
    pub fn stoppable(mut self, on: bool) -> Self {
        self.stoppable = on;
        self
    }

    /// Show Dig deeper on every section that isn't written.
    pub fn digging(mut self, on: bool) -> Self {
        self.digging = on;
        self
    }

    /// Show Open report once it's done.
    pub fn openable(mut self, on: bool) -> Self {
        self.openable = on;
        self
    }

    /// The fewest source rows the list shows.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Replace the sources; the one being read scrolls into view.
    pub fn set_sources(&mut self, sources: Vec<ResearchSource>, cx: &mut Context<Self>) {
        let before = reading(&self.sources);
        self.sources = sources;
        if let Some(ix) = reading(&self.sources).filter(|ix| Some(*ix) != before) {
            self.scroll.scroll_to_item(ix);
        }
        if self.card.is_some_and(|(ix, _)| ix >= self.sources.len()) {
            self.card = None;
        }
        cx.notify();
    }

    /// Replace the sections.
    pub fn set_sections(&mut self, sections: Vec<ResearchSection>, cx: &mut Context<Self>) {
        self.sections = sections;
        cx.notify();
    }

    /// Update the clock.
    pub fn set_elapsed(&mut self, seconds: u64, cx: &mut Context<Self>) {
        self.elapsed = seconds;
        cx.notify();
    }

    /// Change where it stands.
    pub fn set_status(&mut self, status: ResearchStatus, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    /// The source the keyboard is on.
    pub fn cursor(&self) -> Option<&SharedString> {
        self.sources.get(self.cursor).map(|s| &s.id)
    }

    /// The source whose card shows.
    pub fn card(&self) -> Option<&SharedString> {
        self.card
            .and_then(|(ix, _)| self.sources.get(ix))
            .map(|s| &s.id)
    }

    fn deeper_handle(&mut self, id: &SharedString, cx: &mut App) -> FocusHandle {
        if let Some((_, h)) = self.deeper_focus.iter().find(|(i, _)| i == id) {
            return h.clone();
        }
        let h = cx.focus_handle().tab_stop(true);
        self.deeper_focus.push((id.clone(), h.clone()));
        h
    }

    fn section_handle(&mut self, id: &SharedString, cx: &mut App) -> FocusHandle {
        if let Some((_, h)) = self.section_focus.iter().find(|(i, _)| i == id) {
            return h.clone();
        }
        let h = cx.focus_handle().tab_stop(true);
        self.section_focus.push((id.clone(), h.clone()));
        h
    }

    /// Whether a source feeds the picked section, or `None` with no section
    /// picked.
    fn feeds_picked(&self, source: &ResearchSource) -> Option<bool> {
        let picked = self.picked.as_ref()?;
        let section = self.sections.iter().find(|s| &s.id == picked)?;
        Some(section.cites.contains(&source.id) || source.sections.contains(picked))
    }

    /// Opens the card of the source at `ix` as a press on its row would.
    fn show_source(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.cursor = ix;
        self.card = match self.card {
            Some((c, true)) if c == ix => None,
            _ => Some((ix, true)),
        };
        self.scroll.scroll_to_item(ix);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.sources.len();
        if n == 0 {
            return;
        }
        let here = self.cursor.min(n - 1);
        let to = match event.keystroke.key.as_str() {
            "up" => here.saturating_sub(1),
            "down" => (here + 1).min(n - 1),
            "home" => 0,
            "end" => n - 1,
            "enter" | "space" => {
                self.card = match self.card {
                    Some((ix, true)) if ix == here => None,
                    _ => Some((here, true)),
                };
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "escape" if self.card.is_some() => {
                self.card = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        self.cursor = to;
        self.card = Some((to, false));
        self.scroll.scroll_to_item(to);
        cx.notify();
        cx.stop_propagation();
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("drp-{}-{part}", self.agent_id).into())
    }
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
            .text_color(theme.background)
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

impl DeepResearchProgress {
    fn render_head(&self, still: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let running = self.status == ResearchStatus::Running;
        let stacked = self.stacked();
        h_flex()
            .gap(px(8.))
            .pt(px(14.))
            .px(px(14.))
            .when(!stacked, |this| this.pl(px(18.)))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(pixel_mark(
                        self.key("mark"),
                        &self.agent_id,
                        theme.info,
                        running,
                        still,
                        3.,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.agent_name.clone()),
                    )
                    .when(!stacked, |this| {
                        this.children(self.model.clone().map(|model| {
                            h_flex()
                                .flex_shrink(1.)
                                .min_w_0()
                                .h(px(22.))
                                .pl(px(6.))
                                .pr(px(7.))
                                .gap(px(5.))
                                .rounded(corner::md(cx))
                                .bg(look::ink::wash_strong(cx))
                                .text_size(px(12.))
                                .text_color(look::ink::muted(cx))
                                .child(Icon::new(AssetIcon::ChatBot).size(px(12.)))
                                .child(div().min_w_0().truncate().child(model))
                        }))
                    }),
            )
            .child(match self.status {
                ResearchStatus::Running => div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(look::ink::muted(cx))
                    .child(clock(self.elapsed))
                    .into_any_element(),
                ResearchStatus::Done => div()
                    .flex_none()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded(corner::md(cx))
                    .bg(theme.success.opacity(0.16))
                    .text_color(theme.success)
                    .text_size(px(12.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::MEDIUM)
                    .child("Ready")
                    .into_any_element(),
                ResearchStatus::Stopped => div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(look::ink::muted(cx))
                    .child("Stopped")
                    .into_any_element(),
            })
            .when(running && self.stoppable, |this| {
                this.child(
                    Button::new(self.key("stop"))
                        .outline()
                        .icon(Icon::new(AssetIcon::StopFilledAlt))
                        .label("Stop")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ResearchEvent::Stop))),
                )
            })
            .into_any_element()
    }

    fn stacked(&self) -> bool {
        let w = self.width.get();
        w > 0. && w < STACK_BELOW
    }

    fn render_sources(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let focused = self.focus.is_focused(window);
        // A card the arrow keys showed goes once the list loses focus.
        if !focused && self.card.is_some_and(|(_, pinned)| !pinned) {
            self.card = None;
        }
        let now = reading(&self.sources);
        let stacked = self.stacked();
        let hover = look::ink::wash(cx);
        let held = look::ink::wash_strong(cx);
        let mut rows = Vec::new();
        for (ix, source) in self.sources.iter().enumerate() {
            let came = Presence::new(self.key(format!("src-{}", source.id)), true)
                .transition(over(380, ease()))
                .sample(window, cx)
                .progress;
            let status = source.status;
            // A picked section lights the sources it draws on.
            let unlit = self.feeds_picked(source) == Some(false);
            let shows = self.card.is_some_and(|(c, _)| c == ix);
            let on_cursor = focused && self.cursor == ix;
            let entity = cx.entity().downgrade();
            rows.push(
                h_flex()
                    .id(self.key(format!("row-{}", source.id)))
                    .test_support()
                    .role(Role::ListBoxOption)
                    .aria_label(spoken_source(source))
                    .aria_selected(on_cursor)
                    .relative()
                    .flex_none()
                    .h(px(ROW_H))
                    .pl(px(6.))
                    .pr(px(8.))
                    .gap(px(10.))
                    .rounded(corner::lg(cx))
                    .cursor_pointer()
                    .top(px(-6. * (1. - came)))
                    .opacity(
                        came * if unlit { 0.4 } else { 1. }
                            * match status {
                                SourceStatus::Queued => 0.5,
                                SourceStatus::Skipped => 0.45,
                                _ => 1.,
                            },
                    )
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(held))
                    .when(shows, |this| this.bg(hover))
                    .when(status == SourceStatus::Reading, |this| {
                        this.bg(theme.info.opacity(0.14))
                    })
                    .when(on_cursor, |this| {
                        this.border_2()
                            .border_color(theme.ring)
                            .pl(px(4.))
                            .pr(px(6.))
                    })
                    .on_click(move |_: &ClickEvent, _, cx| {
                        _ = entity.update(cx, |this, cx| this.show_source(ix, cx));
                    })
                    .child(note(&self.spots, Slot::Row(ix)))
                    .child(tile(source, 24., cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(15.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .text_color(theme.foreground)
                                    .when(status == SourceStatus::Skipped, |this| {
                                        this.line_through()
                                    })
                                    .child(if status == SourceStatus::Reading && !still {
                                        ShimmerText::new(source.title.clone())
                                            .id(self.key(format!("shine-{}", source.id)))
                                            .into_any_element()
                                    } else {
                                        source.title.clone().into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(look::ink::muted(cx))
                                    .child(source.domain.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .min_w(px(14.))
                            .h(px(14.))
                            .text_size(px(11.))
                            .text_color(look::ink::muted(cx))
                            .map(|this| match status {
                                SourceStatus::Read => this.child(
                                    Icon::new(AssetIcon::Checkmark)
                                        .size(px(11.))
                                        .text_color(theme.success),
                                ),
                                SourceStatus::Reading => this.child(
                                    Spinner::new().arc().with_size(px(12.)).color(theme.info),
                                ),
                                SourceStatus::Skipped => this.child("Skipped"),
                                SourceStatus::Queued => this,
                            }),
                    )
                    .children(if shows {
                        self.render_card(ix, window, cx)
                    } else {
                        None
                    })
                    .into_any_element(),
            );
        }
        let min_rows = self.rows.min(self.sources.len().max(1)) as f32;
        let list = div()
            .id(self.key("sources"))
            .test_support()
            .track_focus(&self.focus)
            .key_context("DeepResearchSources")
            .on_key_down(cx.listener(Self::key_down))
            .role(Role::ListBox)
            .aria_label("Sources")
            .relative()
            .mt(px(4.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .map(|this| {
                if stacked {
                    this.max_h(px(184.))
                } else {
                    this.flex_grow(1.)
                        .flex_basis(px(0.))
                        .min_h(px(ROW_H * min_rows))
                }
            })
            .child(note(&self.spots, Slot::List))
            .when(self.sources.is_empty(), |this| {
                this.child(
                    div()
                        .py(px(10.))
                        .px(px(6.))
                        .text_size(px(12.))
                        .text_color(look::ink::muted(cx))
                        .child("Looking for sources…"),
                )
            })
            .children(rows);
        v_flex()
            .min_w_0()
            .child(
                h_flex()
                    .h(px(24.))
                    .px(px(6.))
                    .justify_between()
                    .text_size(px(13.))
                    .text_color(look::ink::muted(cx))
                    .child("Sources")
                    .when(now.is_some(), |this| {
                        this.child(
                            div()
                                .h(px(18.))
                                .px(px(6.))
                                .rounded(corner::sm(cx))
                                .bg(theme.info.opacity(0.14))
                                .text_color(theme.info)
                                .text_size(px(11.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .child("Reading"),
                        )
                    }),
            )
            .child(list)
            .when(!stacked, |this| this.h_full())
            .into_any_element()
    }

    fn render_card(
        &self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let source = self.sources.get(ix)?;
        let theme = cx.theme().clone();
        let p = Presence::new(self.key(format!("card-{ix}")), true)
            .transition(over(180, ease_out()))
            .sample(window, cx)
            .progress;
        let feeds: Vec<SharedString> = source
            .sections
            .iter()
            .filter_map(|id| self.sections.iter().find(|s| &s.id == id))
            .map(|s| s.title.clone())
            .collect();
        let quote = source.quote.clone().map(|quote| {
            let mut text = StyledText::new(quote.clone());
            if let Some(start) = source.mark.as_ref().and_then(|m| quote.find(m.as_ref())) {
                let end = start + source.mark.as_ref().map_or(0, |m| m.len());
                text = text.with_highlights(vec![(
                    start..end,
                    HighlightStyle {
                        background_color: Some(theme.warning.opacity(0.22)),
                        ..Default::default()
                    },
                )]);
            }
            text
        });
        let card = v_flex()
            .id(self.key("card"))
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("{} card", source.title))
            .absolute()
            .top(relative(1.))
            .mt(px(4. - 4. * (1. - p)))
            .left(px(-6.))
            .right(px(-6.))
            .opacity(p)
            .gap(px(10.))
            .p(px(12.))
            .rounded(corner::xl(cx))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow(look::surface::floating(cx))
            .cursor_default()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .gap(px(10.))
                    .min_w_0()
                    .child(tile(source, 24., cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(16.))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(source.title.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(look::ink::muted(cx))
                                    .child(source.domain.clone()),
                            ),
                    ),
            )
            .children(quote.map(|text| {
                div()
                    .py(px(8.))
                    .px(px(10.))
                    .rounded(corner::lg(cx))
                    .bg(look::ink::wash(cx))
                    .shadow(look::surface::well(cx))
                    .text_size(px(12.5))
                    .line_height(px(19.))
                    .text_color(theme.foreground)
                    .line_clamp(4)
                    .text_ellipsis()
                    .child(text)
            }))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(look::ink::muted(cx))
                    .child(if feeds.is_empty() {
                        "Feeds no section yet"
                    } else {
                        "Feeds"
                    })
                    .children(feeds.into_iter().map(|title| {
                        div()
                            .max_w_full()
                            .truncate()
                            .px(px(6.))
                            .rounded(corner::sm(cx))
                            .bg(look::ink::wash_strong(cx))
                            .text_size(px(11.5))
                            .line_height(px(18.))
                            .child(title)
                    })),
            );
        Some(deferred(card).with_priority(1).into_any_element())
    }

    fn render_sections(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let stacked = self.stacked();
        let running = self.status == ResearchStatus::Running;
        let mut cards = Vec::new();
        for ix in 0..self.sections.len() {
            let section = self.sections[ix].clone();
            let status = section.status;
            let writing = status == SectionStatus::Writing && running;
            let dig = self.digging && running && status != SectionStatus::Done;
            let dig_handle = dig.then(|| self.deeper_handle(&section.id, cx));
            let dig_focused = dig_handle.as_ref().is_some_and(|h| h.is_focused(window));
            let sec_handle = self.section_handle(&section.id, cx);
            let group: SharedString = format!("drp-sec-{}-{}", self.agent_id, section.id).into();
            let cites: Vec<&ResearchSource> = section
                .cites
                .iter()
                .filter_map(|id| self.sources.iter().find(|s| &s.id == id))
                .collect();
            let extra = cites.len().saturating_sub(CITES);
            let check = Presence::new(
                self.key(format!("check-{}", section.id)),
                status == SectionStatus::Done,
            )
            .transition(over(360, ease()))
            .sample(window, cx)
            .progress;
            let summary: SharedString = match (&section.summary, status) {
                (Some(s), _) if !s.trim().is_empty() => s.clone(),
                (_, SectionStatus::Writing) => "Writing…".into(),
                (_, SectionStatus::Queued) => "Waiting for sources".into(),
                _ => "Written".into(),
            };
            let blue = theme.info;
            let entity = cx.entity().downgrade();
            let section_id = section.id.clone();
            let sec_focused = sec_handle.is_focused(window);
            let picked = self.picked.as_ref() == Some(&section.id);
            // The card's own fill, which its hover and press tint lie over.
            let rest = if picked {
                look::mix(theme.background, blue, 0.08)
            } else {
                match status {
                    SectionStatus::Queued if !writing => isonomic_ui::transparent_black(),
                    _ if writing => look::mix(theme.background, blue, 0.04),
                    _ => theme.background,
                }
            };
            let pick = {
                let entity = entity.clone();
                let id = section.id.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    _ = entity.update(cx, |this, cx| {
                        this.picked = (this.picked.as_ref() != Some(&id)).then(|| id.clone());
                        cx.notify();
                    });
                }
            };
            let unpick = {
                let entity = entity.clone();
                let handle = sec_handle.clone();
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if event.keystroke.key != "escape"
                        || event.keystroke.modifiers.modified()
                        || !handle.is_focused(window)
                    {
                        return;
                    }
                    let changed = entity
                        .update(cx, |this, cx| {
                            let had = this.picked.take().is_some();
                            if had {
                                cx.notify();
                            }
                            had
                        })
                        .unwrap_or(false);
                    if changed {
                        cx.stop_propagation();
                    }
                }
            };
            let section_words = format!("Section {}: {}, {}", ix + 1, section.title, summary);
            cards.push(
                h_flex()
                    .id(self.key(format!("sec-{}", section.id)))
                    .group(group.clone())
                    .track_focus(&sec_handle)
                    .role(Role::Button)
                    .aria_label(section_words)
                    .aria_toggled(if picked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .cursor_pointer()
                    .on_click(pick)
                    .on_key_down(unpick)
                    .relative()
                    .items_start()
                    .gap(px(10.))
                    .min_h(px(56.))
                    .pt(px(10.))
                    .pr(px(10.))
                    .pb(px(10.))
                    .pl(px(12.))
                    .rounded(corner::container(cx))
                    .map(|this| match status {
                        SectionStatus::Queued if !writing => this.shadow(vec![BoxShadow {
                            color: look::ink::hairline(cx),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: px(1.),
                            inset: true,
                        }]),
                        _ if writing => {
                            this.bg(look::mix(theme.background, blue, 0.04))
                                .shadow(vec![
                                    BoxShadow {
                                        color: blue.opacity(0.3),
                                        offset: point(px(0.), px(0.)),
                                        blur_radius: px(0.),
                                        spread_radius: px(0.5),
                                        inset: false,
                                    },
                                    BoxShadow {
                                        color: blue.opacity(0.18),
                                        offset: point(px(0.), px(2.)),
                                        blur_radius: px(4.),
                                        spread_radius: px(-2.),
                                        inset: false,
                                    },
                                ])
                        }
                        _ => this.bg(theme.background).shadow(look::surface::resting(cx)),
                    })
                    .when(picked, |this| this.bg(rest))
                    .press_tint_on(rest, cx)
                    .when(sec_focused, |this| this.focus_ring_style(window, cx))
                    .child(note(&self.spots, Slot::Section(ix)))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .w(px(16.))
                            .h(px(20.))
                            .map(|this| match status {
                                SectionStatus::Done => this.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(16. * (0.5 + 0.5 * check)))
                                        .opacity(check)
                                        .rounded_full_style(cx)
                                        .bg(theme.success.opacity(0.18))
                                        .child(
                                            Icon::new(AssetIcon::Checkmark)
                                                .size(px(10.))
                                                .text_color(theme.success),
                                        ),
                                ),
                                SectionStatus::Writing if running => {
                                    this.child(Spinner::new().arc().with_size(px(12.)).color(blue))
                                }
                                _ => this.child(dashed(look::ink::faint_mark(cx))),
                            }),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(1.))
                            .when(status == SectionStatus::Queued, |this| this.opacity(0.6))
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .when(dig && !stacked, |this| this.pr(px(0.)))
                                    .when(dig && stacked, |this| this.pr(px(22.)))
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_color(look::ink::muted(cx))
                                            .child(format!("{}", ix + 1)),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.foreground)
                                            .child(if writing && !still {
                                                ShimmerText::new(section.title.clone())
                                                    .id(self
                                                        .key(format!("sec-shine-{}", section.id)))
                                                    .into_any_element()
                                            } else {
                                                section.title.clone().into_any_element()
                                            }),
                                    )
                                    .when(section.deeper, |this| {
                                        this.child(
                                            div()
                                                .flex_none()
                                                .px(px(6.))
                                                .rounded(corner::sm(cx))
                                                .bg(blue.opacity(0.14))
                                                .text_color(blue)
                                                .text_size(px(11.))
                                                .line_height(px(18.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child("Deeper"),
                                        )
                                    })
                                    .when(section.words > 0 && !stacked, |this| {
                                        this.child(
                                            h_flex()
                                                .flex_none()
                                                .ml_auto()
                                                .pl(px(6.))
                                                .gap(px(3.))
                                                .text_size(px(13.))
                                                .text_color(look::ink::muted(cx))
                                                .when(dig, |this| {
                                                    this.group_hover(group.clone(), |s| {
                                                        s.opacity(0.)
                                                    })
                                                    .when(dig_focused, |this| this.opacity(0.))
                                                })
                                                .child(
                                                    RollingNumber::grouped(
                                                        self.key(format!("words-{}", section.id)),
                                                        section.words,
                                                    )
                                                    .line_height(px(20.)),
                                                )
                                                .child("words"),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .h(px(20.))
                                    .gap(px(10.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.))
                                            .line_height(px(18.))
                                            .text_color(look::ink::muted(cx))
                                            .child(summary),
                                    )
                                    .when(!cites.is_empty(), |this| {
                                        this.child(
                                            h_flex()
                                                .flex_none()
                                                .id(self.key(format!("cites-{}", section.id)))
                                                .role(Role::Group)
                                                .aria_label(format!("{} citations", cites.len()))
                                                .children(cites.iter().take(CITES).enumerate().map(
                                                    |(i, source)| {
                                                        let came = Presence::new(
                                                            self.key(format!(
                                                                "cite-{}-{}",
                                                                section.id, source.id
                                                            )),
                                                            true,
                                                        )
                                                        .transition(over(520, ease()))
                                                        .sample(window, cx)
                                                        .progress;
                                                        let at = self
                                                            .sources
                                                            .iter()
                                                            .position(|s| s.id == source.id);
                                                        let entity = entity.clone();
                                                        let ring = |color: Hsla| {
                                                            vec![BoxShadow {
                                                                color,
                                                                offset: point(px(0.), px(0.)),
                                                                blur_radius: px(0.),
                                                                spread_radius: px(1.5),
                                                                inset: false,
                                                            }]
                                                        };
                                                        let (lit, held) =
                                                            (ring(blue.opacity(0.55)), ring(blue));
                                                        // A Tab stop of its own, so Enter and
                                                        // Space open the source too.
                                                        let cite_focus = window
                                                            .use_keyed_state(
                                                                self.key(format!(
                                                                    "cite-focus-{}-{}",
                                                                    section.id, source.id
                                                                )),
                                                                cx,
                                                                |_, cx| {
                                                                    cx.focus_handle().tab_stop(true)
                                                                },
                                                            )
                                                            .read(cx)
                                                            .clone();
                                                        let cite_ring = cite_focus
                                                            .is_focused(window)
                                                            && window.last_input_was_keyboard();
                                                        div()
                                                            .id(self.key(format!(
                                                                "cite-tile-{}-{}",
                                                                section.id, source.id
                                                            )))
                                                            .track_focus(&cite_focus)
                                                            .role(Role::Link)
                                                            .aria_label(format!(
                                                                "Show {}",
                                                                source.title
                                                            ))
                                                            .cursor_pointer()
                                                            .hover(move |s| s.shadow(lit))
                                                            .active(move |s| s.shadow(held))
                                                            .on_click(
                                                                move |_: &ClickEvent, _, cx| {
                                                                    cx.stop_propagation();
                                                                    if let Some(at) = at {
                                                                        _ = entity.update(
                                                                            cx,
                                                                            |this, cx| {
                                                                                this.show_source(
                                                                                    at, cx,
                                                                                )
                                                                            },
                                                                        );
                                                                    }
                                                                },
                                                            )
                                                            .relative()
                                                            .when(i > 0, |this| this.ml(px(-5.)))
                                                            .left(px(-14. * (1. - came)))
                                                            .top(px(-10. * (1. - came)))
                                                            .opacity(came)
                                                            .rounded(corner::md(cx))
                                                            .shadow(vec![BoxShadow {
                                                                color: theme.background,
                                                                offset: point(px(0.), px(0.)),
                                                                blur_radius: px(0.),
                                                                spread_radius: px(1.5),
                                                                inset: false,
                                                            }])
                                                            .when(cite_ring, |this| {
                                                                this.focus_ring_style(window, cx)
                                                            })
                                                            .child(tile(source, 18., cx))
                                                    },
                                                ))
                                                .when(extra > 0, |this| {
                                                    this.child(
                                                        div()
                                                            .ml(px(4.))
                                                            .text_size(px(11.5))
                                                            .text_color(look::ink::muted(cx))
                                                            .child(format!("+{extra}")),
                                                    )
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .children(dig_handle.map(|handle| {
                        div()
                            .id(self.key(format!("dig-{}", section.id)))
                            .test_support()
                            .track_focus(&handle)
                            .role(Role::Button)
                            .aria_label(format!("Dig deeper into {}", section.title))
                            .absolute()
                            .top(px(9.))
                            .right(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .rounded(corner::md(cx))
                            .cursor_pointer()
                            .text_color(look::ink::muted(cx))
                            .when(!stacked && !dig_focused, |this| {
                                this.opacity(0.)
                                    .group_hover(group.clone(), |s| s.opacity(1.))
                            })
                            .press_tint(cx)
                            .when(dig_focused, |this| this.focus_ring_style(window, cx))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                let id = section_id.clone();
                                _ = entity.update(cx, |_, cx| cx.emit(ResearchEvent::Deeper(id)));
                            })
                            .child(Icon::new(AssetIcon::ZoomIn).size(px(13.)))
                    }))
                    .into_any_element(),
            );
        }
        v_flex()
            .min_w_0()
            .child(
                h_flex()
                    .h(px(24.))
                    .px(px(6.))
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(look::ink::muted(cx))
                    .child(Icon::new(AssetIcon::Report).size(px(13.)))
                    .child("Report"),
            )
            .child(v_flex().mt(px(4.)).gap(px(6.)).children(cards))
            .into_any_element()
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let [read, found, cites, words, written] = tally(&self.sources, &self.sections);
        let stacked = self.stacked();
        let stat = |icon: AssetIcon, label: &'static str, value: AnyElement| {
            h_flex()
                .flex_none()
                .gap(px(6.))
                .id(self.key(format!("stat-{label}")))
                .role(Role::Group)
                .child(
                    Icon::new(icon)
                        .size(px(14.))
                        .text_color(look::ink::muted(cx)),
                )
                .when(!stacked, |this| {
                    this.child(
                        div()
                            .text_size(px(12.))
                            .text_color(look::ink::muted(cx))
                            .child(label),
                    )
                })
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look::ink::strong(cx))
                        .child(value),
                )
        };
        let total = self.sections.len() as u64;
        h_flex()
            .justify_between()
            .gap(px(12.))
            .min_h(px(52.))
            .py(px(8.))
            .pr(px(14.))
            .pl(px(if stacked { 14. } else { 18. }))
            .border_t(px(0.5))
            .border_color(look::ink::hairline(cx))
            .child(
                h_flex()
                    .min_w_0()
                    .gap(px(if stacked { 14. } else { 18. }))
                    .child(stat(
                        AssetIcon::Earth,
                        "Sources",
                        h_flex()
                            .gap(px(4.))
                            .child(format!("{read}"))
                            .child(
                                div()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(look::ink::muted(cx))
                                    .child(format!("/ {found}")),
                            )
                            .into_any_element(),
                    ))
                    .child(stat(
                        AssetIcon::Quotes,
                        "Citations",
                        format!("{cites}").into_any_element(),
                    ))
                    .child(stat(
                        AssetIcon::TextAlignLeft,
                        "Words",
                        RollingNumber::grouped(self.key("words"), words)
                            .line_height(px(20.))
                            .into_any_element(),
                    )),
            )
            .child(if self.status == ResearchStatus::Done && self.openable {
                Button::new(self.key("open"))
                    .small()
                    .primary()
                    .label("Open report")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ResearchEvent::Open)))
                    .into_any_element()
            } else {
                h_flex()
                    .id(self.key("ring"))
                    .role(Role::Status)
                    .aria_label(format!("{written} of {total} sections written"))
                    .flex_none()
                    .gap(px(6.))
                    .child(ring(
                        if total == 0 {
                            0.
                        } else {
                            written as f32 / total as f32
                        },
                        look::ink::hairline(cx),
                        theme.info,
                    ))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(format!("{written}/{total}")),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(look::ink::muted(cx))
                            .child("sections"),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }
}

impl Render for DeepResearchProgress {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let stacked = self.stacked();
        {
            let mut spots = self.spots.borrow_mut();
            spots.rows.truncate(self.sources.len());
            spots.sections.truncate(self.sections.len());
        }
        let head = self.render_head(still, cx);
        let sources = self.render_sources(still, window, cx);
        let sections = self.render_sections(still, window, cx);
        let foot = self.render_foot(cx);

        // The line from the source being read to the section it feeds.
        let link = (self.status == ResearchStatus::Running)
            .then(|| reading(&self.sources).zip(fed_section(&self.sources, &self.sections)))
            .flatten();
        let lights = link.is_some() && !still && !stacked;
        let phase = Rc::new(Cell::new(0.));
        let shared = phase.clone();
        let spots = self.spots.clone();
        let (blue, fill) = (theme.info, theme.background);
        let wire = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let Some((from, to)) = link else { return };
                let spots = spots.borrow();
                let (Some(Some(row)), Some(Some(sec))) =
                    (spots.rows.get(from), spots.sections.get(to))
                else {
                    return;
                };
                // A row scrolled out of the list has no line.
                if let Some(list) = spots.list {
                    let mid = row.center().y;
                    if mid < list.origin.y || mid > list.origin.y + list.size.height {
                        return;
                    }
                }
                let a = (
                    f32::from(row.origin.x + row.size.width) + 6.,
                    f32::from(row.center().y),
                );
                let b = (f32::from(sec.origin.x), f32::from(sec.center().y));
                let points = if (a.1 - b.1).abs() < 1. {
                    vec![a, b]
                } else {
                    let x = (a.0 + b.0) / 2.;
                    round_corners(&[a, (x, a.1), (x, b.1), b], 8.)
                };
                wire_stroke(&points, 1.25, blue.opacity(0.55), window);
                if lights {
                    wire_light(&points, shared.get(), blue, window);
                }
                wire_port(a, fill, blue, window);
                wire_port(b, fill, blue, window);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let wire = div().absolute().top_0().left_0().size_full().child(wire);
        let wire = if lights {
            wire.with_animation(
                self.key("light"),
                Animation::new(LIGHT).repeat(),
                move |this, t| {
                    phase.set(t);
                    this
                },
            )
            .into_any_element()
        } else {
            wire.into_any_element()
        };

        let measured = self.width.clone();
        let entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if before == 0. || (before < STACK_BELOW) != (now < STACK_BELOW) {
                    _ = entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let body = if stacked {
            v_flex()
                .gap(px(14.))
                .pt(px(12.))
                .px(px(10.))
                .pb(px(14.))
                .child(sources)
                .child(sections)
                .into_any_element()
        } else {
            let mut left = div().h_full().child(sources);
            left.style().flex_grow = Some(1.);
            left.style().flex_basis = Some(px(0.).into());
            left.style().min_size.width = Some(px(0.).into());
            let mut right = div().child(sections);
            right.style().flex_grow = Some(1.3);
            right.style().flex_basis = Some(px(0.).into());
            right.style().min_size.width = Some(px(0.).into());
            h_flex()
                .relative()
                .items_stretch()
                .gap(px(36.))
                .pt(px(12.))
                .px(px(14.))
                .pb(px(14.))
                .child(left)
                .child(right)
                .child(wire)
                .into_any_element()
        };

        let announce = now_line(&self.sources, &self.sections, self.status);
        v_flex()
            .id(self.key("root"))
            .role(Role::Region)
            .aria_label(format!("Deep research: {}", self.question))
            .relative()
            .w_full()
            .rounded(corner::xl(cx))
            .bg(theme.background)
            .shadow(look::surface::resting(cx))
            .text_body()
            .text_color(theme.foreground)
            .child(ruler)
            .child(head)
            .child(body)
            .child(foot)
            .children(announce.map(|text| {
                div()
                    .id(self.key("announce"))
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .absolute()
                    .size(px(1.))
                    .overflow_hidden()
                    .opacity(0.)
                    .child(text)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Vec<ResearchSource> {
        vec![
            ResearchSource::new("a", "Seat prices", "alpha.test")
                .status(SourceStatus::Read)
                .feeds(&["one"]),
            ResearchSource::new("b", "Credit plans", "beta.test")
                .status(SourceStatus::Reading)
                .feeds(&["one", "two"]),
            ResearchSource::new("c", "Old blog post", "gamma.test").status(SourceStatus::Skipped),
        ]
    }

    fn report() -> Vec<ResearchSection> {
        vec![
            ResearchSection::new("one", "How teams pay")
                .status(SectionStatus::Done)
                .words(420)
                .cites(&["a", "b"]),
            ResearchSection::new("two", "What it costs")
                .status(SectionStatus::Writing)
                .words(80)
                .cites(&["b"]),
            ResearchSection::new("three", "What to do"),
        ]
    }

    #[test]
    fn the_line_goes_to_the_first_section_still_open() {
        let (sources, sections) = (found(), report());
        assert_eq!(reading(&sources), Some(1));
        assert_eq!(fed_section(&sources, &sections), Some(1));
    }

    #[test]
    fn the_footer_adds_it_all_up() {
        assert_eq!(tally(&found(), &report()), [1, 3, 3, 500, 1]);
        assert_eq!(clock(65), "1:05");
        assert_eq!(clock(5), "0:05");
        assert_eq!(grouped(1100), "1,100");
    }

    #[test]
    fn sources_and_progress_read_in_words() {
        let sources = found();
        assert_eq!(
            spoken_source(&sources[2]),
            "Old blog post, gamma.test, skipped"
        );
        assert_eq!(
            now_line(&sources, &report(), ResearchStatus::Running).as_deref(),
            Some("Reading Credit plans")
        );
        assert_eq!(
            now_line(&sources, &report(), ResearchStatus::Done).as_deref(),
            Some("The report is ready")
        );
        assert_eq!(letter("www.example.test"), "W");
        assert_eq!(letter("9lives.test"), "9");
    }
}
