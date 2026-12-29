// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cost breakdown waterfall: what each step of a run cost, stacked up to the total.
//!
//! Each row is a step, and its bar starts where the step before it ended,
//! so the bars walk down and across to the run's total. Steps
//! that ran helpers fold open into their own steps, which split the
//! parent's bar. A switch shows cost or tokens. Selecting a row picks it
//! out, and a screen reader hears its share of the whole.

use std::rc::Rc;
use std::time::Duration;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _, h_flex,
    v_flex,
};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{EscapeLetsGoExt as _, KeyStopExt as _, Tone, panel, resting_shadow};

/// One step's cost, and the steps inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct CostStep {
    /// Identifies it.
    pub id: SharedString,
    /// What it was.
    pub label: SharedString,
    /// What it cost on its own, in hundredths of a cent.
    pub cost: u32,
    /// Tokens it used on its own.
    pub tokens: u32,
    /// The tokens it read and the tokens it wrote, when known.
    pub split: Option<(u32, u32)>,
    /// How long it took, when known.
    pub time: Option<Duration>,
    /// The model it ran on, shown quietly after its name.
    pub model: Option<SharedString>,
    /// Whether it is still running.
    pub running: bool,
    /// The mark of the agent or tool that ran it, shown in a small tile
    /// before its name.
    pub icon: Option<CatalogIcon>,
    /// Steps inside it.
    pub children: Vec<CostStep>,
}

impl CostStep {
    /// Create a step with its own cost in hundredths of a cent and its tokens.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        cost: u32,
        tokens: u32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            cost,
            tokens,
            split: None,
            time: None,
            model: None,
            running: false,
            icon: None,
            children: Vec::new(),
        }
    }

    /// Say how its tokens divide into read and written.
    pub fn split(mut self, read: u32, written: u32) -> Self {
        self.split = Some((read, written));
        self
    }

    /// Say how long it took on its own.
    pub fn time(mut self, time: Duration) -> Self {
        self.time = Some(time);
        self
    }

    /// Name the model it ran on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Show the mark of the agent or tool that ran it before its name.
    pub fn icon(mut self, icon: CatalogIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Show it as still running.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Its own figures, or with `all` everything inside it too.
    fn figures(&self, all: bool) -> Figures {
        let mut sum = Figures {
            cost: self.cost as u64,
            tokens: self.tokens as u64,
            split: self.split.map(|(a, b)| (a as u64, b as u64)),
            time: self.time,
        };
        if all {
            for child in &self.children {
                sum.add(&child.figures(true));
            }
        }
        sum
    }

    /// Add a step inside it.
    pub fn child(mut self, step: CostStep) -> Self {
        self.children.push(step);
        self
    }

    /// Its total, itself and everything inside, in the chosen measure.
    pub fn total(&self, tokens: bool) -> u64 {
        (if tokens { self.tokens } else { self.cost }) as u64
            + self.children.iter().map(|c| c.total(tokens)).sum::<u64>()
    }
}

/// What a step or a run adds up to.
#[derive(Debug, Clone, Default, PartialEq)]
struct Figures {
    cost: u64,
    tokens: u64,
    split: Option<(u64, u64)>,
    time: Option<Duration>,
}

impl Figures {
    fn add(&mut self, other: &Figures) {
        self.cost += other.cost;
        self.tokens += other.tokens;
        self.split = match (self.split, other.split) {
            (Some((a, b)), Some((c, d))) => Some((a + c, b + d)),
            (one, other) => one.or(other),
        };
        self.time = match (self.time, other.time) {
            (Some(a), Some(b)) => Some(a + b),
            (one, other) => one.or(other),
        };
    }
}

/// A step's time: "2.9s", "1m 04s".
fn time_words(time: Duration) -> String {
    let seconds = time.as_secs_f64();
    if seconds < 60. {
        format!("{seconds:.1}s")
    } else {
        format!("{}m {:02}s", time.as_secs() / 60, time.as_secs() % 60)
    }
}

/// The step that cost the most on its own, wherever it sits.
fn dearest(steps: &[CostStep]) -> Option<&CostStep> {
    steps
        .iter()
        .flat_map(|step| [Some(step), dearest(&step.children)])
        .flatten()
        .max_by_key(|step| step.cost)
}

/// Even marks along the axis, about three of them, at tidy values.
fn axis_marks(total: u64) -> Vec<u64> {
    if total == 0 {
        return vec![0];
    }
    let rough = total as f64 / 3.;
    let unit = 10f64.powf(rough.log10().floor());
    let step = [1., 2., 5., 10.]
        .into_iter()
        .map(|n| n * unit)
        .find(|step| *step >= rough)
        .unwrap_or(10. * unit)
        .max(1.) as u64;
    (0..)
        .map(|n| n * step)
        .take_while(|at| *at < total)
        .collect()
}

