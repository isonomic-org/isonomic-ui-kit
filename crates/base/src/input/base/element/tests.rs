use super::*;
use crate::input::{
    EditorMode, EditorState, FoldPlaceholderRenderer, FoldRange, GutterDecoration,
    GutterDecorationCollection, OverviewRulerDecoration, OverviewRulerDecorationCollection,
    RangeDecoration, Redo, Undo,
};
use gpui::{
    AppContext as _, Context, EntityInputHandler as _, ListAlignment, ListOffset, ListState,
    Render, TestAppContext, VisualTestContext, div, list, prelude::FluentBuilder as _,
};

struct ScaledTextareaHarness(Entity<crate::input::TextareaState>);

fn textarea_layout(
    cx: &mut TestAppContext,
    scale: f32,
    text: &str,
    min_rows: usize,
    max_rows: usize,
) -> (Pixels, Pixels, Pixels) {
    cx.update(crate::init);
    let text = text.to_string();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        ScaledTextareaHarness(cx.new(|cx| {
            crate::input::TextareaState::new(window, cx)
                .auto_grow(min_rows, max_rows)
                .default_value(text)
        }))
    });
    cx.simulate_scale_factor_change(scale);
    let field = view.read_with(cx, |view, _| view.0.clone());
    for _ in 0..2 {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    field.read_with(cx, |field, _| {
        (
            field.text_bounds().unwrap().size.height,
            field.scroll_size.height,
            field.line_height().unwrap(),
        )
    })
}

struct DecorationHarness(Entity<EditorState>);

fn decoration_editor(
    cx: &mut TestAppContext,
    text: &str,
    wrap: bool,
) -> (Entity<EditorState>, gpui::WindowHandle<DecorationHarness>) {
    cx.update(crate::init);
    let mut editor = None;
    let window = cx.open_window(size(px(240.), px(140.)), |window, cx| {
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .soft_wrap(wrap)
                .folding(true)
                .default_value(text)
        });
        editor = Some(state.clone());
        DecorationHarness(state)
    });
    (editor.unwrap(), window)
}

/// A list as tall as the window, whose second item is an input that
/// starts 180 px down, so its bottom is cut off by the window's edge.
struct RevealHarness {
    input: Entity<crate::input::InputState>,
    list: ListState,
    show_input: bool,
}

struct TextareaHarness(Entity<crate::input::TextareaState>);

/// A textarea 100 px down a taller bouncing scroll area.
struct NestedTextarea(Entity<crate::input::TextareaState>, gpui::ScrollHandle);
use gpui::StatefulInteractiveElement as _;

/// Scroll to the far right and assert the caret at `end` lands inside the
/// viewport, so the line ending there can be revealed completely.
fn assert_horizontal_scroll_reaches_line_end(
    editor: &Entity<EditorState>,
    end: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let (layout, input_bounds, scroll_size) = {
        let state = editor.read(cx);
        (
            state.last_layout.clone().expect("layout"),
            state.input_bounds,
            state.scroll_size,
        )
    };

    editor.update(cx, |state, cx| {
        state.set_selected_range(end..end, cx);
        state.deferred_scroll_offset = Some(point(px(-1_000_000.), px(0.)));
    });

    let element = TextElement::new(editor.clone());
    let mut bounds = input_bounds;
    let (carets, offset, _, _) =
        element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
    let caret = carets.first().expect("a caret").bounds;
    assert!(
        caret.left() <= input_bounds.right() + px(1.),
        "scrolling to the end ({offset:?}) leaves the caret at {caret:?} past {:?}",
        input_bounds.right()
    );
}

#[path = "tests/editing.rs"]
mod editing;
#[path = "tests/events.rs"]
mod events;
#[path = "tests/ime.rs"]
mod ime;
#[path = "tests/layout.rs"]
mod layout;
#[path = "tests/layout_2.rs"]
mod layout_2;
#[path = "tests/render.rs"]
mod render;
#[path = "tests/scroll.rs"]
mod scroll;
