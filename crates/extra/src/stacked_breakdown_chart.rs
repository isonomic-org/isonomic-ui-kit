// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stacked breakdown chart: one set of records, split the way the reader asks.
//!
//! The owner hands over flat records, the dimensions they can be grouped by
//! and the measures that can be added up. The reader picks what to measure,
//! which dimension runs along the bars and which one stacks them. A table
//! under the bars repeats every number, so nothing depends on colour or on
//! pointing.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{self, Toggle};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::Button,
    h_flex, look,
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use isonomic_ui::component::{PressTintExt as _, ThemeStyled as _, press_fills};
use isonomic_ui::{
    App, Div, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Pixels, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, TextRun, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{lifted_shadow, resting_shadow};

/// How tall the bars' area is.
const PLOT_HEIGHT: f32 = 180.;
/// The width of a number column in the table.
const NUMBER_COLUMN: f32 = 64.;

const COLUMN_GAP: f32 = 8.;

// Keep the label and the figures on separate lines when the icon and
// name would otherwise be squeezed out. Both lines share one hit target.
fn table_line<T: Styled>(line: T, height: f32) -> T {
    line.flex()
        .flex_row()
        .items_center()
        .justify_end()
        .flex_wrap()
        .gap_x(px(COLUMN_GAP))
        .gap_y_1()
        .px_4()
        .py_1()
        .min_h(px(height))
}

fn table_label() -> Div {
    h_flex().flex_1().flex_basis(px(112.)).min_w_0().gap_2()
}

fn number_column(segments: usize) -> f32 {
    if segments >= 5 { 52. } else { NUMBER_COLUMN }
}

fn table_figures(widths: &[Pixels]) -> Div {
    // Headings and figures share widths so they wrap in the same places.
    let gaps = px(widths.len().saturating_sub(1) as f32 * COLUMN_GAP);
    let width = widths.iter().fold(gaps, |sum, width| sum + *width);
    h_flex()
        .w(width)
        .max_w_full()
        .min_w_0()
        .flex_wrap()
        .justify_end()
        .gap_x(px(COLUMN_GAP))
        .gap_y_1()
}

/// One thing that is counted: a task, a ticket, an order.
#[derive(Debug, Clone, Default)]
pub struct BreakdownRecord {
    fields: Vec<(SharedString, SharedString)>,
    numbers: Vec<(SharedString, f64)>,
}

impl BreakdownRecord {
    /// Create a record with no fields.
    pub fn new() -> Self {
        Self::default()
    }

    /// Say which value of a dimension the record has, by the dimension's key.
    pub fn field(mut self, key: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        self.fields.push((key.into(), value.into()));
        self
    }

    /// Give the record a number a measure can add up, such as hours.
    pub fn number(mut self, key: impl Into<SharedString>, value: f64) -> Self {
        self.numbers.push((key.into(), value));
        self
    }
}

/// A way to group the records, with its values in the order to show them.
#[derive(Debug, Clone)]
pub struct BreakdownDimension {
    key: SharedString,
    label: SharedString,
    values: Vec<(SharedString, Option<Hsla>)>,
    icons: Vec<Option<CatalogIcon>>,
}

impl BreakdownDimension {
    /// Create a dimension. Records point at it with `key`.
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            values: Vec::new(),
            icons: Vec::new(),
        }
    }

    /// Add a value. Values without a colour take the theme's chart colours.
    pub fn value(mut self, name: impl Into<SharedString>) -> Self {
        self.values.push((name.into(), None));
        self
    }

    /// Give the value added last an icon. Along the bars the icon stands
    /// under its bar in place of the name, and the table leads its row with
    /// it.
    pub fn icon(mut self, icon: impl Into<CatalogIcon>) -> Self {
        if let Some(last) = self.values.len().checked_sub(1) {
            self.icons.resize(last + 1, None);
            self.icons[last] = Some(icon.into());
        }
        self
    }

    fn icon_of(&self, ix: usize) -> Option<CatalogIcon> {
        self.icons.get(ix).copied().flatten()
    }

    /// Add a value with its own colour.
    pub fn colored_value(mut self, name: impl Into<SharedString>, color: impl Into<Hsla>) -> Self {
        self.values.push((name.into(), Some(color.into())));
        self
    }

    /// Where the record's value sits among this dimension's values.
    fn position_of(&self, record: &BreakdownRecord) -> Option<usize> {
        let (_, value) = record.fields.iter().find(|(key, _)| *key == self.key)?;
        self.values.iter().position(|(name, _)| name == value)
    }
}

/// Something to add up per group.
#[derive(Debug, Clone)]
pub struct BreakdownMeasure {
    label: SharedString,
    unit: SharedString,
    field: Option<SharedString>,
}

impl BreakdownMeasure {
    /// Count the records.
    pub fn count(label: impl Into<SharedString>, unit: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            unit: unit.into(),
            field: None,
        }
    }

    /// Add up one of the records' numbers.
    pub fn sum(
        label: impl Into<SharedString>,
        unit: impl Into<SharedString>,
        field: impl Into<SharedString>,
    ) -> Self {
        Self {
            label: label.into(),
            unit: unit.into(),
            field: Some(field.into()),
        }
    }
}