/// A row of the waterfall: where its bar starts and how long it is.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterfallRow {
    /// The step's id.
    pub id: SharedString,
    /// How deep it sits.
    pub depth: usize,
    /// Where its bar starts.
    pub start: u64,
    /// How long its bar is.
    pub value: u64,
    /// Whether it has steps inside.
    pub has_children: bool,
}

/// The rows showing when `open` steps are unfolded. An open step's bar
/// covers only its own share; its steps follow on from there.
pub fn waterfall(steps: &[CostStep], open: &[SharedString], tokens: bool) -> Vec<WaterfallRow> {
    fn walk(
        steps: &[CostStep],
        open: &[SharedString],
        tokens: bool,
        depth: usize,
        at: &mut u64,
        rows: &mut Vec<WaterfallRow>,
    ) {
        for step in steps {
            let is_open = open.contains(&step.id) && !step.children.is_empty();
            let value = if is_open {
                (if tokens { step.tokens } else { step.cost }) as u64
            } else {
                step.total(tokens)
            };
            rows.push(WaterfallRow {
                id: step.id.clone(),
                depth,
                start: *at,
                value,
                has_children: !step.children.is_empty(),
            });
            *at += value;
            if is_open {
                walk(&step.children, open, tokens, depth + 1, at, rows);
            }
        }
    }
    let mut rows = Vec::new();
    let mut at = 0;
    walk(steps, open, tokens, 0, &mut at, &mut rows);
    rows
}

/// Write a measure: hundredths of a cent as dollars, or tokens short.
pub fn measure_words(value: u64, tokens: bool) -> String {
    if tokens {
        match value {
            0..=999 => value.to_string(),
            1_000..=999_999 => format!("{:.1}k", value as f64 / 1000.),
            _ => format!("{:.2}M", value as f64 / 1_000_000.),
        }
    } else {
        let cents = value as f64 / 100.;
        if value == 0 {
            "$0".into()
        } else if cents < 100. {
            format!("{cents:.1}\u{a2}")
        } else {
            format!("${:.2}", cents / 100.)
        }
    }
}

fn find<'a>(steps: &'a [CostStep], id: &str) -> Option<&'a CostStep> {
    steps.iter().find_map(|s| {
        if s.id.as_ref() == id {
            Some(s)
        } else {
            find(&s.children, id)
        }
    })
}

type IdHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type MeasureHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type ClearHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A run's cost as a waterfall of steps.
#[derive(IntoElement)]
pub struct CostBreakdownWaterfall {
    id: ElementId,
    style: StyleRefinement,
    steps: Vec<CostStep>,
    title: SharedString,
    subtitle: Option<SharedString>,
    tokens: bool,
    open: Vec<SharedString>,
    selected: Option<SharedString>,
    on_select: Option<IdHandler>,
    on_toggle: Option<IdHandler>,
    on_measure: Option<MeasureHandler>,
    on_clear: Option<ClearHandler>,
}

impl CostBreakdownWaterfall {
    /// Create a waterfall of a run's top-level steps.
    pub fn new(id: impl Into<ElementId>, steps: Vec<CostStep>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            steps,
            title: "Run cost".into(),
            subtitle: None,
            tokens: false,
            open: Vec::new(),
            selected: None,
            on_select: None,
            on_toggle: None,
            on_measure: None,
            on_clear: None,
        }
    }

    /// Name the run in the header.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Add a quiet line under the title.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Show tokens instead of cost.
    pub fn tokens(mut self, tokens: bool) -> Self {
        self.tokens = tokens;
        self
    }

    /// The steps that are unfolded.
    pub fn open(mut self, ids: Vec<SharedString>) -> Self {
        self.open = ids;
        self
    }

    /// The selected step.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Run when a row is clicked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Run when Escape clears the selected row, so the owner can set
    /// `selected(None)`.
    pub fn on_clear_selection(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }

    /// Run when a step is folded or unfolded.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Run when the measure switch is clicked, with `true` for tokens.
    pub fn on_measure(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_measure = Some(Rc::new(handler));
        self
    }
}

impl Styled for CostBreakdownWaterfall {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How wide the names column is.
const NAMES: f32 = 210.;

impl RenderOnce for CostBreakdownWaterfall {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = isonomic_ui::component::look::ink::hairline(cx);
        let chip = theme.muted;
        let picked = isonomic_ui::component::look::ink::wash_strong(cx);
        let accent = isonomic_ui::component::look::data_palette(cx)[4];
        let radius = theme.radius;
        let live = theme.info;
        let tokens = self.tokens;

