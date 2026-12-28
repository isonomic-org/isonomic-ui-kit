use super::*;

#[gpui::test]
fn inline_resource_size_update_reflows_without_changing_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let prepared_size = Arc::new(AtomicUsize::new(16));
    let (root, cx) = cx.add_window_view(|_, cx| InlinePluginTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown("中文 $x$ $y$ English", cx)),
        width: px(160.),
        font_size: px(16.),
        source_format: false,
        prepared_size: Some(prepared_size.clone()),
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let before = root.read_with(cx, |root, cx| root.text_view.read(cx).bounds());
    let regions = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    let first = regions.first().unwrap();
    let last = regions.last().unwrap();
    let start = point(first.left() + px(0.1), first.top() + px(10.));
    let end = point(last.right() - px(0.1), last.top() + px(10.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim(),
        "中文 x² y² English"
    );
    prepared_size.store(100, Ordering::Relaxed);
    root.update(cx, |root, cx| {
        root.text_view
            .update(cx, |state, cx| state.invalidate_inline_layout(cx))
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let after = root.read_with(cx, |root, cx| root.text_view.read(cx).bounds());
    assert!(after.size.height > before.size.height * 2.);
    assert_eq!(
        root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim(),
        "中文 x² y² English"
    );
}

#[gpui::test]
fn text_view_constructors_are_selectable_by_default(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("state", cx)));

    assert!(TextView::new(&state).selectable);
    assert!(TextView::markdown("markdown", "text").selectable);
    assert!(TextView::html("html", "<p>text</p>").selectable);
}

#[gpui::test]
fn unstyled_text_view_uses_base_tokens_for_link_and_input_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| {
        let colors = &mut crate::Theme::global_mut(cx).tokens.colors;
        colors.primary = gpui::rgb(0x55aaff).into();
        colors.selection = gpui::rgb(0x335577).into();
    });
    let (root, cx) = cx.add_window_view(|_, cx| TextViewTestRoot::new("[link](url)", cx));
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    root.read_with(cx, |root, cx| {
        let style = &root.text_view.read(cx).text_view_style;
        assert_eq!(style.link(), gpui::rgb(0x55aaff).into());
        assert_eq!(style.selection(), gpui::rgb(0x335577).into());
    });
}

#[gpui::test]
fn table_cell_touch_select_all_includes_every_cell(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| CellSelectionTestRoot {
        text_view: cx.new(|cx| {
            TextViewState::markdown("| Header | Other |\n| --- | --- |\n| Cell A | Cell B |", cx)
        }),
        scrollable: false,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rows = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    let position = rows[2].center();
    for phase in [gpui::TouchPhase::Started, gpui::TouchPhase::Ended] {
        cx.simulate_event(gpui::LongPressEvent {
            phase,
            start_position: position,
            position,
        });
    }
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        crate::TextSelection::select_all(window, cx);
        window.draw(cx).clear(cx);
    });
    let copied = cx.update(|window, cx| crate::TextSelection::selected_text(window, cx));
    let selected = root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
    for text in ["Header", "Other", "Cell A", "Cell B"] {
        assert!(selected.contains(text), "{selected:?}");
        assert!(copied.contains(text), "{copied:?}");
    }
}

