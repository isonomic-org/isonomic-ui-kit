// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A panel drawn with documentation under its story.

// The glob also carries GPUI's `test` attribute; keep the built-in one for `#[test]`.
use super::*;
#[allow(unused_imports)]
use core::prelude::v1::test;

#[test]
fn keyboard_reveal_moves_only_as_far_as_needed() {
    let rect = |y, h| Bounds::new(point(px(0.), px(y)), size(px(320.), px(h)));
    let panel = rect(50., 400.);
    assert_eq!(focus_scroll_delta(panel, rect(65., 16.)), px(0.));
    assert_eq!(focus_scroll_delta(panel, rect(30., 16.)), px(28.));
    assert_eq!(focus_scroll_delta(panel, rect(475., 16.)), px(-49.));
    assert_eq!(focus_scroll_delta(panel, rect(90., 800.)), px(-32.));
}

const PANEL_HEIGHT: f32 = 400.;
const DOCS: &str = "## Usage\n\nGive it a range.\n";

/// A story whose root fills the panel around rows drawn only when in view.
struct FillingStory;

impl Render for FillingStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .debug_selector(|| "filling-story".into())
            .child(
                uniform_list("rows", 1000, |range, _, _| {
                    range
                        .map(|ix| div().h(px(20.)).child(format!("Row {ix}")))
                        .collect()
                })
                .size_full()
                .debug_selector(|| "filling-rows".into()),
            )
    }
}

/// A story as tall as what it shows.
struct ShortStory;

impl Render for ShortStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .h(px(40.))
            .debug_selector(|| "short-story".into())
    }
}

/// A panel of a fixed height.
struct Host(Entity<StoryContainer>, f32);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(600.)).h(px(self.1)).child(self.0.clone())
    }
}

/// Draws the panel of `story` with a document of this test's own, and gives
/// the height of its paddings.
fn panel<S: Render>(
    story: impl FnOnce() -> S + 'static,
    cx: &mut TestAppContext,
) -> (f32, &mut VisualTestContext) {
    panel_of_height(PANEL_HEIGHT, story, cx)
}

/// [`panel`], `height` high.
fn panel_of_height<S: Render>(
    height: f32,
    story: impl FnOnce() -> S + 'static,
    cx: &mut TestAppContext,
) -> (f32, &mut VisualTestContext) {
    let docs = [(
        "stepper",
        false,
        "crates/gallery/src/stories/stepper_story.rs",
        DOCS,
    )];

    cx.update(isonomic_ui::init);
    let (host, cx) = cx.add_window_view(|window, cx| {
        let story: AnyView = cx.new(|_| story()).into();
        let container = cx.new(|cx| {
            let mut container = StoryContainer::new(window, cx);
            container.docs = doc_sections::DocSections::from_docs(
                &docs,
                "StepperStory",
                &container.scroll_handle,
                cx,
            );
            container.story = Some(story);
            container
        });
        Host(container, height)
    });
    let paddings = host.read_with(cx, |host, cx| {
        let container = host.0.read(cx);
        assert!(container.docs.is_some(), "the file is read");
        f32::from(container.paddings)
    });
    // The story is measured on the first frame and settles on the next.
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    (paddings, cx)
}

#[isonomic_ui::test]
fn a_story_that_fills_the_panel_keeps_its_height_above_documentation(cx: &mut TestAppContext) {
    let (paddings, cx) = panel(|| FillingStory, cx);

    let story = cx
        .debug_bounds("filling-story")
        .expect("the story is drawn");
    let rows = cx.debug_bounds("filling-rows").expect("the rows are drawn");
    assert_eq!(story.size.height, px(PANEL_HEIGHT - 2. * paddings));
    assert_eq!(rows.size.height, story.size.height);

    // The documentation follows the panel's worth of story.
    let heading = cx
        .debug_bounds("doc-toggle-0")
        .expect("the documentation is drawn");
    assert!(heading.top() >= story.bottom() + px(paddings));
}

#[isonomic_ui::test]
fn documentation_starts_right_under_a_story_shorter_than_the_panel(cx: &mut TestAppContext) {
    let (paddings, cx) = panel(|| ShortStory, cx);

    let story = cx.debug_bounds("short-story").expect("the story is drawn");
    assert_eq!(story.size.height, px(40.));
    let heading = cx
        .debug_bounds("doc-toggle-0")
        .expect("the documentation is drawn");
    assert!(heading.top() >= story.bottom());
    // Under the story: its padding, then the documentation's own and its rule.
    assert!(heading.top() < story.bottom() + px(2. * paddings + 100.));
    assert!(heading.top() < px(PANEL_HEIGHT));
}

#[isonomic_ui::test]
fn a_panel_with_no_height_stops_asking_for_frames(cx: &mut TestAppContext) {
    // A hidden panel is 0 high: its height never becomes known.
    let (_, cx) = panel_of_height(0., || FillingStory, cx);

    let pending = cx.update(|window, cx| {
        for _ in 0..3 {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        }
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
        window.simulate_next_frame(cx)
    });
    assert_eq!(pending, 0, "a frame is asked for on every frame");
}

struct TallFilters;

impl Render for TallFilters {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .flex_none()
            .child(div().h(px(720.)).flex_none())
            .child(
                div().debug_selector(|| "removable-filter".into()).child(
                    isonomic_ui_extra::status_badge::StatusBadge::new("filter", "Draft")
                        .on_remove(|_, _| {}),
                ),
            )
    }
}

#[isonomic_ui::test]
fn a_tab_stop_below_the_fold_is_revealed_on_keyboard_entry(cx: &mut TestAppContext) {
    let (_, cx) = panel(|| TallFilters, cx);
    let before = cx.debug_bounds("removable-filter").expect("filter");
    assert!(before.top() > px(PANEL_HEIGHT));
    // The panel test omits the app's Tab handler. Set keyboard modality
    // before dispatching the same focus traversal as that handler.
    cx.simulate_keystrokes("right");
    cx.update(|window, cx| {
        assert!(window.last_input_was_keyboard());
        window.focus_next(cx);
        for _ in 0..3 {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        }
    });
    let after = cx.debug_bounds("removable-filter").expect("filter");
    assert!(after.top() >= px(0.) && after.bottom() <= px(PANEL_HEIGHT));
}

struct TallActions;

impl Render for TallActions {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .flex_none()
            .child(div().h(px(720.)).flex_none())
            .child(
                div()
                    .debug_selector(|| "retry-row".into())
                    .child(Button::new("retry").small().label("Try again")),
            )
    }
}

#[isonomic_ui::test]
fn keyboard_entry_reveals_a_button_once_and_respects_manual_scroll(cx: &mut TestAppContext) {
    let (_, cx) = panel(|| TallActions, cx);
    let draw = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            for _ in 0..3 {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            }
        });
        cx.debug_bounds("retry-row").expect("retry row")
    };
    assert!(draw(cx).top() > px(PANEL_HEIGHT));
    cx.simulate_keystrokes("right");
    cx.update(|window, cx| window.focus_next(cx));
    let visible = draw(cx);
    assert!(visible.top() >= px(0.) && visible.bottom() <= px(PANEL_HEIGHT));

    // The focused button should not pull the panel back after a wheel event,
    // even when we return to keyboard input without changing focus.
    cx.simulate_event(ScrollEvent {
        position: point(px(100.), px(100.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(600.))),
        ..Default::default()
    });
    assert!(draw(cx).top() > px(PANEL_HEIGHT));
    cx.simulate_keystrokes("right");
    assert!(draw(cx).top() > px(PANEL_HEIGHT));
}
