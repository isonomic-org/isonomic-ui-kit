use super::*;

#[gpui::test]
fn test_set_value_waits_for_the_first_layout(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (state, cx) = cx.add_window_view(|window, cx| {
        let mut state = crate::input::InputState::new(window, cx);
        state.set_value("hello", window, cx);
        // Made outside drawing, the state only has a placeholder font to shape with.
        assert_eq!(state.display_map().wrap_row_count(), 0);
        state
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    state.read_with(cx, |state, _| {
        assert_eq!(state.value(), "hello");
        assert_eq!(state.display_map().wrap_row_count(), 1);
    });
}

#[gpui::test]
fn test_set_tokens_refreshes_the_token_layout(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InputContent};
    let view = InputView::build_textarea(cx, |state| state.default_value("@a x @a y"));
    let mention = || InlineToken::new("a", "@a");
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, cx| {
                let content = InputContent::new("@a x @a y")
                    .with_token(0..2, mention())
                    .and_then(|content| content.with_token(5..7, mention()))
                    .unwrap();
                state.set_tokens(content, cx).unwrap();
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    view.input.update(&mut visual, |state, cx| {
        let content = InputContent::new("@a x @a y")
            .with_token(5..7, mention())
            .unwrap();
        state.set_tokens(content, cx).unwrap();
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));
    view.input.read_with(&visual, |state, _| {
        let cache = state.token_layout_cache.as_ref().unwrap();
        let ranges: Vec<_> = cache
            .metrics
            .iter()
            .map(|(range, _)| range.clone())
            .collect();
        assert_eq!(ranges, vec![5..7]);
    });
}

#[gpui::test]
fn test_inline_token_wrap_and_size_refresh(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    let width = Rc::new(Cell::new(4000.));
    let render_width = width.clone();
    let view = InputView::build_textarea(cx, |state| state.rows(4).default_value("@a@b"));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(0..2, InlineToken::new("a", "@a"), window, cx)
                    .unwrap();
                state
                    .replace_range_with_token(2..4, InlineToken::new("b", "@b"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default()
                        .token(move |_, _, _| div().w(px(render_width.get()))),
                );
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    view.input.read_with(&visual, |state, _| {
        assert_eq!(state.display_map.wrap_row_count(), 2);
        let first = state.range_to_bounds(&(0..2)).unwrap();
        let second = state.range_to_bounds(&(2..4)).unwrap();
        assert!(second.origin.y > first.origin.y);
        assert_eq!(
            state.last_layout.as_ref().unwrap().lines[0].wrapped_lines[0].len,
            2
        );
    });
    width.set(100.);
    view.input.update(&mut visual, |_, cx| cx.notify());
    visual.update(|window, cx| window.draw(cx).clear(cx));
    view.input.read_with(&visual, |state, _| {
        assert_eq!(state.display_map.wrap_row_count(), 1)
    });
}

#[gpui::test]
fn test_inline_token_geometry_and_reentrant_activation(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    let view = InputView::build(cx, |state| state.default_value("before @alice after"));
    let target = view.input.clone();
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(7..13, InlineToken::new("a", "@alice"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default()
                        .token(|_, _, _| div().w(px(100.)).h(px(20.)))
                        .on_token_click(move |_, window, cx| {
                            target.update(cx, |state, cx| state.set_value("activated", window, cx))
                        }),
                );
                state.focus(window, cx);
                state.set_selected_range(7..13, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.update(|window, cx| {
        let state = view.input.read(cx);
        let bounds = state.range_to_bounds(&(7..13)).unwrap();
        assert!((bounds.size.width - px(100.)).abs() < px(1.), "{bounds:?}");
        let (left, _) = state.index_for_mouse_position(bounds.origin + point(px(10.), px(5.)));
        let (right, _) = state.index_for_mouse_position(bounds.origin + point(px(90.), px(5.)));
        assert_eq!((left, right), (7, 13));
        window.dispatch_action(Box::new(ActivateToken), cx);
    });
    visual.run_until_parked();
    view.input.read_with(&visual, |state, _| {
        assert_eq!(state.value().as_ref(), "activated")
    });
}

/// The frame is laid out by the application, which should not have to
/// center a single line inside it.
#[gpui::test]
fn single_line_is_centered_in_a_taller_frame(cx: &mut TestAppContext) {
    struct Frame(Entity<InputBaseState<InputMode>>);
    impl Render for Frame {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::input::InputBase::new("frame")
                .h(px(60.))
                .child(crate::input::Input::new(&self.0))
        }
    }

    cx.update(crate::init);
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let state = cx.new(|cx| crate::input::InputState::new(window, cx).default_value("a"));
        input = Some(state.clone());
        Frame(state)
    });
    let input = input.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    input.read_with(&cx, |state, _| {
        let line = state.input_bounds;
        assert_eq!(line.center().y, px(30.), "line {line:?}");
    });
}

#[gpui::test]
fn test_set_line_number_notifies_only_on_change(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    cx.update(crate::init);
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        input = Some(cx.new(|cx| crate::input::EditorState::new(window, cx)));
        gpui::EmptyView
    });
    let input = input.unwrap();
    let shown = input.read_with(cx, |state, _| state.mode.line_number());
    let notifications = Rc::new(Cell::new(0));
    let count = notifications.clone();
    let _subscription = cx.update(|cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));

    window
        .update(cx, |_, window, cx| {
            input.update(cx, |state, cx| state.set_line_number(shown, window, cx))
        })
        .unwrap();
    assert_eq!(notifications.get(), 0);

    window
        .update(cx, |_, window, cx| {
            input.update(cx, |state, cx| state.set_line_number(!shown, window, cx))
        })
        .unwrap();
    assert_eq!(notifications.get(), 1);
    assert_eq!(
        input.read_with(cx, |state, _| state.mode.line_number()),
        !shown
    );
}

