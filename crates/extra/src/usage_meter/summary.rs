// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The usage summary card: cost per day as bars stacked by model, the
//! period's total with its change on the previous period, the models with
//! their tokens and cost, and a striped budget bar in the footer.
//!
//! The plot is one Tab stop. Left and Right move between days, Home and End
//! jump to the first and last, Escape lets go; pointing at a bar does the
//! same. The picked day shows a tip with its cost per model, and the other
//! bars dim. Today's bar is striped, since it is still counting up.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::base::{PressableExt as _, transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, look, progress::Progress,
    rolling_number::RollingNumber, v_flex,
};
use isonomic_ui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, pattern_slash, prelude::FluentBuilder as _, px, relative,
};

use super::{UsageHistory, UsageMetric, money_words, stack_days, step_day};
use crate::common::{KeyStopExt as _, ease_out, over, panel, shell, shell_header};

type DayHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Where the spend stands against the budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetState {
    /// Under the warning share.
    Fine,
    /// Past the warning share.
    Close,
    /// At or past the budget.
    Over,
}

/// Where `spent` stands against `budget`, warning from `warn_at` of it.
pub fn budget_state(spent: f64, budget: f64, warn_at: f32) -> BudgetState {
    let share = spent / budget.max(1e-9);
    if share >= 1. {
        BudgetState::Over
    } else if share as f32 >= warn_at {
        BudgetState::Close
    } else {
        BudgetState::Fine
    }
}

/// The change on the previous period, in whole percent: up (`true`) or
/// down, or `None` without a previous period to compare with.
pub fn period_change(total: f64, previous: Option<f64>) -> Option<(bool, u32)> {
    let previous = previous.filter(|p| *p > 0.)?;
    let change = (total - previous) / previous;
    Some((change > 0., (change.abs() * 100.).round() as u32))
}

/// Tokens in a few characters: "950", "48.2k", "312k", "1.4M".
pub fn summary_tokens(tokens: f64) -> String {
    if tokens < 1000. {
        format!("{tokens:.0}")
    } else if tokens < 100_000. {
        format!("{:.1}k", tokens / 1e3)
    } else if tokens < 1e6 {
        format!("{:.0}k", tokens / 1e3)
    } else {
        format!("{:.1}M", tokens / 1e6)
    }
}

/// Which day labels show under the plot: every day, or past two weeks
/// every fifth and the last.
pub fn shown_labels(days: usize) -> Vec<usize> {
    if days <= 14 {
        (0..days).collect()
    } else {
        (0..days)
            .filter(|ix| ix % 5 == 0 || *ix == days - 1)
            .collect()
    }
}

/// Cost per day by model, against a budget.
#[derive(IntoElement)]
pub struct UsageSummary {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    history: UsageHistory,
    previous: Option<f64>,
    warn_at: f32,
    budget_label: SharedString,
    on_select_day: Option<DayHandler>,
}

impl UsageSummary {
    /// Create a summary of a history. The history's budget, if any, fills
    /// the footer; its days name the bars.
    pub fn new(id: impl Into<ElementId>, history: UsageHistory) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Usage".into(),
            history,
            previous: None,
            warn_at: 0.8,
            budget_label: "Monthly budget".into(),
            on_select_day: None,
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Give the previous period's total cost, for the change under the total.
    pub fn previous_cost(mut self, cost: f64) -> Self {
        self.previous = Some(cost);
        self
    }

    /// Set the share of the budget from which the footer warns. 0.8 by default.
    pub fn warn_at(mut self, share: f32) -> Self {
        self.warn_at = share;
        self
    }

    /// Name the budget in the footer. "Monthly budget" by default.
    pub fn budget_label(mut self, label: impl Into<SharedString>) -> Self {
        self.budget_label = label.into();
        self
    }

    /// Run with a day's index when its bar is clicked.
    pub fn on_select_day(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select_day = Some(Rc::new(handler));
        self
    }
}

