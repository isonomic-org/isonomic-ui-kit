// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Context usage grid: what fills a model's context budget.
//!
//! The budget is a field of small cells, coloured by the part that takes
//! them up: instructions, tools, attached files, the conversation. Pointing
//! at a part lights its cells and puts its size in the headline. Files can be
//! removed one by one, and a long part can be compacted: the card asks, and
//! its owner passes the parts as they are afterwards.
//!
//! The card is a shell around one panel: the head names the model, the
//! headline rolls to the tokens used, the field has a cell for each
//! hundredth of the budget, and the empty cells past the warning share are
//! tinted. Under the field one line says what the tint means, or, once the
//! budget is in the warning zone, how much room is left. The parts are
//! listed under the panel with a swatch, an optional detail line and a lock
//! when they are kept.
//!
//! Opt-in extras: a slim meter (one bar split by part, with a tick where
//! the warning starts) in place of the field, an inline row of twenty cells
//! for a composer footer, and a Compact button for the whole context, with
//! a working state while that runs.

use std::{collections::HashSet, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::base::{Easing, PressableExt as _, Transition, transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex, look,
    rolling_number::RollingNumber,
    v_flex,
};
use isonomic_ui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Rgba, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas,
    div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::panel;

/// One thing inside a part, such as an attached file.
#[derive(Debug, Clone)]
pub struct BudgetItem {
    id: SharedString,
    label: SharedString,
    tokens: u64,
}

impl BudgetItem {
    /// Create an item with its size in tokens.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, tokens: u64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tokens,
        }
    }
}

/// One part of the budget.
#[derive(Debug, Clone)]
pub struct BudgetPart {
    id: SharedString,
    label: SharedString,
    tokens: u64,
    items: Vec<BudgetItem>,
    locked: bool,
    compactable: bool,
    compacted: bool,
    color: Option<Hsla>,
    detail: Option<SharedString>,
}

impl BudgetPart {
    /// Create a part with its size in tokens.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, tokens: u64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tokens,
            items: Vec::new(),
            locked: false,
            compactable: false,
            compacted: false,
            color: None,
            detail: None,
        }
    }

    /// Add an item. A part with items takes its size from them.
    pub fn item(mut self, item: BudgetItem) -> Self {
        self.items.push(item);
        self
    }

    /// Add a quieter line under the label, such as "14 tools".
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Keep it: its items cannot be removed and a lock shows by its label.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// Offer a Compact button for the part.
    pub fn compactable(mut self, compactable: bool) -> Self {
        self.compactable = compactable;
        self
    }

    /// Say the part has been compacted: the button gives way to a check.
    pub fn compacted(mut self, compacted: bool) -> Self {
        self.compacted = compacted;
        self
    }

    /// Set its colour. The theme's base hues otherwise, in order.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

/// How the budget is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContextDisplay {
    /// A field of small cells.
    #[default]
    Cells,
    /// One slim bar split by part, with a tick where the warning starts.
    Meter,
    /// A single row for a composer footer: twenty cells, the count, and
    /// Compact once the budget is in the warning zone. The parts list is
    /// left out.
    Inline,
}

type RemoveHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
type CompactHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A field of cells showing what fills a context budget, with the parts
/// listed under it.
#[derive(IntoElement)]
pub struct ContextUsageGrid {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    model: Option<SharedString>,
    limit: u64,
    parts: Vec<BudgetPart>,
    warn_at: f32,
    cells: usize,
    columns: usize,
    on_remove_item: Option<RemoveHandler>,
    on_compact: Option<CompactHandler>,
    action: Option<(SharedString, ActionHandler)>,
    display: ContextDisplay,
    on_compact_all: Option<ActionHandler>,
    compacting: bool,
    frees: Option<u64>,
}

