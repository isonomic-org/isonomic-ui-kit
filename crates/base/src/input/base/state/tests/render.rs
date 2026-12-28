use super::*;

#[gpui::test]
fn test_input_does_not_invalidate_cached_parent_during_paint(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    struct Panel {
        input: Entity<crate::input::InputState>,
        renders: Rc<Cell<usize>>,
    }
    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            div().size_full().child(self.input.clone())
        }
    }
    struct Root(Entity<Panel>);
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                self.0
                    .clone()
                    .cached(gpui::StyleRefinement::default().size_full()),
            )
        }
    }

    cx.update(crate::init);
    let renders = Rc::new(Cell::new(0));
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let state = cx.new(|cx| crate::input::InputState::new(window, cx));
        input = Some(state.clone());
        Root(cx.new(|_| Panel {
            input: state,
            renders: renders.clone(),
        }))
    });
    cx.run_until_parked();
    let before = renders.get();
    assert!(before > 0);
    for _ in 0..60 {
        window.update(cx, |_, _, cx| cx.notify()).unwrap();
    }
    assert_eq!(
        renders.get(),
        before,
        "an idle input must not invalidate its cached parent"
    );

    let input = input.unwrap();
    window
        .update(cx, |_, window, cx| {
            input.update(cx, |state, cx| state.set_value("changed", window, cx));
        })
        .unwrap();
    assert!(
        renders.get() > before,
        "text changes must invalidate the parent"
    );
    // The first paint reports the changed text extent to layout consumers.
    window.update(cx, |_, _, cx| cx.notify()).unwrap();
    let before = renders.get();
    for _ in 0..60 {
        window.update(cx, |_, _, cx| cx.notify()).unwrap();
    }
    assert_eq!(renders.get(), before, "the edited input must settle again");

    cx.simulate_window_resize(window.into(), size(px(240.), px(100.)));
    cx.run_until_parked();
    assert!(renders.get() > before, "resizing must invalidate layout");
}

#[gpui::test]
fn only_a_multi_line_input_paints_scrollbars(cx: &mut TestAppContext) {
    cx.update(crate::init);

    // A single-line input keeps its caret in view by moving its own offset;
    // it has no viewport to drag, so a scrollbar in a text field is a
    // control that does not exist.
    let single = InputView::build(cx, |state| state);
    single
        .input
        .update(cx, |state, _| assert!(!state.shows_scrollbar()));

    let multi = InputView::build_textarea(cx, |state| state);
    multi
        .input
        .update(cx, |state, _| assert!(state.shows_scrollbar()));
}

#[gpui::test]
fn test_masked_textarea_keeps_its_offsets_and_wraps_as_drawn(cx: &mut TestAppContext) {
    let secret = "iiii iiii iiii iiii 中文🎉 iiii iiii iiii iiii iiii iiii\nsecond line";
    let input_view = InputView::build_textarea(cx, |state| state.masked(true));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    cx.simulate_resize(gpui::size(px(180.), px(400.)));
    cx.update(|window, cx| {
        input.update(cx, |state, cx| state.set_value(secret, window, cx));
        window.draw(cx).clear(cx);
    });

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            assert!(state.display_map().wrap_row_count() > 2);
            for row in 0..2 {
                let line = state.text.slice_line(row).to_string();
                let start = state.text.line_start_offset(row);
                let item = state.display_map().line(row).unwrap();
                assert_eq!(item.len(), line.len());
                for range in &item.wrapped_lines {
                    assert!(line.is_char_boundary(range.start));
                    assert!(line.is_char_boundary(range.end));
                }
                // Every place a click can land is between two characters.
                let layout = state.last_layout.as_ref().unwrap();
                let bounds = state.last_bounds.unwrap();
                let rows = item.lines_len();
                for y in 0..rows {
                    for x in 0..60 {
                        let at = bounds.origin
                            + point(px(x as f32 * 3.), layout.line_height * (y as f32 + 0.5));
                        let (offset, ..) = state.index_for_mouse_position(at);
                        assert!(state.text.is_char_boundary(offset), "{offset} from {start}");
                    }
                }
            }

            // Moving by rows lands between characters too.
            for offset in 0..secret.len() {
                if secret.is_char_boundary(offset) {
                    for lines in [-1, 1] {
                        let (target, _) = state.vertical_target(offset, None, false, lines);
                        assert!(secret.is_char_boundary(target));
                    }
                }
            }

            // It keeps the value to itself, as a single-line one does.
            state.select_all(window, cx);
            cx.write_to_clipboard(ClipboardItem::new_string("sentinel".into()));
            state.copy(&Copy, window, cx);
            state.cut(&Cut, window, cx);
            assert_eq!(state.value(), secret);
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()),
                Some("sentinel".to_string())
            );

            // Shown, it wraps as text again.
            let masked_rows = state.display_map().line(0).unwrap().wrapped_lines.clone();
            state.toggle_masked(window, cx);
            assert_ne!(
                state.display_map().line(0).unwrap().wrapped_lines,
                masked_rows
            );
            state.replace_text_in_range(None, "new\nvalue", window, cx);
            assert_eq!(state.value(), "new\nvalue");
        });
        window.draw(cx).clear(cx);
    });
}

