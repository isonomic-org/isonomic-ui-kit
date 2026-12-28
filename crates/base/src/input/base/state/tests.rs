use super::*;

use crate::theme::Theme;
use gpui::{TestAppContext, VisualTestContext, size};

use crate::input::{EditorMode, EditorState, InputMode, LanguageConfig, TabSize, TextareaMode};

fn set_test_syntax_provider(provider: Rc<dyn crate::input::SyntaxContextProvider>, cx: &mut App) {
    struct TestLanguages(Rc<dyn crate::input::SyntaxContextProvider>);
    impl crate::input::LanguageProvider for TestLanguages {
        fn syntax_context_provider(
            &self,
            _: &str,
        ) -> Option<Rc<dyn crate::input::SyntaxContextProvider>> {
            Some(self.0.clone())
        }
    }
    crate::input::set_language_provider(Rc::new(TestLanguages(provider)), cx);
}

struct TestRoot<M: InputModeKind>(Entity<InputBaseState<M>>);

struct InputView<M: InputModeKind> {
    input: Entity<InputBaseState<M>>,
    window_handle: gpui::WindowHandle<TestRoot<M>>,
}

/// Sends one trackpad packet straight to the input.
fn swipe<M: InputModeKind>(
    view: &InputView<M>,
    cx: &mut VisualTestContext,
    dy: f32,
    phase: gpui::TouchPhase,
) {
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.on_scroll_wheel(
                &ScrollEvent {
                    delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
                    touch_phase: phase,
                    ..Default::default()
                },
                window,
                cx,
            )
        })
    });
}

fn long_text() -> String {
    (0..60)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Swipes far past the end of the text and returns where the text
/// scrolled to and how far its edge stretched.
fn swipe_past_the_end(view: &InputView<TextareaMode>, cx: &mut VisualTestContext) -> (Pixels, f32) {
    use gpui::TouchPhase::{Moved, Started};

    cx.update(|window, cx| window.draw(cx).clear(cx));
    swipe(view, cx, -20., Started);
    swipe(view, cx, -100_000., Moved);
    view.input.read_with(cx, |state, _| {
        (state.scroll_handle.offset().y, state.overscroll.offset())
    })
}

fn assert_search_reveals_with_padding_after_manual_scroll(previous: bool, cx: &mut TestAppContext) {
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    let text = (0..160)
        .map(|row| {
            if matches!(row, 20 | 60 | 100) {
                format!("match on row {row}")
            } else {
                format!("line {row}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let start = text.match_indices("match").nth(1).unwrap().0;
    let expected_match = start..start + "match".len();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_cursor_surrounding_lines(Some(3), window, cx);
            state.set_value(text, window, cx);
            state.set_search_query("match", true, cx);
            if previous {
                state.search_session.matcher.next();
                state.search_session.matcher.next();
            }
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            let y = if previous { px(0.) } else { -line_height * 80. };
            state.set_scroll_offset(point(px(0.), y), cx);
        });
    });
    cx.run_until_parked();
    input.read_with(&cx, |state, _| {
        let visible = state.visible_row_range().unwrap();
        if previous {
            assert!(visible.end <= 60, "target must be below the viewport");
        } else {
            assert!(visible.start > 60, "target must be above the viewport");
        }
    });
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            let range = if previous {
                state.previous_search_match(cx)
            } else {
                state.next_search_match(cx)
            };
            assert_eq!(range, Some(expected_match));
            assert_eq!(state.search_session.matcher.label(), "2/3");
        });
    });
    cx.run_until_parked();
    input.read_with(&cx, |state, _| {
        assert!(state.visible_row_range().unwrap().contains(&60));
        let line_height = state.last_layout.as_ref().unwrap().line_height;
        let target_y = line_height * 60. + state.scroll_handle.offset().y;
        // Three lines of edge clearance include the matched line itself.
        assert!(target_y >= line_height * 2. - px(0.1));
        assert!(
            target_y + line_height * 3.
                <= state.last_bounds.as_ref().unwrap().size.height + px(0.1),
            "search must preserve the configured surrounding-line padding"
        );
    });
}

/// A host that wants the search shortcut for its own search UI.
struct SearchHost {
    editor: Entity<InputBaseState<EditorMode>>,
    search_requests: Rc<Cell<usize>>,
}

/// Opens an editor inside [`SearchHost`], focused, and presses the search
/// shortcut once. Returns the editor and the host's request count.
fn press_search_shortcut(
    cx: &mut TestAppContext,
    searchable: bool,
) -> (Entity<InputBaseState<EditorMode>>, Rc<Cell<usize>>) {
    let search_requests = Rc::new(Cell::new(0));
    let mut editor = None;
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            cx.set_global(Theme::default());
            super::super::init(cx);
            let state =
                cx.new(|cx| crate::input::EditorState::new(window, cx).searchable(searchable));
            editor = Some(state.clone());
            cx.new(|_| SearchHost {
                editor: state,
                search_requests: search_requests.clone(),
            })
        })
        .unwrap()
    });
    let editor = editor.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        editor.update(cx, |state, cx| state.focus(window, cx));
    });
    cx.run_until_parked();
    #[cfg(target_os = "macos")]
    cx.simulate_keystrokes("cmd-f");
    #[cfg(not(target_os = "macos"))]
    cx.simulate_keystrokes("ctrl-f");
    cx.run_until_parked();
    (editor, search_requests)
}

