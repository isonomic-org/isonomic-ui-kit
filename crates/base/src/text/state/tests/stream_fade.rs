use std::{cell::Cell, ops::Range, rc::Rc, time::Duration};

use gpui::{Entity, TestAppContext};

use super::super::*;
use crate::{motion::Easing, text::stream_fade::TextLeafKey};

/// Long enough that a debug test cannot outrun the fade before it
/// samples the first frame.
const FADE: Duration = Duration::from_secs(10);

fn fading_state(markdown: &str, cx: &mut TestAppContext) -> Entity<TextViewState> {
    cx.update(crate::init);
    let state = cx.update(|cx| {
        cx.new(|cx| {
            TextViewState::markdown(markdown, cx).motion(
                TextViewMotion::default()
                    .with_stream_fade(FADE)
                    .with_stream_fade_easing(Easing::Linear),
            )
        })
    });
    cx.run_until_parked();
    state
}

/// The fade ranges of `key` sampled right now, or `None` when the
/// state has nothing fading.
fn fades(
    state: &Entity<TextViewState>,
    key: TextLeafKey,
    cx: &mut TestAppContext,
) -> Option<Vec<Range<usize>>> {
    state.update(cx, |state, _| {
        let frame = state.stream_fade.frame(Instant::now(), false)?;
        let fades = frame.fades(key)?;
        assert!(
            fades.iter().all(|(_, fade_out)| *fade_out > 0.9),
            "a fade sampled right after it starts is still transparent: {fades:?}"
        );
        Some(fades.iter().map(|(range, _)| range.clone()).collect())
    })
}

#[gpui::test]
fn push_str_fades_only_the_appended_text(cx: &mut TestAppContext) {
    let state = fading_state("hello", cx);
    state.update(cx, |state, cx| state.push_str(" world", cx));
    cx.run_until_parked();

    assert_eq!(fades(&state, TextLeafKey::block(0), cx), Some(vec![5..11]));

    state.update(cx, |state, _| {
        let later = Instant::now() + FADE + Duration::from_secs(1);
        assert!(state.stream_fade.frame(later, false).is_none());
        assert!(state.stream_fade.frame(Instant::now(), false).is_none());
    });
}

#[gpui::test]
fn overtaken_parse_preserves_the_remaining_chunks_fade(cx: &mut TestAppContext) {
    let state = fading_state("hello", cx);
    let parsed = super::push_and_parse(&state, " one", cx);
    state.update(cx, |state, cx| {
        state.push_str(" two", cx);
        state.commit_parsed_update(parsed, cx);
    });
    assert_eq!(fades(&state, TextLeafKey::block(0), cx), Some(vec![5..9]));

    cx.run_until_parked();
    assert_eq!(
        fades(&state, TextLeafKey::block(0), cx),
        Some(vec![5..9, 9..13])
    );
}

#[gpui::test]
fn overtaken_parse_preserves_a_remaining_blocks_fade(cx: &mut TestAppContext) {
    let state = fading_state("hello", cx);
    let parsed = super::push_and_parse(&state, " one", cx);
    state.update(cx, |state, cx| {
        state.push_str("\n\nsecond", cx);
        state.commit_parsed_update(parsed, cx);
    });
    assert_eq!(fades(&state, TextLeafKey::block(0), cx), Some(vec![5..9]));

    // A third chunk arrives while the second is still uncommitted.
    state.update(cx, |state, cx| state.push_str(" third", cx));
    cx.run_until_parked();
    let ranges = fades(&state, TextLeafKey::block(11), cx).expect("new paragraph fades");
    assert_eq!(
        ranges.into_iter().flatten().collect::<Vec<_>>(),
        (0..12).collect::<Vec<_>>()
    );
}

#[gpui::test]
fn set_text_extending_the_text_fades_like_push_str(cx: &mut TestAppContext) {
    let state = fading_state("hello", cx);
    state.update(cx, |state, cx| state.set_text("hello world", cx));
    cx.run_until_parked();

    assert_eq!(fades(&state, TextLeafKey::block(0), cx), Some(vec![5..11]));
}

#[gpui::test]
fn set_text_replacing_the_text_shows_it_at_once(cx: &mut TestAppContext) {
    let state = fading_state("hello", cx);
    state.update(cx, |state, cx| state.push_str(" world", cx));
    cx.run_until_parked();
    assert!(fades(&state, TextLeafKey::block(0), cx).is_some());

    state.update(cx, |state, cx| state.set_text("other", cx));
    cx.run_until_parked();

    assert_eq!(fades(&state, TextLeafKey::block(0), cx), None);
}

#[gpui::test]
fn completed_markup_refades_from_the_divergence(cx: &mut TestAppContext) {
    // The paragraph renders `text` (trailing space trimmed), then
    // `text **bo` literally.
    let state = fading_state("text ", cx);
    state.update(cx, |state, cx| state.push_str("**bo", cx));
    cx.run_until_parked();
    assert_eq!(fades(&state, TextLeafKey::block(0), cx), Some(vec![4..9]));

    // `text **bold**` renders `text bold`: the space keeps its fade,
    // the glyphs from byte 5 on changed and fade again as one run.
    state.update(cx, |state, cx| state.push_str("ld**", cx));
    cx.run_until_parked();
    assert_eq!(
        fades(&state, TextLeafKey::block(0), cx),
        Some(vec![4..5, 5..9])
    );
}

