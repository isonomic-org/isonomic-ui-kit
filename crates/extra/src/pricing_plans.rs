// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pricing plans: a pricing section with a monthly / yearly switch, plan
//! cards and details that fold.
//!
//! The head has a title, a line under it and the billing switch; Yearly
//! carries the biggest saving any plan gets, and drops it when yearly is not
//! cheaper. Each card shows the plan's name (and a badge), the price per
//! month for the chosen period, which rolls digit by digit after a switch, a
//! button, a few limits, and details that fold: how often it syncs, the
//! tools it connects, and features ticked or dashed. The plan with a badge
//! gets the one filled button and an accent ring.
//!
//! One to three plans sit side by side and four go two by two from 860px;
//! below that the cards stack.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, PressTintExt as _, Sizable as _, h_flex, look,
    rolling_number::RollingNumber, tooltip::Tooltip, v_flex,
};
use isonomic_ui::{
    AnyElement, App, BoxShadow, Context, ElementId, EventEmitter, FocusHandle, Focusable,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    point, prelude::FluentBuilder as _, px,
};

/// From this width the cards sit side by side.
const SIDE_BY_SIDE: f32 = 680.;

/// How the plans are billed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Billing {
    /// Every month.
    Monthly,
    /// Once a year.
    #[default]
    Yearly,
}

/// A limit with its icon, such as seats.
#[derive(Debug, Clone)]
pub struct PlanLimit {
    icon: AssetIcon,
    label: SharedString,
    value: SharedString,
}

impl PlanLimit {
    /// A limit, its icon and its value as shown.
    pub fn new(
        icon: AssetIcon,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            label: label.into(),
            value: value.into(),
        }
    }
}

/// A tool a plan connects, shown as a small lettered tile.
#[derive(Debug, Clone)]
pub struct PlanTool {
    name: SharedString,
    color: Option<Hsla>,
}

impl PlanTool {
    /// A tool by name; with a color its tile is filled.
    pub fn new(name: impl Into<SharedString>, color: Option<Hsla>) -> Self {
        Self {
            name: name.into(),
            color,
        }
    }
}

/// One feature, included or not.
#[derive(Debug, Clone)]
pub struct PlanFeature {
    label: SharedString,
    included: bool,
}

impl PlanFeature {
    /// A feature and whether the plan includes it.
    pub fn new(label: impl Into<SharedString>, included: bool) -> Self {
        Self {
            label: label.into(),
            included,
        }
    }
}

/// One plan.
#[derive(Debug, Clone)]
pub struct PricingPlan {
    id: SharedString,
    name: SharedString,
    monthly: Option<f64>,
    yearly: Option<f64>,
    badge: Option<SharedString>,
    action: SharedString,
    limits: Vec<PlanLimit>,
    sync: Option<(SharedString, SharedString, SharedString)>,
    tools: Vec<PlanTool>,
    features: Vec<PlanFeature>,
}

impl PricingPlan {
    /// A plan with its price per month when billed monthly and when billed
    /// yearly; `None` reads "Custom".
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        monthly: Option<f64>,
        yearly: Option<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            monthly,
            yearly,
            badge: None,
            action: "Start free trial".into(),
            limits: Vec::new(),
            sync: None,
            tools: Vec::new(),
            features: Vec::new(),
        }
    }

    /// A badge next to the name; the plan with one is the highlighted one.
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// The button's label.
    pub fn action(mut self, action: impl Into<SharedString>) -> Self {
        self.action = action.into();
        self
    }

    /// The limits listed under the button.
    pub fn limits(mut self, limits: Vec<PlanLimit>) -> Self {
        self.limits = limits;
        self
    }

    /// How often it syncs, the chip beside the tools, and the line on how
    /// many tools it takes.
    pub fn sync(
        mut self,
        every: impl Into<SharedString>,
        chip: impl Into<SharedString>,
        choose: impl Into<SharedString>,
    ) -> Self {
        self.sync = Some((every.into(), chip.into(), choose.into()));
        self
    }

    /// The tools it connects.
    pub fn tools(mut self, tools: Vec<PlanTool>) -> Self {
        self.tools = tools;
        self
    }

    /// The features, included or not.
    pub fn features(mut self, features: Vec<PlanFeature>) -> Self {
        self.features = features;
        self
    }

    /// The price per month for this billing.
    pub fn price(&self, billing: Billing) -> Option<f64> {
        match billing {
            Billing::Monthly => self.monthly,
            Billing::Yearly => self.yearly,
        }
    }
}

