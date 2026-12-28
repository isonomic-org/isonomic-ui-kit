use super::*;

impl Render for ScrollTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(20.)).child(
            ScrollBounce::new(
                "bounce",
                &self.handle,
                div()
                    .id("viewport")
                    .w(px(200.))
                    .h(px(200.))
                    .overflow_y_scroll()
                    .track_scroll(&self.handle)
                    .child(div().h(px(600.)).w_full()),
            )
            .enabled(self.enabled)
            .scroll_wheel(false),
        )
    }
}

impl Render for WheelViewport {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ScrollBounce::new(
            "wheel-bounce",
            &self.0,
            div()
                .id("wheel-viewport")
                .w(px(200.))
                .h(px(200.))
                .overflow_y_scroll()
                .track_scroll(&self.0)
                .child(div().h(self.1).w_full()),
        )
        .enabled(true)
        .scroll_wheel(true)
    }
}

impl Render for Nested {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ScrollBounce::new(
            "outer",
            &self.outer,
            div()
                .id("outer-viewport")
                .w(px(200.))
                .h(px(300.))
                .overflow_y_scroll()
                .track_scroll(&self.outer)
                .child(div().h(px(100.)).w_full())
                .child(
                    ScrollBounce::new(
                        "inner",
                        &self.inner,
                        div()
                            .id("inner-viewport")
                            .w(px(200.))
                            .h(px(100.))
                            .overflow_y_scroll()
                            .track_scroll(&self.inner)
                            .child(div().h(px(400.)).w_full()),
                    )
                    .enabled(self.inner_enabled),
                )
                .child(div().h(px(600.)).w_full()),
        )
        .enabled(true)
    }
}

impl Render for ListTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ScrollBounce::new(
            "bounce-list",
            &self.0,
            gpui::list(self.0.clone(), |_, _, _| {
                div().h(px(40.)).into_any_element()
            })
            .w(px(200.))
            .h(px(200.)),
        )
        .enabled(true)
        .scroll_wheel(false)
    }
}