impl ContextUsageGrid {
    /// Create a grid for a budget of `limit` tokens.
    pub fn new(id: impl Into<ElementId>, limit: u64) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Context".into(),
            model: None,
            limit,
            parts: Vec::new(),
            warn_at: 0.8,
            cells: 100,
            columns: 20,
            on_remove_item: None,
            on_compact: None,
            action: None,
            display: ContextDisplay::default(),
            on_compact_all: None,
            compacting: false,
            frees: None,
        }
    }

    /// Draw the budget as a field of cells (the default) or a slim meter.
    pub fn display(mut self, display: ContextDisplay) -> Self {
        self.display = display;
        self
    }

    /// Offer to compact the whole context: a Compact button in the card's
    /// head (tinted once the budget is in the warning zone), and in the
    /// inline row once it is. Run when it is pressed; pass `compacting`
    /// while it runs, then the parts at their new sizes.
    pub fn on_compact_all(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_compact_all = Some(Rc::new(handler));
        self
    }

    /// Say the whole context is being compacted: Compact shows it working.
    pub fn compacting(mut self, compacting: bool) -> Self {
        self.compacting = compacting;
        self
    }

    /// Say about how many tokens compacting would free, for the warning.
    pub fn frees(mut self, tokens: u64) -> Self {
        self.frees = Some(tokens);
        self
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Name the model, in a small tag in the head.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Add a part. Parts fill the field in this order; up to six read well.
    pub fn part(mut self, part: BudgetPart) -> Self {
        self.parts.push(part);
        self
    }

    /// Set the share of the budget from which the card warns. 0.8 by
    /// default; from 0.95 the budget counts as full.
    pub fn warn_at(mut self, share: f32) -> Self {
        self.warn_at = share;
        self
    }

    /// Set how many cells the field has, and how many make a row. 100 in
    /// rows of 20 by default, so each cell is a hundredth of the budget.
    pub fn cells(mut self, cells: usize, columns: usize) -> Self {
        self.cells = cells.max(1);
        self.columns = columns.max(1);
        self
    }

    /// Run with the part's and the item's ids when an item's Remove is
    /// pressed. Pass the parts again without it.
    pub fn on_remove_item(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove_item = Some(Rc::new(handler));
        self
    }

    /// Run with the part's id when its Compact is pressed. Pass the part again
    /// at its new size, marked `compacted`.
    pub fn on_compact(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_compact = Some(Rc::new(handler));
        self
    }

    /// Add a button to the last row, such as one that starts afresh.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }
}

impl Styled for ContextUsageGrid {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A token count in a few characters: "950", "4.2k", "23.5k", "200k",
/// "1.3M". One decimal below a hundred thousand, none above.
fn tokens_words(tokens: u64) -> String {
    if tokens < 1000 {
        tokens.to_string()
    } else if tokens < 100_000 {
        format!("{:.1}k", (tokens as f64 / 100.).round() / 10.)
    } else if tokens < 1_000_000 {
        format!("{:.0}k", tokens as f64 / 1e3)
    } else {
        format!("{:.1}M", (tokens as f64 / 1e5).round() / 10.)
    }
}

/// Whether the empty cell at `index` of `count` lies past the warning
/// share, where it is tinted.
fn in_warning_zone(index: usize, count: usize, warn_at: f32) -> bool {
    index >= (warn_at.clamp(0., 1.) * count as f32).round() as usize
}

/// The line under the field: what the tinted cells mean, or, in the
/// warning zone, how much room is left and what compacting would free.
pub fn zone_words(used: u64, limit: u64, warn_at: f32, frees: Option<u64>) -> String {
    let share = used as f32 / limit.max(1) as f32;
    if share < warn_at {
        let last = 100u32.saturating_sub((warn_at.clamp(0., 1.) * 100.).round() as u32);
        return format!("Tinted cells mark the last {last}%");
    }
    let mut words = format!(
        "In the warning zone, {} tokens left",
        tokens_words(limit.saturating_sub(used))
    );
    if let Some(frees) = frees.filter(|frees| *frees > 0) {
        words.push_str(&format!(". Compacting frees about {}", tokens_words(frees)));
    }
    words
}

/// How many cells each part takes. A part with any tokens gets at least one
/// cell, and the parts never take more cells than the field has.
fn cell_counts(sizes: &[u64], limit: u64, cells: usize) -> Vec<usize> {
    let per_cell = limit.max(1) as f64 / cells as f64;
    let mut left = cells;
    sizes
        .iter()
        .map(|size| {
            let wanted = if *size == 0 {
                0
            } else {
                ((*size as f64 / per_cell).round() as usize).max(1)
            };
            let given = wanted.min(left);
            left -= given;
            given
        })
        .collect()
}

/// The near-limit warning's title and words, or `None` below the warning
/// share. From 0.95 of the limit the budget counts as full.
pub fn limit_warning(
    used: u64,
    limit: u64,
    warn_at: f32,
    frees: Option<u64>,
) -> Option<(&'static str, String)> {
    let share = used as f32 / limit.max(1) as f32;
    if share < warn_at {
        return None;
    }
    let left = limit.saturating_sub(used);
    let title = if share >= 0.95 {
        "Context is full"
    } else {
        "Context is nearly full"
    };
    let mut words = format!(
        "{}% used, {} tokens left. Older turns will be dropped soon.",
        (share * 100.).round() as u32,
        tokens_words(left)
    );
    if let Some(frees) = frees.filter(|frees| *frees > 0) {
        words.push_str(&format!(" Compacting frees about {}.", tokens_words(frees)));
    }
    Some((title, words))
}

/// What the meter's bar says out loud: the total, then each part.
pub fn meter_words(labels: &[SharedString], sizes: &[u64], limit: u64) -> String {
    let used: u64 = sizes.iter().sum();
    let mut words = format!(
        "{} of {} tokens used, {}%",
        tokens_words(used),
        tokens_words(limit),
        (used as f64 / limit.max(1) as f64 * 100.).round() as u32
    );
    for (label, size) in labels.iter().zip(sizes) {
        if *size > 0 {
            words.push_str(&format!(", {label} {}", tokens_words(*size)));
        }
    }
    words
}

#[derive(Default)]
struct GridState {
    hovered: Option<usize>,
    open: HashSet<SharedString>,
    /// The legend's width at the last paint, which picks one or two columns.
    legend_width: f32,
}

/// The card's default width cap. The legend keeps one column up to it and
/// takes two once a card is made wider than it through its style.
const CARD_MAX_WIDTH: f32 = 448.;

/// How many columns the legend takes in a card `width` wide.
fn legend_columns(width: f32) -> u16 {
    if width > CARD_MAX_WIDTH { 2 } else { 1 }
}

/// Mixes two colours channel by channel in RGB, so a fade between two hues
/// does not pass through a third.
fn mix_rgb(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    Hsla::from(Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    })
}