/// What the section tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum PricingEvent {
    /// A plan's button was pressed, with the billing chosen.
    Select(SharedString, Billing),
    /// The billing period was switched.
    Billing(Billing),
}

/// The biggest yearly saving any plan gets, in whole percent; `None` when
/// yearly is not cheaper for any plan.
pub fn best_saving(plans: &[PricingPlan]) -> Option<u32> {
    plans
        .iter()
        .filter_map(|p| match (p.monthly, p.yearly) {
            (Some(m), Some(y)) if m > 0. && y < m => Some(((1. - y / m) * 100.).round() as u32),
            _ => None,
        })
        .filter(|s| *s > 0)
        .max()
}

/// A price with its currency, with cents only when it has them.
pub fn price_text(amount: Option<f64>, currency: &str) -> String {
    let Some(amount) = amount else {
        return "Custom".into();
    };
    let iso = currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase());
    let symbol = if iso {
        match currency {
            "USD" => "$".to_string(),
            "EUR" => "€".to_string(),
            "GBP" => "£".to_string(),
            "JPY" => "¥".to_string(),
            other => format!("{other} "),
        }
    } else {
        currency.to_string()
    };
    let cents = (amount * 100.).round() as i64;
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if cents % 100 == 0 {
        format!("{symbol}{grouped}")
    } else {
        format!("{symbol}{grouped}.{:02}", (cents % 100).abs())
    }
}

/// A pricing section.
pub struct PricingPlans {
    id: SharedString,
    title: SharedString,
    subtitle: Option<SharedString>,
    plans: Vec<PricingPlan>,
    currency: SharedString,
    billing: Billing,
    closed: HashSet<SharedString>,
    focus: FocusHandle,
    width: Rc<Cell<f32>>,
}

impl EventEmitter<PricingEvent> for PricingPlans {}

impl Focusable for PricingPlans {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PricingPlans {
    /// An empty section titled "Choose your plan", billed yearly.
    pub fn new(id: impl Into<SharedString>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            id: id.into(),
            title: "Choose your plan".into(),
            subtitle: None,
            plans: Vec::new(),
            currency: "$".into(),
            billing: Billing::Yearly,
            closed: HashSet::new(),
            focus: cx.focus_handle().tab_stop(true),
            width: Rc::new(Cell::new(0.)),
        }
    }

    /// The heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The line under the heading.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The plans, in order.
    pub fn plans(mut self, plans: Vec<PricingPlan>) -> Self {
        self.plans = plans;
        self
    }

    /// A symbol ("$") or a three-letter code ("EUR").
    pub fn currency(mut self, currency: impl Into<SharedString>) -> Self {
        self.currency = currency.into();
        self
    }

    /// The billing shown first.
    pub fn billing(mut self, billing: Billing) -> Self {
        self.billing = billing;
        self
    }

    /// Start with every plan's details folded.
    pub fn details_closed(mut self) -> Self {
        self.closed = self.plans.iter().map(|p| p.id.clone()).collect();
        self
    }

    /// Switch the billing period.
    pub fn set_billing(&mut self, billing: Billing, cx: &mut Context<Self>) {
        if self.billing != billing {
            self.billing = billing;
            cx.emit(PricingEvent::Billing(billing));
            cx.notify();
        }
    }

    /// The soft lift under the picked billing segment.
    fn segment_shadow(cx: &App) -> Vec<BoxShadow> {
        look::surface::resting(cx)
    }

    /// The billing shown now.
    pub fn current_billing(&self) -> Billing {
        self.billing
    }

    /// Whether a plan's details are open.
    pub fn details_open(&self, plan: &str) -> bool {
        !self.closed.contains(plan)
    }

