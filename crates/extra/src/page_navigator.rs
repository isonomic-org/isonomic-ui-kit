// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page navigator: moves through a long list a page at a time, showing which rows are on screen and the pages around the current one.
//!
//! The numbered strip includes both endpoints, the current page and its
//! neighbours. When the strip cannot fit, only the arrows remain. A longer gap
//! shows "…". The current page sits on a soft grey fill. Previous and next
//! turn off at the ends, and an optional "Rows per page" select, left of the
//! range, changes how many rows a page holds.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use isonomic_ui::{
    App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Refineable as _, RenderOnce, Role, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, container_query, div, prelude::FluentBuilder as _, px,
};

/// How many pages hold `total` rows, never fewer than one.
pub fn page_count(total: usize, per_page: usize) -> usize {
    total.div_ceil(per_page.max(1)).max(1)
}

fn slot_limit(siblings: usize) -> usize {
    // The current page and its neighbours, plus two ends and two folds.
    siblings.saturating_mul(2).saturating_add(5)
}

/// Pages to show around `current`, with `None` where a gap folds.
/// Near either end, use the spare slots for nearby page numbers.
pub fn page_window(current: usize, pages: usize, siblings: usize) -> Vec<Option<usize>> {
    let pages = pages.max(1);
    let current = current.clamp(1, pages);
    let len = pages.min(slot_limit(siblings));
    let first = current.saturating_sub(len / 2).clamp(1, pages - len + 1);
    let last = first + (len - 1);
    let mut slots: Vec<_> = (first..=last).map(Some).collect();

    // Only a window of at least five slots can leave pages outside it.
    // Replace the outer pair on each omitted side with its end and fold.
    if first > 1 {
        slots[0] = Some(1);
        slots[1] = None;
    }
    if last < pages {
        slots[len - 2] = None;
        slots[len - 1] = Some(pages);
    }
    slots
}

const BUTTON: f32 = 32.;
const ELLIPSIS: f32 = 20.;
const GAP: f32 = 4.;

fn page_button_width(pages: usize, digit: f32) -> f32 {
    // Reserve a whole pixel for any fractional advance. Individual buttons
    // are snapped to the pixel grid before the strip is painted.
    BUTTON.max((16. + digit * pages.to_string().len() as f32).ceil())
}

fn strip_width(pages: usize, siblings: usize, number_width: f32) -> f32 {
    // Reserve the widest window so numbering stays folded when the user
    // moves to an end. A list longer than the window has at least one gap.
    let slots = slot_limit(siblings);
    let folded = usize::from(pages > slots);
    let numbers = pages.min(slots) - folded;
    2. * BUTTON + GAP + numbers as f32 * (number_width + GAP) + folded as f32 * (ELLIPSIS + GAP)
}

/// Which rows a page holds, such as "21–40 of 312".
pub fn range_label(page: usize, per_page: usize, total: usize) -> String {
    if total == 0 {
        return "No rows".into();
    }
    let per_page = per_page.max(1);
    let page = page.clamp(1, page_count(total, per_page));
    let first = (page - 1) * per_page + 1;
    let last = page.saturating_mul(per_page).min(total);
    format!("{first}\u{2013}{last} of {total}")
}

type PickHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Moves through pages of a list.
#[derive(IntoElement)]
pub struct PageNavigator {
    id: ElementId,
    style: StyleRefinement,
    page: usize,
    total: usize,
    per_page: usize,
    sizes: Vec<usize>,
    siblings: usize,
    on_page: Option<PickHandler>,
    on_per_page: Option<PickHandler>,
}

impl PageNavigator {
    /// Create a navigator on `page` (from 1) of a list with `total` rows.
    pub fn new(id: impl Into<ElementId>, page: usize, total: usize) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            page,
            total,
            per_page: 20,
            sizes: Vec::new(),
            siblings: 1,
            on_page: None,
            on_per_page: None,
        }
    }

    /// Set how many rows a page holds. Twenty by default.
    pub fn per_page(mut self, per_page: usize) -> Self {
        self.per_page = per_page.max(1);
        self
    }

    /// Offer these page sizes in a menu.
    pub fn sizes(mut self, sizes: impl IntoIterator<Item = usize>) -> Self {
        self.sizes = sizes.into_iter().filter(|s| *s > 0).collect();
        self
    }

    /// Show this many pages on each side of the current one. One by default.
    pub fn siblings(mut self, siblings: usize) -> Self {
        self.siblings = siblings;
        self
    }

    /// Run with the page picked.
    pub fn on_page(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_page = Some(Rc::new(handler));
        self
    }

    /// Run with the page size picked.
    pub fn on_per_page(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_per_page = Some(Rc::new(handler));
        self
    }
}