/// Where one cell's colour fade stands.
#[derive(Clone, Copy)]
struct CellFade {
    from: Hsla,
    to: Hsla,
    /// Counts the colour changes; the fade's clock runs toward it.
    step: f32,
    /// The clock's value when the latest change began.
    start: f32,
    /// The clock's value at the last render.
    clock: f32,
}

impl CellFade {
    fn progress(&self, clock: f32) -> f32 {
        let span = self.step - self.start;
        if span <= 0. {
            1.
        } else {
            ((clock - self.start) / span).clamp(0., 1.)
        }
    }
}

/// A cell's colour, eased over 200ms whenever it changes: a part filling
/// it, a part dimming while another is pointed at, or the cell emptying.
/// A change in the middle of a fade starts from the colour shown.
fn eased_cell_color(id: ElementId, target: Hsla, window: &mut Window, cx: &mut App) -> Hsla {
    let state = window.use_keyed_state(id.clone(), cx, |_, _| CellFade {
        from: target,
        to: target,
        step: 0.,
        start: 0.,
        clock: 0.,
    });
    let mut fade = *state.read(cx);
    if fade.to != target {
        fade.from = mix_rgb(fade.from, fade.to, fade.progress(fade.clock));
        fade.to = target;
        fade.start = fade.clock;
        fade.step += 1.;
    }
    let ease_out = Easing::cubic_bezier(0., 0., 0.2, 1.).unwrap_or(Easing::Linear);
    fade.clock = transition(
        ElementId::NamedChild(std::sync::Arc::new(id), "fade".into()),
        fade.step,
        Transition::new(Duration::from_millis(200)).easing(ease_out),
        window,
        cx,
    );
    state.update(cx, |state, _| *state = fade);
    mix_rgb(fade.from, fade.to, fade.progress(fade.clock))
}

/// The six part hues in fill order: three graded blues, then violet, green
/// and grey, all from the theme.
fn part_palette(cx: &App) -> [Hsla; 6] {
    let theme = cx.theme();
    [
        theme.blue,
        // Paler blues mixed in RGB: an HSL mix toward the white page would
        // turn the hue through green on the way.
        mix_rgb(theme.blue, theme.background, 0.4),
        mix_rgb(theme.blue, theme.background, 0.68),
        theme.magenta,
        theme.green,
        theme.muted_foreground,
    ]
}

