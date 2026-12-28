use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use super::{TaskToggleEvent, TextView, TextViewPlugin};
use crate::text::{SelectionFormat, TableData, TextViewState, TextViewStyle};
use gpui::{
    AppContext as _, Bounds, ClickEvent, Context, CursorStyle, Entity, InteractiveElement as _,
    IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Overflow,
    ParentElement as _, Pixels, Render, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, TestAppContext, VisualTestContext, Window, div, point,
    prelude::FluentBuilder as _, px, rems,
};

struct TextViewTestRoot {
    text_view: Entity<TextViewState>,
}

struct InlineHoverTestRoot {
    view: Entity<TextViewState>,
    builds: Arc<AtomicUsize>,
    format: crate::text::SelectionFormat,
}

struct InlineHoverCard;

struct InlinePluginTestRoot {
    text_view: Entity<TextViewState>,
    width: Pixels,
    font_size: Pixels,
    source_format: bool,
    prepared_size: Option<Arc<AtomicUsize>>,
}

/// Triple clicks the second row of the first paragraph of `markdown`,
/// laid out 160px wide, and returns the selected text.
fn triple_click_second_row(markdown: &'static str, cx: &mut TestAppContext) -> String {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| InlinePluginTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown(markdown, cx)),
        width: px(160.),
        font_size: px(16.),
        source_format: false,
        prepared_size: None,
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let regions = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    let first_top = regions[0].top();
    let second_row = regions
        .iter()
        .filter(|region| region.top() > first_top + px(4.))
        .min_by(|a, b| a.top().partial_cmp(&b.top()).unwrap())
        .copied()
        .expect("the paragraph wraps");
    let position = second_row.center();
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
    cx.update(|window, cx| window.draw(cx).clear(cx));
    root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text())
        .trim()
        .to_string()
}

/// A scrollable viewport, so the list has a bounded height to measure
/// against and `max_offset_for_scrollbar` reports a real scroll extent.
struct ScrollExtentTestRoot {
    text_view: Entity<TextViewState>,
}

/// `count` paragraphs, each `words` words long, so two documents can share
/// a block count while differing wildly in height.
fn document_of(count: usize, words: usize) -> String {
    (1..=count)
        .map(|i| format!("Block {i}: {}", "lorem ipsum dolor ".repeat(words)))
        .collect::<Vec<_>>()
        .join("\n\n")
}

struct StatelessMarkdownRoot {
    renders: Arc<AtomicUsize>,
}

struct DummyTextViewPlugin;

struct TableSelectionTestRoot {
    text_view: Entity<TextViewState>,
}

struct CellSelectionTestRoot {
    text_view: Entity<TextViewState>,
    scrollable: bool,
}

struct InlineImageTextViewTestRoot {
    text_view: Entity<TextViewState>,
}

struct FittedListTestRoot {
    text_view: Entity<TextViewState>,
    width: Pixels,
}

/// The fitted box around `source`, drawn and measured.
fn fitted_bubble(source: &str, cx: &mut TestAppContext) -> Bounds<Pixels> {
    let (_, cx) = cx.add_window_view(|_, cx| FittedListTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown(source, cx)),
        width: px(300.),
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.debug_bounds("fitted-list").unwrap()
}

fn fitted_list_bounds(
    source: &str,
    width: f32,
    cx: &mut TestAppContext,
) -> (Bounds<Pixels>, Vec<Bounds<Pixels>>) {
    let (root, cx) = cx.add_window_view(|_, cx| FittedListTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown(source, cx)),
        width: px(width),
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bubble = cx.debug_bounds("fitted-list").unwrap();
    let rows = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    assert!(!rows.is_empty(), "list text must be painted: {source:?}");
    for row in &rows {
        assert!(
            row.left() >= bubble.left() && row.right() <= bubble.right(),
            "text must remain visible inside the fitted container: {source:?}, {bubble:?}, {row:?}"
        );
    }
    (bubble, rows)
}

/// Height cap of the scrolling code block in [`ScrollingCodeRoot`].
const CODE_HEIGHT: Pixels = px(60.);

struct ScrollingCodeRoot {
    text_view: Entity<TextViewState>,
    actions: bool,
}