    /// Fold or unfold a plan's details.
    pub fn toggle_details(&mut self, plan: &str, cx: &mut Context<Self>) {
        let id = SharedString::from(plan.to_string());
        if !self.closed.remove(&id) {
            self.closed.insert(id);
        }
        cx.notify();
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("pp-{}-{part}", self.id).into())
    }

    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    fn render_tool(&self, plan: &PricingPlan, ix: usize, tool: &PlanTool, cx: &App) -> AnyElement {
        let initial: String = tool.name.chars().take(1).collect();
        let name = tool.name.clone();
        let fill = tool.color.unwrap_or_else(|| Self::card_fill(cx));
        let ink = if tool.color.is_some() {
            cx.theme().background
        } else {
            look::ink::muted(cx)
        };
        div()
            .id(self.key(format!("{}-tool-{ix}", plan.id)))
            .role(Role::Image)
            .aria_label(name.clone())
            .size(px(16.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(corner::sm(cx))
            .bg(fill)
            .shadow(look::surface::resting(cx))
            .text_size(px(9.))
            .line_height(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(crate::common::readable(ink, fill, cx))
            .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            .child(initial)
            .into_any_element()
    }

    fn render_details(&self, plan: &PricingPlan, cx: &App) -> AnyElement {
        let theme = cx.theme().clone();
        v_flex()
            .id(self.key(format!("{}-details", plan.id)))
            .role(Role::Group)
            .aria_label(format!("{} details", plan.name))
            .gap(px(10.))
            .pt(px(12.))
            .border_t_1()
            .border_color(look::ink::hairline(cx))
            .when_some(plan.sync.as_ref(), |d, (every, chip, choose)| {
                d.child(
                    v_flex()
                        .gap(px(8.))
                        .child(
                            h_flex()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(8.))
                                        .line_height(px(14.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look::ink::subtle(cx))
                                        .child("INTEGRATIONS"),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(10.))
                                        .line_height(px(14.))
                                        .text_color(look::ink::subtle(cx))
                                        .child(every.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .px(px(5.))
                                        .rounded(corner::sm(cx))
                                        .bg(theme.info.opacity(0.14))
                                        .text_color(crate::common::readable(
                                            theme.info,
                                            Self::card_fill(cx).blend(theme.info.opacity(0.14)),
                                            cx,
                                        ))
                                        .text_size(px(9.))
                                        .line_height(px(14.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .child(chip.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(10.))
                                        .line_height(px(14.))
                                        .text_color(look::ink::subtle(cx))
                                        .child(choose.clone()),
                                ),
                        ),
                )
            })
            .when(!plan.tools.is_empty(), |d| {
                d.child(
                    h_flex().flex_wrap().gap(px(5.)).children(
                        plan.tools
                            .iter()
                            .enumerate()
                            .map(|(ix, tool)| self.render_tool(plan, ix, tool, cx)),
                    ),
                )
            })
            .child(
                v_flex()
                    .gap(px(2.))
                    .children(plan.features.iter().enumerate().map(|(ix, f)| {
                        h_flex()
                            .id(self.key(format!("{}-feature-{ix}", plan.id)))
                            .test_support()
                            // Plain text that says whether the plan has it;
                            // nothing here is pressed or picked.
                            .role(Role::Label)
                            .aria_label(if f.included {
                                f.label.to_string()
                            } else {
                                format!("{}, not included", f.label)
                            })
                            .items_start()
                            .gap(px(7.))
                            .py(px(1.))
                            .child(
                                div().pt(px(4.)).flex_none().child(
                                    Icon::new(if f.included {
                                        AssetIcon::Checkmark
                                    } else {
                                        AssetIcon::Subtract
                                    })
                                    .size(px(11.))
                                    .text_color(
                                        if f.included {
                                            look::ink::strong(cx)
                                        } else {
                                            look::ink::faint(cx)
                                        },
                                    ),
                                ),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(10.5))
                                    .line_height(px(18.))
                                    .text_color(if f.included {
                                        look::ink::strong(cx)
                                    } else {
                                        look::ink::subtle(cx)
                                    })
                                    .child(f.label.clone()),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_plan(&self, plan: &PricingPlan, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let featured = plan.badge.is_some();
        let open = self.details_open(&plan.id);
        let price = plan.price(self.billing);
        let text = price_text(price, &self.currency);
        let plan_id = plan.id.clone();
        let toggle_id = plan.id.clone();
        let billing = self.billing;
        let mut shadow = look::surface::resting(cx);
        if featured {
            shadow.push(BoxShadow {
                color: theme.info.opacity(0.22),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            });
        }
        let action = Button::new(self.key(format!("{}-start", plan.id)))
            .w_full()
            .xsmall()
            .h(px(24.))
            .label(plan.action.clone())
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(PricingEvent::Select(plan_id.clone(), billing))
            }));
        let action = if featured {
            action.primary()
        } else {
            // A faint edge, so the one filled button leads.
            action.outline().border_color(look::ink::hairline(cx))
        };
        v_flex()
            .id(self.key(format!("{}-card", plan.id)))
            .test_support()
            .role(Role::Group)
            .aria_label(format!(
                "{}{}, {} per month",
                plan.name,
                plan.badge
                    .as_ref()
                    .map(|b| format!(", {b}"))
                    .unwrap_or_default(),
                text
            ))
            .flex_1()
            .min_w_0()
            .gap(px(12.))
            .p(px(14.))
            .rounded(corner::container(cx))
            .bg(Self::card_fill(cx))
            .shadow(shadow)
            .child(
                v_flex()
                    .gap(px(2.))
                    .child(
                        h_flex()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::muted(cx))
                                    .child(plan.name.clone()),
                            )
                            .when_some(plan.badge.clone(), |d, badge| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .px(px(5.))
                                        .rounded(corner::sm(cx))
                                        .bg(theme.info.opacity(0.14))
                                        .text_color(crate::common::readable(
                                            theme.info,
                                            Self::card_fill(cx).blend(theme.info.opacity(0.14)),
                                            cx,
                                        ))
                                        .text_size(px(9.))
                                        .line_height(px(15.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(badge),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(19.))
                                    .line_height(px(26.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(
                                        RollingNumber::new(
                                            self.key(format!("{}-price", plan.id)),
                                            text,
                                        )
                                        .line_height(px(26.)),
                                    ),
                            )
                            .when(price.is_some(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(9.))
                                        .text_color(look::ink::subtle(cx))
                                        .child("per month"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .line_height(px(12.))
                            .text_color(look::ink::subtle(cx))
                            .child(match self.billing {
                                Billing::Monthly => "Billed monthly",
                                Billing::Yearly => "Billed yearly",
                            }),
                    ),
            )
            .child(action)
            .when(!plan.limits.is_empty(), |d| {
                d.child(
                    v_flex()
                        .gap(px(6.))
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(look::ink::hairline(cx))
                        .children(plan.limits.iter().map(|l| {
                            h_flex()
                                .gap(px(7.))
                                .text_size(px(10.5))
                                .line_height(px(16.))
                                .child(
                                    Icon::new(l.icon)
                                        .size(px(12.))
                                        .text_color(look::ink::icon(cx)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(look::ink::muted(cx))
                                        .child(l.label.clone()),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look::ink::strong(cx))
                                        .child(l.value.clone()),
                                )
                        })),
                )
            })
            .child(
                h_flex().justify_center().child(
                    Button::new(self.key(format!("{}-toggle", plan.id)))
                        .ghost()
                        .xsmall()
                        // The chevron trails the words.
                        .child(
                            h_flex()
                                .gap_1()
                                .text_eyebrow()
                                .text_color(look::ink::muted(cx))
                                .child(if open { "Hide details" } else { "Show details" })
                                .child(
                                    Icon::new(if open {
                                        AssetIcon::ChevronUp
                                    } else {
                                        AssetIcon::ChevronDown
                                    })
                                    .size(px(10.)),
                                ),
                        )
                        .accessibility_label(format!(
                            "{} details, {}",
                            plan.name,
                            if open { "open" } else { "closed" }
                        ))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.toggle_details(&toggle_id, cx)),
                        ),
                ),
            )
            .when(open, |d| d.child(self.render_details(plan, cx)))
            .into_any_element()
    }
}

impl Render for PricingPlans {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let measured = self.width.clone();
        let ruler_entity = cx.entity().downgrade();
        let ruler = canvas(
            |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before - now).abs() > 0.5 {
                    _ = ruler_entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let width = self.width.get();
        let side = width >= SIDE_BY_SIDE;
        let saving = best_saving(&self.plans);
        let cards: Vec<AnyElement> = self.plans.iter().map(|p| self.render_plan(p, cx)).collect();
        let per_row = if !side {
            1
        } else if cards.len() == 4 {
            2
        } else {
            cards.len().max(1)
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let row: Vec<AnyElement> = cards.by_ref().take(per_row).collect();
            rows.push(
                h_flex()
                    .items_start()
                    .gap(px(10.))
                    .children(row)
                    .into_any_element(),
            );
        }
        let saving_badge = saving.map(|s| {
            let surface = if self.billing == Billing::Yearly {
                theme.background
            } else {
                theme.background.blend(look::ink::wash(cx))
            };
            div()
                .ml(px(6.))
                .px(px(5.))
                .rounded(corner::sm(cx))
                .bg(theme.info.opacity(0.14))
                .text_color(crate::common::readable(
                    theme.info,
                    surface.blend(theme.info.opacity(0.14)),
                    cx,
                ))
                .text_size(px(9.))
                .line_height(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(format!("\u{2212}{s}%"))
        });
        let focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let ring = crate::common::focus_ring_shadow(false, cx);
        let fill = theme.background;
        let segment = |billing: Billing, label: &'static str, cx: &mut Context<Self>| {
            let picked = self.billing == billing;
            div()
                .id(self.key(format!("billing-{label}")))
                .role(Role::RadioButton)
                .aria_label(label)
                .aria_selected(picked)
                .flex()
                .items_center()
                .h(px(20.))
                .px(px(8.))
                .rounded(corner::sm(cx))
                .text_size(px(10.))
                .cursor_pointer()
                .map(|d| {
                    if picked {
                        d.bg(fill)
                            .text_color(look::ink::strong(cx))
                            .font_weight(FontWeight::MEDIUM)
                            .shadow(if focused {
                                vec![ring.clone()]
                            } else {
                                Self::segment_shadow(cx)
                            })
                            .press_tint_on(fill, cx)
                    } else {
                        d.text_color(look::ink::muted(cx)).press_tint(cx)
                    }
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_billing(billing, cx);
                }))
                .child(label)
        };
        let monthly = segment(Billing::Monthly, "Monthly", cx);
        let yearly = segment(Billing::Yearly, "Yearly", cx).children(saving_badge);
        v_flex()
            .id(self.key("root"))
            .role(Role::Group)
            .aria_label(self.title.clone())
            .relative()
            .w_full()
            .gap(px(16.))
            .px(px(if side { 8. } else { 0. }))
            .py(px(24.))
            .child(ruler)
            .child(
                v_flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        v_flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .line_height(px(26.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(self.title.clone()),
                            )
                            .when_some(self.subtitle.clone(), |d, s| {
                                d.child(
                                    div()
                                        .text_center()
                                        .text_size(px(10.))
                                        .line_height(px(14.))
                                        .text_color(look::ink::muted(cx))
                                        .child(s),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id(self.key("billing"))
                            .test_support()
                            .role(Role::RadioGroup)
                            .aria_label(format!(
                                "Billing, {}",
                                match self.billing {
                                    Billing::Monthly => "monthly",
                                    Billing::Yearly => "yearly",
                                }
                            ))
                            // One Tab stop: the arrows, Home and End pick.
                            .track_focus(&self.focus)
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                if !this.focus.is_focused(window)
                                    || event.keystroke.modifiers.modified()
                                {
                                    return;
                                }
                                // The arrows go round, as in any radio
                                // group; Home and End jump to the ends.
                                let other = match this.billing {
                                    Billing::Monthly => Billing::Yearly,
                                    Billing::Yearly => Billing::Monthly,
                                };
                                let billing = match event.keystroke.key.as_str() {
                                    "left" | "up" | "right" | "down" => other,
                                    "home" => Billing::Monthly,
                                    "end" => Billing::Yearly,
                                    _ => return,
                                };
                                this.set_billing(billing, cx);
                                cx.stop_propagation();
                            }))
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .p(px(2.))
                            .rounded(corner::lg(cx))
                            .bg(look::ink::wash(cx))
                            .child(monthly)
                            .child(yearly),
                    ),
            )
            .when(self.plans.is_empty(), |d| {
                d.child(
                    div()
                        .text_center()
                        .text_body()
                        .text_color(look::ink::subtle(cx))
                        .child("No plans to show yet."),
                )
            })
            .child(v_flex().gap(px(10.)).children(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saving_is_the_best_any_plan_gets() {
        let plans = vec![
            PricingPlan::new("a", "A", Some(30.), Some(24.)),
            PricingPlan::new("b", "B", Some(99.), Some(79.)),
            PricingPlan::new("c", "C", None, None),
        ];
        assert_eq!(best_saving(&plans), Some(20));
        let flat = vec![PricingPlan::new("a", "A", Some(30.), Some(30.))];
        assert_eq!(best_saving(&flat), None);
    }

    #[test]
    fn prices_show_cents_only_when_they_have_them() {
        assert_eq!(price_text(Some(24.), "$"), "$24");
        assert_eq!(price_text(Some(1299.5), "EUR"), "€1,299.50");
        assert_eq!(price_text(Some(18.), "CHF"), "CHF 18");
        assert_eq!(price_text(None, "$"), "Custom");
    }

    #[test]
    fn each_plan_prices_its_billing() {
        let plan = PricingPlan::new("a", "A", Some(30.), Some(24.));
        assert_eq!(plan.price(Billing::Monthly), Some(30.));
        assert_eq!(plan.price(Billing::Yearly), Some(24.));
    }
}
