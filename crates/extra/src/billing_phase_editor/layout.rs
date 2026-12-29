use super::*;

impl EventEmitter<BillingPhaseEvent> for BillingPhaseEditor {}

impl BillingPhaseEditor {
    pub(super) fn edit(&mut self, field: &Field, text: &str, cx: &mut Context<Self>) {
        let mut valid = true;
        match field {
            Field::Start(phase) => {
                if let Some(phase) = self.phase_mut(phase) {
                    phase.start = text.trim().to_string().into();
                }
            }
            Field::Minimum(phase) => match parse_cents(text) {
                Some(cents) => {
                    if let Some(phase) = self.phase_mut(phase) {
                        phase.minimum_cents = cents;
                    }
                }
                None => valid = false,
            },
            Field::ItemName(phase, item) => {
                if let Some(item) = self.item_mut(phase, item) {
                    item.name = text.trim().to_string().into();
                }
            }
            Field::ItemPrice(phase, item) => match parse_cents(text) {
                Some(cents) => {
                    if let Some(item) = self.item_mut(phase, item) {
                        item.unit_cents = cents;
                    }
                }
                None => valid = false,
            },
        }
        self.invalid.retain(|bad| bad != field);
        if !valid {
            self.invalid.push(field.clone());
        }
        self.changed(cx);
    }

    pub(super) fn input(&self, field: &Field) -> Option<Input> {
        let bad = self.invalid.contains(field);
        self.inputs
            .get(field)
            .map(|input| Input::new(input).invalid(bad))
    }

    /// Whether the field is being typed in.
    pub(super) fn has_caret(&self, field: &Field, window: &Window, cx: &App) -> bool {
        self.inputs
            .get(field)
            .is_some_and(|state| state.read(cx).focus_handle(cx).is_focused(window))
    }

    /// A borderless field in a product line, in a cell that tints under the
    /// pointer and takes the pressed fill while it holds the caret, as the
    /// boxed fields do with their edge.
    pub(super) fn bare_field(
        &self,
        id: impl Into<ElementId>,
        field: &Field,
        input: Input,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let focused = self.has_caret(field, window, cx);
        div()
            .id(id.into())
            .px_1()
            .mx_neg_1()
            .rounded(cx.theme().radius)
            .field_well(cx.theme().transparent, focused, cx)
            .child(input.appearance(false))
    }
}