        let rows = waterfall(&self.steps, &self.open, tokens);
        let total: u64 = self.steps.iter().map(|s| s.total(tokens)).sum();
        let scale = total.max(1) as f32;
        let biggest = rows.iter().map(|r| r.value).max().unwrap_or(0);
        let mut sum = Figures::default();
        for step in &self.steps {
            sum.add(&step.figures(true));
        }
        let (with_split, with_time) = (sum.split.is_some(), sum.time.is_some());
        let marks = axis_marks(total);
        let running = rows
            .iter()
            .filter_map(|row| find(&self.steps, &row.id))
            .any(|step| step.running);
        // The figure columns, in the order they stand.
        let figures = |all: &Figures, strong: bool| {
            let cell = |width: f32, words: String, loud: bool| {
                div()
                    .w(px(width))
                    .flex_none()
                    .text_right()
                    .text_caption()
                    .text_color(if loud { ink } else { quiet })
                    .when(strong && loud, |this| this.font_medium())
                    .child(words)
            };
            let none = || "\u{2013}".to_string();
            h_flex()
                .flex_none()
                .gap_2()
                .when(with_split, |this| {
                    let (read, written) = all
                        .split
                        .map(|(a, b)| (measure_words(a, true), measure_words(b, true)))
                        .unwrap_or_else(|| (none(), none()));
                    this.child(cell(44., read, false))
                        .child(cell(44., written, false))
                })
                .when(!with_split || tokens, |this| {
                    this.child(cell(48., measure_words(all.tokens, true), tokens))
                })
                .child(cell(48., measure_words(all.cost, false), !tokens))
                .when(with_time, |this| {
                    this.child(cell(
                        48.,
                        all.time.map(time_words).unwrap_or_else(none),
                        false,
                    ))
                })
        };