impl Styled for UsageSummary {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct PlotState {
    active: Option<usize>,
}

impl RenderOnce for UsageSummary {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let state =
            window.use_keyed_state(part("plot-state".into()), cx, |_, _| PlotState::default());
        let active = state.read(cx).active;
        let history = &self.history;
        let costs = stack_days(&history.models, UsageMetric::Cost);
        let tokens = stack_days(&history.models, UsageMetric::Tokens);
        let known = costs.len();
        let active = active.filter(|ix| *ix < known);
        let day_cost: Vec<f64> = costs.iter().map(|day| day.iter().sum()).collect();
        let total_cost: f64 = day_cost.iter().sum();
        let total_tokens: f64 = tokens.iter().flatten().sum();
        let max = day_cost.iter().copied().fold(0.0001, f64::max);
        let dense = known > 14;
        let sign = history.currency.to_string();
        let money = |value: f64| money_words(&sign, value);
        // Bars grow to their height on the reference's ease-out.
        let heights: Vec<f32> = day_cost
            .iter()
            .enumerate()
            .map(|(ix, cost)| {
                transition(
                    part(format!("height-{ix}")),
                    (*cost / max) as f32,
                    over(500, ease_out()),
                    window,
                    cx,
                )
            })
            .collect();

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let palette = [
            theme.info,
            theme.magenta,
            theme.cyan,
            theme.yellow,
            theme.green,
            theme.muted_foreground,
        ];
        let colors: Vec<Hsla> = history
            .models
            .iter()
            .enumerate()
            .map(|(ix, m)| m.color.unwrap_or(palette[ix % palette.len()]))
            .collect();
        let stripes = pattern_slash(theme.background.opacity(0.16), 3., 4.);
        let tip_fill = theme.popover;
        let mono = theme.mono_font_family.clone();
        let (warning, danger, success) = (theme.warning, theme.danger, theme.success);
        let tip_shadow = look::surface::floating(cx);

        let plot_name = format!("Daily cost by model, {known}-day period.");
        let describe = |ix: usize| {
            let mut words = format!(
                "{plot_name} {}: {}, {} tokens.",
                history.days.get(ix).cloned().unwrap_or_default(),
                money(day_cost[ix]),
                summary_tokens(tokens[ix].iter().sum())
            );
            for (m, model) in history.models.iter().enumerate() {
                if costs[ix][m] > 0. {
                    words.push_str(&format!(" {} {}", model.label, money(costs[ix][m])));
                }
            }
            words
        };

        // Each bar eases between full and quiet as the hover moves.
        let fades: Vec<f32> = (0..known)
            .map(|ix| {
                look::hover_fade(
                    part(format!("bar-fade-{ix}")),
                    active.is_none_or(|a| a == ix),
                    window,
                    cx,
                )
            })
            .collect();
        let bars = (0..known).map(|ix| {
            let fade = fades[ix];
            let today = ix + 1 == known;
            let share_of = |m: usize| costs[ix][m] / day_cost[ix].max(0.0001);
            let segments = (0..history.models.len())
                .rev()
                .filter(|m| costs[ix][*m] > 0.)
                .map(|m| {
                    div()
                        .relative()
                        .w_full()
                        .flex_none()
                        .h(relative(share_of(m) as f32))
                        .rounded(if dense {
                            corner::xs(cx)
                        } else {
                            corner::md(cx) * (5. / 6.)
                        })
                        .overflow_hidden()
                        .bg(colors[m])
                        .when(today, |this| {
                            this.child(div().absolute().inset_0().bg(stripes))
                        })
                })
                .collect::<Vec<_>>();
            let tip = (active == Some(ix)).then(|| {
                let card = v_flex()
                    .min_w(px(144.))
                    .px_3()
                    .py_2()
                    .rounded(corner::xxl(cx))
                    .bg(tip_fill)
                    .shadow(tip_shadow.clone())
                    .text_caption()
                    .whitespace_nowrap()
                    .child(
                        h_flex()
                            .mb_1()
                            .justify_between()
                            .gap_4()
                            .font_medium()
                            .child(history.days.get(ix).cloned().unwrap_or_default())
                            .child(money(day_cost[ix])),
                    )
                    .children(
                        (0..history.models.len())
                            .filter(|m| costs[ix][*m] > 0.)
                            .map(|m| {
                                h_flex()
                                    .gap_1p5()
                                    .text_color(quiet)
                                    .child(div().size(px(6.)).rounded_full_style(cx).bg(colors[m]))
                                    .child(div().flex_1().child(history.models[m].label.clone()))
                                    .child(money(costs[ix][m]))
                            }),
                    );
                let holder = div().absolute().bottom_full().mb_2();
                if ix < 2 {
                    holder.left_0().child(card)
                } else if ix + 3 > known {
                    holder.right_0().child(card)
                } else {
                    holder
                        .left(relative(0.5))
                        .w(px(0.))
                        .flex()
                        .justify_center()
                        .child(div().flex_none().child(card))
                }
            });
            let hover_state = state.clone();
            let select = self.on_select_day.clone();
            div()
                .relative()
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .justify_end()
                .child(
                    div()
                        .id(part(format!("day-{ix}")))
                        .w_full()
                        .h(relative(heights[ix].max(0.)))
                        .min_h(px(4.))
                        .flex()
                        .flex_col()
                        .gap(px(if dense { 1. } else { 3. }))
                        .opacity(0.45 + 0.55 * fade)
                        .pressable(true)
                        .on_hover(move |hovered, _, cx| {
                            hover_state.update(cx, |state, cx| {
                                if *hovered {
                                    state.active = Some(ix);
                                } else if state.active == Some(ix) {
                                    state.active = None;
                                }
                                cx.notify();
                            })
                        })
                        .on_click(move |_, window, cx| {
                            if let Some(select) = &select {
                                select(ix, window, cx);
                            }
                        })
                        .children(segments),
                )
                .children(tip)
        });

