use super::*;

impl Render for HorizontalScrollAreaTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(100.)).h(px(40.)).child(horizontal_scroll_area(
            "horizontal-scroll-area",
            &self.scroll_handle,
            &Default::default(),
            div().w(px(300.)).h(px(40.)),
        ))
    }
}

impl Render for ListWithHorizontalAreaTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scroll_handle = self.scroll_handle.clone();
        let mut root = div().w(px(100.)).h(px(100.)).child(
            list(self.list_state.clone(), move |ix, _, _| {
                if ix == 0 {
                    horizontal_scroll_area(
                        "horizontal-scroll-area",
                        &scroll_handle,
                        &Default::default(),
                        div().w(px(300.)).h(px(40.)),
                    )
                    .into_any_element()
                } else {
                    div().w(px(100.)).h(px(40.)).into_any_element()
                }
            })
            .w_full()
            .h_full(),
        );
        if self.occluded {
            // An overlay above the list, like an open dialog or menu.
            root = root.child(div().absolute().top_0().left_0().size_full().occlude());
        }
        root
    }
}

impl Render for ListWithFittingAreaTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(100.)).h(px(100.)).child(
            list(self.0.clone(), |ix, _, _| {
                if ix == 0 {
                    horizontal_scroll_area(
                        "fitting-area",
                        &ScrollHandle::new(),
                        &Default::default(),
                        div().w(px(50.)).h(px(40.)),
                    )
                    .into_any_element()
                } else {
                    div().w(px(100.)).h(px(40.)).into_any_element()
                }
            })
            .w_full()
            .h_full(),
        )
    }
}

impl Render for ListWithVerticalMaskTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("outer")
            .w(px(100.))
            .h(px(100.))
            .overflow_y_scroll()
            .track_scroll(&self.outer_handle)
            .child(
                div().w_full().h(px(400.)).child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(80.))
                        .overflow_hidden()
                        .child(
                            list(self.list_state.clone(), |_, _, _| {
                                div().w_full().h(px(40.)).into_any_element()
                            })
                            .w_full()
                            .h_full(),
                        )
                        .child(ScrollableMask::new(Axis::Vertical, &self.list_state)),
                ),
            )
    }
}

impl Render for NestedVerticalScrollTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("outer")
            .w(px(100.))
            .h(px(100.))
            .overflow_y_scroll()
            .track_scroll(&self.outer_handle)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(60.))
                    .child(
                        div()
                            .id("inner")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.inner_handle)
                            .child(div().w_full().h(self.inner_content_height)),
                    )
                    .child(ScrollableMask::new(Axis::Vertical, &self.inner_handle)),
            )
            .child(div().w_full().h(px(400.)))
    }
}

impl Render for ListWithVerticalAreaTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scroll_handle = self.scroll_handle.clone();
        div().w(px(100.)).h(px(100.)).child(
            list(self.list_state.clone(), move |ix, _, _| {
                if ix == 0 {
                    div()
                        .relative()
                        .w_full()
                        .h(px(60.))
                        .child(
                            div()
                                .id("inner")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&scroll_handle)
                                .child(div().w_full().h(px(300.))),
                        )
                        .child(ScrollableMask::new(Axis::Vertical, &scroll_handle))
                        .into_any_element()
                } else {
                    div().w(px(100.)).h(px(40.)).into_any_element()
                }
            })
            .w_full()
            .h_full(),
        )
    }
}

impl Render for VerticalWheelTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("page")
            .w(px(100.))
            .h(px(60.))
            .overflow_y_scroll()
            .track_scroll(&self.page)
            .child(
                div()
                    .relative()
                    .w(px(100.))
                    .h(px(40.))
                    .child(
                        div()
                            .id("strip")
                            .size_full()
                            .flex()
                            .overflow_x_scroll()
                            .restrict_scroll_to_axis()
                            .track_scroll(&self.strip)
                            .child(div().flex_none().w(px(300.)).h(px(40.))),
                    )
                    .child(ScrollableMask::vertical_wheel(&self.strip)),
            )
            .child(div().h(px(200.)))
    }
}
