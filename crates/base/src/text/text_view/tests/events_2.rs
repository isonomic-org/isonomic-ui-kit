use super::*;

#[gpui::test]
fn scaled_inline_code_keeps_links_and_drag_selection(cx: &mut TestAppContext) {
    struct SelectionRoot {
        text_view: Entity<TextViewState>,
        format: crate::text::SelectionFormat,
    }
    impl Render for SelectionRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(160.))
                .child(crate::TextSelectionLayer)
                .child(TextView::new(&self.text_view).selection_format(self.format))
        }
    }
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| SelectionRoot {
        format: crate::text::SelectionFormat::Plain,
        text_view: cx.new(|cx| TextViewState::markdown("[`code`](https://example.com) after", cx)),
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    assert_eq!(cx.opened_url(), Some("https://example.com".to_string()));
    // Just past the code span's leading padding, on its first glyph.
    cx.simulate_mouse_down(
        point(px(5.), px(8.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_move(
        point(px(155.), px(20.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_up(
        point(px(155.), px(20.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let selected = view.read_with(cx, |view, cx| view.text_view.read(cx).selected_text());
    assert_eq!(selected.trim(), "code after");
    view.update(cx, |view, cx| {
        view.format = crate::text::SelectionFormat::Source;
        cx.notify();
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let selected = view.read_with(cx, |view, cx| view.text_view.read(cx).selected_text());
    assert_eq!(selected.trim(), "[`code`](https://example.com) after");
}

/// A table body row under the pointer takes the hover background and the
/// header does not. Every row of every table keeps its own hover state, so
/// each move onto or off a row notifies the view, even a move between the
/// same row of two tables.
#[test]
fn table_body_row_under_the_pointer_takes_the_hover_background() {
    use gpui::TestApp;
    use std::{cell::Cell, rc::Rc};

    const HEAD_BACKGROUND: u32 = 0x11aa77;
    const ROW_HOVER: u32 = 0x7711aa;

    struct HoverTableRoot {
        text_view: Entity<TextViewState>,
        scroll: bool,
    }

    impl Render for HoverTableRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut table = StyleRefinement::default();
            if self.scroll {
                table.overflow.x = Some(Overflow::Scroll);
            }
            let style = TextViewStyle::default()
                .with_code_background(gpui::rgb(HEAD_BACKGROUND).into())
                .with_table(table)
                .with_table_row_hover(gpui::rgb(ROW_HOVER).into());
            div()
                .w(px(400.))
                .child(TextView::new(&self.text_view).style(style))
        }
    }

    let table = "| a | b |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |";
    let source = format!("{table}\n\nBetween\n\n{table}");
    for scroll in [false, true] {
        let mode = if scroll { "scroll" } else { "wrap" };
        let mut app = TestApp::new();
        app.update(crate::init);
        let mut window = app.open_window(|_, cx| HoverTableRoot {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
            scroll,
        });
        window.draw();
        app.run_until_parked();
        window.draw();

        // The text view's own view paints the rows, so it is the one
        // their hover notifies.
        let notifications = Rc::new(Cell::new(0));
        let text_view = window.update(|root, _, _| root.text_view.clone());
        app.update(|cx| {
            let notifications = notifications.clone();
            cx.observe(&text_view, move |_, _| {
                notifications.set(notifications.get() + 1)
            })
            .detach();
        });

        // The header rows, top to bottom, in logical pixels.
        let (heads, scale) = window.update(|_, window, _| {
            let scale = window.scale_factor();
            let head: gpui::Background = gpui::rgb(HEAD_BACKGROUND).into();
            let mut heads = window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.background == head)
                .map(|quad| quad.bounds.map(|value| px(value.as_f32() / scale)))
                .collect::<Vec<_>>();
            heads.sort_by_key(|bounds| bounds.origin.y);
            (heads, scale)
        });
        assert_eq!(heads.len(), 2, "{mode}: two header rows");
        let first_body_row = |head: Bounds<Pixels>| point(head.center().x, head.bottom() + px(4.));
        let first_head = heads[0].center();
        let first_row = first_body_row(heads[0]);
        let second_row = first_body_row(heads[1]);
        let outside = point(px(600.), first_row.y);

        for (step, position, highlighted) in [
            ("first table's body row", first_row, true),
            ("first table's header", first_head, false),
            ("second table's body row", second_row, true),
            ("same row of the first table", first_row, true),
            ("outside the tables", outside, false),
        ] {
            let before = notifications.get();
            window.simulate_mouse_move(position);
            assert!(
                notifications.get() > before,
                "{mode}: moving onto the {step} notifies the view"
            );
            window.draw();

            let hovered = window.update(|_, window, _| {
                let hover: gpui::Background = gpui::rgb(ROW_HOVER).into();
                window
                    .painted_quads()
                    .into_iter()
                    .filter(|quad| quad.background == hover)
                    .map(|quad| quad.bounds)
                    .collect::<Vec<_>>()
            });
            if highlighted {
                assert_eq!(
                    hovered.len(),
                    1,
                    "{mode}: one row is highlighted on the {step}"
                );
                assert!(
                    hovered[0].contains(&position.scale(scale)),
                    "{mode}: the {step} is highlighted, not {:?}",
                    hovered[0]
                );
            } else {
                assert!(
                    hovered.is_empty(),
                    "{mode}: nothing is highlighted on the {step}"
                );
            }
        }
    }
}

#[gpui::test]
fn right_click_does_not_open_url_without_handler(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) =
        cx.add_window_view(|_, cx| TextViewTestRoot::new("[example](https://example.com)", cx));
    let cx: &mut VisualTestContext = cx;

    cx.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Right,
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(10.), px(10.)),
        MouseButton::Right,
        Modifiers::default(),
    );

    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn inline_object_inherits_bold_and_link_clicks_without_opening_on_drag(cx: &mut TestAppContext) {
    use std::sync::{Arc, Mutex};
    struct Root {
        state: Entity<TextViewState>,
        clicks: Arc<Mutex<Vec<SharedString>>>,
    }
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            let extensions = crate::text::MarkdownExtensions::default().plugin(
                crate::text::markdown_ext::TestInlinePlugin::new("math")
                    .parse_with(|node, _| {
                        matches!(node, markdown::mdast::Node::InlineMath(_)).then(|| {
                            super::super::super::MarkdownNode::new("math", ()).text("formula")
                        })
                    })
                    .render_with(|_, context, _, _| {
                        assert_eq!(context.text_style().font_weight, gpui::FontWeight::BOLD);
                        Some(super::super::super::InlineElement::new(
                            div().child("formula"),
                        ))
                    }),
            );
            div().w(px(300.)).child(crate::TextSelectionLayer).child(
                TextView::new(&self.state)
                    .markdown_extensions(extensions)
                    .on_link_click(move |url, _, _, _| clicks.lock().unwrap().push(url.clone())),
            )
        }
    }
    cx.update(crate::init);
    let clicks = Arc::new(Mutex::new(Vec::new()));
    let captured = clicks.clone();
    let (root, cx) = cx.add_window_view(move |_, cx| Root {
        state: cx.new(|cx| TextViewState::markdown("**[$x$](https://example.com)**", cx)),
        clicks,
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let bounds = root.read_with(cx, |root, cx| {
        root.state.read(cx).selection_adapter.text_bounds()[0]
    });
    for button in [MouseButton::Left, MouseButton::Middle, MouseButton::Right] {
        cx.simulate_mouse_down(bounds.center(), button, Modifiers::default());
        cx.simulate_mouse_up(bounds.center(), button, Modifiers::default());
    }
    assert_eq!(captured.lock().unwrap().len(), 3);
    let start = point(bounds.left() + px(1.), bounds.center().y);
    let end = point(bounds.right() - px(1.), bounds.center().y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    assert_eq!(captured.lock().unwrap().len(), 3);
}

#[gpui::test]
fn linked_image_handler_receives_left_middle_and_right_clicks(cx: &mut TestAppContext) {
    use std::sync::{Arc, Mutex};

    struct LinkedImageRoot {
        text_view: Entity<TextViewState>,
        clicks: Arc<Mutex<Vec<(SharedString, ClickEvent)>>>,
    }

    impl Render for LinkedImageRoot {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div().w(px(160.)).child(
                TextView::new(&self.text_view)
                    .selectable(true)
                    .on_link_click(move |url, event, _, _| {
                        clicks.lock().unwrap().push((url.clone(), event.clone()));
                    }),
            )
        }
    }

    cx.update(crate::init);
    let clicks = Arc::new(Mutex::new(Vec::new()));
    let captured = clicks.clone();
    let (content, cx) = cx.add_window_view(move |_, cx| LinkedImageRoot {
            text_view: cx.new(|cx| {
                TextViewState::markdown(
                    r#"Before [<img src="https://example.com/image.svg" width="32" height="32">](https://example.com/image-link) after."#,
                    cx,
                )
            }),
            clicks,
        }
    );
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let inline_bounds = content.read_with(cx, |content, cx| {
        content.text_view.read(cx).selection_adapter.text_bounds()
    });
    assert!(
        inline_bounds.len() >= 2,
        "linked image needs text bounds on both sides: {inline_bounds:?}"
    );
    assert!(
        inline_bounds[1].left() - inline_bounds[0].right() >= px(24.),
        "linked image did not reserve the expected click target: {inline_bounds:?}"
    );
    let position = point(
        inline_bounds[0].right() + (inline_bounds[1].left() - inline_bounds[0].right()) * 0.5,
        inline_bounds[0].top() + px(8.),
    );
    for button in [MouseButton::Left, MouseButton::Middle, MouseButton::Right] {
        cx.simulate_mouse_down(position, button, Modifiers::default());
        cx.simulate_mouse_up(position, button, Modifiers::default());
    }

    let clicks = captured.lock().unwrap();
    assert_eq!(clicks.len(), 3);
    assert!(
        clicks
            .iter()
            .all(|(url, _)| url == "https://example.com/image-link")
    );
    assert!(!clicks[0].1.is_right_click() && !clicks[0].1.is_middle_click());
    assert!(clicks[1].1.is_middle_click());
    assert!(clicks[2].1.is_right_click());
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn double_click_selects_word(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| TextViewTestRoot::new("quick select value", cx));

    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let position = point(px(10.), px(16.));
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let selected_text = view.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
    assert_eq!(selected_text.trim(), "quick");
}

#[gpui::test]
fn long_press_selects_word_then_drag_extends_selection(cx: &mut TestAppContext) {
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
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let start_position = point(px(10.), px(16.));
    cx.simulate_event(gpui::LongPressEvent {
        phase: gpui::TouchPhase::Started,
        start_position,
        position: start_position,
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    assert_eq!(
        view.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim(),
        "quick"
    );
    for phase in [gpui::TouchPhase::Moved, gpui::TouchPhase::Ended] {
        cx.simulate_event(gpui::LongPressEvent {
            phase,
            start_position,
            position: point(px(220.), px(16.)),
        });
    }
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    assert_eq!(
        view.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
            .trim(),
        "quick select value"
    );
}
