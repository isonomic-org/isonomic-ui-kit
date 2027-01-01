// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Equal-width cards that reflow as their containing pane changes width.

use gpui::{
    AnyElement, App, IntoElement, ParentElement, Pixels, RenderOnce, Styled, Window, px, relative,
};
use isonomic_ui_base::LogicalStyledExt as _;

use crate::{ActiveTheme as _, v_flex};

/// A wrapping grid. Cards share all available width, with the same column
/// widths in the last row as in the first. The grid grows with its content
/// and can sit in a scrolling page.
///
/// ```
/// use gpui::{ParentElement as _, Styled as _, div, px};
/// use isonomic_ui_component::card_grid::CardGrid;
///
/// let cards = CardGrid::new()
///     .min_column(px(240.))
///     .max_columns(3)
///     .children(["Spring", "Summer", "Autumn", "Winter"].map(|name| div().w_full().child(name)));
/// ```
#[derive(IntoElement)]
pub struct CardGrid {
    min_column: Pixels,
    max_columns: u8,
    gap: Option<Pixels>,
    cards: Vec<AnyElement>,
}

impl Default for CardGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl CardGrid {
    /// Up to three columns of at least 240 px, with the theme's large gap.
    pub fn new() -> Self {
        Self {
            min_column: px(240.),
            max_columns: 3,
            gap: None,
            cards: Vec::new(),
        }
    }

    /// The least space each card needs before another column can fit.
    /// In a narrower pane the single remaining column shrinks to fit.
    pub fn min_column(mut self, width: Pixels) -> Self {
        self.min_column = width.max(px(1.));
        self
    }

    /// The most columns in a row. A value of zero still gives one column.
    pub fn max_columns(mut self, count: u8) -> Self {
        self.max_columns = count.max(1);
        self
    }

    /// Horizontal and vertical space between cards, with none at the edges.
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = Some(gap.max(px(0.)));
        self
    }
}

impl ParentElement for CardGrid {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.cards.extend(elements);
    }
}

impl RenderOnce for CardGrid {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let grid = v_flex().w_full().min_w_0().flex_none();
        if self.cards.is_empty() {
            return grid;
        }
        let gap = self.gap.unwrap_or_else(|| cx.theme().spacing_tokens().lg);

        // Each cell owns one gutter. Offset the wrapping row to cancel the
        // first gutter, so N cards fit at N * min_column + (N - 1) * gap.
        // A minimum share between 1/(N+1) and 1/N prevents an extra column
        // without losing the Nth to floating-point rounding. Flex growth
        // shares the remaining width equally on every line.
        let share = relative(1. / (f32::from(self.max_columns) + 0.5));
        let basis = self.min_column + gap;
        let cell = || {
            v_flex()
                .flex_basis(basis)
                .min_w(share)
                .max_w_full()
                .flex_grow_1()
        };
        let rows = v_flex()
            .flex_row_dir(cx)
            .flex_wrap()
            .ml(-gap)
            .mt(-gap)
            .children(
                self.cards
                    .into_iter()
                    .map(|card| cell().pl(gap).pt(gap).child(card)),
            )
            // Empty cells take their share of an incomplete row. Any that
            // wrap onto a line of their own have no height, gap or content.
            .children((1..self.max_columns).map(|_| cell().h_0()));
        grid.child(rows)
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui::{Context, InteractiveElement as _, Render, TestAppContext, div};
    use isonomic_ui_base::{LayoutDirection, TestSupportExt as _, test_support::find};

    struct Page {
        width: Pixels,
        cards: usize,
        columns: u8,
        gap: Pixels,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // GPUI forces a window root to the viewport's height. Measure the
            // pane inside it, where content determines the height.
            v_flex().child(
                v_flex()
                    .id("page")
                    .test_support()
                    .flex_none()
                    .w(self.width)
                    .child(
                        CardGrid::new()
                            .min_column(px(240.))
                            .max_columns(self.columns)
                            .gap(self.gap)
                            .children(
                                (0..self.cards).map(|i| {
                                    div().id(("card", i)).test_support().w_full().h(px(40.))
                                }),
                            ),
                    ),
            )
        }
    }

    #[gpui::test]
    fn pane_width_sets_columns_and_the_incomplete_row_keeps_its_size(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| direction.set_global(cx));
            let (page, cx) = cx.add_window_view(|_, _| Page {
                width: px(960.),
                cards: 5,
                columns: 3,
                gap: px(16.),
            });
            for (width, columns) in [
                (1200., 3),
                (960., 3),
                (752., 3),
                (751., 2),
                (560., 2),
                (496., 2),
                (495., 1),
                (180., 1),
            ] {
                page.update(cx, |page, cx| {
                    page.width = px(width);
                    cx.notify();
                });
                cx.update(|window, cx| {
                    window.draw(cx).clear(cx);
                    let page = find(window, &[], &"page".into()).unwrap().bounds();
                    let card = |i: usize| find(window, &[], &("card", i).into()).unwrap().bounds();
                    let expected = (width + 16.) / columns as f32 - 16.;
                    let start = |i| {
                        if direction.is_rtl() {
                            card(i).right()
                        } else {
                            card(i).left()
                        }
                    };
                    assert_eq!(
                        start(0),
                        if direction.is_rtl() {
                            page.right()
                        } else {
                            page.left()
                        }
                    );
                    assert_eq!(card(0).top(), page.top());
                    assert_eq!(card(4).bottom(), page.bottom(), "width {width}");
                    for i in 0..5 {
                        assert!(
                            (card(i).size.width - px(expected)).abs() <= px(1.),
                            "width {width}: {:?}",
                            card(i)
                        );
                        assert_eq!(start(i), start(i % columns));
                        assert_eq!(card(i).top(), page.top() + px(56.) * (i / columns));
                        if i % columns > 0 {
                            let gap = if direction.is_rtl() {
                                card(i - 1).left() - card(i).right()
                            } else {
                                card(i).left() - card(i - 1).right()
                            };
                            assert_eq!(gap, px(16.));
                        }
                    }
                });
            }
        }
    }

    #[gpui::test]
    fn no_phantom_height_for_empty_or_full_rows(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for (cards, columns, height) in [(0, 3, 0.), (3, 3, 40.), (2, 0, 80.)] {
            let (_, cx) = cx.add_window_view(move |_, _| Page {
                width: px(960.),
                cards,
                columns,
                gap: px(0.),
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let page = find(window, &[], &"page".into()).unwrap().bounds();
                assert_eq!(page.size.height, px(height));
            });
        }
    }
}
