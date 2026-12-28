use super::*;

#[gpui::test]
fn text_origin_offset_tracks_rendered_gutter_and_scrolling(cx: &mut TestAppContext) {
    let line = format!("{}\n", "source text ".repeat(20));
    let text = line.repeat(80);
    cx.update(crate::init);
    cx.open_window(size(px(240.), px(140.)), |window, cx| {
        let _editor = cx.new(|cx| {
            let state = EditorState::new(window, cx);
            assert_eq!(state.text_origin_offset(), None);
            state
        });
        gpui::EmptyView
    });
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        editor.update(cx, |state, cx| {
            state.set_scroll_bounce(false, cx);
            state.set_editor_paddings(Edges {
                left: px(11.),
                ..Default::default()
            });
        });

        for font_size in [14., 18., 24.] {
            window.set_rem_size(px(font_size));
            for (numbers, folding) in [(false, false), (true, false), (true, true), (false, false)]
            {
                editor.update(cx, |state, cx| {
                    state.set_line_number(numbers, window, cx);
                    state.set_folding(folding, window, cx);
                    state.set_scroll_offset(Point::default(), cx);
                });
                window.draw(cx).clear(cx);
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let offset = state.text_origin_offset().unwrap();
                let first = state.range_to_bounds(&(0..3)).unwrap();
                assert!((first.origin.x - state.input_bounds().left() - offset).abs() < px(0.001));
                assert!(first.size.width > px(0.));
                if numbers || folding {
                    assert!(offset > LINE_NUMBER_RIGHT_MARGIN);
                } else {
                    assert_eq!(offset, LINE_NUMBER_RIGHT_MARGIN);
                }

                let height = state.line_height().unwrap();
                editor.update(cx, |state, cx| {
                    state.set_scroll_offset(point(px(-25.), -height * 10.), cx);
                });
                window.draw(cx).clear(cx);
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                assert!(state.scroll_offset().x < px(0.));
                assert!(state.scroll_offset().y < px(0.));
                assert_eq!(state.text_origin_offset(), Some(offset));
                let row = state.visible_row_range().unwrap().start;
                assert!(row > 0);
                let start = row * line.len();
                let visible = state.range_to_bounds(&(start..start + 3)).unwrap();
                // Screen coordinates use f32; allow only subpixel roundoff.
                assert!(
                    (visible.origin.x
                        - (state.input_bounds().left() + offset + state.scroll_offset().x))
                        .abs()
                        < px(0.001)
                );
                // Subtracting scrolled f32 coordinates can round differently.
                assert!((visible.size.width - first.size.width).abs() < px(0.001));
            }
        }

        let without = editor.read(cx).text_origin_offset().unwrap();
        let collection = editor.update(cx, |state, cx| {
            state.create_gutter_decorations_collection(Vec::new(), cx)
        });
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let with = state.text_origin_offset().unwrap();
        assert!(
            with > without,
            "decoration lanes contribute to the text origin"
        );
        let row = state.visible_row_range().unwrap().start;
        let start = row * line.len();
        assert!(
            (state.range_to_bounds(&(start..start + 3)).unwrap().origin.x
                - (state.input_bounds().left() + with + state.scroll_offset().x))
                .abs()
                < px(0.001)
        );
        collection.dispose(cx);
        window.draw(cx).clear(cx);
        assert_eq!(editor.read(cx).text_origin_offset(), Some(without));
    });
}

