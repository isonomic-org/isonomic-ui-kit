use gpui::Styled as _;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, TestAppContext,
    Window, div, px,
};

use std::sync::{Arc, Mutex};

use super::RETAINED_LAYOUTS;
use crate::text::{TextView, TextViewState};

/// The same document shown twice in one window, as a preview beside the
/// text: both `Inline`s share every `InlineState`.
struct Twice {
    state: Entity<TextViewState>,
}

impl Render for Twice {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(300.))
            .child(TextView::new(&self.state))
            .child(TextView::new(&self.state))
    }
}

/// Without the hand-over rule the second copy's prepaint replaced the
/// first copy's entry, and the first copy painted with the second's
/// layout — at the second's bounds.
#[gpui::test]
fn the_same_paragraph_rendered_twice_in_a_frame_keeps_one_layout_and_paints_both(
    cx: &mut TestAppContext,
) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, cx| Twice {
        state: cx
            .new(|cx| TextViewState::markdown("First paragraph.\n\nSecond **paragraph**.", cx)),
    });
    cx.run_until_parked();

    // Frame 1 fills the table, frame 2 reuses it; neither may lose the
    // shaped text of either copy (painting an unmeasured placeholder
    // panics inside GPUI).
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let retained = RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len());
    assert_eq!(retained, 2, "one layout per paragraph state");
}

fn hand_over(
    text: &'static str,
    cleanup: Option<&crate::async_util::Sender<()>>,
) -> Arc<Mutex<super::InlineState>> {
    let state = Arc::new(Mutex::new(super::InlineState::default()));
    super::retain_layout(
        &state,
        super::RetainedLayout {
            state: Arc::downgrade(&state),
            styled_text: gpui::StyledText::new(text),
            text: text.into(),
            runs: Vec::new(),
            text_style: gpui::TextStyle::default(),
            base_rtl: None,
        },
        cleanup,
    );
    state
}

/// Tables are per thread and the drop count is global: a hand-over on
/// another thread (tests run side by side) must not use up the drops
/// that this thread's table still has to sweep.
#[test]
fn a_sweep_on_another_thread_leaves_this_threads_dead_layouts_to_it() {
    let dropped = hand_over("dropped", None);
    drop(dropped);
    // The other thread's state outlives this thread's next hand-over, so
    // its drop does not count as a new one here.
    let other = std::thread::spawn(|| hand_over("other thread", None))
        .join()
        .unwrap();
    let _kept = hand_over("kept", None);
    drop(other);

    let (retained, alive) = RETAINED_LAYOUTS.with(|layouts| {
        let layouts = layouts.borrow();
        let alive = layouts
            .values()
            .filter(|retained| retained.state.strong_count() > 0)
            .count();
        (layouts.len(), alive)
    });
    assert_eq!(
        (retained, alive),
        (1, 1),
        "only the live state's layout is left"
    );
}

#[gpui::test]
fn a_background_drop_releases_layouts_without_another_hand_over(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| {
        hand_over(
            "last paragraph",
            Some(&cx.global::<super::RetainedLayoutCleanup>().sender),
        )
    });
    assert_eq!(RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len()), 1);

    cx.background_executor
        .spawn(async move { drop(state) })
        .detach();
    cx.run_until_parked();

    assert!(RETAINED_LAYOUTS.with(|layouts| layouts.borrow().is_empty()));
}

struct Once {
    state: Entity<TextViewState>,
}

impl Render for Once {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(300.)).child(TextView::new(&self.state))
    }
}

/// A paragraph with a code span is laid out by `InlineFlow`, as one
/// `Inline` per wrapped fragment. The fragments' states have to outlive
/// the frame, or every frame shapes the fragments again and leaves the
/// table an entry nobody will take.
#[gpui::test]
fn inline_flow_fragments_keep_their_layouts_across_frames(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, cx| Once {
        state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
    });
    cx.run_until_parked();

    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // "Call ", "foo" and " now.": three fragments on one line.
    let (retained, alive) = RETAINED_LAYOUTS.with(|layouts| {
        let layouts = layouts.borrow();
        (
            layouts.len(),
            layouts
                .values()
                .filter(|retained| retained.state.strong_count() > 0)
                .count(),
        )
    });
    assert_eq!(retained, 3, "one layout per fragment");
    assert_eq!(
        alive, 3,
        "every retained layout belongs to a live fragment state"
    );
}

#[gpui::test]
fn shortening_an_inline_flow_releases_obsolete_fragment_layouts(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let source = "word `code` ".repeat(100);
    let (view, cx) = cx.add_window_view(|_, cx| Once {
        state: cx.new(|cx| TextViewState::markdown(&source, cx)),
    });
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    view.update(cx, |view, cx| {
        view.state.update(cx, |state, cx| {
            state.set_text("word `code` now", cx);
        });
    });
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let alive = RETAINED_LAYOUTS.with(|layouts| {
        layouts
            .borrow()
            .values()
            .filter(|retained| retained.state.strong_count() > 0)
            .count()
    });
    assert_eq!(alive, 3, "one live layout per remaining fragment");
}

/// A text view that is dropped (a closed document, a list row that is
/// gone) gives its shaped text back at the next frame, rather than once
/// the table has filled up with thousands of paragraphs.
#[gpui::test]
fn dropping_a_text_view_releases_its_layouts(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let paragraphs = (0..40)
        .map(|index| format!("Paragraph {index} of the old document."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let (view, cx) = cx.add_window_view(|_, cx| Once {
        state: cx.new(|cx| TextViewState::markdown(&paragraphs, cx)),
    });
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    view.update(cx, |view, cx| {
        view.state = cx.new(|cx| TextViewState::markdown("A new document.", cx));
        cx.notify();
    });
    cx.run_until_parked();

    // The old state drops once nothing holds it (its background parse,
    // the last frame's elements); the first hand-over after that sweeps
    // it. Each frame draws the new paragraph, so it hands one over.
    let count = || {
        RETAINED_LAYOUTS.with(|layouts| {
            let layouts = layouts.borrow();
            let alive = layouts
                .values()
                .filter(|retained| retained.state.strong_count() > 0)
                .count();
            (layouts.len(), alive)
        })
    };
    let mut frames = 0;
    while frames < 3 && count() != (1, 1) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        frames += 1;
    }
    assert_eq!(
        count(),
        (1, 1),
        "within {frames} frames only the new document's paragraph is left"
    );
}

struct Removable {
    state: Option<Entity<TextViewState>>,
}

impl Render for Removable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(300.))
            .children(self.state.as_ref().map(TextView::new))
    }
}

#[gpui::test]
fn closing_the_last_text_view_releases_its_layouts(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let paragraphs = (0..40)
        .map(|index| format!("Paragraph {index} of the closed document."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let (view, cx) = cx.add_window_view(|_, cx| Removable {
        state: Some(cx.new(|cx| TextViewState::markdown(&paragraphs, cx))),
    });
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len()), 40);

    view.update(cx, |view, cx| {
        view.state = None;
        cx.notify();
    });
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }

    assert!(
        RETAINED_LAYOUTS.with(|layouts| layouts.borrow().is_empty()),
        "closing the last document must not need another text layout to release it"
    );
}
