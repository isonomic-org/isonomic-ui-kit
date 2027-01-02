// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool activity: which tools an agent used, day by day, as a field of dots.
//! Each dot lights up in its tool's colour, the stronger the busier, with
//! today's calls and the total on top.

use std::{rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{TestSupportExt as _, Transition, transition};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, StyledExt as _, TextRole as _, h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::common::{figure_beside, raised_icon_tile, shell, shell_header_with_tile};

type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A dot's side.
const DOT: f32 = 7.;
/// The square each dot sits in, and so the rows' pitch.
const CELL: f32 = 16.;
/// Faintest a used day reads, so a quiet day still shows.
const FLOOR: f32 = 0.22;

/// One tool, one row.
#[derive(Clone, Debug, PartialEq)]
pub struct ActivityTool {
    pub id: SharedString,
    pub name: SharedString,
    pub color: Option<Hsla>,
}

impl ActivityTool {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color: None,
        }
    }

    /// Keeps the tool's colour fixed whatever its row.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// One day: its label and calls per tool id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActivityDay {
    pub label: SharedString,
    pub counts: Vec<(SharedString, u64)>,
}

impl ActivityDay {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            counts: Vec::new(),
        }
    }

    pub fn count(mut self, tool: impl Into<SharedString>, calls: u64) -> Self {
        self.counts.push((tool.into(), calls));
        self
    }

    fn calls(&self, tool: &str) -> u64 {
        self.counts
            .iter()
            .filter(|(id, _)| id.as_ref() == tool)
            .map(|(_, calls)| *calls)
            .sum()
    }
}

/// "982", "12.4k", "128k", "1.29M".
pub fn compact(value: u64) -> String {
    let short = |scaled: f64, unit: &str| {
        let text = if scaled < 10. {
            format!("{scaled:.2}")
        } else if scaled < 100. {
            format!("{scaled:.1}")
        } else {
            format!("{scaled:.0}")
        };
        let text = if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text
        };
        format!("{text}{unit}")
    };
    match value {
        0..1_000 => value.to_string(),
        1_000..1_000_000 => short(value as f64 / 1e3, "k"),
        _ => short(value as f64 / 1e6, "M"),
    }
}

/// Each tool's calls per day measured against its own busiest day, so a
/// quiet tool still reads. Zero stays zero; anything used reads at least
/// [`FLOOR`].
pub fn strengths(calls: &[u64]) -> Vec<f32> {
    let peak = calls.iter().copied().max().unwrap_or(0).max(1) as f32;
    calls
        .iter()
        .map(|&calls| {
            if calls == 0 {
                0.
            } else {
                FLOOR + (1. - FLOOR) * calls as f32 / peak
            }
        })
        .collect()
}

/// Moves the picked dot; `None` lets go.
pub fn step(
    at: Option<(usize, usize)>,
    key: &str,
    rows: usize,
    days: usize,
) -> Option<Option<(usize, usize)>> {
    if rows == 0 || days == 0 {
        return None;
    }
    let (row, day) = at.unwrap_or((0, days - 1));
    let moved = match key {
        _ if at.is_none() && key != "escape" => (row, day),
        "left" => (row, day.saturating_sub(1)),
        "right" => (row, (day + 1).min(days - 1)),
        "up" => (row.saturating_sub(1), day),
        "down" => ((row + 1).min(rows - 1), day),
        "home" => (row, 0),
        "end" => (row, days - 1),
        "escape" => return at.map(|_| None),
        _ => return None,
    };
    match key {
        "left" | "right" | "up" | "down" | "home" | "end" => Some(Some(moved)),
        _ => None,
    }
}

/// Which tools an agent used, day by day, as a card.
#[derive(IntoElement)]
pub struct ToolActivity {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    tools: Vec<ActivityTool>,
    days: Vec<ActivityDay>,
    unit: SharedString,
    names: bool,
    action_label: SharedString,
    on_action: Option<ActionHandler>,
}

impl ToolActivity {
    pub fn new(
        id: impl Into<ElementId>,
        tools: impl IntoIterator<Item = ActivityTool>,
        days: impl IntoIterator<Item = ActivityDay>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Tool activity".into(),
            tools: tools.into_iter().collect(),
            days: days.into_iter().collect(),
            unit: "calls".into(),
            names: false,
            action_label: "Open".into(),
            on_action: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// What a count is: "calls" by default.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Name every tool with its total beside its row of dots. Off by default:
    /// the card stays small and the dot under the pointer names its tool.
    pub fn names(mut self, names: bool) -> Self {
        self.names = names;
        self
    }

    pub fn on_action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action_label = label.into();
        self.on_action = Some(Rc::new(handler));
        self
    }
}