#[gpui::test]
fn context_menu_handler_can_read_the_offset_under_the_pointer(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};
    cx.update(crate::init);
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    let seen = Rc::new(Cell::new(None));

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("hello world", window, cx);
            assert_eq!(state.context_menu_offset(), None);
            state.select_all(window, cx);
            let weak = cx.weak_entity();
            let seen = seen.clone();
            state.on_context_menu(Rc::new(move |_, _, _, _, cx| {
                seen.set(weak.upgrade().map(|input| {
                    let input = input.read(cx);
                    (input.cursor(), input.context_menu_offset())
                }));
            }));
            // A right-click inside the selection keeps the cursor at its end.
            state.handle_right_click_menu(point(px(0.), px(0.)), 2, window, cx);
        })
    });
    assert_eq!(seen.get(), Some((11, Some(2))));
}

/// Regression test: changing the auto-grow limits keeps the rows fitted to
/// the text. `set_auto_grow` used to start over at `min_rows`, and the rows
/// were counted again only on the next edit or wrap width change.
#[gpui::test]
fn test_set_auto_grow_keeps_rows_fitted(cx: &mut TestAppContext) {
    let mut input = None;
    let window = cx.open_window(size(px(720.), px(400.)), |window, cx| {
        cx.set_global(Theme::default());
        super::super::super::init(cx);
        let state = cx.new(|cx| crate::input::TextareaState::new(window, cx).auto_grow(1, 10));
        input = Some(state.clone());
        TestRoot(state)
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let input = input.unwrap();

    let text: String = (1..=8)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| state.set_value(text, window, cx));
    });
    cx.run_until_parked();
    cx.update(|_, cx| input.read_with(cx, |state, _| assert_eq!(state.mode.rows(), 8)));

    // A larger maximum keeps all eight rows.
    cx.update(|_, cx| input.update(cx, |state, cx| state.set_auto_grow(1, 12, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| input.read_with(cx, |state, _| assert_eq!(state.mode.rows(), 8)));

    // A smaller maximum caps them.
    cx.update(|_, cx| input.update(cx, |state, cx| state.set_auto_grow(1, 4, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| input.read_with(cx, |state, _| assert_eq!(state.mode.rows(), 4)));
}

/// Widths measured for tokens and rows cut without an indent must not cut
/// a masked line inside a character.
#[gpui::test]
fn test_masking_a_wrapped_textarea_with_token_widths(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| {
        state.wrapping_indent(crate::input::WrappingIndent::None)
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    cx.simulate_resize(gpui::size(px(120.), px(400.)));
    let value = format!("@Ada {}", "中文🎉".repeat(20));
    cx.update(|window, cx| {
        input_view
            .input
            .update(cx, |state, cx| state.set_value(value.clone(), window, cx));
        window.draw(cx).clear(cx);
        input_view.input.update(cx, |state, cx| {
            state
                .display_map
                .set_inline_metrics(Rc::from([(0..4, px(30.))]), cx);
            state.toggle_masked(window, cx);
            let line = state.display_map().line(0).unwrap();
            assert!(line.lines_len() > 1);
            assert!(line.wrapped_lines.iter().all(|row| {
                value.is_char_boundary(row.start) && value.is_char_boundary(row.end)
            }));
        });
        window.draw(cx).clear(cx);
    });
}

/// The mode marker is the only source of truth for the kind of input.
///
/// An auto-growing textarea capped at one row used to report itself as
/// single-line, because the answer was derived from the row counts.
#[gpui::test]
fn test_kind_does_not_follow_the_row_count(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| state.auto_grow(1, 1));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    view.input.read_with(&mut cx, |state, _| {
        assert!(state.is_multi_line());
        assert!(!state.is_single_line());
        assert!(!state.is_code_editor());
    });
}

#[gpui::test]
fn test_textarea_prewrap_prepares_content_rows_before_layout(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for (value, expected_rows) in [("", 1), ("one\ntwo", 2)] {
        cx.open_window(size(px(400.), px(100.)), |window, cx| {
            let font = window.text_style().font();
            cx.new(|cx| {
                let mut state = crate::input::TextareaState::new(window, cx)
                    .rows(12)
                    .default_value(value);
                assert_eq!(state.display_map().wrap_row_count(), 0);
                state.prewrap(font, px(14.), px(120.), cx);
                assert_eq!(state.display_map().wrap_row_count(), expected_rows);
                assert_eq!(state.value(), value);
                state
            });
            gpui::EmptyView
        });
    }
}

#[gpui::test]
fn test_textarea_prewrap_respects_soft_wrap_before_layout(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let value = "select id, name, email, phone from users where active\nlimit 10";
    for soft_wrap in [true, false] {
        cx.open_window(size(px(400.), px(100.)), |window, cx| {
            let font = window.text_style().font();
            cx.new(|cx| {
                let mut state = crate::input::TextareaState::new(window, cx)
                    .rows(1)
                    .soft_wrap(soft_wrap)
                    .default_value(value);
                state.prewrap(font, px(14.), px(120.), cx);
                let rows = state.display_map().wrap_row_count();
                if soft_wrap {
                    assert!(rows > 2, "the first logical line must wrap");
                } else {
                    assert_eq!(rows, 2);
                }
                assert_eq!(state.value(), value);
                state
            });
            gpui::EmptyView
        });
    }
}

#[gpui::test]
fn test_prewrap_uses_the_configured_tab_stops(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let font = window.text_style().font();
        let font_size = px(14.);
        let font_id = window.text_system().resolve_font(&font);
        let space_width = window.text_system().layout_width(font_id, font_size, ' ');
        cx.new(|cx| {
            let mut state = crate::input::EditorState::new(window, cx)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: true,
                })
                .default_value("\t\t");
            for (tab_size, expected_rows) in [(4, 2), (2, 1), (8, 2)] {
                state.set_tab_size(
                    TabSize {
                        tab_size,
                        hard_tabs: true,
                    },
                    cx,
                );
                state.prewrap(font.clone(), font_size, space_width * 5. + RIGHT_MARGIN, cx);
                assert_eq!(state.display_map().wrap_row_count(), expected_rows);
            }
            state
        });
        gpui::EmptyView
    });
}
