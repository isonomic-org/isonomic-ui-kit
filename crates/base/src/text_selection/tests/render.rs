use super::*;

impl Render for WindowSelectionView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Render for SelectionElementOnlyView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(TextSelectionLayer)
            .child(
                div()
                    .size_full()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        GlobalState::suppress_text_selection(cx);
                    }),
            )
    }
}

impl Render for ToggleSelectionElementView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let selection = self.selection.clone();
        div().when(self.enabled, |this| {
            this.child(TextSelectionLayer)
                .child(div().size_full().on_prepaint(move |bounds, window, cx| {
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    selection.register(
                        TextSelectionRegistration::new(hitbox, bounds)
                            .with_text_bounds(vec![bounds]),
                        window,
                        cx,
                    );
                }))
        })
    }
}

impl Render for DoubleSelectionElementView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let selection = self.selection.clone();
        div()
            .size_full()
            .child(TextSelectionLayer)
            .child(TextSelectionLayer)
            .on_prepaint(move |bounds, window, cx| {
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                selection.register(
                    TextSelectionRegistration::new(hitbox, bounds).with_text_bounds(vec![bounds]),
                    window,
                    cx,
                );
            })
    }
}

impl Render for WindowOwnedSelectionView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let selection = self.selection.clone();
        div()
            .size_full()
            .child(TextSelectionLayer)
            .child(div().size_full().on_prepaint(move |bounds, window, cx| {
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                selection.register(
                    TextSelectionRegistration::new(hitbox, bounds).with_text_bounds(vec![bounds]),
                    window,
                    cx,
                );
            }))
    }
}

impl Render for FirstFrameScopedSelectionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scope = TextSelectionScopeId::from_raw(23);
        TextSelection::activate_scope(scope, window, cx);
        let selection = self.selection.clone();

        div().child(TextSelectionLayer).child(
            div()
                .size_full()
                .on_prepaint(move |bounds, window, cx| {
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    selection.register(
                        TextSelectionRegistration::new(hitbox, bounds)
                            .with_text_bounds(vec![bounds]),
                        window,
                        cx,
                    );
                })
                .text_selection_scope(scope),
        )
    }
}

impl Render for PlainRunLayoutView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.layouts.clear();
        let children = self
            .texts
            .iter()
            .enumerate()
            .map(|(index, text)| {
                let text = StyledText::new(text.clone());
                self.layouts.push(text.layout().clone());
                div().absolute().top(px(index as f32 * 40.)).child(text)
            })
            .collect::<Vec<_>>();
        div().size_full().children(children)
    }
}

impl Render for RetainedSelectionText {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div()
            .w(px(240.))
            .h(px(32.))
            .child(crate::text::TextView::new(&self.text).scrollable(self.scrollable))
    }
}

impl Render for RetainedSelectionRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(TextSelectionLayer)
            .children(self.texts.iter().cloned())
    }
}

#[cfg(feature = "gpui-fast")]
impl Render for RetainedScrollingSelectionRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(TextSelectionLayer)
            .child(
                div()
                    .id("scrolling-texts")
                    .w(px(240.))
                    .h(px(64.))
                    .flex_none()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(div().h(px(352.)).child(self.text.clone())),
            )
            .child(self.unrelated.clone())
    }
}

#[cfg(feature = "gpui-fast")]
impl Render for SelectionStateReader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        if let Some(state) = WindowSelectionState::existing(window, cx) {
            let _ = state.read(cx).participants.borrow().len();
        }
        div().size_full()
    }
}

#[cfg(feature = "gpui-fast")]
impl Render for ReaderBesideSelectionView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(self.reader.clone())
            .child(self.text.clone())
    }
}

impl Render for SelectableTextsView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(TextSelectionLayer)
            .child(
                div()
                    .w(px(400.))
                    .children(self.texts.iter().enumerate().map(|(ix, text)| {
                        crate::SelectableText::new(("text", ix), *text).document_order(ix as u64)
                    })),
            )
    }
}
