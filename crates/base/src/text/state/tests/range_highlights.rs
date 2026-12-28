use std::ops::Range;

use gpui::{Entity, TestAppContext};

use super::super::*;
use crate::text::stream_fade::TextLeafKey;

fn state(markdown: &str, cx: &mut TestAppContext) -> Entity<TextViewState> {
    cx.update(crate::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown(markdown, cx)));
    cx.run_until_parked();
    state
}

fn highlight(range: Range<usize>) -> RangeHighlight {
    RangeHighlight::new(range, gpui::hsla(0.15, 1., 0.5, 0.4))
}

/// Highlights `ranges` of the current rendered text.
fn set(
    state: &Entity<TextViewState>,
    ranges: impl IntoIterator<Item = Range<usize>>,
    cx: &mut TestAppContext,
) -> Result<(), RangeHighlightError> {
    state.update(cx, |state, cx| {
        state.set_range_highlights(ranges.into_iter().map(highlight), cx)
    })
}

/// The ranges leaf `key` paints, in its own byte space.
fn painted(
    state: &Entity<TextViewState>,
    key: TextLeafKey,
    cx: &mut TestAppContext,
) -> Vec<Range<usize>> {
    state.read_with(cx, |state, _| {
        state.range_highlights.as_ref().map_or(Vec::new(), |frame| {
            frame
                .backgrounds(key)
                .iter()
                .map(|(range, _)| range.clone())
                .collect()
        })
    })
}

fn has_highlights(state: &Entity<TextViewState>, cx: &mut TestAppContext) -> bool {
    state.read_with(cx, |state, _| state.range_highlights.is_some())
}

pub(super) struct Root {
    pub(super) state: Entity<TextViewState>,
}

/// The ranges of the current rendered text converted from `sources`.
fn converted(
    state: &Entity<TextViewState>,
    sources: impl IntoIterator<Item = Range<usize>>,
    cx: &mut TestAppContext,
) -> Vec<Option<Range<usize>>> {
    state.read_with(cx, |state, _| {
        let text = state.rendered_text();
        sources
            .into_iter()
            .map(|source| text.range_for_source(source))
            .collect()
    })
}

fn find(haystack: &str, needle: &str) -> Range<usize> {
    let start = haystack.find(needle).unwrap();
    start..start + needle.len()
}

mod cases;
mod highlight;