impl Styled for PageNavigator {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn go(
    handler: &Option<PickHandler>,
    page: usize,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let handler = handler.clone();
    move |_, window, cx| {
        if let Some(handler) = &handler {
            handler(page, window, cx);
        }
    }
}

impl RenderOnce for PageNavigator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let quiet = cx.theme().muted_foreground;
        let ink = cx.theme().foreground;
        let pages = page_count(self.total, self.per_page);
        let page = self.page.clamp(1, pages);
        let child = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        // Resolve the same label role as a regular button, including the
        // host font and any text refinements on this navigator.
        let mut style = window.text_style();
        style.refine(&self.style.text);
        style.refine(&div().text_label().style().text);
        let text = window.text_system();
        let font = text.resolve_font(&style.font());
        let digit = text
            .ch_advance(font, style.font_size.to_pixels(window.rem_size()))
            .map(f32::from)
            .unwrap_or(8.);
        let number_width = page_button_width(pages, digit);
        let slots = page_window(page, pages, self.siblings);
        let full_width = strip_width(pages, self.siblings, number_width);
        let arrow =
            |id: &'static str, icon: IconName, label: &'static str, disabled: bool, destination| {
                Button::new(child(String::from(id)))
                    .ghost()
                    .size(px(BUTTON))
                    .icon_size(px(16.))
                    .icon(icon)
                    .accessibility_label(label)
                    .disabled(disabled)
                    .focusable_when_disabled(true)
                    .on_click(go(&self.on_page, destination))
            };
        let previous = arrow(
            "prev",
            IconName::ChevronLeft,
            "Previous page",
            page == 1,
            page.saturating_sub(1).max(1),
        );
        let next = arrow(
            "next",
            IconName::ChevronRight,
            "Next page",
            page == pages,
            page.saturating_add(1).min(pages),
        );
        let mut buttons: Vec<isonomic_ui::AnyElement> = Vec::new();
        for (n, slot) in slots.into_iter().enumerate() {
            match slot {
                Some(p) => {
                    let button = Button::new(child(format!("page-{p}")))
                        .h(px(BUTTON))
                        .w(px(number_width))
                        .px_2()
                        .label(p.to_string());
                    let button = if p == page {
                        button
                            .ghost()
                            .selected(true)
                            .accessibility_label(format!("Page {p}, current"))
                    } else {
                        button
                            .ghost()
                            .accessibility_label(format!("Page {p}"))
                            .on_click(go(&self.on_page, p))
                    };
                    buttons.push(button.into_any_element());
                }
                None => buttons.push(
                    div()
                        .id(child(format!("gap-{n}")))
                        .w(px(ELLIPSIS))
                        .text_center()
                        .text_body()
                        .text_color(quiet)
                        .role(Role::Label)
                        .aria_label("More pages")
                        .child("\u{2026}")
                        .into_any_element(),
                ),
            }
        }
        // Reserve the numbered strip when it fits on a line of its own.
        // Choose its contents from this frame's layout before painting.
        let strip = container_query(move |size, _, _| {
            h_flex()
                .size_full()
                .justify_end()
                .gap(px(GAP))
                .child(previous)
                .when(size.width >= px(full_width), |this| this.children(buttons))
                .child(next)
        })
        .w(px(full_width.ceil()))
        .max_w_full()
        .h(px(BUTTON))
        .ml_auto()
        .flex_none();

        let size_menu = (!self.sizes.is_empty()).then(|| {
            let sizes = self.sizes.clone();
            let current = self.per_page;
            let pick = self.on_per_page.clone();
            Button::new(child("size".into()))
                .h(px(BUTTON))
                .min_w(px(67.))
                .outline()
                .label(current.to_string())
                .dropdown_caret(true)
                .accessibility_label(format!("Rows per page: {current}"))
                .dropdown_menu(move |menu, _, _| {
                    sizes.iter().fold(menu, |menu, size| {
                        let pick = pick.clone();
                        let size = *size;
                        menu.item(
                            PopupMenuItem::new(format!("{size} per page"))
                                .checked(size == current)
                                .on_click(move |_, window, cx| {
                                    if let Some(pick) = &pick {
                                        pick(size, window, cx);
                                    }
                                }),
                        )
                    })
                })
        });

        h_flex()
            .id(self.id.clone())
            .relative()
            .w_full()
            .min_w_0()
            .gap_x_4()
            .gap_y_2()
            .justify_between()
            .flex_wrap()
            .role(Role::Navigation)
            .aria_label(format!("Pages, on page {page} of {pages}"))
            .child(
                h_flex()
                    .gap_4()
                    .min_w_0()
                    .flex_wrap()
                    .text_body()
                    .text_color(quiet)
                    .when_some(size_menu, |this, menu| {
                        this.child(h_flex().gap_2().child("Rows per page").child(menu))
                    })
                    .child({
                        // The row numbers read in ink, the joining "of" stays quiet.
                        let label = range_label(page, self.per_page, self.total);
                        match label.split_once(" of ") {
                            Some((rows, total)) => h_flex()
                                .gap_1()
                                .child(div().text_color(ink).child(rows.to_string()))
                                .child("of")
                                .child(div().text_color(ink).child(total.to_string())),
                            None => h_flex().child(label),
                        }
                    }),
            )
            .child(strip)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_fold_long_gaps_only() {
        assert_eq!(page_window(1, 1, 1), [Some(1)]);
        assert_eq!(
            page_window(5, 10, 1),
            [Some(1), None, Some(4), Some(5), Some(6), None, Some(10)]
        );
        assert_eq!(
            page_window(4, 10, 1),
            [Some(1), Some(2), Some(3), Some(4), Some(5), None, Some(10)]
        );
        assert_eq!(page_window(99, 3, 1), [Some(1), Some(2), Some(3)]);
    }