impl BillingPhaseEditor {
    pub(super) fn product_row(
        &self,
        phase: &BillingPhase,
        item: &LineItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let line = theme.border;
        let pid = phase.id.clone();
        let iid = item.id.clone();
        let key = format!("{pid}-{iid}");
        let named = if item.name.is_empty() {
            "product".to_string()
        } else {
            item.name.to_string()
        };
        let repeats_open = self.menu == Some(Menu::Repeats(iid.clone()));
        let billing_open = self.menu == Some(Menu::Cadence(iid.clone()));

        let (p, i) = (pid.clone(), iid.clone());
        let repeats = div()
            .relative()
            .child(
                div()
                    .id(SharedString::from(format!("{key}-repeats")))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .h(px(28.))
                    .px_2()
                    .rounded(corner::md(cx))
                    .cursor_pointer()
                    .press_tint(cx)
                    .key_stop(cx)
                    .role(Role::ComboBox)
                    .aria_label(format!(
                        "How often {named} repeats: {}",
                        item.repeats.label()
                    ))
                    .aria_expanded(repeats_open)
                    .text_color(quiet)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_menu(Menu::Repeats(i.clone()), cx)
                    }))
                    .child(Icon::new(Glyph::Repeat).xsmall())
                    .child(
                        div()
                            .text_color(theme.foreground)
                            .child(item.repeats.label()),
                    )
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .when(repeats_open, |this| {
                let choices = Repeats::ALL
                    .into_iter()
                    .map(|choice| {
                        let (p, i) = (p.clone(), iid.clone());
                        let act: Box<dyn Fn(&mut Self, &mut Context<Self>)> =
                            Box::new(move |this, cx| this.set_repeats(&p, &i, choice, cx));
                        (choice.label().into(), choice == item.repeats, act)
                    })
                    .collect();
                this.child(self.menu_list(
                    format!("{key}-repeats-menu").into(),
                    "Repeats",
                    150.,
                    choices,
                    cx,
                ))
            });

        let (p, i) = (pid.clone(), iid.clone());
        let billing = div()
            .relative()
            .child(
                div()
                    .id(SharedString::from(format!("{key}-billing")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(22.))
                    .px_1p5()
                    .rounded(corner::sm(cx))
                    .cursor_pointer()
                    .press_tint(cx)
                    .key_stop(cx)
                    .role(Role::ComboBox)
                    .aria_label(format!(
                        "When {named} is billed: {}",
                        if item.in_advance {
                            "in advance"
                        } else {
                            "in arrears"
                        }
                    ))
                    .aria_expanded(billing_open)
                    .text_caption()
                    .text_color(quiet)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_menu(Menu::Cadence(i.clone()), cx)
                    }))
                    .child(if item.in_advance {
                        "Billed in advance"
                    } else {
                        "Billed in arrears"
                    })
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .when(billing_open, |this| {
                let choices = [(true, "In advance"), (false, "In arrears")]
                    .into_iter()
                    .map(|(advance, label)| {
                        let (p, i) = (p.clone(), iid.clone());
                        let act: Box<dyn Fn(&mut Self, &mut Context<Self>)> =
                            Box::new(move |this, cx| this.set_billing(&p, &i, advance, cx));
                        (label.into(), advance == item.in_advance, act)
                    })
                    .collect();
                this.child(self.menu_list(
                    format!("{key}-billing-menu").into(),
                    "Billed",
                    140.,
                    choices,
                    cx,
                ))
            });

        let (p, i) = (pid.clone(), iid.clone());
        h_flex()
            .group("billing-line")
            .gap_2()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(line)
            .child(
                div().flex_1().min_w_0().children(
                    self.input(&Field::ItemName(pid.clone(), iid.clone()))
                        .map(|input| {
                            self.bare_field(
                                SharedString::from(format!("{key}-name-cell")),
                                &Field::ItemName(pid.clone(), iid.clone()),
                                input.accessibility_label("Product name"),
                                window,
                                cx,
                            )
                        }),
                ),
            )
            .child(div().w(px(150.)).flex_none().child(repeats))
            .child(
                v_flex()
                    .w(px(196.))
                    .flex_none()
                    .items_end()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(div().w(px(108.)).children(
                                self.input(&Field::ItemPrice(pid.clone(), iid.clone())).map(
                                    |input| {
                                        self.bare_field(
                                            SharedString::from(format!("{key}-price-cell")),
                                            &Field::ItemPrice(pid, iid),
                                            input
                                                .prefix(div().child(self.currency.clone()))
                                                .accessibility_label(format!("Price of {named}")),
                                            window,
                                            cx,
                                        )
                                    },
                                ),
                            ))
                            .child(div().text_color(quiet).child(if item.quantity == 1 {
                                format!("/ {}", item.repeats.per())
                            } else {
                                format!("\u{d7} {} / {}", item.quantity, item.repeats.per())
                            })),
                    )
                    .child(billing),
            )
            .child(
                Button::new(SharedString::from(format!("{key}-remove")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    // Out of sight until the line is pointed at or the
                    // keyboard lands on it.
                    .opacity(0.)
                    .group_hover("billing-line", |style| style.opacity(1.))
                    .focus_visible(|style| style.opacity(1.))
                    .accessibility_label(format!("Remove {named}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_item(&p, &i, cx))),
            )
            .into_any_element()
    }

    pub(super) fn adjustment_row(
        &self,
        key: String,
        label: &'static str,
        control: impl IntoElement,
        effect: String,
        on_remove: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        h_flex()
            .gap_2()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .w(px(96.))
                    .text_color(theme.muted_foreground)
                    .child(label),
            )
            .child(control)
            .child(div().flex_1())
            .child(div().font_medium().child(effect))
            .child(
                Button::new(SharedString::from(format!("{key}-remove")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .accessibility_label(format!("Remove {}", label.to_lowercase()))
                    .on_click(cx.listener(move |this, _, window, cx| on_remove(this, window, cx))),
            )
            .into_any_element()
    }
}
