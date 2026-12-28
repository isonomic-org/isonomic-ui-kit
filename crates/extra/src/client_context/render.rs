use super::*;

impl EventEmitter<ClientContextEvent> for ClientContext {}

impl Focusable for ClientContext {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ClientContext {
    pub(super) fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("cctx-{}-{part}", self.id).into())
    }
}

impl Render for ClientContext {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.width.get();
        let four = width == 0. || width >= FOUR_ACROSS;
        let measured = self.width.clone();
        let ruler_entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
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
        self.ensure_stops(cx);
        let head = self.render_head(cx);
        let find = self.render_find(cx);
        let figures = self.render_figures(four, window, cx);
        let body = match self.tab {
            ClientTab::Context => self.render_context(window, cx),
            ClientTab::Reports => self.render_reports(window, cx),
            ClientTab::Financials => self.render_financials(cx),
            ClientTab::Settings => self.render_settings(cx),
        };
        let entity = cx.entity().downgrade();
        let (_, tab_held) = isonomic_ui::component::press_fills(cx.theme().transparent, cx);
        let selected = ClientTab::ALL
            .iter()
            .position(|t| *t == self.tab)
            .unwrap_or(0);
        v_flex()
            .id(self.key("root"))
            .track_focus(&self.focus)
            // Escape lets go of a picked figure, then clears the search, then
            // steps out of the figure strip.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                if this.picked.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                } else if !this.search.read(cx).value().is_empty() {
                    cx.stop_propagation();
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    cx.notify();
                } else if this.fig_focus.is_focused(window) {
                    // Then it steps out of the figure strip.
                    cx.stop_propagation();
                    this.focus.focus(window, cx);
                    cx.notify();
                }
            }))
            .role(Role::Group)
            .aria_label(format!("{} workspace", self.client.name))
            .relative()
            .w_full()
            .gap(px(16.))
            .child(ruler)
            .child(head)
            .child(figures)
            .child(
                v_flex()
                    .p(px(12.))
                    .rounded(corner::xl(cx))
                    .bg(Self::card_fill(cx))
                    .shadow(look::surface::resting(cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(
                                TabBar::new(self.key("tabs"))
                                    .segmented()
                                    .small()
                                    .activate_on_focus(true)
                                    .selected_index(selected)
                                    .children(ClientTab::ALL.map(|t| {
                                        Tab::new().label(t.word()).active(move |s| s.bg(tab_held))
                                    }))
                                    .on_click(move |ix: &usize, _, cx| {
                                        let tab = ClientTab::ALL[*ix];
                                        _ = entity.update(cx, |this, cx| this.set_tab(tab, cx));
                                    }),
                            )
                            .child(div().flex_1())
                            .when(self.tab == ClientTab::Context, |d| d.child(find)),
                    )
                    .child(div().pt(px(16.)).px(px(4.)).pb(px(4.)).child(body)),
            )
    }
}
