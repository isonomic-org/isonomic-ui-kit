use super::*;

impl FakeParticipant {
    pub(super) fn new(text: &str, cx: &mut gpui::App) -> Self {
        let selection = TextSelectionHandle::new(text, cx);
        Self { selection }
    }

    pub(super) fn register(
        &self,
        selection_state: &mut WindowSelectionState,
        y: f32,
        scope: TextSelectionScopeId,
        document_order: u64,
        cx: &mut gpui::App,
    ) {
        let bounds = Bounds::new(point(px(0.), px(y)), size(px(100.), px(10.)));
        selection_state.register_participant(
            self.selection.clone(),
            TextSelectionRegistration::new(
                Hitbox {
                    id: HitboxId::placeholder(),
                    bounds,
                    content_mask: ContentMask { bounds },
                    behavior: HitboxBehavior::Normal,
                },
                bounds,
            )
            .with_scope(scope)
            .with_document_order(document_order)
            .with_text_bounds(vec![bounds]),
            cx,
        );
    }
}

impl RetainedSelectionText {
    pub(super) fn new(text: &str, cx: &mut App) -> Entity<Self> {
        let text = cx.new(|cx| crate::text::TextViewState::markdown(text, cx));
        cx.new(|_| Self {
            text,
            renders: Rc::new(Cell::new(0)),
            scrollable: false,
        })
    }
}

/// Uses only the original public TextView/selection APIs and real retained
/// views, so this also runs against the implementation before this fix.
#[cfg(feature = "gpui-fast")]
#[gpui::test]
fn active_selection_keeps_unrelated_text_views_retained(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| RetainedSelectionRoot {
        texts: ["alpha", "bravo", "charlie"]
            .into_iter()
            .map(|text| RetainedSelectionText::new(text, cx))
            .collect(),
    });
    draw_selection_frame(cx);
    draw_selection_frame(cx);
    assert_eq!(select_retained_texts(0, false, cx).trim(), "alpha");
    draw_selection_frame(cx);
    draw_selection_frame(cx);
    let texts = root.read_with(cx, |root, _| root.texts.clone());
    let unrelated = texts[1].read_with(cx, |text, _| text.renders.clone());
    let before = unrelated.get();
    let first_line = cx.update(|window, cx| {
        let state = WindowSelectionState::existing(window, cx).unwrap();
        state
            .read(cx)
            .participants
            .borrow()
            .values()
            .map(|participant| participant.registration.text_bounds[0])
            .min_by(|a, b| a.top().partial_cmp(&b.top()).unwrap())
            .unwrap()
    });
    for fraction in [0.2, 0.4, 0.6, 0.8] {
        cx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(MouseMoveEvent {
                    position: point(
                        first_line.left() + first_line.size.width * fraction,
                        first_line.center().y,
                    ),
                    pressed_button: Some(MouseButton::Left),
                    ..Default::default()
                }),
                cx,
            );
        });
        draw_selection_frame(cx);
    }
    assert_ne!(
        cx.update(|window, cx| TextSelection::selected_text(window, cx))
            .trim(),
        "alpha"
    );
    assert_eq!(
        unrelated.get(),
        before,
        "active registration redrew an unrelated view"
    );
}

#[gpui::test]
fn active_selection_frame_publication_visits_participants_linearly(cx: &mut TestAppContext) {
    for count in [4, 16] {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, cx| RetainedSelectionRoot {
            texts: (0..count)
                .map(|_| RetainedSelectionText::new("text", cx))
                .collect(),
        });
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        assert_eq!(select_retained_texts(0, false, cx).trim(), "text");
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        cx.update(|window, cx| {
            let state = WindowSelectionState::existing(window, cx).unwrap();
            state.read(cx).snapshot_visits.set(0);
            window.refresh();
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let state = WindowSelectionState::existing(window, cx).unwrap();
            let visits = state.read(cx).snapshot_visits.get();
            assert!(
                visits >= count,
                "the frame must actually visit the participants"
            );
            assert!(
                visits <= 3 * count,
                "{count} participants required {visits} snapshot visits"
            );
        });
    }
}

#[gpui::test]
fn retained_selection_state_releases_and_does_not_resurrect_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| ToggleSelectionElementView {
        enabled: true,
        selection: TextSelectionHandle::new("local", cx),
    });
    let selection = cx.update(|_, cx| view.read(cx).selection.clone());
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        selection.set_local_selection(true, cx);
        assert!(TextSelection::has_selection(window, cx));

        window.simulate_next_frame(cx);
        assert!(TextSelection::has_selection(window, cx));
        let _ = window.draw(cx);
        assert!(TextSelection::has_selection(window, cx));
    });
    view.update(cx, |view, cx| {
        view.enabled = false;
        cx.notify();
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
    });
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        assert!(!TextSelection::has_selection(window, cx));
        assert_eq!(TextSelection::selected_text(window, cx), "");
        assert!(!selection.has_local_selection(cx));
    });

    view.update(cx, |view, cx| {
        view.enabled = true;
        cx.notify();
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        assert!(!TextSelection::has_selection(window, cx));
        assert_eq!(TextSelection::selected_text(window, cx), "");
    });
}