#[gpui::test]
fn without_stagger_an_update_fades_as_one_chunk(cx: &mut TestAppContext) {
    let state = fading_state("hello", cx);
    state.update(cx, |state, cx| state.push_str(" one two three", cx));
    cx.run_until_parked();

    assert_eq!(fades(&state, TextLeafKey::block(0), cx), Some(vec![5..19]));
}

#[gpui::test]
fn words_of_one_update_start_one_after_another(cx: &mut TestAppContext) {
    let stagger = Duration::from_millis(100);
    let state = fading_state("hello", cx);
    state.update(cx, |state, _| {
        state.set_motion(
            TextViewMotion::default()
                .with_stream_fade(FADE)
                .with_stream_fade_stagger(stagger)
                .with_stream_fade_easing(Easing::Linear),
        )
    });
    state.update(cx, |state, cx| state.push_str(" one two three", cx));
    cx.run_until_parked();

    state.update(cx, |state, _| {
        let frame = state
            .stream_fade
            .frame(Instant::now() + stagger * 3, false)
            .expect("words still fading");
        let fades = frame.fades(TextLeafKey::block(0)).expect("paragraph fades");
        let ranges: Vec<_> = fades.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(ranges, vec![5..10, 10..14, 14..19]);
        // A later word has faded less, so it is still more transparent.
        assert!(
            fades[0].1 < fades[1].1 && fades[1].1 < fades[2].1,
            "{fades:?}"
        );
    });
}

#[gpui::test]
fn a_new_paragraph_fades_as_a_whole(cx: &mut TestAppContext) {
    let state = fading_state("first", cx);
    state.update(cx, |state, cx| state.push_str("\n\nsecond", cx));
    cx.run_until_parked();

    assert_eq!(fades(&state, TextLeafKey::block(0), cx), None);
    assert_eq!(fades(&state, TextLeafKey::block(7), cx), Some(vec![0..6]));
}

#[gpui::test]
fn code_block_text_fades_by_block(cx: &mut TestAppContext) {
    let state = fading_state("```rs\nlet", cx);
    state.update(cx, |state, cx| state.push_str(" x", cx));
    cx.run_until_parked();

    assert_eq!(fades(&state, TextLeafKey::block(0), cx), Some(vec![3..5]));
}

#[gpui::test]
fn table_cells_fade_by_ordinal(cx: &mut TestAppContext) {
    let state = fading_state("| a | b |\n|---|---|\n| c | d", cx);
    state.update(cx, |state, cx| state.push_str("e |", cx));
    cx.run_until_parked();

    assert_eq!(fades(&state, TextLeafKey::table_cell(0, 2), cx), None);
    assert_eq!(
        fades(&state, TextLeafKey::table_cell(0, 3), cx),
        Some(vec![1..2])
    );
}

#[gpui::test]
fn zero_duration_records_nothing(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown("hello", cx)));
    cx.run_until_parked();
    state.update(cx, |state, cx| state.push_str(" world", cx));
    cx.run_until_parked();

    state.update(cx, |state, _| {
        assert!(state.stream_fade.frame(Instant::now(), false).is_none());
    });
}

#[gpui::test]
fn reduced_motion_drops_the_fade(cx: &mut TestAppContext) {
    let state = fading_state("hello", cx);
    state.update(cx, |state, cx| state.push_str(" world", cx));
    cx.run_until_parked();

    state.update(cx, |state, _| {
        assert!(state.stream_fade.frame(Instant::now(), true).is_none());
        assert!(state.stream_fade.frame(Instant::now(), false).is_none());
    });
}

#[gpui::test]
fn a_fade_repaints_on_a_timer_until_nothing_fades(cx: &mut TestAppContext) {
    struct FadeRoot(Entity<TextViewState>);
    impl Render for FadeRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::text::TextView::new(&self.0)
        }
    }

    let state = fading_state("hello", cx);
    let (_, cx) = cx.add_window_view(|_, _| FadeRoot(state.clone()));
    let notifies = Rc::new(Cell::new(0));
    let _subscription = cx.update(|_, cx| {
        let notifies = notifies.clone();
        cx.observe(&state, move |_, _| notifies.set(notifies.get() + 1))
    });

    state.update(cx, |state, cx| state.push_str(" world", cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let before = notifies.get();

    cx.executor().advance_clock(STREAM_FADE_TICK / 2);
    cx.run_until_parked();
    assert_eq!(notifies.get(), before);

    // Each tick repaints once, and that frame schedules the next tick.
    for tick in 1..=3 {
        cx.executor().advance_clock(STREAM_FADE_TICK);
        cx.run_until_parked();
        assert_eq!(notifies.get(), before + tick);
    }

    // Replacing the text drops the fade, so the ticks stop.
    state.update(cx, |state, cx| state.set_text("other", cx));
    cx.run_until_parked();
    cx.executor().advance_clock(STREAM_FADE_TICK);
    cx.run_until_parked();
    let after = notifies.get();
    cx.executor().advance_clock(STREAM_FADE_TICK * 10);
    cx.run_until_parked();
    assert_eq!(notifies.get(), after);
    assert!(state.read_with(cx, |state, _| state.fade_tick.is_none()));
}
