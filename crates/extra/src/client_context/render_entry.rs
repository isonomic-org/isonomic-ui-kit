use super::*;

impl ClientContext {
    pub(super) fn render_note_body(
        &self,
        owner: &str,
        text: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let chip = theme.info.opacity(0.14);
        let (hover, held) = isonomic_ui::component::press_fills(chip, cx);
        h_flex()
            .flex_wrap()
            .items_center()
            .text_body()
            .text_color(look::ink::strong(cx))
            .children(
                pieces(text)
                    .into_iter()
                    .enumerate()
                    .flat_map(|(ix, (report, run))| {
                        if report {
                            let jump = run.clone();
                            vec![
                                h_flex()
                                    .id(self.key(format!("chip-{owner}-{ix}")))
                                    .role(Role::Link)
                                    .aria_label(format!("Open {run}"))
                                    .key_stop(cx)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .active(move |s| s.bg(held))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_report_named(&jump, cx)
                                    }))
                                    .h(px(20.))
                                    .mx(px(2.))
                                    .pl(px(5.))
                                    .pr(px(6.))
                                    .gap(px(4.))
                                    .rounded(corner::sm(cx))
                                    .bg(chip)
                                    .text_color(crate::common::readable(theme.info, chip, cx))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(
                                        Icon::new(AssetIcon::Document)
                                            .size(px(12.))
                                            .text_color(theme.info),
                                    )
                                    .child(run)
                                    .into_any_element(),
                            ]
                        } else {
                            run.split_inclusive(' ')
                                .map(|word| {
                                    div()
                                        .whitespace_nowrap()
                                        .child(word.to_string())
                                        .into_any_element()
                                })
                                .collect()
                        }
                    }),
            )
            .into_any_element()
    }

    pub(super) fn render_entry(
        &self,
        entry: &ContextEntry,
        last: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = self.key(format!("entry-{}", entry.id));
        let (hover, on_hover) = look::tracked_hover(key.clone(), true, window, cx);
        let strong = look::ink::strong(cx);
        let muted = look::ink::muted(cx);
        let name = |text: SharedString| {
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(strong)
                .child(text)
        };
        let reference = |text: SharedString| {
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(strong)
                .underline()
                .child(text)
        };
        let mut line = h_flex().flex_wrap().gap(px(4.)).text_color(muted);
        let spoken;
        match entry.kind {
            EntryKind::Note => {
                line = line.child(name(entry.who.clone())).child("added context");
                spoken = format!("{} added context, {}", entry.who, entry.when);
            }
            EntryKind::Report => {
                let report = entry.target.clone().unwrap_or_default();
                let jump = report.clone();
                line =
                    line.child(name(entry.who.clone()))
                        .child("generated")
                        .child(
                            reference(report.clone())
                                .id(self.key(format!("ref-{}", entry.id)))
                                .rounded(corner::xs(cx))
                                .cursor_pointer()
                                .press_tint(cx)
                                .role(Role::Link)
                                .aria_label(format!("Open {report}"))
                                .key_stop(cx)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_report_named(&jump, cx)
                                })),
                        );
                spoken = format!("{} generated {report}, {}", entry.who, entry.when);
            }
            EntryKind::Files => {
                line = line.child(name(entry.who.clone())).child("added");
                for (i, file) in entry.files.iter().enumerate() {
                    if i > 0 {
                        line = line.child(if i + 1 == entry.files.len() {
                            "and"
                        } else {
                            ","
                        });
                    }
                    // A file wears its type's colour: red for a PDF,
                    // green for a spreadsheet, quiet for anything else.
                    let lower = file.to_lowercase();
                    let (glyph, tint) = if lower.ends_with(".pdf") {
                        (AssetIcon::DocumentPdf, cx.theme().danger)
                    } else if [".xlsx", ".xls", ".csv"]
                        .iter()
                        .any(|ext| lower.ends_with(ext))
                    {
                        (AssetIcon::DataTable, cx.theme().success)
                    } else {
                        (AssetIcon::Document, muted)
                    };
                    line = line.child(
                        h_flex()
                            .gap(px(4.))
                            .child(Icon::new(glyph).size(px(12.)).text_color(tint))
                            .child(reference(file.clone())),
                    );
                }
                spoken = format!(
                    "{} added {}, {}",
                    entry.who,
                    entry.files.join(", "),
                    entry.when
                );
            }
            EntryKind::Source => {
                let source = entry.target.clone().unwrap_or_default();
                line = line.child("Connected").child(name(source.clone()));
                spoken = format!("Connected {source}, {}", entry.when);
            }
        }
        let remove_id = entry.id.clone();
        h_flex()
            .id(key)
            .test_support()
            .role(Role::ListItem)
            .aria_label(spoken)
            .items_start()
            .gap(px(12.))
            .on_hover(on_hover)
            .child(
                v_flex().flex_none().items_center().self_stretch().child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(corner::lg(cx))
                        .bg(Self::card_fill(cx))
                        .shadow(look::surface::resting(cx))
                        .child(
                            Icon::new(entry.kind.icon())
                                .size(px(14.))
                                .text_color(look::ink::icon(cx)),
                        ),
                ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .pt(px(4.))
                    .pb(px(if last { 0. } else { 16. }))
                    .child(
                        h_flex()
                            .items_start()
                            .gap(px(8.))
                            .text_body()
                            .when(!entry.who.is_empty(), |d| {
                                d.child(Avatar::new().name(entry.who.clone()).with_size(px(20.)))
                            })
                            .child(
                                line.child(
                                    div()
                                        .ml(px(4.))
                                        .text_size(px(12.))
                                        .text_color(look::ink::subtle(cx))
                                        .child(entry.when.clone()),
                                )
                                .flex_1()
                                .min_w_0(),
                            )
                            .when(entry.kind == EntryKind::Note, |d| {
                                d.child(
                                    div().opacity(hover).child(
                                        Button::new(self.key(format!("remove-{}", entry.id)))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(AssetIcon::Close))
                                            .accessibility_label("Remove note")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.entries.retain(|e| e.id != remove_id);
                                                cx.emit(ClientContextEvent::Removed(
                                                    remove_id.clone(),
                                                ));
                                                cx.notify();
                                            })),
                                    ),
                                )
                            }),
                    )
                    .children(entry.body.as_ref().map(|b| {
                        div()
                            .mt(px(2.))
                            .child(self.render_note_body(&entry.id, b, cx))
                    })),
            )
            .into_any_element()
    }

    /// The search and the kind filter, on the tab row's end.
    pub(super) fn render_find(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().downgrade();
        let kind = self.kind;
        h_flex()
            .gap(px(8.))
            .child(
                div().w(px(180.)).min_w_0().child(
                    Input::new(&self.search)
                        .id(self.key("find"))
                        .accessibility_label("Find in context")
                        .small()
                        .prefix(
                            Icon::new(AssetIcon::Search)
                                .size(px(14.))
                                .text_color(look::ink::icon(cx)),
                        ),
                ),
            )
            .child(
                Button::new(self.key("kind"))
                    .small()
                    .outline()
                    .icon(Icon::new(AssetIcon::Filter))
                    .label(kind.map_or("All", |k| k.plural()))
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        let choices = [
                            None,
                            Some(EntryKind::Note),
                            Some(EntryKind::Report),
                            Some(EntryKind::Files),
                            Some(EntryKind::Source),
                        ];
                        for choice in choices {
                            let entity = entity.clone();
                            menu = menu.item(
                                PopupMenuItem::new(choice.map_or("All", |k| k.plural()))
                                    .id(SharedString::from(format!(
                                        "kind-{}",
                                        choice.map_or("all", |k| k.plural())
                                    )))
                                    .checked(kind == choice)
                                    .on_click(move |_, _, cx| {
                                        _ = entity.update(cx, |this, cx| {
                                            this.kind = choice;
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        menu
                    }),
            )
            .into_any_element()
    }
}