/// Draw a Markdown table with a `table_actions` hook installed, and return
/// the painted bounds of the actions element plus the data it received.
/// `scroll` opts into the horizontally scrollable table layout.
fn draw_table_with_actions(cx: &mut TestAppContext, scroll: bool) -> (Bounds<Pixels>, TableData) {
    use std::sync::{Arc, Mutex};

    struct TableRoot {
        scroll: bool,
        captured: Arc<Mutex<Vec<TableData>>>,
    }

    impl Render for TableRoot {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let captured = self.captured.clone();
            let mut table_style = StyleRefinement::default();
            if self.scroll {
                table_style.overflow.x = Some(Overflow::Scroll);
            }

            div().w(px(320.)).child(
                TextView::markdown(
                    "table-actions",
                    "| Name | Age |\n|:--|--:|\n| Alice | 30 |\n| Bob | 41 |",
                )
                .style(TextViewStyle::default().with_table(table_style))
                .table_actions(move |table, _, _| {
                    if let Ok(mut captured) = captured.lock() {
                        captured.push(table.clone());
                    }
                    div().debug_selector(|| "table-action".into()).child("Copy")
                }),
            )
        }
    }

    cx.update(crate::init);
    let captured = Arc::new(Mutex::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let captured = captured.clone();
        move |_, _| TableRoot { scroll, captured }
    });
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let bounds = cx
        .debug_bounds("table-action")
        .expect("table actions should be painted");
    let data = captured
        .lock()
        .expect("captured table data")
        .last()
        .cloned()
        .expect("table actions hook should receive the table");

    (bounds, data)
}

/// A task under each list marker, one of them nested.
const TASK_LIST: &str =
    "- [ ] Open\n  - [x] Nested\n* [X] Star\n+ [ ] Plus\n1. [x] One\n2) [ ] Two\n";
const TASK_LABELS: [&str; 6] = ["Open", "Nested", "Star", "Plus", "One", "Two"];

type TaskToggles = Arc<std::sync::Mutex<Vec<TaskToggleEvent>>>;

struct TaskListTestRoot {
    text_view: Entity<TextViewState>,
    toggles: Option<TaskToggles>,
    container_clicks: Arc<AtomicUsize>,
}

/// Clicks the checkbox of each item of [`TASK_LIST`], then the text of
/// its first item, and returns how many clicks reached the container.
fn click_task_list(toggles: Option<TaskToggles>, cx: &mut TestAppContext) -> usize {
    cx.update(crate::init);
    let container_clicks = Arc::new(AtomicUsize::new(0));
    let (root, cx) = cx.add_window_view({
        let container_clicks = container_clicks.clone();
        move |_, cx| TaskListTestRoot {
            text_view: cx.new(|cx| TextViewState::markdown(TASK_LIST, cx)),
            toggles,
            container_clicks,
        }
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let text = |label: &str, cx: &mut VisualTestContext| {
        root.read_with(cx, |root, cx| {
            root.text_view
                .read(cx)
                .selection_adapter
                .text_position(label, 0)
        })
    };
    for label in TASK_LABELS {
        // The checkbox sits just before the item's text.
        let checkbox = text(label, cx) - point(px(16.), px(0.));
        cx.simulate_click(checkbox, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let open = text("Open", cx);
    cx.simulate_click(open, Modifiers::default());
    container_clicks.load(Ordering::Relaxed)
}

struct MaxLinesTestRoot {
    text_view: Entity<TextViewState>,
    max_lines: usize,
}

/// A clamped view nested the way an application nests one: inside a card,
/// inside a region that fills a window of a known height. The height an
/// ancestor hands down must not reach the clamped content and hide the
/// overflow the clamp measures — with the content stretched to the capped
/// box, nothing looks clipped and lines get cut in half.
struct ClampedPageRoot {
    text_view: Entity<TextViewState>,
    max_lines: usize,
}

/// A tall selectable TextView clipped by a short `overflow_hidden` viewport,
/// with a large blank footer below so a drag can extend the selection band
/// past the bottom of the clip while still proxy-anchoring to the view.
struct ClippedTallTextViewTestRoot {
    text_view: Entity<TextViewState>,
}

mod multi_click_drag;

mod copy_before_paint;

mod cases;
mod events;
mod events_2;
mod layout;
mod layout_2;
mod render;
mod render_2;
mod render_3;
mod selection;