        let key_state = state.clone();
        let plot = h_flex()
            .id(part("plot".into()))
            .relative()
            .h(px(176.))
            .items_end()
            .px_4()
            .pt(px(56.))
            .pb_2()
            .gap(px(if dense { 3. } else { 8. }))
            .key_stop_inside(cx)
            .test_support()
            .role(Role::Group)
            .aria_label(match active {
                Some(ix) => describe(ix),
                None => format!("{plot_name} Use arrow keys to move between days."),
            })
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let at = key_state.read(cx).active;
                if let Some(next) = step_day(at, event.keystroke.key.as_str(), known) {
                    key_state.update(cx, |state, cx| {
                        state.active = next;
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            })
            .children(bars);

        let labels = shown_labels(known);
        let axis = h_flex()
            .justify_between()
            .px_4()
            .pb_3()
            .font_family(mono.clone())
            .text_size(px(11.))
            .line_height(px(16.))
            .text_color(quiet)
            .children(labels.iter().map(|ix| {
                div()
                    .when(!dense, |this| this.flex_1().text_center())
                    .child(history.days.get(*ix).cloned().unwrap_or_default())
            }));

        let models = history.models.iter().enumerate().map(|(m, model)| {
            let model_tokens: f64 = tokens.iter().map(|day| day[m]).sum();
            let model_cost: f64 = costs.iter().map(|day| day[m]).sum();
            h_flex()
                .gap_3()
                .px_2()
                .py_2()
                .rounded(corner::xxl(cx))
                .text_size(px(14.))
                .line_height(px(20.))
                .child(
                    div()
                        .flex_none()
                        .size_2()
                        .rounded_full_style(cx)
                        .bg(colors[m]),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(model.label.clone()),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_body()
                        .text_color(quiet)
                        .child(summary_tokens(model_tokens)),
                )
                .child(
                    div()
                        .w(px(80.))
                        .text_right()
                        .font_family(mono.clone())
                        .text_body()
                        .child(money(model_cost)),
                )
        });

        let change = period_change(total_cost, self.previous);
        let aside = v_flex()
            .items_end()
            .child(div().text_size(px(24.)).font_medium().child(
                RollingNumber::new(part("total".into()), money(total_cost)).line_height(px(32.)),
            ))
            .when_some(change, |this, (up, percent)| {
                let tone = if up { warning } else { success };
                this.child(
                    h_flex()
                        .mt_0p5()
                        .gap_0p5()
                        .px_1p5()
                        .rounded_full_style(cx)
                        .bg(tone.opacity(0.15))
                        .text_color(crate::common::readable(
                            tone,
                            cx.theme()
                                .background
                                .blend(look::ink::tray(cx))
                                .blend(tone.opacity(0.15)),
                            cx,
                        ))
                        .text_label_small()
                        .id(part("change".into()))
                        .aria_label(format!(
                            "{} {percent}% on the previous period",
                            if up { "Up" } else { "Down" }
                        ))
                        .child(
                            Icon::new(if up {
                                CatalogIcon::ArrowUpRight
                            } else {
                                CatalogIcon::ArrowDownRight
                            })
                            .size(px(12.)),
                        )
                        .child(format!("{percent}% vs previous")),
                )
            });

        let footer = history.budget.map(|budget| {
            let state = budget_state(total_cost, budget, self.warn_at);
            let tone = match state {
                BudgetState::Over => danger,
                BudgetState::Close => warning,
                BudgetState::Fine => success,
            };
            v_flex()
                .px(px(14.))
                .pt_3()
                .pb(px(10.))
                .child(
                    h_flex()
                        .mb_2()
                        .justify_between()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_1p5()
                                .text_color(match state {
                                    BudgetState::Fine => quiet,
                                    _ => tone,
                                })
                                .when(state != BudgetState::Fine, |this| {
                                    this.child(Icon::new(CatalogIcon::WarningFilled).size(px(14.)))
                                })
                                .child(match state {
                                    BudgetState::Over => "Over budget".into(),
                                    BudgetState::Close => "Close to the budget".into(),
                                    BudgetState::Fine => self.budget_label.clone(),
                                }),
                        )
                        .child(
                            h_flex()
                                .font_family(mono.clone())
                                .text_color(quiet)
                                .child(div().text_color(ink).child(RollingNumber::new(
                                    part("spent".into()),
                                    money(total_cost),
                                )))
                                .child(format!("\u{a0}/ {}", money(budget))),
                        ),
                )
                .child(
                    Progress::new(part("budget".into()))
                        .with_size(px(6.))
                        .striped(true)
                        .color(tone)
                        .value((total_cost / budget.max(1e-9) * 100.) as f32)
                        .accessibility_label(format!(
                            "Budget used: {} of {} ({}%)",
                            money(total_cost),
                            money(budget),
                            (total_cost / budget.max(1e-9) * 100.).round() as u32
                        )),
                )
        });

