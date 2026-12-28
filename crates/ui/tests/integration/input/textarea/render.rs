use super::*;

impl Render for Composer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            Textarea::new(&self.text)
                .w_full()
                .when_some(self.height, |input, height| input.h(height)),
        )
    }
}

impl Render for RowCounts {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().children(
            [
                ("rows-one", &self.one),
                ("rows-two", &self.two),
                ("rows-five", &self.five),
            ]
            .map(|(id, state)| div().id(id).child(Textarea::new(state)).test_support()),
        )
    }
}

impl Render for PreferredRows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self
            .text
            .read(cx)
            .display_map()
            .wrap_row_count()
            .clamp(3, 12);
        div().size_full().flex().flex_col().child(
            div()
                .id("preferred-rows")
                .w_full()
                .h(px(rows as f32 * 24. + 32.))
                .min_h(px(0.))
                .flex_shrink(1.)
                .child(
                    Textarea::new(&self.text)
                        .w_full()
                        .h(isonomic_ui::relative(1.)),
                )
                .test_support(),
        )
    }
}

impl Render for ScrollingPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.page)
            .child(div().h(px(120.)))
            .child(Textarea::new(&self.text).h(px(160.)))
            .child(div().h(px(1200.)))
    }
}

impl Render for SingleLinePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.page)
            .child(div().h(px(120.)))
            .child(Input::new(&self.input).w(px(160.)))
            .child(div().h(px(1200.)))
    }
}
