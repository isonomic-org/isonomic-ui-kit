// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows as many items of a toolbar as there is room for.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, Entity,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Size, Style, Window, point,
    px, size,
};
use isonomic_ui_base::LayoutDirection;

/// The width of the button that opens the rest.
pub(super) const MORE: Pixels = px(28.);

/// What is known of the items from the frames before.
#[derive(Default)]
pub(super) struct FitState {
    /// The width of each item when it was last shown.
    widths: Vec<Pixels>,
    separators: Vec<bool>,
    gap: Pixels,
    /// How many items this frame draws.
    shown: usize,
}

impl FitState {
    /// Takes the items of this frame, and says how many of them to draw.
    pub(super) fn prepare(&mut self, separators: Vec<bool>, gap: Pixels) -> usize {
        self.gap = gap;
        // Other items than before: draw all of them once, to measure them.
        if self.separators != separators {
            self.shown = separators.len();
            self.widths = vec![px(0.); separators.len()];
            self.separators = separators;
        }
        self.shown
    }

    fn row(&self) -> Row {
        Row {
            widths: self.widths.clone(),
            separators: self.separators.clone(),
            gap: self.gap,
        }
    }
}

/// The items in a row, by their widths.
struct Row {
    widths: Vec<Pixels>,
    separators: Vec<bool>,
    gap: Pixels,
}

impl Row {
    /// The width of the first `count` items, with the button after them when
    /// there are more.
    fn width(&self, count: usize) -> Pixels {
        let more = (count < self.widths.len()).then_some(MORE);
        let parts = count + usize::from(more.is_some());
        let items = self.widths[..count]
            .iter()
            .fold(px(0.), |sum, width| sum + *width);
        items + more.unwrap_or_default() + self.gap * parts.saturating_sub(1) as f32
    }

    /// How many items there is room for in `width`.
    fn fitting(&self, width: Pixels) -> usize {
        // Bounds are rounded to whole device pixels.
        let width = width + px(1.);
        let mut count = self.widths.len();
        while count > 0 && self.width(count) > width {
            count -= 1;
        }
        // A separator divides nothing from the button.
        while count < self.widths.len() && count > 0 && self.separators[count - 1] {
            count -= 1;
        }
        count
    }
}

/// Lays out the items there is room for, and the button that opens the rest
/// at the far end.
///
/// The room is known only once the frame is laid out, so a change of width
/// takes one more frame to settle.
pub(super) struct Fit {
    items: Vec<AnyElement>,
    more: Option<AnyElement>,
    state: Entity<FitState>,
}

impl Fit {
    pub(super) fn new(
        items: Vec<AnyElement>,
        more: Option<AnyElement>,
        state: Entity<FitState>,
    ) -> Self {
        Self { items, more, state }
    }
}

impl IntoElement for Fit {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Fit {
    /// The size of each item and of the button.
    type RequestLayoutState = (Vec<Size<Pixels>>, Size<Pixels>);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let free = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let sizes: Vec<_> = self
            .items
            .iter_mut()
            .map(|item| item.layout_as_root(free, window, cx))
            .collect();
        let more = self
            .more
            .as_mut()
            .map(|more| more.layout_as_root(free, window, cx))
            .unwrap_or_default();
        let height = sizes
            .iter()
            .fold(more.height, |height, size| height.max(size.height));
        let row = Rc::new(self.state.update(cx, |state, _| {
            for (width, size) in state.widths.iter_mut().zip(&sizes) {
                *width = size.width;
            }
            state.row()
        }));
        let layout =
            window.request_measured_layout(Style::default(), move |known, available, _, _| {
                let width = known.width.unwrap_or_else(|| match available.width {
                    AvailableSpace::Definite(width) => row.width(row.fitting(width)),
                    AvailableSpace::MinContent => row.width(0),
                    AvailableSpace::MaxContent => row.width(row.widths.len()),
                });
                size(width, height)
            });
        (layout, (sizes, more))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (sizes, more): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (gap, settled) = self.state.update(cx, |state, cx| {
            let shown = state.row().fitting(bounds.size.width);
            let settled = shown == state.shown;
            if !settled {
                state.shown = shown;
                // Drawing again has to wait until this draw is over.
                let state = cx.entity().downgrade();
                window.defer(cx, move |_, cx| {
                    state.update(cx, |_, cx| cx.notify()).ok();
                });
            }
            (state.gap, settled)
        });
        let rtl = LayoutDirection::global(cx).is_rtl();
        let place = |start: Pixels, size: &Size<Pixels>| {
            let x = if rtl {
                bounds.right() - start - size.width
            } else {
                bounds.left() + start
            };
            point(x, bounds.top() + (bounds.size.height - size.height) / 2.)
        };
        // What does not fit yet must not show past the edge.
        let mask = (!settled).then_some(ContentMask { bounds });
        window.with_content_mask(mask, |window| {
            let mut start = px(0.);
            for (item, size) in self.items.iter_mut().zip(sizes.iter()) {
                item.prepaint_at(place(start, size), window, cx);
                start += size.width + gap;
            }
            if let Some(button) = &mut self.more {
                button.prepaint_at(place(bounds.size.width - more.width, more), window, cx);
            }
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let settled = self.state.read(cx).shown == self.items.len();
        let mask = (!settled).then_some(ContentMask { bounds });
        window.with_content_mask(mask, |window| {
            for item in self.items.iter_mut().chain(&mut self.more) {
                item.paint(window, cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(widths: &[f32], separators: &[usize]) -> Row {
        Row {
            widths: widths.iter().map(|width| px(*width)).collect(),
            separators: (0..widths.len())
                .map(|ix| separators.contains(&ix))
                .collect(),
            gap: px(4.),
        }
    }

    #[test]
    fn items_leave_from_the_end_and_make_room_for_the_button() {
        let row = row(&[50., 50., 50.], &[]);
        assert_eq!(row.fitting(px(158.)), 3);
        // Two items take 104, and the button 32 with its gap.
        assert_eq!(row.fitting(px(150.)), 2);
        assert_eq!(row.fitting(px(130.)), 1);
        assert_eq!(row.fitting(px(20.)), 0);
        assert_eq!(super::Row::fitting(&self::row(&[], &[]), px(0.)), 0);
    }

    #[test]
    fn a_separator_does_not_end_the_bar() {
        let row = row(&[50., 1., 50., 1., 50.], &[1, 3]);
        assert_eq!(row.fitting(px(150.)), 3);
        assert_eq!(row.fitting(px(100.)), 1);
    }

    #[test]
    fn the_width_it_asks_for_holds_as_many_items() {
        let row = row(&[50., 1., 50., 1., 50.], &[1, 3]);
        for width in 0..200 {
            let count = row.fitting(px(width as f32));
            assert_eq!(row.fitting(row.width(count)), count, "at {width}");
        }
    }
}
