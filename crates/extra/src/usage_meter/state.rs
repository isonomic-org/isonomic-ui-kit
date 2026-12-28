use super::*;

impl UsagePart {
    /// Create a part with the amount it used.
    pub fn new(label: impl Into<SharedString>, amount: f64) -> Self {
        Self {
            label: label.into(),
            amount,
            color: None,
        }
    }

    /// Set the colour. Without one, parts get lighter tints of the accent and
    /// then grey, in order.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl UsageLimit {
    /// Create a limit with no cap.
    pub fn new(label: impl Into<SharedString>, used: f64) -> Self {
        Self {
            label: label.into(),
            used,
            cap: None,
            unit: None,
        }
    }

    /// Set the most the plan allows.
    pub fn cap(mut self, cap: f64) -> Self {
        self.cap = Some(cap);
        self
    }

    /// Set the unit shown after the cap, such as "GB".
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }
}

impl UsageModel {
    /// Create a model's line, with its tokens and cost on each day so far,
    /// oldest first.
    pub fn new(label: impl Into<SharedString>, days: impl IntoIterator<Item = (f64, f64)>) -> Self {
        Self {
            label: label.into(),
            days: days.into_iter().collect(),
            color: None,
        }
    }

    /// Set its colour. The theme's chart colours otherwise, in order.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl UsageHistory {
    /// Create a history over these days, named as they should be read
    /// ("Mar 3"). Days past the models' data are still to come.
    pub fn new(days: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        Self {
            days: days.into_iter().map(Into::into).collect(),
            models: Vec::new(),
            budget: None,
            currency: "$".into(),
            metric: UsageMetric::default(),
        }
    }

    /// Add a model. Up to five read well.
    pub fn model(mut self, model: UsageModel) -> Self {
        self.models.push(model);
        self
    }

    /// Set the spending budget for the whole period.
    pub fn budget(mut self, budget: f64) -> Self {
        self.budget = Some(budget);
        self
    }

    /// Set the sign written before money. "$" by default.
    pub fn currency(mut self, sign: impl Into<SharedString>) -> Self {
        self.currency = sign.into();
        self
    }

    /// Set what the bars count at first. Tokens by default.
    pub fn metric(mut self, metric: UsageMetric) -> Self {
        self.metric = metric;
        self
    }
}

impl UsageMeter {
    /// Create a meter for an allowance, counted in "credits" unless `unit`
    /// says otherwise.
    pub fn new(id: impl Into<ElementId>, allowance: f64) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Usage".into(),
            plan: None,
            renews_in: None,
            allowance,
            unit: "credits".into(),
            parts: Vec::new(),
            limits: Vec::new(),
            periods: Vec::new(),
            period: None,
            daily: Vec::new(),
            daily_label: "Each day".into(),
            warn_at: 0.8,
            action_label: "See plans".into(),
            low_action_label: "Top up".into(),
            on_period_change: None,
            on_action: None,
            history: None,
        }
    }

    /// Show tokens and cost over the days of the period, by model, against
    /// a budget.
    pub fn history(mut self, history: UsageHistory) -> Self {
        self.history = Some(history);
        self
    }

    /// Set the heading, such as the workspace name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Name the plan under the heading.
    pub fn plan(mut self, plan: impl Into<SharedString>) -> Self {
        self.plan = Some(plan.into());
        self
    }

    /// Say how long until the allowance starts over.
    pub fn renews_in(mut self, left: Duration) -> Self {
        self.renews_in = Some(left);
        self
    }

    /// Set what the allowance is counted in.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Add something the allowance went into. Up to five read well; group
    /// the small ones.
    pub fn part(mut self, part: UsagePart) -> Self {
        self.parts.push(part);
        self
    }

    /// Add another limit of the plan under the allowance.
    pub fn limit(mut self, limit: UsageLimit) -> Self {
        self.limits.push(limit);
        self
    }

    /// Offer a period to look at, by id and label. Pass the parts, days and
    /// limits of the chosen period along with `selected_period`.
    pub fn period(mut self, id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.periods.push((id.into(), label.into()));
        self
    }

    /// Mark the period the numbers belong to. The first one otherwise.
    pub fn selected_period(mut self, id: impl Into<SharedString>) -> Self {
        self.period = Some(id.into());
        self
    }

    /// Set the amount used on each day, oldest first. `None` is a day still
    /// to come.
    pub fn daily(mut self, days: impl IntoIterator<Item = Option<f64>>) -> Self {
        self.daily = days.into_iter().collect();
        self
    }

    /// Set the heading over the days.
    pub fn daily_label(mut self, label: impl Into<SharedString>) -> Self {
        self.daily_label = label.into();
        self
    }

    /// Set the share, from 0 to 1, where the allowance and the limits start
    /// to warn. 0.8 by default.
    pub fn warn_at(mut self, share: f32) -> Self {
        self.warn_at = share;
        self
    }

    /// Set the button's label while there is room left.
    pub fn action_label(mut self, label: impl Into<SharedString>) -> Self {
        self.action_label = label.into();
        self
    }

    /// Set the button's label once the allowance is low or used up.
    pub fn low_action_label(mut self, label: impl Into<SharedString>) -> Self {
        self.low_action_label = label.into();
        self
    }

    /// Run when another period is picked, with its id.
    pub fn on_period_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_period_change = Some(Rc::new(handler));
        self
    }

    /// Show the button, and run with the current level when it is pressed.
    pub fn on_action(
        mut self,
        handler: impl Fn(UsageLevel, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }
}

impl Styled for UsageMeter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