/// A scrollbar supplied through `set_scrollbar_renderer` gets the editor's own
/// scroll range through the standard ScrollbarHandle contract, so a
/// scrollbar can drag to the same end as wheel scrolling.
#[gpui::test]
fn scrollbar_renderer_receives_the_editors_scroll_range(cx: &mut TestAppContext) {
    use crate::ScrollbarHandle as _;

    let text = (0..60)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (editor, window) = decoration_editor(cx, &text, true);
    let presented = std::rc::Rc::new(std::cell::RefCell::new(None));
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        editor.update(cx, |state, cx| {
            state.set_scroll_bounce(false, cx);
            state.set_editor_paddings(Edges {
                top: px(10.),
                bottom: px(10.),
                ..Default::default()
            });
            let presented = presented.clone();
            state.set_scrollbar_renderer(Some(std::rc::Rc::new(move |context, _, _| {
                *presented.borrow_mut() = Some(context.clone());
                Scrollbar::vertical(&context)
                    .mode(crate::ScrollbarMode::Always)
                    .into_any_element()
            })));
        });
        window.draw(cx).clear(cx);
        editor.update(cx, |state, cx| {
            state.on_scroll_wheel(
                &gpui::ScrollEvent {
                    delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-10_000.))),
                    touch_phase: gpui::TouchPhase::Moved,
                    ..Default::default()
                },
                window,
                cx,
            );
        });
        window.draw(cx).clear(cx);
    });

    let context = presented.borrow().clone().unwrap();
    let track = context.viewport_bounds();
    let wheel_end = context.offset();
    assert!(wheel_end.y < px(0.));
    assert_eq!(
        track.size.height - context.scroll_viewport_size().height,
        px(20.)
    );
    cx.update(|window, cx| {
        context.set_offset(Point::default());
        window.refresh();
        window.draw(cx).clear(cx);
    });

    let grab = point(track.right() - px(5.), track.top() + px(10.));
    let end = point(grab.x, track.bottom() - px(1.));
    cx.simulate_mouse_down(grab, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(
        end,
        Some(gpui::MouseButton::Left),
        gpui::Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_up(end, gpui::MouseButton::Left, gpui::Modifiers::default());

    assert_eq!(
        editor.read_with(&cx, |state, _| state.scroll_offset()),
        wheel_end
    );
    assert_eq!(
        context.content_size().height - track.size.height,
        -wheel_end.y
    );
}

/// A wheel over a list builds the view holding it again, and draws the
/// page around that view from the last frame. The page was checked before
/// the view in it painted, so an input in that view writing its layout
/// while painting would read as a change to what the page read, and the
/// page would be built again on the next frame. Only GPUI Fast draws a
/// view around another.
#[cfg(feature = "gpui-fast")]
#[gpui::test]
fn drawing_an_input_leaves_the_view_around_it_clean(cx: &mut TestAppContext) {
    use gpui::{
        InteractiveElement as _, ScrollDelta, ScrollEvent, StatefulInteractiveElement as _,
    };
    use std::{cell::Cell, rc::Rc};

    struct Form(Entity<crate::input::InputState>);

    impl Render for Form {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(div().w(px(200.)).child(crate::input::Input::new(&self.0)))
                .child(
                    div()
                        .id("list")
                        .h(px(200.))
                        .overflow_y_scroll()
                        .child(div().h(px(1000.))),
                )
        }
    }

    struct Page(Entity<Form>, Rc<Cell<usize>>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.1.set(self.1.get() + 1);
            div().size_full().child(self.0.clone())
        }
    }

    cx.update(crate::init);
    let renders = Rc::new(Cell::new(0));
    let window = cx.open_window(size(px(400.), px(300.)), |window, cx| {
        let input = cx.new(|cx| crate::input::InputState::new(window, cx).default_value("a"));
        Page(cx.new(|_| Form(input)), renders.clone())
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    // The input's first layout notifies it, for a second frame.
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }

    let page_renders = renders.get();
    for wheel in 0..3 {
        // A test window draws as soon as the wheel leaves it dirty.
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(150.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-8.))),
            ..Default::default()
        });
        cx.run_until_parked();
        // The next frame, with nothing dirty.
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(renders.get(), page_renders, "wheel {wheel}");
    }
}

#[gpui::test]
fn geometric_decorations_clip_scrolled_viewport_and_cull_offscreen_ranges(cx: &mut TestAppContext) {
    let text = "abcdefghij\n".repeat(100);
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        editor.update(cx, |state, cx| {
            state.create_range_decorations_collection(
                vec![
                    RangeDecoration::new(0..text.len()).with_style(RangeDecorationStyle::Fill),
                    RangeDecoration::new(0..text.len()),
                    RangeDecoration::new(0..3),
                    RangeDecoration::new(text.len() - 3..text.len()),
                ],
                cx,
            );
        });
        window.draw(cx).clear(cx);
        editor.update(cx, |state, cx| {
            let height = state.last_layout.as_ref().unwrap().line_height;
            state.set_scroll_offset(point(px(0.), -height * 40.), cx);
        });
        // Deferred scroll is committed by prepaint and reflected next frame.
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let layout = state.last_layout.as_ref().unwrap();
        assert!(layout.visible_range_offset.start > 0);
        assert!(layout.visible_range_offset.end < text.len());
        let all =
            TextElement::<EditorMode>::layout_range_corners(&(0..text.len()), layout).unwrap();
        let clipped =
            TextElement::<EditorMode>::layout_range_corners(&layout.visible_range_offset, layout)
                .unwrap();
        assert_eq!(all, clipped);
        assert!(!all.is_empty());
        assert!(TextElement::<EditorMode>::layout_range_corners(&(0..3), layout).is_none());
        // Also execute the production path building seam, not just the corner helper.
        let (fills, frames) = TextElement::new(editor.clone()).layout_range_decorations(
            layout,
            &state.input_bounds,
            window,
            state.input_bounds,
            cx,
        );
        assert_eq!(fills.len(), 1);
        assert_eq!(frames.len(), 1);
    });
}