impl Styled for ToolActivity {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn palette(ix: usize, cx: &App) -> Hsla {
    let data = isonomic_ui::component::look::data_palette(cx);
    data[ix % data.len()]
}

impl RenderOnce for ToolActivity {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_lg = corner::lg(cx);
        let corner_full = corner::full(cx);
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let rows = self.tools.len();
        let days = self.days.len();
        let unit = self.unit.clone();

        let picked_state =
            window.use_keyed_state(part("picked".into()), cx, |_, _| None::<(usize, usize)>);
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let picked = picked_state
            .read(cx)
            .filter(|(row, day)| *row < rows && *day < days);
        let fade = transition(
            part("fade".into()),
            if picked.is_some() { 1. } else { 0. },
            Transition::new(Duration::from_millis(140)),
            window,
            cx,
        );

        let calls: Vec<Vec<u64>> = self
            .tools
            .iter()
            .map(|tool| self.days.iter().map(|day| day.calls(&tool.id)).collect())
            .collect();
        let levels: Vec<Vec<f32>> = calls.iter().map(|row| strengths(row)).collect();
        let total: u64 = calls.iter().flatten().sum();
        let today: u64 = calls.iter().filter_map(|row| row.last()).sum();
        let colors: Vec<Hsla> = self
            .tools
            .iter()
            .enumerate()
            .map(|(ix, tool)| tool.color.unwrap_or_else(|| palette(ix, cx)))
            .collect();

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let off = theme.foreground.opacity(0.07);

        // A day in four is labelled, or in two for a short run, counted back from today.
        let every = if days > 8 { 4 } else { 2 };
        let labelled = |day: usize| (days - 1 - day).is_multiple_of(every);
        // The oldest days fade out at the left edge.
        let edge = |day: usize| [0.25_f32, 0.5, 0.75].get(day).copied().unwrap_or(1.);
        // Picking a dot steps back everything off its day and its tool.
        let lit = move |row: usize, day: usize| match picked {
            Some((at_row, at_day)) if at_row != row && at_day != day => 1. - 0.7 * fade,
            _ => 1.,
        };

        let field_rows: Vec<Vec<(Hsla, f32, f32)>> = (0..rows)
            .map(|row| {
                (0..days)
                    .map(|day| {
                        let level = levels[row][day];
                        let color = if level > 0. {
                            colors[row].opacity(level)
                        } else {
                            off
                        };
                        let order = (row + day) as f32 / (rows + days).max(1) as f32;
                        (color, edge(day) * lit(row, day), order)
                    })
                    .collect()
            })
            .collect();
        let picked_dot = picked;
        let pointed = picked_state.clone();
        let field = div().id(part("field".into())).with_animation(
            part("wave".into()),
            Animation::new(Duration::from_millis(560)).with_easing(|t| 1. - (1. - t).powi(2)),
            move |this, wave| {
                this.child(
                    v_flex().children(field_rows.iter().enumerate().map(|(row, dots)| {
                        h_flex()
                            .h(px(CELL))
                            .items_center()
                            .justify_between()
                            .children(dots.iter().enumerate().map(
                                |(day, (color, strength, order))| {
                                    let shown = ((wave * 1.4 - order) / 0.4).clamp(0., 1.);
                                    let size = DOT * shown;
                                    let here = picked_dot == Some((row, day));
                                    let pointed = pointed.clone();
                                    div()
                                        .id(("dot", row * 1000 + day))
                                        .on_hover(move |over, _, cx| {
                                            pointed.update(cx, |picked, cx| {
                                                if *over {
                                                    *picked = Some((row, day));
                                                } else if *picked == Some((row, day)) {
                                                    *picked = None;
                                                }
                                                cx.notify();
                                            })
                                        })
                                        .flex_none()
                                        .size(px(CELL))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(corner_full)
                                        .when(here, |this| this.border_1().border_color(ink))
                                        .child(
                                            div()
                                                .size(px(size))
                                                .rounded(corner_full)
                                                .bg(*color)
                                                .opacity(*strength),
                                        )
                                },
                            ))
                    })),
                )
            },
        );

        let names = v_flex().children(self.tools.iter().enumerate().map(|(row, tool)| {
            let tool_total: u64 = calls[row].iter().sum();
            h_flex()
                .h(px(CELL))
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .size(px(8.))
                        .rounded(corner_full)
                        .opacity(match picked {
                            Some((at, _)) if at != row => 1. - 0.7 * fade,
                            _ => 1.,
                        })
                        .bg(colors[row]),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .text_color(ink)
                        .child(tool.name.clone()),
                )
                .child(
                    div()
                        .text_caption()
                        .text_color(quiet)
                        .child(compact(tool_total)),
                )
        }));