#[gpui::test]
fn table_cell_selection_does_not_leak_into_another_window(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let start = {
        let (root, cx) = cx.add_window_view(|_, cx| CellSelectionTestRoot {
            text_view: cx.new(|cx| {
                TextViewState::markdown(
                    "| Header | Other |\n| --- | --- |\n| Cell A | Cell B |",
                    cx,
                )
            }),
            scrollable: false,
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let rows = root.read_with(cx, |root, cx| {
            root.text_view.read(cx).selection_adapter.text_bounds()
        });
        let start = point(rows[0].left() + px(0.1), rows[0].center().y);
        let end = point(rows[0].right() - px(0.1), rows[0].center().y);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            cx.update(|window, cx| crate::TextSelection::selected_text(window, cx))
                .trim(),
            "Header"
        );
        start
    };
    let (root, cx) = cx.add_window_view(|_, cx| CellSelectionTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown("ordinary text in another window", cx)),
        scrollable: false,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rows = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    assert!(rows[0].contains(&start), "{start:?}, {rows:?}");
    let end = point(rows[0].right() - px(0.1), rows[0].center().y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let selected = root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
    let copied = cx.update(|window, cx| crate::TextSelection::selected_text(window, cx));
    assert!(!selected.trim().is_empty());
    assert_eq!(copied, selected);
}

#[gpui::test]
fn clipped_markdown_cannot_start_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) =
        cx.add_window_view(|_, cx| TextViewTestRoot::new("visible\n\nhidden selection text", cx));
    let cx: &mut VisualTestContext = cx;

    cx.simulate_mouse_down(
        point(px(10.), px(34.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(90.), px(34.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(90.), px(34.)),
        MouseButton::Left,
        Modifiers::default(),
    );

    let selected_text = view.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
    assert!(
        selected_text.is_empty(),
        "unexpected selection: {selected_text:?}"
    );
}

/// Regression for copying a selection taller than the visible viewport.
///
/// The selection band runs from visible text at the top down to a point
/// far below the clip. Every glyph of the painted TextView is laid out even
/// though the lower ones are clipped away, so the copied text must include
/// the clipped-out "charlie"/"delta" — not just what is on screen. This
/// guards against re-adding a `content_mask` gate in
/// `Inline::layout_selections`.
#[gpui::test]
fn selection_band_beyond_clip_copies_offscreen_text(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (content, cx) = cx.add_window_view(|_, cx| ClippedTallTextViewTestRoot::new(cx));
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    // Anchor on visible text near the top, then drag to a point well below
    // the 40px clip (into the blank footer) and to the far right so the
    // last line is fully covered.
    cx.simulate_mouse_down(
        point(px(2.), px(8.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_move(
        point(px(180.), px(150.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_up(
        point(px(180.), px(150.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let selected_text = content.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
    assert!(
        selected_text.contains("delta"),
        "clipped-out text was not copied: {selected_text:?}"
    );
    assert!(
        selected_text.contains("charlie"),
        "clipped-out text was not copied: {selected_text:?}"
    );
}

#[gpui::test]
fn long_press_release_keeps_handles_which_drag_the_selection(cx: &mut TestAppContext) {
    use crate::{SelectionEdge, TextSelection};

    struct TouchRoot {
        text_view: Entity<TextViewState>,
    }
    impl Render for TouchRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(300.))
                .child(crate::TextSelectionLayer)
                .child(TextView::new(&self.text_view).selectable(true))
        }
    }
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| TouchRoot {
        text_view: cx.new(|cx| TextViewState::markdown("quick select value", cx)),
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
    };
    let selected = |cx: &mut VisualTestContext| {
        view.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim()
            .to_string()
    };
    cx.run_until_parked();
    draw(cx);

    let start_position = point(px(70.), px(16.));
    for phase in [gpui::TouchPhase::Started, gpui::TouchPhase::Ended] {
        cx.simulate_event(gpui::LongPressEvent {
            phase,
            start_position,
            position: start_position,
        });
        draw(cx);
    }
    assert_eq!(selected(cx), "select");
    let snapshot = cx
        .update(|window, cx| TextSelection::touch_selection(window, cx))
        .expect("a released long press keeps its handles");
    assert!(snapshot.is_menu_open());
    assert!(!snapshot.is_empty());
    assert!(snapshot.start().left() < snapshot.end().left());

    // Drag the end handle to the end of the line. The finger holds the
    // knob below the line, the selection follows along the line.
    let end = snapshot.end();
    let finger = point(end.left(), end.bottom() + px(20.));
    cx.update(|window, cx| {
        TextSelection::begin_edge_drag(SelectionEdge::End, finger, window, cx);
    });
    draw(cx);
    let snapshot = cx
        .update(|window, cx| TextSelection::touch_selection(window, cx))
        .unwrap();
    assert_eq!(snapshot.dragging(), Some(SelectionEdge::End));
    assert!(!snapshot.is_menu_open());
    cx.update(|window, cx| {
        TextSelection::update_edge_drag(point(px(290.), finger.y), window, cx);
    });
    draw(cx);
    assert_eq!(selected(cx), "select value");
    cx.update(|window, cx| TextSelection::end_edge_drag(window, cx));
    draw(cx);
    let snapshot = cx
        .update(|window, cx| TextSelection::touch_selection(window, cx))
        .unwrap();
    assert!(snapshot.is_menu_open());
    assert_eq!(snapshot.dragging(), None);
    let select_start = snapshot.start().left();

    // Select All from the menu is a view-local selection; its handles
    // still drag, turning it back into a point selection.
    cx.update(|_, cx| {
        view.update(cx, |root, cx| {
            root.text_view.update(cx, |state, cx| state.select_all(cx));
        });
    });
    draw(cx);
    assert_eq!(selected(cx), "quick select value");
    let snapshot = cx
        .update(|window, cx| TextSelection::touch_selection(window, cx))
        .expect("select all keeps the touch selection");
    let start = snapshot.start();
    cx.update(|window, cx| {
        TextSelection::begin_edge_drag(SelectionEdge::Start, start.origin, window, cx);
        TextSelection::update_edge_drag(point(select_start, start.origin.y), window, cx);
        TextSelection::end_edge_drag(window, cx);
    });
    draw(cx);
    assert_eq!(selected(cx), "select value");

    // A press on the menu leaves the selection alone; one on the text
    // clears it.
    let menu = gpui::Bounds::new(point(px(0.), px(200.)), gpui::size(px(120.), px(32.)));
    cx.update(|window, cx| TextSelection::register_touch_ui(menu, window, cx));
    cx.simulate_event(MouseDownEvent {
        position: point(px(10.), px(210.)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    assert_eq!(selected(cx), "select value");
    cx.simulate_event(MouseDownEvent {
        position: point(px(10.), px(16.)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position: point(px(10.), px(16.)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
    draw(cx);
    assert!(
        cx.update(|window, cx| TextSelection::touch_selection(window, cx))
            .is_none()
    );
}

#[gpui::test]
fn triple_click_selects_paragraph(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| TextViewTestRoot::new("quick select value", cx));

    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let position = point(px(10.), px(10.));
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 3,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 3,
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let selected_text = view.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
    assert_eq!(selected_text.trim(), "quick select value");
}