/// Stacked bars with pickers for what they show, and a table of the numbers.
#[derive(IntoElement)]
pub struct StackedBreakdownChart {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    records: Vec<BreakdownRecord>,
    dimensions: Vec<BreakdownDimension>,
    measures: Vec<BreakdownMeasure>,
    default_measure: usize,
    default_slice: usize,
    default_segment: Option<usize>,
}

impl StackedBreakdownChart {
    /// Create a chart with a heading. It starts with the first measure, the
    /// first dimension along the bars and the second one stacking them.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            records: Vec::new(),
            dimensions: Vec::new(),
            measures: Vec::new(),
            default_measure: 0,
            default_slice: 0,
            default_segment: Some(1),
        }
    }

    /// Set the records.
    pub fn records(mut self, records: impl IntoIterator<Item = BreakdownRecord>) -> Self {
        self.records = records.into_iter().collect();
        self
    }

    /// Add a dimension the records can be grouped by.
    pub fn dimension(mut self, dimension: BreakdownDimension) -> Self {
        self.dimensions.push(dimension);
        self
    }

    /// Add a measure. Without any, the records are counted.
    pub fn measure(mut self, measure: BreakdownMeasure) -> Self {
        self.measures.push(measure);
        self
    }

    /// Start with this measure, by position.
    pub fn default_measure(mut self, measure: usize) -> Self {
        self.default_measure = measure;
        self
    }

    /// Start with this dimension along the bars, by position.
    pub fn default_slice(mut self, dimension: usize) -> Self {
        self.default_slice = dimension;
        self
    }

    /// Start with this dimension stacking the bars, by position, or with
    /// plain bars.
    pub fn default_segment(mut self, dimension: Option<usize>) -> Self {
        self.default_segment = dimension;
        self
    }
}

impl Styled for StackedBreakdownChart {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The measure per slice value and segment value. Without a segment
/// dimension every slice has one column. A record that names a value its
/// dimension does not list is left out.
fn tally(
    records: &[BreakdownRecord],
    slice: &BreakdownDimension,
    segment: Option<&BreakdownDimension>,
    measure: &BreakdownMeasure,
) -> Vec<Vec<f64>> {
    let columns = segment.map_or(1, |segment| segment.values.len());
    let mut table = vec![vec![0.; columns]; slice.values.len()];
    for record in records {
        let Some(row) = slice.position_of(record) else {
            continue;
        };
        let column = match segment {
            Some(segment) => match segment.position_of(record) {
                Some(column) => column,
                None => continue,
            },
            None => 0,
        };
        table[row][column] += match &measure.field {
            Some(field) => record
                .numbers
                .iter()
                .find(|(key, _)| key == field)
                .map_or(0., |(_, value)| *value),
            None => 1.,
        };
    }
    table
}

/// The top of the axis: a round number at or above `peak` that splits into
/// four neat steps.
fn axis_top(peak: f64) -> f64 {
    if peak <= 0. {
        return 4.;
    }
    let magnitude = 10f64.powf(peak.log10().floor());
    [1., 2., 4., 6., 8., 10.]
        .into_iter()
        .map(|step| step * magnitude)
        .find(|top| *top >= peak)
        .unwrap_or(10. * magnitude)
}

/// An amount with grouped thousands and at most one decimal.
fn amount_words(value: f64) -> String {
    let tenths = (value.abs() * 10.).round() as u64;
    let digits = (tenths / 10).to_string();
    let mut words = String::new();
    if value < 0. && tenths > 0 {
        words.push('-');
    }
    for (n, digit) in digits.chars().enumerate() {
        if n > 0 && (digits.len() - n).is_multiple_of(3) {
            words.push(',');
        }
        words.push(digit);
    }
    if !tenths.is_multiple_of(10) {
        words.push('.');
        words.push_str(&(tenths % 10).to_string());
    }
    words
}

/// An axis label in a few characters: "800", "2.5k", "40k", "1.2M".
fn axis_words(value: f64) -> String {
    if value >= 1e15 {
        return format!("{value:.1e}");
    }
    let (scaled, suffix) = if value >= 1e12 {
        (value / 1e12, "T")
    } else if value >= 1e9 {
        (value / 1e9, "B")
    } else if value >= 1e6 {
        (value / 1e6, "M")
    } else if value >= 1e3 {
        (value / 1e3, "k")
    } else {
        (value, "")
    };
    let rounded = (scaled * 10.).round() / 10.;
    if rounded.fract() == 0. {
        format!("{rounded:.0}{suffix}")
    } else {
        format!("{rounded:.1}{suffix}")
    }
}

/// The columns from biggest to smallest, leaving out empty and hidden ones.
fn ranked_columns(row: &[f64], hidden: &[usize]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..row.len())
        .filter(|column| row[*column] > 0. && !hidden.contains(column))
        .collect();
    order.sort_by(|a, b| row[*b].total_cmp(&row[*a]));
    order
}