        let day_labels = h_flex().justify_between().children((0..days).map(|day| {
            div()
                .flex_none()
                .w(px(CELL))
                .flex()
                .justify_center()
                .when(day == 0, |this| this.justify_start())
                .when(day + 1 == days, |this| this.justify_end())
                .text_caption()
                .text_color(crate::common::control_label(quiet, cx))
                .whitespace_nowrap()
                .when(labelled(day), |this| {
                    this.child(self.days[day].label.clone())
                })
        }));

        let describe = |row: usize, day: usize| {
            format!(
                "{}, {}: {} {unit}",
                self.tools[row].name, self.days[day].label, calls[row][day]
            )
        };
        let summary = format!(
            "{} {unit} over {days} days and {rows} tools, {} today",
            compact(total),
            compact(today)
        );
        // The figure beside the dots is the dot picked, else the whole run.
        let (tag, tag_value, value, note) = match picked {
            Some((row, day)) => (
                self.days[day].label.to_uppercase(),
                Some((
                    self.tools[row].name.clone(),
                    crate::common::readable(colors[row], theme.background, cx),
                )),
                compact(calls[row][day]),
                format!("{} in all", compact(calls[row].iter().sum())),
            ),
            None => (
                "TODAY".to_string(),
                Some((
                    compact(today).into(),
                    crate::common::readable(theme.magenta, theme.background, cx),
                )),
                compact(total),
                format!("{days} days \u{b7} {rows} tools"),
            ),
        };

        let chart = {
            h_flex()
                .id(part("chart".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(summary)
                .when_some(
                    picked.map(|(row, day)| describe(row, day)),
                    |this, words| this.aria_description(words),
                )
                .items_start()
                .gap_4()
                .rounded(corner_lg)
                .focus_visible(|this| this.bg(off))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let at = *picked_state.read(cx);
                    if let Some(next) = step(at, key, rows, days) {
                        picked_state.update(cx, |picked, cx| {
                            *picked = next;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    } else if key == "escape" && !event.keystroke.modifiers.modified() {
                        // With no dot picked, Escape leaves the field and
                        // passes on.
                        window.blur(cx);
                    }
                })
                .when(self.names, |this| this.child(names.w(px(132.)).flex_none()))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(field)
                        .child(day_labels),
                )
        };

        let action = self.on_action.clone().map(|handler| {
            crate::common::shell_action(
                part("action".into()),
                self.action_label.clone(),
                move |window, cx| handler(window, cx),
            )
            .into_any_element()
        });

        shell(cx)
            .id(self.id.clone())
            .max_w(px(500.))
            .child(shell_header_with_tile(
                // The bolt in the palette's orange, on a tile raised off the tray.
                Some(raised_icon_tile(
                    Icon::new(CatalogIcon::FlashFilled)
                        .text_color(isonomic_ui::component::look::data_palette(cx)[3]),
                    cx,
                )),
                crate::common::shell_action_title(self.title.clone()),
                None,
                action,
                cx,
            ))
            .child(figure_beside(
                tag,
                tag_value,
                h_flex().items_baseline().gap_1().child(value).child(
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(theme.muted_foreground)
                        .child(unit.clone()),
                ),
                note,
                chart,
                cx,
            ))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_get_short_as_they_grow() {
        assert_eq!(compact(982), "982");
        assert_eq!(compact(12_400), "12.4k");
        assert_eq!(compact(128_000), "128k");
        assert_eq!(compact(1_290_000), "1.29M");
        assert_eq!(compact(2_000_000), "2M");
    }

    #[test]
    fn a_quiet_tool_reads_against_its_own_busiest_day() {
        let levels = strengths(&[0, 1, 2]);
        assert_eq!(levels[0], 0.);
        assert!(levels[1] >= FLOOR);
        assert_eq!(levels[2], 1.);
    }

    #[test]
    fn the_first_arrow_lands_on_today_then_walks() {
        assert_eq!(step(None, "left", 3, 14), Some(Some((0, 13))));
        assert_eq!(step(Some((0, 13)), "left", 3, 14), Some(Some((0, 12))));
        assert_eq!(step(Some((2, 4)), "down", 3, 14), Some(Some((2, 4))));
        assert_eq!(step(Some((1, 4)), "home", 3, 14), Some(Some((1, 0))));
        assert_eq!(step(Some((1, 4)), "escape", 3, 14), Some(None));
        assert_eq!(step(None, "escape", 3, 14), None);
        assert_eq!(step(Some((1, 4)), "a", 3, 14), None);
    }

    #[test]
    fn calls_add_up_per_tool() {
        let day = ActivityDay::new("Mon")
            .count("search", 3)
            .count("search", 2);
        assert_eq!(day.calls("search"), 5);
        assert_eq!(day.calls("files"), 0);
    }
}
