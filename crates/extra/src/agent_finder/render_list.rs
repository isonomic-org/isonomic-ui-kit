use super::*;

impl AgentFinder {
    pub(super) fn render_list(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let text = look::ink::muted(cx);
        let quiet = theme.muted_foreground;
        let on = theme.info;
        let on_ink = theme.info_foreground;
        let zebra = theme
            .foreground
            .opacity(if theme.is_dark() { 0.035 } else { 0.028 });
        let hair = look::ink::hairline(cx);
        let is_focused = self.focus.is_focused(window);
        let rows = self.rows();

        let head_cell = |label: &'static str, first: bool, right: bool| {
            div()
                .px(px(14.))
                .when(first, |this| this.pl(px(28.)))
                .when(!first, |this| this.border_l(px(0.5)).border_color(hair))
                .when(right, |this| this.text_right())
                .truncate()
                .child(label)
        };
        let head = h_flex()
            .h(px(26.))
            .px(px(10.))
            .border_b(px(0.5))
            .border_color(look::ink::hairline(cx))
            .text_size(px(11.))
            .font_medium()
            .text_color(text)
            .child(head_cell("Name", true, false).flex_basis(relative(0.43)))
            .child(head_cell("Status", false, false).flex_basis(relative(0.16)))
            .child(head_cell("Model", false, false).flex_basis(relative(0.25)))
            .child(head_cell("Tokens", false, true).flex_basis(relative(0.16)));

        let mut lines: Vec<AnyElement> = Vec::new();
        for (ix, row) in rows.iter().enumerate() {
            let selected = self.selected.as_ref() == Some(&row.item);
            let (name, status_word, model, amount, status, folder, open, label, failed) =
                match &row.item {
                    FinderItem::Agent(id) => {
                        // The list is built from `self.agents` in this same render.
                        let agent = find(&self.agents, id).expect("listed agent exists");
                        (
                            agent.name.clone(),
                            SharedString::from(agent.status.word()),
                            agent.model.clone(),
                            agent.tokens.map(|t| SharedString::from(format_tokens(t))),
                            agent.status,
                            true,
                            self.open_rows.contains(id),
                            agent_name(agent),
                            false,
                        )
                    }
                    FinderItem::File(id) => {
                        // The list is built from `self.agents` in this same render.
                        let (file, _) = find_file(&self.agents, id).expect("listed file exists");
                        (
                            file.name.clone(),
                            file.kind_word(),
                            file.tool.clone(),
                            file.size.clone(),
                            FinderStatus::Idle,
                            false,
                            false,
                            file_name(file),
                            file.failed,
                        )
                    }
                };
            let key = match &row.item {
                FinderItem::Agent(id) | FinderItem::File(id) => id.clone(),
            };
            let turn = transition(
                ElementId::Name(format!("finder-tri-{key}").into()),
                if open { 0.25_f32 } else { 0. },
                over(160, ease_out()),
                window,
                cx,
            );
            let cell_ink = if selected { on_ink } else { text };
            let toggle = folder.then(|| {
                let this = cx.entity().downgrade();
                let key = key.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    _ = this.update(cx, |this, cx| {
                        if !this.open_rows.remove(&key) {
                            this.open_rows.insert(key.clone());
                        }
                        cx.notify();
                    });
                }
            });
            lines.push(
                h_flex()
                    .id(ElementId::Name(format!("finder-row-{key}").into()))
                    .test_support()
                    .role(Role::TreeItem)
                    .aria_label(label)
                    .aria_selected(selected)
                    .when(folder, |this| this.aria_expanded(open))
                    .h(px(24.))
                    .mx(px(10.))
                    .rounded(corner::sm(cx))
                    .text_caption()
                    .when(ix % 2 == 1, |this| this.bg(zebra))
                    .when(selected, |this| this.bg(on))
                    .when(!selected, |this| this.press_tint(cx))
                    .when(selected, |this| this.press_tint_on(on, cx))
                    .when(selected && is_focused, |this| {
                        this.border_2().border_color(theme.ring)
                    })
                    .pressable(true)
                    .on_click(self.item_click(row.item.clone(), cx))
                    .child(
                        h_flex()
                            .flex_basis(relative(0.43))
                            .min_w_0()
                            .gap(px(6.))
                            .pl(px(14. + 16. * row.depth as f32))
                            .pr(px(14.))
                            .text_color(if selected {
                                on_ink
                            } else if failed {
                                theme.danger
                            } else {
                                ink
                            })
                            .child(
                                div()
                                    .id(ElementId::Name(format!("finder-disclose-{key}").into()))
                                    .flex_none()
                                    .size(px(14.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(if selected { on_ink } else { quiet })
                                    .when_some(toggle, |this, toggle| {
                                        this.pressable(true)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(toggle)
                                            .child(
                                                Icon::new(AssetIcon::CaretRight)
                                                    .size(px(12.))
                                                    .rotate(percentage(turn)),
                                            )
                                    }),
                            )
                            .child(div().flex_none().w(px(16.)).flex().justify_center().map(
                                |this| match &row.item {
                                    FinderItem::Agent(_) => this.child(folder_art(16., None, cx)),
                                    FinderItem::File(id) => {
                                        // The list is built from `self.agents` in this same render.
                                        let (file, _) = find_file(&self.agents, id)
                                            .expect("listed file exists");
                                        this.child(document_art(file, 16., cx))
                                    }
                                },
                            ))
                            .child(div().min_w_0().truncate().child(name))
                            .children(tag(status, selected.then_some(on_ink), cx)),
                    )
                    .child(
                        div()
                            .flex_basis(relative(0.16))
                            .min_w_0()
                            .px(px(14.))
                            .truncate()
                            .text_color(cell_ink)
                            .child(status_word),
                    )
                    .child(
                        div()
                            .flex_basis(relative(0.25))
                            .min_w_0()
                            .px(px(14.))
                            .truncate()
                            .text_color(cell_ink)
                            .children(model),
                    )
                    .child(
                        div()
                            .flex_basis(relative(0.16))
                            .min_w_0()
                            .px(px(14.))
                            .text_right()
                            .truncate()
                            .text_color(cell_ink)
                            .children(amount),
                    )
                    .into_any_element(),
            );
        }
        v_flex()
            .size_full()
            .child(head)
            .child(
                v_flex()
                    .id("finder-list")
                    .role(Role::Tree)
                    .track_focus(&self.focus)
                    .aria_label(self.heading())
                    .pb(px(8.))
                    .children(lines),
            )
            .into_any_element()
    }
}