impl RenderOnce for ContextUsageGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| GridState::default());
        let (hovered, open, legend_width) = {
            let state = state.read(cx);
            (state.hovered, state.open.clone(), state.legend_width)
        };
        let palette = part_palette(cx);
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let success = theme.success;
        let warning = theme.warning;
        let radius = theme.radius;
        let ring = theme.ring;
        let mono = theme.mono_font_family.clone();
        // Empty cells: a faint ink wash, tinted past the warning share.
        let empty = ink.opacity(0.07);
        let empty_warn = warning.opacity(0.2);
        let part = |name: &str| ElementId::NamedChild(self.id.clone().into(), name.into());

        // A part with items takes its size from them.
        let sizes: Vec<u64> = self
            .parts
            .iter()
            .map(|part| {
                if part.items.is_empty() {
                    part.tokens
                } else {
                    part.items.iter().map(|item| item.tokens).sum()
                }
            })
            .collect();
        let labels: Vec<SharedString> = self.parts.iter().map(|part| part.label.clone()).collect();
        let spoken = meter_words(&labels, &sizes, self.limit);
        let used: u64 = sizes.iter().sum();
        let share = used as f32 / self.limit.max(1) as f32;
        let warn = share >= self.warn_at;
        let percent = (share * 100.).round() as u32;
        let hovered = hovered.filter(|ix| *ix < self.parts.len());
        let colors: Vec<Hsla> = self
            .parts
            .iter()
            .enumerate()
            .map(|(ix, part)| part.color.unwrap_or(palette[ix % palette.len()]))
            .collect();
        let hover = |ix: usize| {
            let state = state.clone();
            move |hovered: &bool, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    if *hovered {
                        state.hovered = Some(ix);
                        cx.notify();
                    } else if state.hovered == Some(ix) {
                        state.hovered = None;
                        cx.notify();
                    }
                })
            }
        };
        // Every cell of a field of `count`, in part order, then the empty ones.
        let fill_cells = |count: usize| {
            let mut cells: Vec<Option<usize>> = Vec::with_capacity(count);
            for (ix, n) in cell_counts(&sizes, self.limit, count).iter().enumerate() {
                cells.extend(std::iter::repeat_n(Some(ix), *n));
            }
            cells.resize(count, None);
            cells
        };
        let cell_color = |cell: Option<usize>, index: usize, count: usize| match cell {
            Some(ix) => {
                let lit = hovered.is_none_or(|hovered| hovered == ix);
                colors[ix].opacity(if lit { 1. } else { 0.3 })
            }
            // The inline meter tints its empty cells past the warning share;
            // the full field leaves them plain and says so in the badge.
            None if self.display == ContextDisplay::Inline
                && in_warning_zone(index, count, self.warn_at) =>
            {
                empty_warn
            }
            None => empty,
        };

        let compact_button = |inline: bool, cx: &App| {
            self.on_compact_all.clone().map(|handler| {
                let label = if self.compacting {
                    "Compacting…"
                } else {
                    "Compact"
                };
                let button = Button::new(part(if inline {
                    "compact-inline"
                } else {
                    "compact-all"
                }))
                .icon(IconName::Minimize)
                .label(label)
                .accessibility_label(if self.compacting {
                    "Compacting context"
                } else {
                    "Compact context"
                })
                .loading(self.compacting)
                .disabled(self.compacting)
                .on_click(move |_, window, cx| handler(window, cx));
                let button = if inline {
                    button.xsmall()
                } else {
                    button.small()
                };
                if warn {
                    button.custom(
                        ButtonCustomVariant::new(cx)
                            .color(warning.opacity(0.15))
                            .foreground(warning)
                            .hover(warning.opacity(0.25))
                            .active(warning.opacity(0.3)),
                    )
                } else {
                    button
                }
            })
        };

        if self.display == ContextDisplay::Inline {
            const INLINE_CELLS: usize = 20;
            let cells = fill_cells(INLINE_CELLS);
            let shown: Vec<Hsla> = cells
                .iter()
                .enumerate()
                .map(|(index, cell)| {
                    let target = cell_color(*cell, index, INLINE_CELLS);
                    eased_cell_color(part(&format!("inline-cell-{index}")), target, window, cx)
                })
                .collect();
            return h_flex()
                .id(self.id.clone())
                .gap_2()
                .text_caption()
                .text_color(quiet)
                .when(warn, |this| {
                    this.child(
                        Icon::new(CatalogIcon::WarningFilled)
                            .size(px(14.))
                            .text_color(warning),
                    )
                })
                .child(
                    h_flex()
                        .id(part("meter"))
                        .flex_none()
                        .w(px(112.))
                        .gap(px(1.))
                        .role(isonomic_ui::Role::Meter)
                        .aria_label(spoken)
                        .aria_numeric_value(used as f64)
                        .children(
                            shown
                                .iter()
                                .map(|color| div().flex_1().h(px(10.)).rounded(corner::xs(cx)).bg(*color)),
                        ),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .font_family(mono)
                        .child(
                            div().text_color(if warn { warning } else { ink }).child(
                                RollingNumber::new(part("inline-used"), tokens_words(used))
                                    .line_height(px(16.)),
                            ),
                        )
                        .child(format!("\u{a0}/\u{a0}{}", tokens_words(self.limit))),
                )
                .when(warn, |this| this.children(compact_button(true, cx)))
                .refine_style(&self.style)
                .into_any_element();
        }

        let field = match self.display {
            ContextDisplay::Cells | ContextDisplay::Inline => {
                let count = self.cells;
                let cells = fill_cells(count);
                let shown: Vec<Hsla> = cells
                    .iter()
                    .enumerate()
                    .map(|(index, cell)| {
                        let target = cell_color(*cell, index, count);
                        eased_cell_color(part(&format!("cell-{index}")), target, window, cx)
                    })
                    .collect();
                // A fine field of many columns takes small square cells.
                let (size, gap, round) = if self.columns >= 30 {
                    (px(8.), px(2.), px(2.))
                } else {
                    (px(16.), px(4.), px(3.))
                };
                v_flex()
                    .id(part("meter"))
                    .gap(gap)
                    .role(isonomic_ui::Role::Meter)
                    .aria_label(spoken)
                    .aria_numeric_value(used as f64)
                    .children(shown.chunks(self.columns).map(|chunk| {
                        let columns = self.columns;
                        h_flex()
                            .gap(gap)
                            .children(
                                chunk
                                    .iter()
                                    .map(|color| div().flex_1().h(size).rounded(round).bg(*color)),
                            )
                            // A short last row keeps the cells the same width.
                            .children((chunk.len()..columns).map(|_| div().flex_1().h(size)))
                    }))
                    .into_any_element()
            }
            ContextDisplay::Meter => {
                let limit = self.limit.max(1) as f32;
                let segments = sizes.iter().enumerate().map(|(ix, size)| {
                    let lit = hovered.is_none_or(|hovered| hovered == ix);
                    div()
                        .id(part(&format!("segment-{ix}")))
                        .h_full()
                        .flex_basis(relative((*size as f32 / limit).min(1.)))
                        .flex_shrink(1.)
                        .bg(colors[ix].opacity(if lit { 1. } else { 0.3 }))
                        .when(ix > 0, |this| {
                            this.border_l_1().border_color(cx.theme().background)
                        })
                        .on_hover(hover(ix))
                });
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .id(part("meter"))
                            .relative()
                            .h(px(10.))
                            .role(isonomic_ui::Role::Meter)
                            .aria_label(spoken)
                            .aria_numeric_value(used as f64)
                            .child(
                                h_flex()
                                    .size_full()
                                    .rounded(corner::xs(cx))
                                    .overflow_hidden()
                                    .bg(empty)
                                    .children(segments),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(-3.))
                                    .bottom(px(-3.))
                                    .left(relative(self.warn_at.clamp(0., 1.)))
                                    .w(px(1.5))
                                    .rounded_full_style(cx)
                                    .bg(if warn { warning } else { quiet.opacity(0.6) }),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .h(px(16.))
                            .text_size(px(10.))
                            .line_height(px(16.))
                            .text_color(quiet)
                            .child(div().absolute().left_0().child("0"))
                            .child(
                                div()
                                    .absolute()
                                    .left(relative(self.warn_at.clamp(0., 1.)))
                                    .w(px(0.))
                                    .flex()
                                    .justify_center()
                                    .child(div().flex_none().whitespace_nowrap().child(format!(
                                        "warn {}%",
                                        (self.warn_at * 100.).round() as u32
                                    ))),
                            )
                            .child(div().absolute().right_0().child(tokens_words(self.limit))),
                    )
                    .into_any_element()
            }
        };

        // The headline: the tokens used, or the pointed-at part's.
        let (figure, caption) = match hovered {
            Some(ix) => (
                tokens_words(sizes[ix]),
                h_flex()
                    .child(format!("{} tokens", self.parts[ix].label))
                    .into_any_element(),
            ),
            None => (
                tokens_words(used),
                h_flex()
                    .child(format!("of {} tokens", tokens_words(self.limit)))
                    .into_any_element(),
            ),
        };
        let badge = div()
            .flex_none()
            .px_1p5()
            .rounded(corner::md(cx))
            .bg(if warn {
                warning.opacity(0.14)
            } else {
                look::ink::wash_strong(cx)
            })
            .text_color(if warn { warning } else { quiet })
            .text_body()
            .font_medium()
            .child(RollingNumber::new(part("percent"), format!("{percent}%")).line_height(px(24.)));
        let left = format!("{} left", tokens_words(self.limit.saturating_sub(used)));
        let zone = if self.display == ContextDisplay::Meter && !warn {
            format!(
                "{} tokens left",
                tokens_words(self.limit.saturating_sub(used))
            )
        } else {
            zone_words(used, self.limit, self.warn_at, self.frees)
        };

        let model_tag = self.model.clone().map(|model| {
            h_flex()
                .flex_none()
                .h(px(22.))
                .px_2()
                .gap_1()
                .rounded(corner::md(cx))
                .bg(look::ink::wash_strong(cx))
                .text_caption()
                .text_color(ink)
                .child(
                    Icon::new(CatalogIcon::Asterisk)
                        .size(px(12.))
                        .text_color(quiet),
                )
                .child(model)
        });
        let head = h_flex()
            .mb_1()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_body_large()
                    .font_medium()
                    .child(self.title.clone()),
            )
            .children(model_tag)
            .children(compact_button(false, cx));

        let rows: Vec<_> = self
            .parts
            .iter()
            .enumerate()
            .map(|(ix, budget)| {
                let items = &budget.items;
                let tokens = &sizes[ix];
                let is_open = open.contains(&budget.id);
                let has_items = !budget.items.is_empty();
                let compact = budget.compactable.then(|| {
                    if budget.compacted {
                        h_flex()
                            .gap_1()
                            .text_caption()
                            .text_color(success)
                            .child(Icon::new(IconName::Check).xsmall())
                            .child("Compacted")
                            .into_any_element()
                    } else {
                        let id = budget.id.clone();
                        let on_compact = self.on_compact.clone();
                        Button::new(("compact", ix))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Minimize)
                            .label("Compact")
                            .on_click(move |_, window, cx| {
                                if let Some(handler) = &on_compact {
                                    handler(&id, window, cx);
                                }
                            })
                            .into_any_element()
                    }
                });
                let lit =
                    look::hover_fade(part(&format!("head-{ix}")), hovered == Some(ix), window, cx);
                let wash = look::ink::wash(cx);
                let head = h_flex()
                    .id(("part", ix))
                    .items_start()
                    .gap(px(10.))
                    .py_1p5()
                    .px_1()
                    .rounded(radius)
                    .bg(look::mix(wash.opacity(0.), wash, lit))
                    .on_hover(hover(ix))
                    .when(has_items, |this| {
                        let state = state.clone();
                        let id = budget.id.clone();
                        this.pressable(true)
                            .tab_index(0)
                            .focus_visible(move |s| s.border_1().border_color(ring))
                            .role(isonomic_ui::Role::Button)
                            .aria_label(format!(
                                "{}, {} tokens, {}",
                                budget.label,
                                tokens_words(*tokens),
                                if is_open { "open" } else { "closed" }
                            ))
                            .aria_expanded(is_open)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, cx| {
                                    if !state.open.remove(&id) {
                                        state.open.insert(id.clone());
                                    }
                                    cx.notify();
                                })
                            })
                    })
                    .child(
                        div()
                            .flex_none()
                            .mt(px(6.))
                            .size(px(8.))
                            .rounded(corner::xs(cx))
                            .bg(colors[ix]),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_body_large()
                                            .child(budget.label.clone()),
                                    )
                                    .when(budget.locked, |this| {
                                        this.child(
                                            Icon::new(CatalogIcon::LockedFilled)
                                                .size(px(12.))
                                                .text_color(quiet),
                                        )
                                    })
                                    .when(has_items, |this| {
                                        this.child(
                                            Icon::new(if is_open {
                                                IconName::ChevronUp
                                            } else {
                                                IconName::ChevronDown
                                            })
                                            .xsmall()
                                            .text_color(quiet),
                                        )
                                    }),
                            )
                            .when_some(budget.detail.clone(), |this, detail| {
                                this.child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(detail),
                                )
                            }),
                    )
                    // Compact sits on the part's line, just before its size.
                    .children(compact.map(|compact| div().flex_none().child(compact)))
                    .child(
                        div()
                            .flex_none()
                            .text_body()
                            .line_height(px(20.))
                            .text_color(quiet)
                            .child(tokens_words(*tokens)),
                    );
                let list = (is_open && has_items).then(|| {
                    v_flex().pl(px(24.)).children(items.iter().map(|item| {
                        let on_remove = self.on_remove_item.clone();
                        let (part_id, item_id) = (budget.id.clone(), item.id.clone());
                        h_flex()
                            .gap_2()
                            .h(px(26.))
                            .pr_1()
                            .text_caption()
                            .child(Icon::new(IconName::File).xsmall().text_color(quiet))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(item.label.clone()),
                            )
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_color(quiet)
                                    .child(tokens_words(item.tokens)),
                            )
                            .when(!budget.locked, |this| {
                                this.child(
                                    Button::new(SharedString::from(format!(
                                        "remove-{part_id}-{item_id}"
                                    )))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Close)
                                    .accessibility_label(format!("Remove {}", item.label))
                                    .on_click(
                                        move |_, window, cx| {
                                            if let Some(handler) = &on_remove {
                                                handler(&part_id, &item_id, window, cx);
                                            }
                                        },
                                    ),
                                )
                            })
                    }))
                });
                v_flex().child(head).children(list)
            })
            .collect();

        let action = self.action.map(|(label, handler)| {
            Button::new(part("action"))
                .outline()
                .accessibility_label(label.clone())
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(label)
                        .child(Icon::new(IconName::ArrowRight).xsmall().text_color(quiet)),
                )
                .on_click(move |_, window, cx| handler(window, cx))
        });
        let meter = self.display == ContextDisplay::Meter;

        panel(cx)
            .id(self.id.clone())
            .max_w(px(CARD_MAX_WIDTH))
            .text_color(ink)
            .text_body()
            .role(isonomic_ui::Role::Group)
            .aria_label(self.title.clone())
            .child(
                v_flex()
                    .p_4()
                    .child(head)
                    .child(
                        h_flex()
                            .mb_3()
                            .items_baseline()
                            .gap_2()
                            .child(div().flex_none().text_size(px(25.)).text_color(ink).child(
                                RollingNumber::new(part("used"), figure).line_height(px(36.)),
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_body()
                                    .text_color(quiet)
                                    .child(caption),
                            )
                            .child(badge),
                    )
                    .child(field)
                    // The meter spells out the zone under it; the cells leave
                    // the room left to the footer.
                    .when(meter, |this| {
                        this.child(
                            h_flex()
                                .mt_3()
                                .gap_1p5()
                                .text_caption()
                                .text_color(if warn { warning } else { quiet })
                                .when(warn, |this| {
                                    this.child(
                                        Icon::new(CatalogIcon::WarningFilled)
                                            .size(px(14.))
                                            .flex_none(),
                                    )
                                })
                                .child(div().min_w_0().child(zone)),
                        )
                    }),
            )
            .child({
                // One column, or two once the card is wide enough.
                let columns = legend_columns(legend_width);
                let measure = state.clone();
                div()
                    .relative()
                    .grid()
                    .grid_cols(columns)
                    .gap_x_4()
                    .px_3()
                    .pb_3()
                    .children(rows)
                    .child(
                        canvas(
                            move |bounds, _, cx| {
                                let width = f32::from(bounds.size.width);
                                measure.update(cx, |state, cx| {
                                    if (state.legend_width - width).abs() > 0.5 {
                                        state.legend_width = width;
                                        cx.notify();
                                    }
                                })
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
            })
            .child(
                h_flex()
                    .gap_2()
                    .pl_4()
                    .pr_2()
                    .py_2()
                    .min_h(px(44.))
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .child(
                        div()
                            .flex_1()
                            .text_body()
                            .text_color(if warn { warning } else { quiet })
                            .child(left),
                    )
                    .children(action),
            )
            .refine_style(&self.style)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_counts_shorten() {
        assert_eq!(tokens_words(950), "950");
        assert_eq!(tokens_words(4200), "4.2k");
        assert_eq!(tokens_words(23_500), "23.5k");
        assert_eq!(tokens_words(200_000), "200k");
        assert_eq!(tokens_words(1_250_000), "1.3M");
    }

    #[test]
    fn every_part_with_tokens_gets_a_cell() {
        // 100 tokens a cell: 40 rounds to nothing but still gets one.
        assert_eq!(cell_counts(&[40, 1000, 0], 10_000, 100), [1, 10, 0]);
    }

    #[test]
    fn warning_starts_at_the_share_and_names_the_room_left() {
        assert_eq!(limit_warning(70_000, 100_000, 0.8, None), None);
        let (title, words) = limit_warning(84_000, 100_000, 0.8, Some(30_000)).unwrap();
        assert_eq!(title, "Context is nearly full");
        assert_eq!(
            words,
            "84% used, 16.0k tokens left. Older turns will be dropped soon. Compacting frees about 30.0k."
        );
        let (title, words) = limit_warning(97_000, 100_000, 0.8, Some(0)).unwrap();
        assert_eq!(title, "Context is full");
        assert!(!words.contains("Compacting"));
    }

    #[test]
    fn meter_speaks_the_total_then_each_part() {
        let labels: Vec<SharedString> = vec!["Tools".into(), "Files".into(), "Notes".into()];
        assert_eq!(
            meter_words(&labels, &[9_800, 0, 2_700], 128_000),
            "12.5k of 128k tokens used, 10%, Tools 9.8k, Notes 2.7k"
        );
    }

    #[test]
    fn empty_cells_past_the_warning_share_are_tinted() {
        assert!(!in_warning_zone(79, 100, 0.8));
        assert!(in_warning_zone(80, 100, 0.8));
        assert!(in_warning_zone(16, 20, 0.8));
        assert!(!in_warning_zone(15, 20, 0.8));
    }

    #[test]
    fn the_line_under_the_field_explains_the_tint_or_the_room_left() {
        assert_eq!(
            zone_words(41_900, 200_000, 0.8, None),
            "Tinted cells mark the last 20%"
        );
        assert_eq!(
            zone_words(170_000, 200_000, 0.8, Some(70_000)),
            "In the warning zone, 30.0k tokens left. Compacting frees about 70.0k"
        );
        assert_eq!(
            zone_words(210_000, 200_000, 0.8, None),
            "In the warning zone, 0 tokens left"
        );
    }

    #[test]
    fn the_legend_takes_two_columns_on_a_wide_card() {
        assert_eq!(legend_columns(0.), 1);
        assert_eq!(legend_columns(CARD_MAX_WIDTH), 1);
        assert_eq!(legend_columns(CARD_MAX_WIDTH + 1.), 2);
        assert_eq!(legend_columns(560.), 2);
    }

    #[test]
    fn cell_fades_mix_in_rgb_and_end_on_the_target() {
        let red = Hsla::from(Rgba {
            r: 1.,
            g: 0.,
            b: 0.,
            a: 1.,
        });
        let blue = Hsla::from(Rgba {
            r: 0.,
            g: 0.,
            b: 1.,
            a: 1.,
        });
        let half = Rgba::from(mix_rgb(red, blue, 0.5));
        assert!((half.r - 0.5).abs() < 0.01 && (half.b - 0.5).abs() < 0.01);
        assert!(half.g.abs() < 0.01, "no green on the way from red to blue");
        assert_eq!(Rgba::from(mix_rgb(red, blue, 1.)), Rgba::from(blue));
        let fade = CellFade {
            from: red,
            to: blue,
            step: 2.,
            start: 1.5,
            clock: 1.5,
        };
        assert_eq!(fade.progress(1.5), 0.);
        assert_eq!(fade.progress(1.75), 0.5);
        assert_eq!(fade.progress(2.), 1.);
    }

    #[test]
    fn the_parts_never_take_more_than_the_field() {
        assert_eq!(cell_counts(&[9000, 9000], 10_000, 10), [9, 1]);
    }
}