    #[test]
    fn the_window_stays_full_at_both_ends() {
        let start = [Some(1), Some(2), Some(3), Some(4), Some(5), None, Some(10)];
        let end = [Some(1), None, Some(6), Some(7), Some(8), Some(9), Some(10)];
        for current in 1..=4 {
            assert_eq!(page_window(current, 10, 1), start);
            assert_eq!(page_window(11 - current, 10, 1), end);
        }
        assert_eq!(page_window(1, 7, 1), (1..=7).map(Some).collect::<Vec<_>>());
    }

    #[test]
    fn sibling_counts_control_the_window_at_the_edge_and_in_the_middle() {
        assert_eq!(
            page_window(0, 9, 0),
            [Some(1), Some(2), Some(3), None, Some(9)]
        );
        assert_eq!(
            page_window(5, 9, 0),
            [Some(1), None, Some(5), None, Some(9)]
        );
        assert_eq!(
            page_window(99, 12, 2),
            [
                Some(1),
                None,
                Some(6),
                Some(7),
                Some(8),
                Some(9),
                Some(10),
                Some(11),
                Some(12)
            ]
        );
        assert_eq!(page_window(0, 0, 0), [Some(1)]);
    }

    #[test]
    fn window_and_range_math_handle_the_largest_page() {
        let last = usize::MAX;
        assert_eq!(page_window(last, 3, last), [Some(1), Some(2), Some(3)]);
        assert_eq!(
            page_window(last, last, 1),
            [
                Some(1),
                None,
                Some(last - 4),
                Some(last - 3),
                Some(last - 2),
                Some(last - 1),
                Some(last)
            ]
        );
        assert_eq!(
            range_label(last, 2, last),
            format!("{last}–{last} of {last}")
        );
    }

    #[test]
    fn button_width_accommodates_the_widest_page() {
        assert_eq!(page_button_width(9, 8.1), 32.);
        assert_eq!(page_button_width(10, 8.1), 33.);
        assert_eq!(page_button_width(100, 8.1), 41.);
    }

    #[test]
    fn strip_reserves_the_widest_window_including_the_arrows() {
        assert_eq!(strip_width(1, 1, 32.), 104.);
        for pages in 1..=24 {
            for siblings in 0..=3 {
                let widest = (1..=pages)
                    .map(|page| {
                        let row = page_window(page, pages, siblings);
                        let mut width = BUTTON * 2. + GAP;
                        for slot in row {
                            width += GAP + if slot.is_some() { 33. } else { ELLIPSIS };
                        }
                        width
                    })
                    .fold(0.0_f32, f32::max);
                assert_eq!(strip_width(pages, siblings, 33.), widest);
            }
        }
    }

    #[isonomic_ui::test]
    fn numbers_follow_the_container_on_the_first_frame_after_each_resize(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use isonomic_ui::{
            Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct View(f32);
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().child(
                    div()
                        .w(px(self.0))
                        .child(PageNavigator::new("ledger", 5, 312).on_page(|_, _, _| {})),
                )
            }
        }

        cx.update(isonomic_ui::init);
        let (view, cx) = cx.add_window_view(|_, _| View(294.));
        cx.update(|window, cx| {
            for (width, numbered) in [(294., false), (606., true), (294., false), (606., true)] {
                view.update(cx, |this, cx| {
                    this.0 = width;
                    cx.notify();
                });
                window.render_frame(cx);
                let previous = window.find_by_label("Previous page");
                let next = window.find_by_label("Next page");
                assert!(previous.bounds().right() < next.bounds().left());
                for label in ["Page 1", "Page 4", "Page 5, current", "Page 6", "Page 16"] {
                    assert_eq!(
                        window.try_find_by_label(label).is_some(),
                        numbered,
                        "{label}"
                    );
                }
            }
        });
    }

    #[test]
    fn ranges_cover_the_last_partial_page() {
        assert_eq!(page_count(312, 20), 16);
        assert_eq!(page_count(0, 20), 1);
        assert_eq!(range_label(2, 20, 312), "21\u{2013}40 of 312");
        assert_eq!(range_label(16, 20, 312), "301\u{2013}312 of 312");
        assert_eq!(range_label(1, 20, 0), "No rows");
    }
}