#[test]
fn test_decorations_override_syntax_highlights() {
    let syntax = vec![(
        0..8,
        HighlightStyle {
            color: Some(gpui::blue()),
            ..Default::default()
        },
    )];
    let decoration = HighlightStyle {
        color: Some(gpui::red()),
        font_style: Some(gpui::FontStyle::Italic),
        ..Default::default()
    };

    let styles = compose_decorations(syntax, [(2..6, decoration)], 0..8).unwrap();

    assert_eq!(styles[1].0, 2..6);
    assert_eq!(styles[1].1.color, Some(gpui::red()));
    assert_eq!(styles[1].1.font_style, Some(gpui::FontStyle::Italic));
}

#[test]
fn later_highlight_layer_wins_over_earlier_one() {
    let syntax = HighlightStyle {
        color: Some(gpui::blue()),
        font_weight: Some(gpui::FontWeight::BOLD),
        ..Default::default()
    };
    let decoration = HighlightStyle {
        color: Some(gpui::red()),
        ..Default::default()
    };

    let styles = combine_highlights([(0..8, syntax)], [(2..6, decoration)]);

    assert_eq!(styles.len(), 3);
    assert_eq!(styles[0], (0..2, syntax));
    assert_eq!(styles[1].0, 2..6);
    assert_eq!(styles[1].1.color, Some(gpui::red()));
    assert_eq!(styles[1].1.font_weight, Some(gpui::FontWeight::BOLD));
    assert_eq!(styles[2], (6..8, syntax));

    // Precedence follows the order layers are passed in, not where a
    // layer starts: the later, wider layer wins over the earlier one.
    let wider = HighlightStyle {
        color: Some(gpui::green()),
        ..Default::default()
    };
    let styles = combine_highlights([], [(2..6, decoration), (0..8, wider)]);
    assert!(
        styles
            .iter()
            .all(|(_, style)| style.color == Some(gpui::green()))
    );
}

#[test]
fn test_editor_scrollbar_layout_uses_current_scroll_size() {
    let input_bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(80.)));
    let paddings = Edges {
        top: px(2.),
        right: px(3.),
        bottom: px(5.),
        left: px(7.),
    };

    let layout = EditorScrollbarLayout::new(
        input_bounds,
        px(40.),
        LINE_NUMBER_RIGHT_MARGIN,
        size(px(1000.), px(200.)),
        paddings,
    );

    assert_eq!(
        layout.bounds,
        Bounds::new(point(px(51.), px(18.)), size(px(262.), px(87.)))
    );
    assert_eq!(layout.scroll_size, size(px(972.), px(200.)));
    assert_eq!(layout.scroll_viewport_size, size(px(262.), px(80.)));

    let layout_without_gutter = EditorScrollbarLayout::new(
        input_bounds,
        px(0.),
        LINE_NUMBER_RIGHT_MARGIN,
        size(px(500.), px(120.)),
        paddings,
    );

    assert_eq!(
        layout_without_gutter.bounds,
        Bounds::new(point(px(10.), px(18.)), size(px(303.), px(87.)))
    );
    assert_eq!(layout_without_gutter.scroll_size, size(px(513.), px(120.)));
    assert_eq!(
        layout_without_gutter.scroll_viewport_size,
        size(px(303.), px(80.))
    );
}

#[test]
fn test_vertical_scroll_offset_is_clamped_to_current_viewport() {
    assert_eq!(
        clamp_vertical_scroll_offset(px(-260.), px(340.), px(160.)),
        px(-180.)
    );
    assert_eq!(
        clamp_vertical_scroll_offset(px(-40.), px(340.), px(160.)),
        px(-40.)
    );
    assert_eq!(
        clamp_vertical_scroll_offset(px(20.), px(340.), px(160.)),
        px(0.)
    );
    assert_eq!(
        clamp_vertical_scroll_offset(px(-40.), px(100.), px(160.)),
        px(0.)
    );
}
