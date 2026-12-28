use super::*;

impl Repeats {
    /// Every choice, in menu order.
    pub const ALL: [Repeats; 4] = [Self::Once, Self::Monthly, Self::Quarterly, Self::Yearly];

    /// What one price covers, after "/".
    pub fn per(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Monthly => "month",
            Self::Quarterly => "quarter",
            Self::Yearly => "year",
        }
    }

    /// How many months one period lasts, or none for a one-off.
    pub fn months(self) -> Option<u32> {
        match self {
            Self::Once => None,
            Self::Monthly => Some(1),
            Self::Quarterly => Some(3),
            Self::Yearly => Some(12),
        }
    }
}

impl LineItem {
    /// Create an item billed monthly, in advance.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        quantity: u32,
        unit_cents: i64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            quantity,
            unit_cents,
            repeats: Repeats::Monthly,
            in_advance: true,
        }
    }

    /// Set how often it is billed.
    pub fn repeats(mut self, repeats: Repeats) -> Self {
        self.repeats = repeats;
        self
    }

    /// Bill each period at its end.
    pub fn in_arrears(mut self) -> Self {
        self.in_advance = false;
        self
    }

    /// What one billing of it comes to, in cents.
    pub fn amount(&self) -> i64 {
        self.unit_cents * self.quantity as i64
    }
}

impl BillingPhase {
    /// Create an empty phase that runs for some months.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        start: impl Into<SharedString>,
        months: u32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            start: start.into(),
            months: months.max(1),
            milestone: false,
            items: Vec::new(),
            discount_percent: 0,
            minimum_cents: 0,
        }
    }

    /// Make the phase last until a milestone rather than a set time.
    pub fn milestone(mut self) -> Self {
        self.milestone = true;
        self
    }

    /// Add a product.
    pub fn item(mut self, item: LineItem) -> Self {
        self.items.push(item);
        self
    }

    /// Set the discount, in percent.
    pub fn discount(mut self, percent: u32) -> Self {
        self.discount_percent = percent.min(100);
        self
    }

    /// Set the least the phase bills, in cents.
    pub fn minimum(mut self, cents: i64) -> Self {
        self.minimum_cents = cents.max(0);
        self
    }

    /// How long it runs, in words: "Milestone" or "6 months".
    pub fn duration(&self) -> String {
        duration_label(self.milestone, self.months)
    }

    /// How many times an item is billed over the phase.
    pub fn times(&self, item: &LineItem) -> i64 {
        match item.repeats.months() {
            None => 1,
            Some(_) if self.milestone => 1,
            Some(period) => self.months.max(1).div_ceil(period) as i64,
        }
    }

    /// What the phase bills, on its first invoice and over its length.
    pub fn totals(&self) -> PhaseTotals {
        let percent = self.discount_percent.min(100) as i64;
        let less = |cents: i64| cents - cents * percent / 100;
        let subtotal: i64 = self
            .items
            .iter()
            .map(|item| item.amount() * self.times(item))
            .sum();
        let discount = subtotal * percent / 100;
        let after = subtotal - discount;
        let top_up = (self.minimum_cents - after).max(0);
        let monthly: i64 = self
            .items
            .iter()
            .filter_map(|item| item.repeats.months().map(|m| item.amount() / m as i64))
            .sum();
        let first: i64 = self
            .items
            .iter()
            .filter(|item| item.repeats == Repeats::Once || item.in_advance)
            .map(LineItem::amount)
            .sum();
        PhaseTotals {
            subtotal,
            discount,
            top_up,
            monthly: less(monthly),
            first_invoice: less(first),
            total: after + top_up,
        }
    }
}

impl BillingPhaseEditor {
    /// Create an editor for these phases.
    pub fn new(phases: Vec<BillingPhase>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut editor = Self {
            phases: Vec::new(),
            title: "Create a billing schedule".into(),
            currency: "$".into(),
            shown: 0,
            phase_controls: true,
            menu: None,
            discounting: HashSet::new(),
            flooring: HashSet::new(),
            inputs: HashMap::new(),
            invalid: Vec::new(),
            made: 0,
            _subscriptions: Vec::new(),
        };
        editor.set_phases(phases, window, cx);
        editor
    }

    /// Set the heading. "Create a billing schedule" by default.
    pub fn set_title(&mut self, title: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.title = title.into();
        cx.notify();
    }

    /// Show or hide the header's phase controls: the pager, remove and add
    /// phase, and the all-phases total. On by default; off, the editor
    /// edits the shown phase alone.
    pub fn set_phase_controls(&mut self, show: bool, cx: &mut Context<Self>) {
        self.phase_controls = show;
        cx.notify();
    }