/// Segment ids are the bar's position times this, plus the column.
const SEGMENT_IDS: usize = 1000;

struct ChartState {
    measure: usize,
    slice: usize,
    segment: Option<usize>,
    /// Segment values switched off in the legend.
    hidden: Vec<usize>,
    /// The bar the pointer is on.
    hovered: Option<usize>,
    /// The segment of that bar the pointer is on, by its column.
    hovered_segment: Option<usize>,
    /// The bar whose readout Escape put away while it kept focus.
    hushed: Option<usize>,
    /// The bar a click pinned, and the segment of it by its column, whose
    /// readout stays up once the pointer leaves.
    pinned: Option<(usize, Option<usize>)>,
}

impl ChartState {
    /// Pin `bar` (and one of its segments), or unpin it when it already is.
    fn toggle_pin(&mut self, bar: usize, column: Option<usize>) {
        self.pinned = if self.pinned == Some((bar, column)) {
            None
        } else {
            Some((bar, column))
        };
        self.hushed = None;
    }
}

type Pick = Rc<dyn Fn(usize, &mut App)>;

impl RenderOnce for StackedBreakdownChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_xs = corner::xs(cx);
        let corner_sm = corner::sm(cx);
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let surface = theme.popover;
        let line = theme.border;
        let chip = theme.muted;
        let accent = theme.info;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let palette = [
            theme.chart_1,
            theme.chart_2,
            theme.chart_3,
            theme.chart_4,
            theme.chart_5,
        ];

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ChartState {
            measure: self.default_measure,
            slice: self.default_slice,
            segment: self.default_segment,
            hidden: Vec::new(),
            hovered: None,
            hovered_segment: None,
            hushed: None,
            pinned: None,
        });
        let (measure_ix, slice_ix, segment_ix, hidden, hovered, hovered_segment, hushed, pinned) = {
            let state = state.read(cx);
            (
                state.measure,
                state.slice,
                state.segment,
                state.hidden.clone(),
                state.hovered,
                state.hovered_segment,
                state.hushed,
                state.pinned,
            )
        };

        let counted = [BreakdownMeasure::count("Count", "records")];
        let measures: &[BreakdownMeasure] = if self.measures.is_empty() {
            &counted
        } else {
            &self.measures
        };
        let measure_ix = measure_ix.min(measures.len() - 1);
        let measure = &measures[measure_ix];
        let card = v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(560.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .line_height(relative(1.45))
            .shadow(resting_shadow(cx));
        if self.dimensions.is_empty() {
            return card
                .p_4()
                .gap_1()
                .child(div().font_medium().child(self.title))
                .child(
                    div()
                        .text_color(quiet)
                        .child("Nothing to group the records by"),
                )
                .refine_style(&self.style);
        }
        let slice_ix = slice_ix.min(self.dimensions.len() - 1);
        let slice = &self.dimensions[slice_ix];
        // A dimension cannot both run along the bars and stack them.
        let segment_ix = segment_ix.filter(|ix| *ix != slice_ix && *ix < self.dimensions.len());
        let segment = segment_ix.map(|ix| &self.dimensions[ix]);
        let hidden: Vec<usize> = if segment.is_some() {
            hidden
        } else {
            Vec::new()
        };

        let table = tally(&self.records, slice, segment, measure);
        let visible = |row: &[f64]| -> f64 {
            row.iter()
                .enumerate()
                .filter(|(column, _)| !hidden.contains(column))
                .map(|(_, value)| *value)
                .sum()
        };
        let totals: Vec<f64> = table.iter().map(|row| visible(row)).collect();
        let grand: f64 = totals.iter().sum();
        let top = axis_top(totals.iter().copied().fold(0., f64::max));
        // Each bar is a tab stop; the one with keyboard focus shows its
        // readout as a hovered one does, until Escape puts it away.
        let bar_focus: Vec<FocusHandle> = (0..table.len())
            .map(|ix| {
                window
                    .use_keyed_state(
                        ElementId::NamedChild(
                            std::sync::Arc::new(self.id.clone()),
                            format!("bar-focus-{ix}").into(),
                        ),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let focused_bar = bar_focus
            .iter()
            .position(|handle| handle.is_focused(window));
        let keyed_bar = focused_bar.filter(|_| window.last_input_was_keyboard());
        let pinned = pinned.filter(|(bar, _)| *bar < table.len());
        // The pointer and the keyboard win over a pinned bar; with neither,
        // the pinned bar keeps its readout up.
        let pointing = hovered.is_some();
        let hovered = hovered
            .or(keyed_bar)
            .filter(|ix| *ix < table.len() && hushed != Some(*ix))
            .or(pinned.map(|(bar, _)| bar));
        // The card takes focus from a click that lands on no bar, so Escape
        // reaches it after the pointer has been on a bar or a row.
        let card_focus = window
            .use_keyed_state(
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "card-focus".into()),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone();
        // Escape puts the readout away and drops the hover, leaving focus where
        // it is; with nothing to clear it lets go of the focused control.
        let escape = {
            let state = state.clone();
            let bar_focus = bar_focus.clone();
            let card_focus = card_focus.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.key != "escape" || event.keystroke.modifiers.modified() {
                    return;
                }
                let focused = bar_focus
                    .iter()
                    .position(|handle| handle.is_focused(window));
                if focused.is_none() && !card_focus.contains_focused(window, cx) {
                    return;
                }
                let changed = state.update(cx, |state, cx| {
                    // A pinned readout is put away first. The focused bar
                    // would show the same readout again, so it is hushed too.
                    if let Some((bar, _)) = state.pinned.take() {
                        if focused == Some(bar) {
                            state.hushed = Some(bar);
                        }
                        state.hovered = None;
                        state.hovered_segment = None;
                        cx.notify();
                        return true;
                    }
                    let shown = state
                        .hovered
                        .or(focused.filter(|_| window.last_input_was_keyboard()))
                        .filter(|ix| state.hushed != Some(*ix));
                    if shown.is_none() && state.hovered.is_none() {
                        return false;
                    }
                    state.hushed = shown.or(state.hovered);
                    state.hovered = None;
                    state.hovered_segment = None;
                    cx.notify();
                    true
                });
                if changed {
                    cx.stop_propagation();
                } else if card_focus.contains_focused(window, cx) {
                    // Nothing left to put away: let go of the focused
                    // control, as Escape does elsewhere in a card.
                    window.blur(cx);
                    cx.stop_propagation();
                }
            }
        };
        let colors: Vec<Hsla> = match segment {
            Some(segment) => segment
                .values
                .iter()
                .enumerate()
                .map(|(ix, (_, color))| color.unwrap_or(palette[ix % palette.len()]))
                .collect(),
            None => vec![accent],
        };

        let set = |change: fn(&mut ChartState, usize)| -> Pick {
            let state = state.clone();
            Rc::new(move |ix, cx| {
                state.update(cx, |state, cx| {
                    change(state, ix);
                    state.hovered = None;
                    state.hovered_segment = None;
                    state.pinned = None;
                    cx.notify();
                })
            })
        };
        let picker = |name: &'static str,
                      label: &'static str,
                      options: Vec<SharedString>,
                      current: usize,
                      pick: Pick| {
            let shown = options.get(current).cloned().unwrap_or_default();
            v_flex()
                .flex_1()
                .flex_basis(px(104.))
                .min_w_0()
                .max_w_full()
                .gap_1()
                .child(div().text_caption().text_color(quiet).child(label))
                .child(
                    Button::new((self.id.clone(), name))
                        .outline()
                        .child(
                            h_flex()
                                .w_full()
                                .gap_2()
                                .child(div().flex_1().min_w_0().truncate().child(shown))
                                .child(Icon::new(IconName::ChevronDown).xsmall().text_color(quiet)),
                        )
                        .dropdown_menu(move |mut menu, _, _| {
                            for (ix, option) in options.iter().enumerate() {
                                let pick = pick.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(option.clone())
                                        .checked(ix == current)
                                        .on_click(move |_, _, cx| pick(ix, cx)),
                                );
                            }
                            menu
                        }),
                )
        };
        let dimension_names: Vec<SharedString> = self
            .dimensions
            .iter()
            .map(|dimension| dimension.label.clone())
            .collect();
        // The last choice of the stacking picker is plain bars.
        let mut stack_names = dimension_names.clone();
        stack_names.push("Nothing".into());
        let plain = self.dimensions.len();
        let pickers = h_flex()
            .flex_wrap()
            .gap_2()
            .child(picker(
                "measure",
                "Measure",
                measures
                    .iter()
                    .map(|measure| measure.label.clone())
                    .collect(),
                measure_ix,
                set(|state, ix| state.measure = ix),
            ))
            .child(picker(
                "slice",
                "Along the bars",
                dimension_names,
                slice_ix,
                set(|state, ix| {
                    // Picking the stacking dimension swaps the two.
                    if state.segment == Some(ix) {
                        state.segment = Some(state.slice);
                    }
                    state.slice = ix;
                    state.hidden.clear();
                }),
            ))
            .child(picker(
                "segment",
                "Stacked by",
                stack_names,
                segment_ix.unwrap_or(plain),
                Rc::new({
                    let state = state.clone();
                    move |ix, cx| {
                        state.update(cx, |state, cx| {
                            if ix != state.slice {
                                state.segment = (ix < plain).then_some(ix);
                                state.hidden.clear();
                                state.hovered = None;
                                state.hovered_segment = None;
                                state.pinned = None;
                                cx.notify();
                            }
                        })
                    }
                }),
            ));

        let hover = |ix: usize| {
            let state = state.clone();
            move |hovered: &bool, _: &mut Window, cx: &mut App| {
                let next = hovered.then_some(ix);
                state.update(cx, |state, cx| {
                    if *hovered || state.hovered == Some(ix) {
                        state.hovered = next;
                        if *hovered {
                            state.hushed = None;
                        } else {
                            state.hovered_segment = None;
                        }
                        cx.notify();
                    }
                })
            }
        };
        // A segment under the pointer shows its own value in the readout.
        let hover_segment = |ix: usize, column: usize| {
            let state = state.clone();
            move |hovered: &bool, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    if *hovered {
                        state.hovered = Some(ix);
                        state.hovered_segment = Some(column);
                        state.hushed = None;
                        cx.notify();
                    } else if state.hovered == Some(ix) && state.hovered_segment == Some(column) {
                        state.hovered_segment = None;
                        cx.notify();
                    }
                })
            }
        };
        let segment_of = |ix: usize| {
            if pointing {
                hovered_segment.filter(|_| hovered == Some(ix))
            } else {
                pinned.and_then(|(bar, column)| column.filter(|_| bar == ix))
            }
        };
        // A click on a segment or a table row pins its readout; another
        // click on it lets it go.
        let pin = |ix: usize, column: Option<usize>| {
            let state = state.clone();
            move |cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.toggle_pin(ix, column);
                    cx.notify();
                })
            }
        };
        let swatch = |color: Hsla| div().flex_none().size_2().rounded(corner_xs).bg(color);

        let bars =
            h_flex()
                .absolute()
                .size_full()
                .items_end()
                .children(table.iter().enumerate().map(|(ix, row)| {
                    let dimmed = hovered.is_some_and(|hovered| hovered != ix);
                    let words = format!(
                        "{}, {} {}",
                        slice.values[ix].0,
                        amount_words(totals[ix]),
                        measure.unit
                    );
                    let keys = {
                        let state = state.clone();
                        let bar_focus = bar_focus.clone();
                        move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                            if event.keystroke.modifiers.modified()
                                || !bar_focus[ix].is_focused(window)
                            {
                                return;
                            }
                            // Enter and Space pin the bar's readout, as a click does.
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                state.update(cx, |state, cx| {
                                    state.toggle_pin(ix, None);
                                    cx.notify();
                                });
                                cx.stop_propagation();
                                return;
                            }
                            let last = bar_focus.len().saturating_sub(1);
                            let to = match event.keystroke.key.as_str() {
                                "left" => ix.saturating_sub(1),
                                "right" => (ix + 1).min(last),
                                "home" => 0,
                                "end" => last,
                                // Escape bubbles to the card, which clears the chart.
                                _ => return,
                            };
                            state.update(cx, |state, cx| {
                                state.hushed = None;
                                cx.notify();
                            });
                            window.focus(&bar_focus[to], cx);
                            cx.stop_propagation();
                        }
                    };
                    div()
                        .id(("bar", ix))
                        .track_focus(&bar_focus[ix])
                        .role(Role::Group)
                        .aria_label(words)
                        .on_key_down(keys)
                        .rounded(corner_sm)
                        .when(focused_bar == Some(ix), |this| {
                            this.focus_ring_style(window, cx)
                        })
                        .flex()
                        .flex_1()
                        .h_full()
                        .items_end()
                        .justify_center()
                        .when(hovered == Some(ix), |this| this.bg(chip.opacity(0.6)))
                        .on_hover(hover(ix))
                        .child(
                            // The first segment value sits at the bottom. Each
                            // segment is a hover target of its own.
                            v_flex()
                                .flex_col_reverse()
                                .w(px(14.))
                                .rounded(corner_xs)
                                .overflow_hidden()
                                .children(row.iter().enumerate().filter_map(|(column, value)| {
                                    if hidden.contains(&column) || *value <= 0. {
                                        return None;
                                    }
                                    let height = (value / top) as f32 * PLOT_HEIGHT;
                                    let pointed = segment_of(ix);
                                    let faded =
                                        dimmed || pointed.is_some_and(|pointed| pointed != column);
                                    let name = match segment {
                                        Some(segment) => format!(
                                            "{}, {}: {} {}",
                                            slice.values[ix].0,
                                            segment.values[column].0,
                                            amount_words(*value),
                                            measure.unit
                                        ),
                                        None => format!(
                                            "{}: {} {}",
                                            slice.values[ix].0,
                                            amount_words(*value),
                                            measure.unit
                                        ),
                                    };
                                    let color = colors[column];
                                    // Under the pointer the segment deepens
                                    // towards the ink, and more while held.
                                    let lit = look::mix(color, ink, 0.2);
                                    let held = look::mix(color, ink, 0.4);
                                    let on_pin = pin(ix, Some(column));
                                    Some(
                                        base::Button::new(("segment", ix * SEGMENT_IDS + column))
                                            .role(Role::Button)
                                            .accessibility_label(name)
                                            .selected(pinned == Some((ix, Some(column))))
                                            // The bar is the Tab stop; its
                                            // segments answer the pointer and
                                            // leave the bar holding focus, so
                                            // its keys keep working.
                                            .tab_stop(false)
                                            .focusable(false)
                                            .w_full()
                                            .h(px(height))
                                            .bg(color.opacity(if faded { 0.35 } else { 1. }))
                                            .cursor_pointer()
                                            .hover(move |style| style.bg(lit))
                                            .active(move |style| style.bg(held))
                                            .on_hover(hover_segment(ix, column))
                                            .on_click(move |_, _, cx| on_pin(cx)),
                                    )
                                })),
                        )
                }));
        let readout = hovered.map(|ix| {
            let row = &table[ix];
            // The panel sits beside the bar, on the side with more room.
            let before = ix * 2 >= table.len();
            let bars = table.len() as f32;
            v_flex()
                .absolute()
                .top_0()
                .map(|this| {
                    if before {
                        this.right(relative((table.len() - ix) as f32 / bars))
                    } else {
                        this.left(relative((ix + 1) as f32 / bars))
                    }
                })
                .min_w(px(148.))
                .gap_1()
                .p_2()
                .rounded(radius)
                .bg(surface)
                .shadow(lifted_shadow(cx))
                .text_caption()
                .child(
                    h_flex()
                        .gap_3()
                        .font_medium()
                        .child(div().flex_1().child(slice.values[ix].0.clone()))
                        .child(amount_words(totals[ix])),
                )
                .when_some(segment, |this, segment| {
                    let pointed = segment_of(ix);
                    this.children(ranked_columns(row, &hidden).into_iter().map(|column| {
                        h_flex()
                            .gap_2()
                            .mx(px(-4.))
                            .px_1()
                            .rounded(corner_sm)
                            .when(pointed == Some(column), |this| this.bg(chip))
                            .child(swatch(colors[column]))
                            .child(
                                div()
                                    .flex_1()
                                    .text_color(quiet)
                                    .child(segment.values[column].0.clone()),
                            )
                            .child(div().font_medium().child(amount_words(row[column])))
                    }))
                })
        });
        // Keep the magnitude readable when grouped digits would crowd the header.
        let headline_total = if grand.abs() >= 1e6 {
            if grand < 0. {
                format!("-{}", axis_words(-grand))
            } else {
                axis_words(grand)
            }
        } else {
            amount_words(grand)
        };
        let axis_width = if top >= 1e15 { px(52.) } else { px(36.) };
        let plot = h_flex()
            .gap_2()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h(px(PLOT_HEIGHT))
                    .children((0..=4).map(|step| {
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px((PLOT_HEIGHT - 1.) * (1. - step as f32 / 4.)))
                            .h(px(1.))
                            .bg(line)
                    }))
                    .child(bars)
                    .children(readout),
            )
            .child(
                v_flex()
                    .flex_none()
                    .flex_col_reverse()
                    .w(axis_width)
                    .h(px(PLOT_HEIGHT))
                    .justify_between()
                    .text_caption()
                    .text_color(quiet)
                    .children((0..=4).map(|step| {
                        div()
                            .line_height(relative(1.))
                            .whitespace_nowrap()
                            .truncate()
                            .child(axis_words(top * f64::from(step) / 4.))
                    })),
            );
        let names = h_flex()
            .pr(axis_width + px(8.))
            .children(slice.values.iter().enumerate().map(|(ix, (name, _))| {
                div()
                    .flex_1()
                    .min_w_0()
                    .px_0p5()
                    .truncate()
                    .text_center()
                    .text_caption()
                    .when(hovered != Some(ix), |this| this.text_color(quiet))
                    .map(|this| match slice.icon_of(ix) {
                        Some(icon) => this.flex().justify_center().child(
                            Icon::new(icon)
                                .size(px(14.))
                                .when(hovered != Some(ix), |icon| icon.text_color(quiet)),
                        ),
                        None => this.child(name.clone()),
                    })
            }));

        let segments = segment.map_or(0, |dimension| dimension.values.len());
        let mut card = card.refine_style(&self.style);
        let mut value_style = window.text_style();
        value_style.refine(card.text_style());
        let value_size = value_style.font_size.to_pixels(window.rem_size());
        let font = value_style.font();
        let total_font = isonomic_ui::Font {
            weight: isonomic_ui::FontWeight::MEDIUM,
            ..font.clone()
        };
        let text_width = |text: &str, font: &isonomic_ui::Font, size: Pixels| {
            text.lines()
                .map(|line| {
                    let run = TextRun {
                        len: line.len(),
                        font: font.clone(),
                        color: quiet,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    window
                        .text_system()
                        .shape_line(line.to_owned().into(), size, &[run], None)
                        .width
                        .ceil()
                })
                .fold(px(0.), |width, line| width.max(line))
        };
        let heading_width = |caption: &str, extra: Pixels| {
            (text_width(caption, &font, px(12.)) + extra).max(px(number_column(segments)))
        };
        let measure_heading = measure.label.clone();
        let mut widths: Vec<_> = std::iter::once(heading_width(&measure_heading, px(0.)))
            .chain(
                segment
                    .into_iter()
                    .flat_map(|dimension| &dimension.values)
                    .map(|(name, _)| heading_width(name, px(12.))),
            )
            .collect();
        let figures: Vec<Vec<String>> = table
            .iter()
            .zip(&totals)
            .map(|(row, total)| {
                std::iter::once(amount_words(*total))
                    .chain(row.iter().take(segments).map(|value| amount_words(*value)))
                    .collect()
            })
            .collect();
        for row in &figures {
            for (column, words) in row.iter().enumerate() {
                let font = if column == 0 { &total_font } else { &font };
                widths[column] = widths[column].max(text_width(words, font, value_size));
            }
        }
        let number = |column: usize, words: String| {
            div()
                .flex_none()
                .w(widths[column])
                .max_w_full()
                .text_right()
                .truncate()
                .child(words)
        };
        let heading = table_line(div(), 32.)
            .border_t_1()
            .border_color(line)
            .text_caption()
            .text_color(quiet)
            .child(table_label().child(div().min_w_0().child(slice.label.to_uppercase())))
            .child(
                table_figures(&widths)
                    .child(
                        div()
                            .flex_none()
                            .w(widths[0])
                            .max_w_full()
                            .text_right()
                            .child(measure_heading),
                    )
                    .when_some(segment, |this, segment| {
                        this.children(segment.values.iter().enumerate().map(
                            |(column, (name, _))| {
                                h_flex()
                                    .flex_none()
                                    .w(widths[column + 1])
                                    .max_w_full()
                                    .justify_end()
                                    .gap_1()
                                    .when(hidden.contains(&column), |this| this.opacity(0.4))
                                    .child(swatch(colors[column]))
                                    .child(div().min_w_0().text_right().child(name.clone()))
                            },
                        ))
                    }),
            );
        let (_, row_held) = press_fills(chip, cx);
        let rows = figures.into_iter().enumerate().map(|(ix, row)| {
            let on_pin = pin(ix, None);
            let bar = bar_focus[ix].clone();
            let row_id = ElementId::NamedChild(
                std::sync::Arc::new(self.id.clone()),
                format!("row-{ix}").into(),
            );
            table_line(Toggle::new(row_id), 34.)
                .pressed(pinned == Some((ix, None)))
                .accessibility_label(format!(
                    "Pin {}, {} {}",
                    slice.values[ix].0,
                    amount_words(totals[ix]),
                    measure.unit
                ))
                // The bars above are the Tab stops for the same values; a click
                // on a row hands focus to its bar, whose keys go on from there.
                .tab_stop(false)
                .focusable(false)
                .on_change(move |_, _, window, cx| {
                    on_pin(cx);
                    window.focus(&bar, cx);
                })
                .border_t_1()
                .border_color(line)
                .cursor_pointer()
                .when(hovered == Some(ix), |this| this.bg(chip))
                .hover(move |style| style.bg(chip))
                .active(move |style| style.bg(row_held))
                .on_hover(hover(ix))
                .child(
                    table_label()
                        .when_some(slice.icon_of(ix), |this, icon| {
                            this.child(Icon::new(icon).size(px(14.)).text_color(quiet))
                        })
                        .child(div().min_w_0().truncate().child(slice.values[ix].0.clone())),
                )
                .child(
                    table_figures(&widths).children(row.into_iter().enumerate().map(
                        |(column, words)| {
                            let cell = number(column, words);
                            if column == 0 {
                                cell.font_medium()
                            } else {
                                cell.text_color(quiet)
                                    .when(hidden.contains(&(column - 1)), |this| this.opacity(0.4))
                            }
                        },
                    )),
                )
        });
        let rows: Vec<_> = rows.collect();

        // Each legend entry switches its segment value off and on.
        let legend = segment.map(|segment| {
            h_flex()
                .flex_wrap()
                .gap_1()
                .px_3()
                .py_2()
                .border_t_1()
                .border_color(line)
                .children(
                    segment
                        .values
                        .iter()
                        .enumerate()
                        .map(|(column, (name, _))| {
                            let state = state.clone();
                            let is_hidden = hidden.contains(&column);
                            let toggle_id = ElementId::NamedChild(
                                std::sync::Arc::new(self.id.clone()),
                                format!("legend-{column}").into(),
                            );
                            let focus = window
                                .use_keyed_state((toggle_id.clone(), "focus"), cx, |_, cx| {
                                    cx.focus_handle()
                                })
                                .read(cx)
                                .clone();
                            let is_focused = focus.is_focused(window);
                            Toggle::new(toggle_id)
                                .pressed(!is_hidden)
                                .accessibility_label(format!("Show {name}"))
                                .track_focus(&focus)
                                .h_flex()
                                .gap_1p5()
                                .h(px(26.))
                                .px_1p5()
                                .rounded(radius)
                                .cursor_pointer()
                                .press_tint(cx)
                                .when(is_focused, |this| this.focus_ring_style(window, cx))
                                .when(is_hidden, |this| this.opacity(0.45).line_through())
                                .on_change(move |_, _, _, cx| {
                                    state.update(cx, |state, cx| {
                                        match state.hidden.iter().position(|other| *other == column)
                                        {
                                            Some(at) => {
                                                state.hidden.remove(at);
                                            }
                                            None => {
                                                state.hidden.push(column);
                                                // A hidden segment cannot stay pinned.
                                                if matches!(state.pinned, Some((_, Some(pinned))) if pinned == column) {
                                                    state.pinned = None;
                                                }
                                            }
                                        }
                                        cx.notify();
                                    })
                                })
                                .child(swatch(colors[column]))
                                .child(name.clone())
                        }),
                )
        });

        card.track_focus(&card_focus)
            .on_key_down(escape)
            .child(
                v_flex()
                    .gap_3()
                    .p_4()
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_x_3()
                            .gap_y_1()
                            .child(
                                div()
                                    .flex_auto()
                                    .min_w_0()
                                    .truncate()
                                    .text_title()
                                    .child(self.title),
                            )
                            .child(
                                h_flex()
                                    .flex_none()
                                    .max_w_full()
                                    .gap_1()
                                    .items_baseline()
                                    .child(
                                        div()
                                            .flex_none()
                                            .max_w_full()
                                            .truncate()
                                            .text_title()
                                            .child(headline_total),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(quiet)
                                            .child(measure.unit.clone()),
                                    ),
                            ),
                    )
                    .child(pickers)
                    .child(v_flex().gap_1p5().child(plot).child(names)),
            )
            .child(heading)
            .children(rows)
            .children(legend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invoice_table_wraps_the_figures_before_losing_the_label() {
        let wrap = Some(isonomic_ui::FlexWrap::Wrap);
        assert_eq!(table_line(div(), 32.).style().flex_wrap, wrap);
        assert_eq!(table_line(Toggle::new("row"), 34.).style().flex_wrap, wrap);
        assert_eq!(table_label().style().flex_basis, Some(px(112.).into()));
        let mut figures = table_figures(&[px(64.); 4]);
        assert_eq!(figures.style().size.width, Some(px(280.).into()));
        assert_eq!(figures.style().flex_wrap, wrap);
        assert_eq!(
            table_figures(&[px(60.); 6]).style().size.width,
            Some(px(400.).into())
        );
    }

    fn records() -> Vec<BreakdownRecord> {
        vec![
            BreakdownRecord::new()
                .field("state", "Open")
                .field("size", "Small")
                .number("hours", 2.),
            BreakdownRecord::new()
                .field("state", "Open")
                .field("size", "Large")
                .number("hours", 8.),
            BreakdownRecord::new()
                .field("state", "Closed")
                .field("size", "Small")
                .number("hours", 1.5),
            // Names a value the dimension does not list.
            BreakdownRecord::new()
                .field("state", "Lost")
                .field("size", "Small"),
        ]
    }

    fn state() -> BreakdownDimension {
        BreakdownDimension::new("state", "State")
            .value("Open")
            .value("Closed")
    }

    fn size() -> BreakdownDimension {
        BreakdownDimension::new("size", "Size")
            .value("Small")
            .value("Large")
    }

    #[test]
    fn records_are_counted_per_slice_and_segment() {
        let count = BreakdownMeasure::count("Count", "records");
        assert_eq!(
            tally(&records(), &state(), Some(&size()), &count),
            [[1., 1.], [1., 0.]]
        );
        assert_eq!(tally(&records(), &state(), None, &count), [[2.], [1.]]);
    }

    #[test]
    fn a_measure_adds_up_its_field() {
        let hours = BreakdownMeasure::sum("Hours", "h", "hours");
        assert_eq!(
            tally(&records(), &size(), Some(&state()), &hours),
            [[2., 1.5], [8., 0.]]
        );
    }

    #[test]
    fn the_axis_splits_into_four_neat_steps() {
        assert_eq!(axis_top(96.), 100.);
        assert_eq!(axis_top(36.), 40.);
        assert_eq!(axis_top(7.), 8.);
        assert_eq!(axis_top(4.5), 6.);
        assert_eq!(axis_top(0.), 4.);
    }

    #[test]
    fn amounts_group_thousands_and_keep_one_decimal() {
        assert_eq!(amount_words(212.), "212");
        assert_eq!(amount_words(12_400.), "12,400");
        assert_eq!(amount_words(1.5), "1.5");
    }

    #[test]
    fn axis_labels_stay_short() {
        assert_eq!(axis_words(80.), "80");
        assert_eq!(axis_words(2500.), "2.5k");
        assert_eq!(axis_words(40_000.), "40k");
        assert_eq!(axis_words(1_200_000.), "1.2M");
        assert_eq!(axis_words(2_500_000_000.), "2.5B");
        assert_eq!(axis_words(2_500_000_000_000.), "2.5T");
        assert_eq!(axis_words(2.5e17), "2.5e17");
    }

    #[test]
    fn the_readout_ranks_what_is_shown() {
        assert_eq!(ranked_columns(&[1., 9., 0., 12.], &[]), [3, 1, 0]);
        assert_eq!(ranked_columns(&[1., 9., 0., 12.], &[3]), [1, 0]);
    }
}
