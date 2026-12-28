use crate::global_state::GlobalState;
use crate::{
    Placement, Root,
    text::{TextView, TextViewState},
};
use gpui::{
    App, AppContext as _, Bounds, Context, Element, ElementId, Entity, FocusHandle,
    GlobalElementId, Hitbox, InspectorElementId, InteractiveElement as _, IntoElement, LayoutId,
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement as _, Pixels, Render,
    SharedString, Styled as _, StyledText, TestAppContext, VisualTestContext, Window, div, point,
    px, relative,
};
use isonomic_ui_base::{
    AutoScroll, TextSelection, TextSelectionHandle, TextSelectionRegistration, TextSelectionRun,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

struct PlainSelectableText {
    selection: TextSelectionHandle,
    text: SharedString,
    styled_text: StyledText,
    document_order: u64,
}

struct MixedAdapterView {
    plain_selection: TextSelectionHandle,
    text_view: Entity<TextViewState>,
}

struct BaseOwnedTextViewSelection {
    text_view: Entity<TextViewState>,
}

struct CrossRendererVirtualView {
    top_selection: TextSelectionHandle,
    bottom_selection: TextSelectionHandle,
    text_view: Entity<TextViewState>,
    format: crate::text::SelectionFormat,
}

enum CrossRendererVirtualScenario {
    PlainToVirtualTail,
    VirtualHeadToPlain,
    VirtualInMiddle,
}

fn assert_cross_renderer_virtual_export(
    format: crate::text::SelectionFormat,
    scenario: CrossRendererVirtualScenario,
    cx: &mut TestAppContext,
) {
    use gpui::ListOffset;

    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(move |window, cx| {
        let content = cx.new(|cx| CrossRendererVirtualView::new(format, cx));
        Root::new(content, window, cx)
    });
    let content = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<CrossRendererVirtualView>()
            .unwrap()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let (bounds, list_state) = content.read_with(cx, |content, cx| {
        let state = content.text_view.read(cx);
        (state.bounds(), state.list_state().clone())
    });
    let top_plain = point(px(1.), bounds.origin.y - px(20.));
    let bottom_plain = point(px(1.), bounds.bottom() + px(20.));

    match scenario {
        CrossRendererVirtualScenario::PlainToVirtualTail => {
            list_state.scroll_to(ListOffset {
                item_ix: 19,
                offset_in_item: px(0.),
            });
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            drag(
                cx,
                top_plain,
                point(bounds.right() - px(1.), bounds.bottom() - px(1.)),
            );
        }
        CrossRendererVirtualScenario::VirtualHeadToPlain => {
            drag(cx, bounds.origin + point(px(1.), px(1.)), bottom_plain);
        }
        CrossRendererVirtualScenario::VirtualInMiddle => {
            drag(cx, top_plain, bottom_plain);
        }
    }

    let text = window_selected_text(cx);
    for ix in 0..20 {
        let expected = if format == crate::text::SelectionFormat::Source {
            format!("**Paragraph{ix}**")
        } else {
            format!("Paragraph{ix}")
        };
        assert!(
            text.contains(&expected),
            "missing {expected:?} for cross-selection virtual selection: {text:?}"
        );
    }
}

struct ChatTestView {
    focus_handle: FocusHandle,
    first: Entity<TextViewState>,
    second: Entity<TextViewState>,
    second_selectable: bool,
    /// Top padding above the views. Bumping it shifts the whole content
    /// down, which is the layout-level equivalent of an outer container
    /// scrolling (see `selection_follows_content_when_layout_shifts`).
    top_offset: gpui::Pixels,
    /// Blank gap between the two views, used to anchor a selection in blank
    /// space (the proxy-anchored endpoint path).
    mid_gap: gpui::Pixels,
    first_style: crate::text::TextViewStyle,
}

fn setup(
    second_selectable: bool,
    cx: &mut TestAppContext,
) -> (Entity<ChatTestView>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let chat = cx.new(|cx| ChatTestView::new(second_selectable, cx));
        Root::new(chat, window, cx)
    });
    let chat = root.read_with(cx, |root, _| {
        root.view().clone().downcast::<ChatTestView>().unwrap()
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    (chat, cx)
}

/// A `scrollable(true)` TextView virtualizes its blocks, so a block only
/// learns its selection once it has been painted. Pressing at the top,
/// scrolling with the wheel and releasing at the bottom leaves every block
/// in between unpainted — copying used to drop all of them.
struct ScrollableTextViewTest {
    text_view: Entity<TextViewState>,
}

struct AutoScrollTextViewTest {
    text_view: Entity<TextViewState>,
}

struct PaddedReaderAutoScrollTest {
    text_view: Entity<TextViewState>,
}

struct PaddedScrollableTextViewTest {
    text_view: Entity<TextViewState>,
}

/// Same as [`ScrollableTextViewTest`], but copying yields source.
struct SourceTextViewTest {
    text_view: Entity<TextViewState>,
}

/// Scroll offset in pixels from the top of the list (positive = scrolled down).
fn list_scroll_px(text_view: &Entity<TextViewState>, cx: &mut VisualTestContext) -> Pixels {
    text_view.read_with(cx, |state, _| {
        -state.list_state().scroll_px_offset_for_scrollbar().y
    })
}

/// Drags from `start` to `edge`, holds for `ticks` auto-scroll frames, and
/// returns how far the list moved. One 16 ms timer drives the list, so the
/// distance is bounded by `ticks` times the per-frame delta; a second
/// writer shows up as an overshoot.
fn drag_and_hold(
    text_view: &Entity<TextViewState>,
    start: gpui::Point<Pixels>,
    edge: gpui::Point<Pixels>,
    ticks: u32,
    cx: &mut VisualTestContext,
) -> Pixels {
    let before = list_scroll_px(text_view, cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(edge, Some(MouseButton::Left), Modifiers::default());
    cx.executor()
        .advance_clock(Duration::from_millis(16 * u64::from(ticks)));
    cx.run_until_parked();
    let after = list_scroll_px(text_view, cx);
    cx.simulate_mouse_up(edge, MouseButton::Left, Modifiers::default());
    after - before
}

fn assert_auto_scroll_magnitude(moved: Pixels, per_tick: Pixels, ticks: u32, label: &str) {
    let max = per_tick * ticks as f32;
    if per_tick > px(0.) {
        assert!(
            moved > px(0.) && moved <= max,
            "{label}: moved {moved:?}, expected within (0, {max:?}] for {ticks} ticks of {per_tick:?}"
        );
    } else {
        assert!(
            moved < px(0.) && moved >= max,
            "{label}: moved {moved:?}, expected within [{max:?}, 0) for {ticks} ticks of {per_tick:?}"
        );
    }
}

struct ClippedReaderAutoScrollTest {
    text_view: Entity<TextViewState>,
}

/// [`Paragraph::render`] stores one `InlineState` per run of children
/// between inline images, so selection offsets belong to a run, not to a
/// single child. Mapping them against every child made the text before an
/// image show up again as if it were the text after it.
struct InlineImageSourceTestView {
    text_view: Entity<TextViewState>,
}

fn drag(
    cx: &mut VisualTestContext,
    from: gpui::Point<gpui::Pixels>,
    to: gpui::Point<gpui::Pixels>,
) {
    drag_through(cx, &[from, to]);
}

fn drag_through(cx: &mut VisualTestContext, points: &[gpui::Point<gpui::Pixels>]) {
    assert!(points.len() >= 2);
    let from = points[0];
    let to = *points.last().unwrap();

    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    for point in &points[1..] {
        cx.simulate_mouse_move(*point, Some(MouseButton::Left), Modifiers::default());
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }

    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn window_selected_text(cx: &mut VisualTestContext) -> String {
    cx.update(|window, cx| TextSelection::selected_text(window, cx))
}

fn click(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>, modifiers: Modifiers) {
    cx.simulate_mouse_down(position, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(position, MouseButton::Left, modifiers);
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn shift_modifiers() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

struct CachedPanelRoot {
    inner: Entity<CachedInnerPanel>,
}

/// Samples, from inside the panel and before the TextView paints, whether
/// the window still holds the selection the TextView is about to draw from.
/// That is exactly what its inlines read, so a `false` sample is a frame
/// painted without the highlight.
struct SelectionPaintProbe {
    samples: Rc<RefCell<Vec<bool>>>,
}

struct CachedInnerPanel {
    text_view: Entity<TextViewState>,
    renders: Rc<Cell<usize>>,
    samples: Rc<RefCell<Vec<bool>>>,
}

/// A view with a selectable TextView used as Root content. Root mounts the
/// Dialog/Drawer layers automatically, so a real modal can be opened above it.
struct ModalScopeTestView {
    focus_handle: FocusHandle,
    base: Entity<TextViewState>,
}

fn setup_modal(cx: &mut TestAppContext) -> (Entity<ModalScopeTestView>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(ModalScopeTestView::new);
        Root::new(view, window, cx)
    });
    let view = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<ModalScopeTestView>()
            .unwrap()
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    (view, cx)
}

/// Advance past the modal open animation so it reaches its resting position,
/// then redraw so its TextViews register and their bounds are stable for the
/// subsequent drag.
fn settle(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn open_dialog_with_text(cx: &mut VisualTestContext, text: &'static str) -> Entity<TextViewState> {
    let state = cx.update(|_, cx| cx.new(|cx| TextViewState::markdown(text, cx)));
    let state_for_builder = state.clone();
    cx.update(|window, cx| {
        crate::root::WindowState::update(window, cx, |root, window, cx| {
            root.open_dialog(
                move |dialog, _, _| {
                    dialog.child(TextView::new(&state_for_builder).selectable(true))
                },
                window,
                cx,
            );
        });
    });
    settle(cx);
    state
}

fn open_drawer_with_text(cx: &mut VisualTestContext, text: &'static str) -> Entity<TextViewState> {
    let state = cx.update(|_, cx| cx.new(|cx| TextViewState::markdown(text, cx)));
    let state_for_builder = state.clone();
    cx.update(|window, cx| {
        crate::root::WindowState::update(window, cx, |root, window, cx| {
            root.open_drawer_at(
                Placement::Right,
                move |drawer, _, _| {
                    drawer.child(TextView::new(&state_for_builder).selectable(true))
                },
                window,
                cx,
            );
        });
    });
    settle(cx);
    state
}

mod events;
mod render;
mod render_2;
mod scroll;
mod selection;