    /// Show this currency sign before amounts. "$" by default.
    pub fn set_currency(&mut self, sign: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.currency = sign.into();
        cx.notify();
    }

    /// Replace the phases, such as after loading a saved plan.
    pub fn set_phases(
        &mut self,
        phases: Vec<BillingPhase>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.phases = phases;
        self.shown = 0;
        self.menu = None;
        self.inputs.clear();
        self.invalid.clear();
        self._subscriptions.clear();
        self.discounting.clear();
        self.flooring.clear();
        let phases = self.phases.clone();
        for phase in &phases {
            self.phase_fields(phase, window, cx);
        }
        cx.notify();
    }

    /// The phases as they now stand.
    pub fn phases(&self) -> &[BillingPhase] {
        &self.phases
    }

    /// Which phase the form shows.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// Show another phase.
    pub fn show(&mut self, ix: usize, cx: &mut Context<Self>) {
        let ix = ix.min(self.phases.len().saturating_sub(1));
        if ix != self.shown {
            self.shown = ix;
            self.menu = None;
            cx.notify();
        }
    }

    pub(super) fn phase_fields(
        &mut self,
        phase: &BillingPhase,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field(
            Field::Start(phase.id.clone()),
            &phase.start,
            "YYYY-MM-DD",
            window,
            cx,
        );
        let minimum = if phase.minimum_cents == 0 {
            String::new()
        } else {
            money(phase.minimum_cents)
        };
        self.field(
            Field::Minimum(phase.id.clone()),
            &minimum,
            "0.00",
            window,
            cx,
        );
        for item in &phase.items {
            self.item_fields(&phase.id, item, window, cx);
        }
    }

    pub(super) fn item_fields(
        &mut self,
        phase: &SharedString,
        item: &LineItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = Field::ItemName(phase.clone(), item.id.clone());
        let price = Field::ItemPrice(phase.clone(), item.id.clone());
        self.field(name, &item.name, "Product name", window, cx);
        self.field(price, &money(item.unit_cents), "0.00", window, cx);
    }