/// Apply an emitted batch as an incremental consumer would and verify every snapshot.
fn replay_input_edits(text: &mut String, event: &InputEditsEvent) {
    for (edit, after) in event.edits() {
        let replacement = after.slice(edit.start_byte..edit.new_end_byte).to_string();
        text.replace_range(edit.start_byte..edit.old_end_byte, &replacement);
        assert_eq!(*text, after.to_string());
    }
}

/// Parse a cursor spec into `(text, cursor_offsets)`. Non-empty lines are
/// joined with `\n` plus a trailing `\n`. `|` marks a cursor. Leading
/// whitespace is kept, so a spec can express indentation.
fn parse_cursor_spec(input: &str) -> (String, Vec<usize>) {
    let mut full_text = String::new();
    let mut cursor_offsets = Vec::new();
    let non_empty_lines: Vec<&str> = input.lines().filter(|l| !l.is_empty()).collect();

    for (line_idx, line) in non_empty_lines.iter().enumerate() {
        let mut positions = Vec::new();
        let mut text = String::new();
        for ch in line.chars() {
            if ch == '|' {
                positions.push(text.len());
            } else {
                text.push(ch);
            }
        }

        if line_idx > 0 {
            full_text.push('\n');
        }
        let line_start = full_text.len();
        for pos in positions {
            cursor_offsets.push(line_start + pos);
        }
        full_text.push_str(&text);
    }
    full_text.push('\n');

    (full_text, cursor_offsets)
}

/// Build a multi-line input for multi-cursor tests.
fn multi_line(cx: &mut TestAppContext) -> InputView<TextareaMode> {
    InputView::build_textarea(cx, |state| state)
}

/// Set the text and cursor positions from a spec (see [`parse_cursor_spec`]).
fn setup_cursors<M: InputModeKind>(
    cx: &mut VisualTestContext,
    input: &Entity<InputBaseState<M>>,
    spec: &str,
) {
    let (full_text, offsets) = parse_cursor_spec(spec);
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(&full_text, window, cx);
            let selections = offsets
                .into_iter()
                .map(|offset| CursorSelection::new(state.selections.generate_id(), offset, offset))
                .collect();
            state.selections.replace_all(selections);
            cx.notify();
        });
    });
}

/// Assert the text and cursor positions match a spec.
#[track_caller]
fn assert_cursors<M: InputModeKind>(
    cx: &mut VisualTestContext,
    input: &Entity<InputBaseState<M>>,
    spec: &str,
) {
    let (expected_text, mut expected_cursors) = parse_cursor_spec(spec);
    expected_cursors.sort();

    let (actual_text, mut actual_cursors) = input.read_with(cx, |state, _| {
        (
            state.text.to_string(),
            state
                .selections
                .iter()
                .map(|s| s.cursor_offset())
                .collect::<Vec<_>>(),
        )
    });
    actual_cursors.sort();

    assert_eq!(
        actual_text, expected_text,
        "Text mismatch:\nExpected: {expected_text:?}\nActual:   {actual_text:?}"
    );
    assert_eq!(
        actual_cursors, expected_cursors,
        "Cursor mismatch:\nExpected: {expected_cursors:?}\nActual:   {actual_cursors:?}"
    );
}

struct CommentAllProvider;

struct StringAllProvider;

#[path = "tests/cases.rs"]
mod cases;
#[path = "tests/cases_2.rs"]
mod cases_2;
#[path = "tests/cursor.rs"]
mod cursor;
#[path = "tests/cursor_2.rs"]
mod cursor_2;
#[path = "tests/editing.rs"]
mod editing;
#[path = "tests/editing_2.rs"]
mod editing_2;
#[path = "tests/editing_3.rs"]
mod editing_3;
#[path = "tests/editing_4.rs"]
mod editing_4;
#[path = "tests/editing_5.rs"]
mod editing_5;
#[path = "tests/events.rs"]
mod events;
#[path = "tests/events_2.rs"]
mod events_2;
#[path = "tests/events_3.rs"]
mod events_3;
#[path = "tests/events_4.rs"]
mod events_4;
#[path = "tests/ime.rs"]
mod ime;
#[path = "tests/layout.rs"]
mod layout;
#[path = "tests/render.rs"]
mod render;
#[path = "tests/scroll.rs"]
mod scroll;
#[path = "tests/search.rs"]
mod search;
#[path = "tests/selection.rs"]
mod selection;
#[path = "tests/selection_2.rs"]
mod selection_2;
#[path = "tests/state.rs"]
mod state;
