use super::*;
use crate::ElementExt as _;
#[cfg(feature = "gpui-fast")]
use gpui::StatefulInteractiveElement as _;
use gpui::{
    Bounds, ContentMask, Context, Hitbox, HitboxBehavior, HitboxId, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, StyledText, TestAppContext,
    TextLayout, Window, div, point, prelude::FluentBuilder as _, px, size,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct FakeParticipant {
    selection: TextSelectionHandle,
}

struct WindowSelectionView {
    selection: TextSelectionHandle,
}

struct SelectionElementOnlyView;
struct ToggleSelectionElementView {
    enabled: bool,
    selection: TextSelectionHandle,
}

struct DoubleSelectionElementView {
    selection: TextSelectionHandle,
}

struct WindowOwnedSelectionView {
    selection: TextSelectionHandle,
}

struct FirstFrameScopedSelectionView {
    selection: TextSelectionHandle,
}

struct PlainRunLayoutView {
    texts: Vec<SharedString>,
    layouts: Vec<TextLayout>,
}

fn laid_out_runs(texts: &[&str], cx: &mut TestAppContext) -> Vec<(SharedString, TextLayout)> {
    let texts = texts
        .iter()
        .map(|text| SharedString::from(*text))
        .collect::<Vec<_>>();
    let view = cx.add_window({
        let texts = texts.clone();
        move |_, _| PlainRunLayoutView {
            texts,
            layouts: Vec::new(),
        }
    });
    cx.update_window(*view, |_, window, cx| {
        let _ = window.draw(cx);
    })
    .unwrap();
    let layouts = cx.update(|cx| view.read(cx).unwrap().layouts.clone());
    texts.into_iter().zip(layouts).collect()
}

fn plain_snapshot(anchor: Point<Pixels>, cursor: Point<Pixels>) -> TextSelectionSnapshot {
    TextSelectionSnapshot::new(
        TextSelectionEndpoint::new(None, anchor),
        TextSelectionEndpoint::new(None, cursor),
    )
    .with_window_points(Some(TextSelectionWindowPoints { anchor, cursor }))
}

fn text_run(order: u64, text: SharedString, layout: TextLayout) -> TextSelectionRun {
    let bounds = layout.bounds();
    TextSelectionRun::new(text, layout, bounds).with_document_order(order)
}

struct RetainedSelectionText {
    text: Entity<crate::text::TextViewState>,
    renders: Rc<Cell<usize>>,
    scrollable: bool,
}

struct RetainedSelectionRoot {
    texts: Vec<Entity<RetainedSelectionText>>,
}

#[cfg(feature = "gpui-fast")]
struct RetainedScrollingSelectionRoot {
    text: Entity<RetainedSelectionText>,
    unrelated: Entity<RetainedSelectionText>,
    scroll: gpui::ScrollHandle,
}

fn draw_selection_frame(cx: &mut gpui::VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// Dispatch the gesture and copy in the same update, before either paint
/// or the TextView's selection subscription can repair its copy cache.
fn select_retained_texts(last: usize, release: bool, cx: &mut gpui::VisualTestContext) -> String {
    cx.update(|window, cx| {
        let state = WindowSelectionState::existing(window, cx).unwrap();
        let mut bounds = state
            .read(cx)
            .participants
            .borrow()
            .values()
            .map(|participant| participant.registration.text_bounds[0])
            .collect::<Vec<_>>();
        bounds.sort_by(|a, b| a.top().partial_cmp(&b.top()).unwrap());
        let start = point(bounds[0].left() + px(0.1), bounds[0].center().y);
        let end = point(bounds[last].right() - px(0.1), bounds[last].center().y);
        window.dispatch_event(
            gpui::PlatformInput::MouseDown(MouseDownEvent {
                position: start,
                button: MouseButton::Left,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        window.dispatch_event(
            gpui::PlatformInput::MouseMove(MouseMoveEvent {
                position: end,
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            }),
            cx,
        );
        if release {
            window.dispatch_event(
                gpui::PlatformInput::MouseUp(MouseUpEvent {
                    position: end,
                    button: MouseButton::Left,
                    modifiers: gpui::Modifiers::default(),
                    click_count: 1,
                }),
                cx,
            );
        }
        assert!(TextSelection::has_selection(window, cx));
        TextSelection::selected_text(window, cx)
    })
}

/// A view reading the window's selection state, beside selectable text,
/// counting its renders.
#[cfg(feature = "gpui-fast")]
struct SelectionStateReader {
    renders: Rc<Cell<usize>>,
}

/// The selectable text of a [`ToggleSelectionElementView`] beside a
/// [`SelectionStateReader`].
#[cfg(feature = "gpui-fast")]
struct ReaderBesideSelectionView {
    text: gpui::Entity<ToggleSelectionElementView>,
    reader: gpui::Entity<SelectionStateReader>,
}

/// Each text a [`crate::SelectableText`] of its own, one below the other.
struct SelectableTextsView {
    texts: Vec<&'static str>,
}

/// The middle of the character at `index` of `text`, as it was painted.
fn painted_position(text: &str, index: usize, window: &Window, cx: &App) -> Point<Pixels> {
    let state = WindowSelectionState::existing(window, cx).unwrap();
    let participants = state.read(cx).participants.borrow();
    participants
        .values()
        .filter_map(|registration| registration.participant.upgrade())
        .find_map(|participant| {
            let runs = participant.read(cx).runs.borrow();
            let run = runs.iter().find(|run| run.text.as_ref() == text)?;
            let position = run.position_for_index(index)?;
            Some(point(
                position.x + px(1.),
                position.y + run.layout.line_height() / 2.,
            ))
        })
        .unwrap()
}

/// Presses the left button `click_count` times at the character `index`
/// of `text`, and returns where.
fn press_at(
    text: &str,
    index: usize,
    click_count: usize,
    shift: bool,
    cx: &mut gpui::VisualTestContext,
) -> Point<Pixels> {
    let position = cx.update(|window, cx| painted_position(text, index, window, cx));
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: gpui::Modifiers {
            shift,
            ..Default::default()
        },
        button: MouseButton::Left,
        click_count,
        first_mouse: false,
    });
    position
}

/// Drags the pressed button to the character `index` of `text`, and
/// returns the text selected there.
fn drag_to(text: &str, index: usize, cx: &mut gpui::VisualTestContext) -> String {
    let position = cx.update(|window, cx| painted_position(text, index, window, cx));
    cx.simulate_event(MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        modifiers: gpui::Modifiers::default(),
    });
    painted_selection(cx)
}

fn release(click_count: usize, cx: &mut gpui::VisualTestContext) {
    let position = cx.update(|window, _| window.mouse_position());
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: gpui::Modifiers::default(),
        button: MouseButton::Left,
        click_count,
    });
}

fn painted_selection(cx: &mut gpui::VisualTestContext) -> String {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        TextSelection::selected_text(window, cx)
    })
}

mod cases;
mod editing;
mod events;
mod render;
mod render_2;
mod selection;
mod selection_2;