#[gpui::test]
fn test_prewrap_counts_wrapped_rows_before_the_first_paint(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let text = "select id, name, email, phone from users where active\nlimit 10";
    for (soft_wrap, wraps) in [(true, true), (false, false)] {
        let mut input = None;
        cx.open_window(size(px(400.), px(100.)), |window, cx| {
            let font = window.text_style().font();
            let editor = cx.new(|cx| {
                let mut state = crate::input::EditorState::new(window, cx)
                    .soft_wrap(soft_wrap)
                    .default_value(text);
                state.prewrap(font, px(14.), px(120.), cx);
                state
            });
            input = Some(editor);
            gpui::EmptyView
        });
        let rows = input
            .unwrap()
            .read_with(cx, |state, _| state.display_map().wrap_row_count());
        // Two lines; at 120px the first wraps unless soft wrap is off.
        assert_eq!(rows > 2, wraps, "soft_wrap({soft_wrap}): {rows} rows");
        if !wraps {
            assert_eq!(rows, 2);
        }
    }
}

#[gpui::test]
fn test_language_config_applies_before_render_and_on_language_change(cx: &mut TestAppContext) {
    use crate::input::{AutoClosingPair, set_language_config};
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        set_language_config(
            "alpha",
            LanguageConfig::default().auto_closing_pairs([AutoClosingPair::new("«", "»")]),
            cx,
        );
        set_language_config(
            "beta",
            LanguageConfig::default().auto_closing_pairs([AutoClosingPair::new("‹", "›")]),
            cx,
        );
        let first = cx.new(|cx| EditorState::new(window, cx).language("ALPHA"));
        let second = cx.new(|cx| EditorState::new(window, cx).language("beta"));
        first.update(cx, |state, cx| {
            state.replace_text_in_range(None, "«", window, cx);
            assert_eq!(state.text().to_string(), "«»");
            state.set_value("", window, cx);
            state.set_smart_indent(false, window, cx);
            state.set_highlighter("beta", cx);
            assert!(!state.mode.is_smart_indent());
            state.replace_text_in_range(None, "‹", window, cx);
            assert_eq!(state.text().to_string(), "‹›");
            state.set_value("", window, cx);
            state.set_highlighter("unknown", cx);
            state.replace_text_in_range(None, "(", window, cx);
            assert_eq!(state.text().to_string(), "()");
        });
        second.update(cx, |state, cx| {
            state.replace_text_in_range(None, "‹", window, cx);
            assert_eq!(state.text().to_string(), "‹›");
        });
    });
}

#[gpui::test]
fn test_language_service_replacement_updates_syntax_without_render(cx: &mut TestAppContext) {
    use crate::input::{LanguageProvider, SyntaxContextProvider, set_language_provider};
    struct StringLanguages(Rc<Cell<usize>>);
    impl LanguageProvider for StringLanguages {
        fn syntax_context_provider(&self, _: &str) -> Option<Rc<dyn SyntaxContextProvider>> {
            self.0.set(self.0.get() + 1);
            Some(Rc::new(StringAllProvider))
        }
    }
    struct CodeLanguages;
    impl LanguageProvider for CodeLanguages {}
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        let creations = Rc::new(Cell::new(0));
        set_language_provider(Rc::new(StringLanguages(creations.clone())), cx);
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "(", window, cx);
            state.replace_text_in_range(None, "[", window, cx);
            assert_eq!(state.text().to_string(), "([");
            assert_eq!(
                creations.get(),
                1,
                "retain the document provider between edits"
            );
        });
        set_language_provider(Rc::new(CodeLanguages), cx);
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "{", window, cx);
            assert_eq!(state.text().to_string(), "([{}");
        });
    });
}

#[gpui::test]
fn character_index_for_point_finds_each_letter_where_it_is_drawn(cx: &mut TestAppContext) {
    // With a gutter and without, on the first line and on the lines after it.
    for line_number in [true, false] {
        let input_view = InputView::build_editor(cx, move |state| {
            state
                .line_number(line_number)
                .default_value("Teh quick\nbrown fox\njumps")
        });
        let mut visual = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));

        visual.update(|window, cx| {
            input_view.input.update(cx, |state, cx| {
                let bounds = state.text_bounds().unwrap();
                for index in [0, 5, 8, 10, 14, 18, 20, 24] {
                    let middle = state
                        .bounds_for_range(index..index + 1, bounds, window, cx)
                        .unwrap()
                        .center();
                    assert_eq!(
                        state.character_index_for_point(middle, window, cx),
                        Some(index),
                        "line numbers: {line_number}"
                    );
                }
            });
        });
    }
}

#[gpui::test]
fn test_ime_candidate_bounds_fallback_before_repaint(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| {
        state.default_value("这是一段已经输入的中文文字")
    });
    let mut visual = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));

    visual.update(|window, cx| {
        input_view.input.update(cx, |state, cx| {
            state.focus(window, cx);
            let len = state.text.len();
            state.set_cursor_to(len);
        });
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));

    visual.update(|window, cx| {
        input_view.input.update(cx, |state, cx| {
            let bounds = state.text_bounds().unwrap_or_default();
            let before = state.selected_text_range(false, window, cx).unwrap().range;
            let previous = state
                .bounds_for_range(before.end..before.end, bounds, window, cx)
                .unwrap();

            state.replace_and_mark_text_in_range(None, "n", None, window, cx);

            let after = state.selected_text_range(false, window, cx).unwrap().range;
            let pending = state
                .bounds_for_range(after.end..after.end, bounds, window, cx)
                .unwrap();

            assert!(
                (pending.origin.x - previous.origin.x).abs() < px(40.0),
                "pending origin.x {:?} must remain close to previous origin.x {:?}",
                pending.origin.x,
                previous.origin.x
            );

            let range_bounds = state
                .bounds_for_range(before.end..after.end, bounds, window, cx)
                .unwrap();
            assert!(
                (range_bounds.origin.x - previous.origin.x).abs() < px(40.0),
                "range_bounds origin.x {:?} must remain close to previous origin.x {:?}",
                range_bounds.origin.x,
                previous.origin.x
            );
            assert!(range_bounds.size.width >= px(0.0));
        });
    });
}
