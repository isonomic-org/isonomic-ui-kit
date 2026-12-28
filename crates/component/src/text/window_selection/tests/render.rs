use super::*;

impl IntoElement for PlainSelectableText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for PlainSelectableText {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.styled_text
            .request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.styled_text
            .prepaint(id, inspector_id, bounds, &mut (), window, cx);
        let hitbox = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
        self.selection.register(
            TextSelectionRegistration::new(hitbox.clone(), bounds)
                .with_document_order(self.document_order)
                .with_text_bounds(vec![bounds])
                .with_rendered_element(&self.selection, window, cx),
            window,
            cx,
        );
        hitbox
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled_text.layout().clone();
        self.selection.update_runs(
            &[TextSelectionRun::new(self.text.clone(), layout, bounds).with_document_order(0)],
            cx,
        );
        self.styled_text
            .paint(id, inspector_id, bounds, &mut (), &mut (), window, cx);
    }
}

impl Render for MixedAdapterView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .pt(px(10.))
            .child(div().h(px(40.)).child(PlainSelectableText::new(
                self.plain_selection.clone(),
                "Plain adapter",
            )))
            .child(
                div()
                    .h(px(40.))
                    .child(TextView::new(&self.text_view).selectable(true)),
            )
    }
}

impl Render for CrossRendererVirtualView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .pt(px(10.))
            .child(div().h(px(40.)).child(
                PlainSelectableText::new(self.top_selection.clone(), "Top plain").document_order(0),
            ))
            .child(
                div().h(px(80.)).child(
                    TextView::new(&self.text_view)
                        .selectable(true)
                        .scrollable(true)
                        .selection_format(self.format),
                ),
            )
            .child(
                div().h(px(40.)).child(
                    PlainSelectableText::new(self.bottom_selection.clone(), "Bottom plain")
                        .document_order(2),
                ),
            )
    }
}

impl Render for BaseOwnedTextViewSelection {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .pt(px(10.))
            .child(
                div()
                    .h(px(40.))
                    .child(TextView::new(&self.text_view).selectable(true)),
            )
    }
}

impl Render for ChatTestView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `track_focus` makes the root a focusable container, so GPUI's
        // focus-on-mouse-down marks every press inside it default-prevented.
        // Selection must still start from blank space here (regression
        // guard for `drag_from_blank_space_selects_views_below`), which the
        // `suppress_text_selection` mechanism guarantees because blank-space
        // presses never set that flag.
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .track_focus(&self.focus_handle)
            .size_full()
            .pt(self.top_offset)
            .child(
                div().h(px(40.)).child(
                    TextView::new(&self.first)
                        .selectable(true)
                        .style(self.first_style.clone()),
                ),
            )
            // A blank gap between the two views. It is not over any
            // TextView hitbox, so a press here exercises the blank-space
            // (proxy-anchored) endpoint path.
            .child(div().h(self.mid_gap))
            .child(
                div()
                    .h(px(40.))
                    .child(TextView::new(&self.second).selectable(self.second_selectable)),
            )
            // A 20px selection below the views that owns its press the way
            // Input/Button do: its bubble-phase handler sets the suppress
            // flag, so a press starting here must not start a selection.
            .child(
                div()
                    .h(px(20.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        GlobalState::suppress_text_selection(cx);
                    }),
            )
    }
}

impl Render for SourceTextViewTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .child(
                div().h(px(60.)).child(
                    TextView::new(&self.text_view)
                        .selectable(true)
                        .scrollable(true)
                        .selection_format(crate::text::SelectionFormat::Source),
                ),
            )
    }
}

impl Render for ScrollableTextViewTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .child(
                div().h(px(60.)).child(
                    TextView::new(&self.text_view)
                        .selectable(true)
                        .scrollable(true),
                ),
            )
    }
}

impl Render for AutoScrollTextViewTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .child(
                div()
                    .debug_selector(|| "scrollable-text-view".into())
                    .h(px(300.))
                    .overflow_hidden()
                    .child(
                        TextView::new(&self.text_view)
                            .flex_none()
                            .px_5()
                            .selectable(true)
                            .scrollable(true),
                    ),
            )
    }
}

/// The reader layout from the field report: a clipping row that centers a
/// vertically padded, full-height scrollable TextView. The list's edges
/// sit inside the padding, so a wheel event synthesized at the clipping
/// ancestor's edge misses the list hitbox; only the participant path
/// scrolls it.
impl Render for PaddedReaderAutoScrollTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .child(
                div()
                    .debug_selector(|| "reader".into())
                    .flex()
                    .flex_row()
                    .h(px(300.))
                    .min_w(px(0.))
                    .overflow_hidden()
                    .justify_center()
                    .child(
                        TextView::new(&self.text_view)
                            .scrollable(true)
                            .selectable(true)
                            .px_5()
                            .py_3()
                            .h_full()
                            .w_full()
                            .max_w(relative(0.85))
                            .mx_auto(),
                    ),
            )
    }
}

// A TextView taller than its clipping ancestor.
impl Render for ClippedReaderAutoScrollTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .child(
                div()
                    .debug_selector(|| "reader".into())
                    .flex()
                    .flex_row()
                    .h(px(300.))
                    .min_w(px(0.))
                    .overflow_hidden()
                    .justify_center()
                    .child(
                        TextView::new(&self.text_view)
                            .scrollable(true)
                            .selectable(true)
                            .h(px(600.))
                            .flex_none()
                            .w_full()
                            .max_w(relative(0.85))
                            .mx_auto(),
                    ),
            )
    }
}

impl Render for PaddedScrollableTextViewTest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .child(
                TextView::new(&self.text_view)
                    .selectable(true)
                    .scrollable(true)
                    .h(px(300.))
                    .p(px(100.)),
            )
    }
}

impl Render for InlineImageSourceTestView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .pt(px(10.))
            .child(
                div().h(px(80.)).child(
                    TextView::new(&self.text_view)
                        .selectable(true)
                        .selection_format(crate::text::SelectionFormat::Source),
                ),
            )
    }
}

impl IntoElement for SelectionPaintProbe {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for SelectionPaintProbe {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (window.request_layout(gpui::Style::default(), None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let has_selection = TextSelection::has_selection(window, cx);
        self.samples.borrow_mut().push(has_selection);
    }
}

impl Render for CachedInnerPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .debug_selector(|| "cached-text-view".into())
            .child(SelectionPaintProbe {
                samples: self.samples.clone(),
            })
            .child(TextView::new(&self.text_view).selectable(true))
    }
}

impl Render for CachedPanelRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(px(16.))
            .line_height(gpui::relative(1.618))
            .size_full()
            .child(
                self.inner
                    .clone()
                    .cached(gpui::StyleRefinement::default().size_full()),
            )
    }
}

impl Render for ModalScopeTestView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus_handle).size_full().child(
            div()
                .h(px(40.))
                .child(TextView::new(&self.base).selectable(true)),
        )
    }
}