        let subtitle = h_flex()
            .child(format!("Last {known} days\u{a0}·\u{a0}"))
            .child(RollingNumber::new(
                part("tokens".into()),
                summary_tokens(total_tokens),
            ))
            .child("\u{a0}tokens");

        shell(cx)
            .id(self.id.clone())
            .max_w(px(512.))
            .text_color(ink)
            .text_body()
            .child(shell_header(
                Some(Icon::new(CatalogIcon::ChartBar)),
                self.title.clone(),
                Some(subtitle.into_any_element()),
                Some(aside.into_any_element()),
                cx,
            ))
            .child(
                panel(cx)
                    .child(plot)
                    .child(axis)
                    .child(v_flex().px_2().pb_2().children(models)),
            )
            .children(footer)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_budget_warns_then_goes_over() {
        assert_eq!(budget_state(50., 100., 0.8), BudgetState::Fine);
        assert_eq!(budget_state(80., 100., 0.8), BudgetState::Close);
        assert_eq!(budget_state(100., 100., 0.8), BudgetState::Over);
    }

    #[test]
    fn the_change_is_whole_percent_up_or_down() {
        assert_eq!(period_change(112., Some(100.)), Some((true, 12)));
        assert_eq!(period_change(75., Some(100.)), Some((false, 25)));
        assert_eq!(period_change(75., None), None);
        assert_eq!(period_change(75., Some(0.)), None);
    }

    #[test]
    fn tokens_shorten_like_the_spec() {
        assert_eq!(summary_tokens(950.), "950");
        assert_eq!(summary_tokens(48_240.), "48.2k");
        assert_eq!(summary_tokens(312_000.), "312k");
        assert_eq!(summary_tokens(1_420_000.), "1.4M");
    }

    #[test]
    fn long_periods_label_every_fifth_day_and_the_last() {
        assert_eq!(shown_labels(3), [0, 1, 2]);
        assert_eq!(shown_labels(30), [0, 5, 10, 15, 20, 25, 29]);
    }
}