    pub(super) fn field(
        &mut self,
        field: Field,
        value: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = value.to_string();
        let placeholder = SharedString::from(placeholder.to_string());
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder(placeholder);
            input.set_value(value, window, cx);
            input
        });
        let key = field.clone();
        let subscription = cx.subscribe_in(&input, window, move |this, input, event, _, cx| {
            if let InputEvent::Change = event {
                let text = input.read(cx).value().to_string();
                this.edit(&key, &text, cx);
            }
        });
        self.inputs.insert(field, input);
        self._subscriptions.push(subscription);
    }

    pub(super) fn phase_mut(&mut self, id: &SharedString) -> Option<&mut BillingPhase> {
        self.phases.iter_mut().find(|phase| &phase.id == id)
    }

    pub(super) fn item_mut(
        &mut self,
        phase: &SharedString,
        item: &SharedString,
    ) -> Option<&mut LineItem> {
        self.phase_mut(phase)
            .and_then(|phase| phase.items.iter_mut().find(|i| &i.id == item))
    }

    pub(super) fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(BillingPhaseEvent::Changed(self.phases.clone()));
        cx.notify();
    }

    pub(super) fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = if self.menu.as_ref() == Some(&menu) {
            None
        } else {
            Some(menu)
        };
        cx.notify();
    }

    pub(super) fn set_duration(
        &mut self,
        phase: &SharedString,
        length: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        if let Some(phase) = self.phase_mut(phase) {
            match length {
                None => phase.milestone = true,
                Some(months) => {
                    phase.milestone = false;
                    phase.months = months.max(1);
                }
            }
        }
        self.changed(cx);
    }

    pub(super) fn set_repeats(
        &mut self,
        phase: &SharedString,
        item: &SharedString,
        repeats: Repeats,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        if let Some(item) = self.item_mut(phase, item) {
            item.repeats = repeats;
        }
        self.changed(cx);
    }

    pub(super) fn set_billing(
        &mut self,
        phase: &SharedString,
        item: &SharedString,
        in_advance: bool,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        if let Some(item) = self.item_mut(phase, item) {
            item.in_advance = in_advance;
        }
        self.changed(cx);
    }

    pub(super) fn step_discount(&mut self, phase: &SharedString, up: bool, cx: &mut Context<Self>) {
        if let Some(phase) = self.phase_mut(phase) {
            phase.discount_percent = if up {
                (phase.discount_percent + 5).min(100)
            } else {
                phase.discount_percent.saturating_sub(5)
            };
        }
        self.changed(cx);
    }

    pub(super) fn add_discount(&mut self, phase: &SharedString, cx: &mut Context<Self>) {
        self.discounting.insert(phase.clone());
        if let Some(phase) = self.phase_mut(phase)
            && phase.discount_percent == 0
        {
            phase.discount_percent = 10;
        }
        self.changed(cx);
    }

    pub(super) fn remove_discount(&mut self, phase: &SharedString, cx: &mut Context<Self>) {
        self.discounting.remove(phase);
        if let Some(phase) = self.phase_mut(phase) {
            phase.discount_percent = 0;
        }
        self.changed(cx);
    }

    pub(super) fn add_minimum(
        &mut self,
        phase: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.flooring.insert(phase.clone());
        if let Some(input) = self.inputs.get(&Field::Minimum(phase.clone())) {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    pub(super) fn remove_minimum(
        &mut self,
        phase: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.flooring.remove(phase);
        let field = Field::Minimum(phase.clone());
        self.invalid.retain(|bad| bad != &field);
        if let Some(phase) = self.phase_mut(phase) {
            phase.minimum_cents = 0;
        }
        if let Some(input) = self.inputs.get(&field) {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.changed(cx);
    }

    pub(super) fn add_item(
        &mut self,
        phase: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.made += 1;
        let item = LineItem::new(format!("new-{}", self.made), "", 1, 0);
        if let Some(target) = self.phase_mut(phase) {
            target.items.push(item.clone());
        }
        self.item_fields(phase, &item, window, cx);
        if let Some(input) = self
            .inputs
            .get(&Field::ItemName(phase.clone(), item.id.clone()))
        {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        self.changed(cx);
    }

    pub(super) fn remove_item(
        &mut self,
        phase: &SharedString,
        item: &SharedString,
        cx: &mut Context<Self>,
    ) {
        if let Some(target) = self.phase_mut(phase) {
            target.items.retain(|i| &i.id != item);
        }
        self.inputs
            .remove(&Field::ItemName(phase.clone(), item.clone()));
        self.inputs
            .remove(&Field::ItemPrice(phase.clone(), item.clone()));
        self.invalid
            .retain(|bad| bad != &Field::ItemPrice(phase.clone(), item.clone()));
        self.menu = None;
        self.changed(cx);
    }

    pub(super) fn add_phase(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.made += 1;
        let number = self.phases.len() + 1;
        let phase = BillingPhase::new(
            format!("phase-{}", self.made),
            format!("Phase {number}"),
            "",
            12,
        );
        self.phase_fields(&phase, window, cx);
        self.phases.push(phase);
        self.shown = self.phases.len() - 1;
        self.menu = None;
        self.changed(cx);
    }

    pub(super) fn remove_phase(&mut self, phase: &SharedString, cx: &mut Context<Self>) {
        if self.phases.len() < 2 {
            return;
        }
        self.phases.retain(|p| &p.id != phase);
        self.inputs.retain(|field, _| match field {
            Field::Start(id) | Field::Minimum(id) => id != phase,
            Field::ItemName(id, _) | Field::ItemPrice(id, _) => id != phase,
        });
        self.invalid.retain(|field| match field {
            Field::Start(id) | Field::Minimum(id) => id != phase,
            Field::ItemName(id, _) | Field::ItemPrice(id, _) => id != phase,
        });
        self.shown = self.shown.min(self.phases.len() - 1);
        self.menu = None;
        self.changed(cx);
    }
}

impl BillingPhaseEditor {
    /// A menu of choices below a trigger.
    pub(super) fn menu_list(
        &self,
        id: SharedString,
        name: &str,
        width: f32,
        choices: Vec<(
            SharedString,
            bool,
            Box<dyn Fn(&mut Self, &mut Context<Self>)>,
        )>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        v_flex()
            .id(id.clone())
            .absolute()
            .top(px(34.))
            .left_0()
            .w(px(width))
            .p_1()
            .popover_style(cx)
            .role(Role::Menu)
            .aria_label(name.to_string())
            .children(
                choices
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (label, on, act))| {
                        div()
                            .id(SharedString::from(format!("{id}-{ix}")))
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(px(28.))
                            .px_2()
                            .rounded(corner::sm(cx))
                            .cursor_pointer()
                            .press_tint(cx)
                            .key_stop_inside(cx)
                            .role(Role::MenuItemRadio)
                            .aria_label(label.clone())
                            .aria_selected(on)
                            .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
                            .child(
                                div().w(px(14.)).when(on, |this| {
                                    this.child(Icon::new(IconName::Check).xsmall())
                                }),
                            )
                            .child(label)
                    }),
            )
            .into_any_element()
    }
}