        let row_views: Vec<_> = rows
            .iter()
            .filter_map(|row| find(&self.steps, &row.id).map(|step| (row, step)))
            .map(|(row, step)| {
                let is_selected = self.selected.as_ref() == Some(&row.id);
                let is_open = self.open.contains(&row.id);
                let select = self.on_select.clone();
                let toggle = self.on_toggle.clone();
                let (id, toggle_id) = (row.id.clone(), row.id.clone());
                let heavy = row.value == biggest && biggest > 0;
                let named =
                    |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
                let (row_fade, row_on_hover) = isonomic_ui::component::look::tracked_hover(
                    named(format!("row-hover-{}", row.id)),
                    true,
                    window,
                    cx,
                );
                let (fold_fade, fold_on_hover) = isonomic_ui::component::look::tracked_hover(
                    named(format!("fold-hover-{}", row.id)),
                    row.has_children,
                    window,
                    cx,
                );
                h_flex()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("row-{}", row.id).into(),
                    ))
                    .group("step")
                    .h(px(32.))
                    .gap_3()
                    .px_2()
                    .rounded(radius)
                    .cursor_pointer()
                    .bg(if is_selected {
                        picked
                    } else {
                        crate::common::hover_wash_strong(row_fade, cx)
                    })
                    .press_tint_on(if is_selected { picked } else { fill }, cx)
                    .key_stop_inside(cx)
                    .on_hover(row_on_hover)
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {}",
                        step.label,
                        measure_words(row.value, tokens)
                    ))
                    .aria_selected(is_selected)
                    .when(row.has_children, |this| this.aria_expanded(is_open))
                    .on_click(move |_, window, cx| {
                        if let Some(select) = &select {
                            select(&id, window, cx);
                        }
                    })
                    .child(
                        h_flex()
                            .w(px(NAMES))
                            .flex_none()
                            .gap_1()
                            .pl(px(row.depth as f32 * 14.))
                            .child(
                                div()
                                    .id(ElementId::NamedChild(
                                        self.id.clone().into(),
                                        format!("fold-{}", row.id).into(),
                                    ))
                                    .size(px(16.))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(row.has_children, |this| {
                                        this.role(Role::Button)
                                            .aria_label(format!(
                                                "{} {}",
                                                if is_open { "Fold" } else { "Unfold" },
                                                step.label
                                            ))
                                            .aria_expanded(is_open)
                                            .rounded(corner::sm(cx))
                                            .bg(crate::common::faded(line, fold_fade))
                                            .on_hover(fold_on_hover)
                                            .key_stop(cx)
                                            .on_click(move |_, window, cx| {
                                                cx.stop_propagation();
                                                if let Some(toggle) = &toggle {
                                                    toggle(&toggle_id, window, cx);
                                                }
                                            })
                                            .child(
                                                Icon::new(if is_open {
                                                    IconName::ChevronDown
                                                } else {
                                                    IconName::ChevronRight
                                                })
                                                .xsmall()
                                                .text_color(quiet),
                                            )
                                    }),
                            )
                            .children(step.icon.map(|icon| {
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(20.))
                                    .mr_1()
                                    .rounded(corner::sm(cx))
                                    .border_1()
                                    .border_color(line)
                                    .bg(fill)
                                    .child(Icon::new(icon).xsmall().text_color(ink))
                            }))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .when(heavy || row.has_children, |this| this.font_medium())
                                    .child(step.label.clone()),
                            )
                            .children(step.model.clone().map(|model| {
                                let mut model_cell = div()
                                    .min_w_0()
                                    .ml_1()
                                    .truncate()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(model);
                                // The model gives way first, so the step's own
                                // name stays whole for as long as it can.
                                model_cell.style().flex_shrink = Some(1000.);
                                model_cell
                            }))
                            .when(step.running, |this| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .ml_1()
                                        .size(px(6.))
                                        .rounded_full_style(cx)
                                        .bg(Tone::Success.color(cx)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h_full()
                            .children(marks.iter().map(|at| {
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(relative(*at as f32 / scale))
                                    .w(px(1.))
                                    .bg(line)
                            }))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(9.))
                                    .h(px(14.))
                                    .left(relative(row.start as f32 / scale))
                                    .w(relative((row.value as f32 / scale).max(0.004)))
                                    .min_w(px(3.))
                                    .rounded(corner::sm(cx))
                                    .border_1()
                                    .border_color(accent.opacity(if heavy { 0.9 } else { 0.35 }))
                                    .bg(accent.opacity(if heavy {
                                        0.75
                                    } else if is_selected {
                                        0.4
                                    } else {
                                        0.18 + 0.1 * row_fade
                                    })),
                            ),
                    )
                    .child(figures(&step.figures(!is_open), heavy))
            })
            .collect();

        let switch = |label: &'static str, want: bool| {
            let on_measure = self.on_measure.clone();
            let active = tokens == want;
            div()
                .id(ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("measure-{label}").into(),
                ))
                .px_3()
                .py_1()
                .rounded(corner::sm(cx))
                .cursor_pointer()
                .text_body()
                .when(active, |this| {
                    this.bg(fill).shadow(resting_shadow(cx)).font_medium()
                })
                .when(!active, |this| this.text_color(quiet))
                .key_stop(cx)
                .press_tint(cx)
                .role(Role::RadioButton)
                .aria_label(format!("Measure in {}", label.to_lowercase()))
                .aria_selected(active)
                .on_click(move |_, window, cx| {
                    if let Some(on_measure) = &on_measure {
                        on_measure(want, window, cx);
                    }
                })
                .child(label)
        };

        let detail = self
            .selected
            .as_ref()
            .and_then(|id| find(&self.steps, id))
            .map(|step| {
                let value = step.total(tokens);
                format!(
                    "{}: {} with everything inside, {:.0}% of the run",
                    step.label,
                    measure_words(value, tokens),
                    100. * value as f64 / total.max(1) as f64
                )
            })
            .unwrap_or_else(|| "Select a row to see its share of the run.".into());

        let stat = |label: &'static str, value: String, note: Option<String>| {
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .px_4()
                .py_3()
                .child(div().text_eyebrow().text_color(quiet).child(label))
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_2()
                        .child(div().text_sheet_title().truncate().child(value))
                        .children(note.map(|note| {
                            div()
                                .flex_none()
                                .text_caption()
                                .text_color(quiet)
                                .child(note)
                        })),
                )
        };
        let head = |width: f32, words: &'static str| {
            div().w(px(width)).flex_none().text_right().child(words)
        };

        // Escape anywhere inside clears the selected row; with none
        // selected it lets go of focus.
        let clear = self.on_clear.clone().filter(|_| self.selected.is_some());
        panel(cx)
            .id(self.id.clone())
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && !event.keystroke.modifiers.modified()
                    && let Some(clear) = &clear
                {
                    clear(window, cx);
                    cx.stop_propagation();
                }
            })
            .escape_lets_go()
            // The selected row's share is read out rather than written in a
            // footer, which the original has none of.
            .role(Role::Group)
            .aria_label(self.title.clone())
            .aria_description(detail)
            .w_full()
            .max_w(px(820.))
            .border_1()
            .border_color(line)
            .text_color(ink)
            .text_body()
            .child(
                h_flex()
                    .gap_2()
                    .pl_4()
                    .pr_3()
                    .h(px(48.))
                    .border_b_1()
                    .border_color(line)
                    .child(Icon::new(CatalogIcon::Sparkles).small().text_color(live))
                    .child(div().flex_none().text_label().child(self.title.clone()))
                    .children(self.subtitle.clone().map(|words| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(quiet)
                            .child(words)
                    }))
                    .when(self.subtitle.is_none(), |this| this.child(div().flex_1()))
                    .child(
                        h_flex()
                            .p_0p5()
                            .rounded(corner::md(cx))
                            .bg(chip)
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                "measure".into(),
                            ))
                            .role(Role::RadioGroup)
                            .aria_label("Measure")
                            .child(switch("Cost", false))
                            .child(switch("Tokens", true)),
                    )
                    .when(running, |this| {
                        this.child(
                            h_flex()
                                .flex_none()
                                .gap_1p5()
                                .h(px(26.))
                                .px_2p5()
                                .rounded_full_style(cx)
                                .bg(live.opacity(0.12))
                                .text_label()
                                .text_color(live)
                                .child(div().size(px(6.)).rounded_full_style(cx).bg(live))
                                .child("Live"),
                        )
                    }),
            )
            .child(
                div()
                    .child(
                        h_flex()
                            .items_stretch()
                            .border_b_1()
                            .border_color(line)
                            .child(stat("TOTAL COST", measure_words(sum.cost, false), None))
                            .child(div().w(px(1.)).bg(line))
                            .child(stat(
                                "TOTAL TOKENS",
                                measure_words(sum.tokens, true),
                                sum.split.map(|(read, written)| {
                                    format!(
                                        "{} in, {} out",
                                        measure_words(read, true),
                                        measure_words(written, true)
                                    )
                                }),
                            ))
                            .child(div().w(px(1.)).bg(line))
                            .children(dearest(&self.steps).map(|step| {
                                stat(
                                    "MOST EXPENSIVE",
                                    step.label.to_string(),
                                    Some(measure_words(step.cost as u64, false)),
                                )
                            })),
                    )
                    .child(
                        h_flex()
                            .gap_3()
                            .px(px(14.))
                            .h(px(30.))
                            .border_b_1()
                            .border_color(line)
                            .text_eyebrow()
                            .text_color(quiet)
                            .child(div().w(px(NAMES)).flex_none().pl(px(20.)).child("STEP"))
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .h(px(16.))
                                    .children(marks.iter().map(|at| {
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left(relative(*at as f32 / scale))
                                            .whitespace_nowrap()
                                            .text_caption()
                                            .child(measure_words(*at, tokens))
                                    })),
                            )
                            .child(
                                h_flex()
                                    .flex_none()
                                    .gap_2()
                                    .when(with_split, |this| {
                                        this.child(head(44., "IN")).child(head(44., "OUT"))
                                    })
                                    .when(!with_split || tokens, |this| {
                                        this.child(head(48., "TOKENS"))
                                    })
                                    .child(head(48., "COST"))
                                    .when(with_time, |this| this.child(head(48., "TIME"))),
                            ),
                    )
                    .child(v_flex().p_1p5().children(row_views)),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Vec<CostStep> {
        vec![
            CostStep::new("a", "Plan", 100, 1_000),
            CostStep::new("b", "Match", 50, 500)
                .child(CostStep::new("b1", "Cards", 300, 3_000))
                .child(CostStep::new("b2", "Bank", 200, 2_000)),
            CostStep::new("c", "Report", 80, 800),
        ]
    }

    #[test]
    fn folded_steps_carry_their_whole_cost() {
        let rows = waterfall(&run(), &[], false);
        let spans: Vec<_> = rows.iter().map(|r| (r.start, r.value)).collect();
        assert_eq!(spans, [(0, 100), (100, 550), (650, 80)]);
    }

    #[test]
    fn open_steps_split_into_their_own() {
        let rows = waterfall(&run(), &["b".into()], true);
        let spans: Vec<_> = rows
            .iter()
            .map(|r| (r.id.to_string(), r.start, r.value))
            .collect();
        assert_eq!(
            spans,
            [
                ("a".into(), 0, 1_000),
                ("b".into(), 1_000, 500),
                ("b1".into(), 1_500, 3_000),
                ("b2".into(), 4_500, 2_000),
                ("c".into(), 6_500, 800)
            ]
        );
    }

    #[test]
    fn measures_read_naturally() {
        assert_eq!(measure_words(4_250, false), "42.5\u{a2}");
        assert_eq!(measure_words(61_000, false), "$6.10");
        assert_eq!(measure_words(12_400, true), "12.4k");
    }
}
