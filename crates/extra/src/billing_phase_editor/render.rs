use super::*;

impl Repeats {
    /// The name shown in the table.
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::Monthly => "Monthly",
            Self::Quarterly => "Quarterly",
            Self::Yearly => "Yearly",
        }
    }
}

impl Render for BillingPhaseEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(phase) = self.phases.get(self.shown).cloned() else {
            return div().id("billing-phase-editor").into_any_element();
        };
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let ink = theme.foreground;
        let line = theme.border;
        let danger = theme.danger;
        let fill = theme.background;
        let radius = theme.radius_lg;
        let sign = self.currency.clone();
        let totals = phase.totals();
        let pid = phase.id.clone();
        let count = self.phases.len();
        let controls = self.phase_controls;
        let shown = self.shown;
        let bad = self.invalid.len();
        let discounting = phase.discount_percent > 0 || self.discounting.contains(&pid);
        let flooring = phase.minimum_cents > 0 || self.flooring.contains(&pid);
        let duration_open = self.menu == Some(Menu::Duration);
        let all: i64 = self.phases.iter().map(|phase| phase.totals().total).sum();

        // Header: title, then the phase line, with a pager when there are several.
        let pager = h_flex()
            .gap_0p5()
            .text_caption()
            .text_color(quiet)
            .when(controls && count > 1, |this| {
                this.child(
                    Button::new("phase-prev")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronLeft)
                        .accessibility_label("Previous phase")
                        .disabled(shown == 0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.show(shown.saturating_sub(1), cx)
                        })),
                )
                .child(format!("{} of {count}", shown + 1))
                .child(
                    Button::new("phase-next")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronRight)
                        .accessibility_label("Next phase")
                        .disabled(shown + 1 >= count)
                        .on_click(cx.listener(move |this, _, _, cx| this.show(shown + 1, cx))),
                )
                .child({
                    let remove = pid.clone();
                    Button::new("phase-remove")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Delete)
                        .accessibility_label(format!("Remove {}", phase.name))
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_phase(&remove, cx)))
                })
            })
            .when(controls, |this| {
                this.child(
                    Button::new("phase-add")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .accessibility_label("Add phase")
                        .on_click(cx.listener(|this, _, window, cx| this.add_phase(window, cx))),
                )
            });
        let header = v_flex()
            .gap_1()
            .px_4()
            .pt_4()
            .child(
                h_flex()
                    .justify_between()
                    .child(div().text_lg().font_medium().child(self.title.clone()))
                    .child(pager),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().font_medium().child(phase.name.clone()))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .text_color(quiet)
                            .child("\u{b7}")
                            .child(if phase.start.is_empty() {
                                "No start date".to_string()
                            } else {
                                readable_date(&phase.start)
                            })
                            .child(Icon::new(IconName::ArrowRight).xsmall())
                            .child(phase.duration()),
                    ),
            );

        // Start date and duration.
        let field_label = |text: &'static str| div().text_color(quiet).child(text);
        let duration_choices = DURATIONS
            .into_iter()
            .map(|length| {
                let p = pid.clone();
                let on = match length {
                    None => phase.milestone,
                    Some(months) => !phase.milestone && phase.months == months,
                };
                let act: Box<dyn Fn(&mut Self, &mut Context<Self>)> =
                    Box::new(move |this, cx| this.set_duration(&p, length, cx));
                (
                    SharedString::from(duration_label(length.is_none(), length.unwrap_or(1))),
                    on,
                    act,
                )
            })
            .collect();
        let duration =
            div()
                .relative()
                .child(
                    div()
                        .id("duration")
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(36.))
                        .px_3()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(line)
                        .bg(fill)
                        .cursor_pointer()
                        .press_tint_on(fill, cx)
                        .key_stop(cx)
                        .role(Role::ComboBox)
                        .aria_label(format!("Duration: {}", phase.duration()))
                        .aria_expanded(duration_open)
                        .on_click(
                            cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Duration, cx)),
                        )
                        .child(phase.duration())
                        .child(Icon::new(IconName::ChevronDown).small().text_color(quiet)),
                )
                .when(duration_open, |this| {
                    this.child(div().absolute().top(px(6.)).left_0().w_full().child(
                        self.menu_list(
                            "duration-menu".into(),
                            "Duration",
                            200.,
                            duration_choices,
                            cx,
                        ),
                    ))
                });
        let fields = h_flex()
            .gap_3()
            .px_4()
            .pt_3()
            .pb_4()
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .gap_1p5()
                    .child(field_label("Start date"))
                    .children(self.input(&Field::Start(pid.clone())).map(|input| {
                        let start = Field::Start(pid.clone());
                        // The box's own fill is laid on the well around it, so
                        // the well's tint shows through.
                        div()
                            .id(ElementId::Name(format!("start-{pid}").into()))
                            .rounded(cx.theme().radius)
                            .field_well(
                                cx.theme().background,
                                self.has_caret(&start, window, cx),
                                cx,
                            )
                            .child(
                                input
                                    .bg(cx.theme().transparent)
                                    .accessibility_label("Start date")
                                    .h(px(36.))
                                    .suffix(Icon::new(Glyph::Calendar).small().text_color(quiet)),
                            )
                    })),
            )
            .child(
                v_flex()
                    .flex_1()
                    .gap_1p5()
                    .child(field_label("Duration"))
                    .child(duration),
            );

        // The product table.
        let column = |text: &'static str| div().child(text);
        let table_head = h_flex()
            .gap_2()
            .px_4()
            .py_2()
            .border_t_1()
            .border_b_1()
            .border_color(line)
            .text_caption()
            .text_color(quiet)
            .child(column("NAME").flex_1())
            .child(column("REPEATS").w(px(150.)).flex_none())
            .child(column("PRICE").w(px(196.)).flex_none().text_right())
            .child(div().w(px(24.)).flex_none());
        let rows: Vec<_> = phase
            .items
            .iter()
            .map(|item| {
                self.product_row(&phase, item, window, cx)
                    .into_any_element()
            })
            .collect();
        let empty = phase.items.is_empty().then(|| {
            div()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(line)
                .text_color(quiet)
                .child("No products in this phase yet")
        });

        let discount = discounting.then(|| {
            let (down, up) = (pid.clone(), pid.clone());
            let remove = pid.clone();
            let stepper = h_flex()
                .gap_0p5()
                .child(
                    Button::new(SharedString::from(format!("{pid}-discount-down")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Minus)
                        .accessibility_label("Less discount")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.step_discount(&down, false, cx)),
                        ),
                )
                .child(
                    div()
                        .min_w(px(36.))
                        .text_center()
                        .font_medium()
                        .child(format!("{}%", phase.discount_percent)),
                )
                .child(
                    Button::new(SharedString::from(format!("{pid}-discount-up")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .accessibility_label("More discount")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.step_discount(&up, true, cx)),
                        ),
                );
            self.adjustment_row(
                format!("{pid}-discount"),
                "Discount",
                stepper,
                format!("-{sign}{}", money(totals.discount)),
                move |this, _, cx| this.remove_discount(&remove, cx),
                cx,
            )
        });
        let minimum = flooring.then(|| {
            let remove = pid.clone();
            let input = div()
                .w(px(132.))
                .children(self.input(&Field::Minimum(pid.clone())).map(|input| {
                    input
                        .small()
                        .prefix(div().child(sign.clone()))
                        .accessibility_label("Minimum for the phase")
                }));
            self.adjustment_row(
                format!("{pid}-minimum"),
                "Minimum",
                input,
                if totals.top_up > 0 {
                    format!("+{sign}{}", money(totals.top_up))
                } else {
                    "Met".to_string()
                },
                move |this, window, cx| this.remove_minimum(&remove, window, cx),
                cx,
            )
        });

        // Actions.
        let (add, disc, floor) = (pid.clone(), pid.clone(), pid.clone());
        let actions = h_flex()
            .gap_2()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(line)
            .child(
                Button::new("add-product")
                    .outline()
                    .small()
                    .icon(IconName::Plus)
                    .label("Add product")
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.add_item(&add, window, cx)),
                    ),
            )
            .child(div().flex_1())
            .when(!discounting, |this| {
                this.child(
                    Button::new("add-discount")
                        .outline()
                        .small()
                        .icon(Icon::new(Glyph::Percentage))
                        .label("Add discount")
                        .on_click(cx.listener(move |this, _, _, cx| this.add_discount(&disc, cx))),
                )
            })
            .when(!flooring, |this| {
                this.child(
                    Button::new("add-minimum")
                        .outline()
                        .small()
                        .icon(Icon::new(Glyph::Meter))
                        .label("Add minimum")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_minimum(&floor, window, cx)
                        })),
                )
            });

        // Footer: first invoice and the phase total.
        let figure = |label: &'static str, cents: i64| {
            h_flex()
                .gap_2()
                .items_baseline()
                .child(div().text_color(quiet).child(label))
                .child(
                    div()
                        .text_lg()
                        .font_medium()
                        .text_color(ink)
                        .child(format!("{sign}{}", money(cents))),
                )
        };
        let footer = v_flex()
            .gap_1()
            .px_4()
            .py_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(figure("First invoice", totals.first_invoice))
                    .child(figure("Phase total", totals.total)),
            )
            .when(count > 1 || bad > 0, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .text_caption()
                        .text_color(quiet)
                        .when(bad > 0, |this| {
                            this.child(
                                h_flex()
                                    .gap_1()
                                    .text_color(danger)
                                    .child(Icon::new(IconName::TriangleAlert).xsmall())
                                    .child(if bad == 1 {
                                        "One amount isn't a number; its last good value is used"
                                            .to_string()
                                    } else {
                                        format!(
                                            "{bad} amounts aren't numbers; their last good values are used"
                                        )
                                    }),
                            )
                        })
                        .child(div().flex_1())
                        .when(controls && count > 1, |this| {
                            this.child(format!("All {count} phases {sign}{}", money(all)))
                        }),
                )
            });

        v_flex()
            .id("billing-phase-editor")
            .w_full()
            .max_w(px(600.))
            .rounded(radius)
            .bg(fill)
            .shadow(resting_shadow(cx))
            .text_body()
            .text_color(ink)
            .line_height(relative(1.45))
            .on_key_down(
                cx.listener(|this, event: &isonomic_ui::KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" && this.menu.is_some() {
                        this.menu = None;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .escape_lets_go()
            .child(header)
            .child(fields)
            .child(table_head)
            .children(rows)
            .children(empty)
            .children(discount)
            .children(minimum)
            .child(actions)
            .child(footer)
            .into_any_element()
    }
}
