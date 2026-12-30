// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::base::ElementExt as _;
use isonomic_ui::component::{
    ActiveTheme, Sizable, Size,
    table::{
        Table, TableBody, TableCaption, TableCell, TableFooter, TableHead, TableHeader, TableRow,
    },
    tag::Tag,
    v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Window, prelude::FluentBuilder as _, px, relative,
};

use crate::{ChangeStorySize, section, story_toolbar};

pub struct TableStory {
    focus_handle: FocusHandle,
    size: Size,
    compact: bool,
}

impl TableStory {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            size: Size::default(),
            compact: false,
        }
    }

    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }
}

impl super::Story for TableStory {
    fn title() -> &'static str {
        "Table"
    }

    fn description() -> &'static str {
        "Rows and columns drawn straight from data, with a head and a foot."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Focusable for TableStory {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn status_tag(status: &str) -> Tag {
    match status {
        "Paid" => Tag::success().outline().child(status.to_string()),
        "Pending" => Tag::warning().outline().child(status.to_string()),
        "Unpaid" => Tag::danger().outline().child(status.to_string()),
        _ => Tag::new().child(status.to_string()),
    }
    .xsmall()
}

fn column<T: Styled>(cell: T, compact: bool, fraction: f32) -> T {
    if compact {
        cell.min_w_0().w(relative(fraction))
    } else {
        cell
    }
}

impl Render for TableStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let invoices: Vec<(&str, &str, &str, &str, &str)> = vec![
            ("INV001", "Paid", "Credit Card", "$250.00", "2024-01-15"),
            ("INV002", "Pending", "PayPal", "$150.00", "2024-02-01"),
            ("INV003", "Unpaid", "Bank Transfer", "$350.00", "2024-02-15"),
            (
                "INV004",
                "Paid",
                "Credit Card\nMaster Card / Visa",
                "$450.00",
                "2024-03-01",
            ),
            ("INV005", "Paid", "PayPal", "$550.00", "2024-03-15"),
            (
                "INV006",
                "Pending",
                "Bank Transfer",
                "$200.00",
                "2024-04-01",
            ),
            ("INV007", "Unpaid", "Credit Card", "$300.00", "2024-04-15"),
        ];
        let hover = cx.theme().table_hover;
        let compact = self.compact;
        let story = cx.entity();
        let invoices_section = section("Default")
            .w_full()
            .on_prepaint(move |bounds, _, cx| {
                // Measure inside the section, after sidebar and host padding.
                // The first column requests 150 px and the other four need 100 each.
                let narrow = bounds.size.width < px(550.);
                if narrow != compact {
                    story.update(cx, |story, cx| {
                        story.compact = narrow;
                        cx.notify();
                    });
                }
            });
        let row = || TableRow::new().when(compact, |row| row.flex_wrap());

        v_flex()
            .size_full()
            .gap_6()
            .on_action(cx.listener(|this, action: &ChangeStorySize, _, cx| {
                this.size = action.0;
                cx.notify();
            }))
            .child(story_toolbar(self.size))
            .child(
                invoices_section.child(
                    Table::new()
                        .with_size(self.size)
                        .child(
                            TableHeader::new().child(
                                row()
                                    .child(
                                        column(TableHead::new().w(px(150.)), compact, 0.3)
                                            .child("Invoice"),
                                    )
                                    .child(
                                        column(TableHead::new().col_span(2), compact, 0.7)
                                            .child("Status"),
                                    )
                                    .child(
                                        column(TableHead::new(), compact, 0.5)
                                            .text_right()
                                            .child("Amount"),
                                    )
                                    .child(
                                        column(TableHead::new(), compact, 0.5)
                                            .text_right()
                                            .child("Date"),
                                    ),
                            ),
                        )
                        .child(TableBody::new().children(invoices.iter().map(
                            |(invoice, status, method, amount, date)| {
                                row()
                                    .hover(|this| this.bg(hover))
                                    .child(
                                        column(TableCell::new().w(px(150.)), compact, 0.3)
                                            .child(invoice.to_string()),
                                    )
                                    .child(
                                        column(TableCell::new(), compact, 0.3)
                                            .accessibility_label(*status)
                                            .child(status_tag(status)),
                                    )
                                    .child(
                                        column(TableCell::new(), compact, 0.4)
                                            .child(method.to_string()),
                                    )
                                    .child(
                                        column(TableCell::new(), compact, 0.5)
                                            .text_right()
                                            .child(amount.to_string()),
                                    )
                                    .child(
                                        column(TableCell::new(), compact, 0.5)
                                            .text_right()
                                            .child(date.to_string()),
                                    )
                            },
                        )))
                        .child(
                            TableFooter::new().child(
                                row()
                                    .child(
                                        column(TableCell::new().col_span(3), compact, 0.5)
                                            .child("Total"),
                                    )
                                    .child(
                                        column(TableCell::new().col_span(2), compact, 0.5)
                                            .text_right()
                                            .child("$2,250.00"),
                                    ),
                            ),
                        )
                        .child(TableCaption::new().child("A list of your recent invoices.")),
                ),
            )
            .child(
                section("Bordered").w_full().child(
                    Table::new()
                        .with_size(self.size)
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded(cx.theme().radius)
                        .child(
                            TableHeader::new().child(
                                row()
                                    .child(
                                        column(TableHead::new().w(px(100.)), compact, 0.3)
                                            .child("Invoice"),
                                    )
                                    .child(column(TableHead::new(), compact, 0.7).child("Method"))
                                    .child(
                                        column(TableHead::new(), compact, 0.5)
                                            .text_right()
                                            .child("Amount"),
                                    )
                                    .child(
                                        column(TableHead::new(), compact, 0.5)
                                            .text_right()
                                            .child("Date"),
                                    ),
                            ),
                        )
                        .child(
                            TableBody::new().children(invoices.iter().enumerate().take(6).map(
                                |(ix, (invoice, _, method, amount, date))| {
                                    row()
                                        .when(ix % 2 != 0, |this| this.bg(cx.theme().table_even))
                                        .hover(|this| this.bg(hover))
                                        .child(
                                            column(TableCell::new().w(px(100.)), compact, 0.3)
                                                .child(invoice.to_string()),
                                        )
                                        .child(
                                            column(TableCell::new(), compact, 0.7)
                                                .child(method.to_string()),
                                        )
                                        .child(
                                            column(TableCell::new(), compact, 0.5)
                                                .text_right()
                                                .child(amount.to_string()),
                                        )
                                        .child(
                                            column(TableCell::new(), compact, 0.5)
                                                .text_right()
                                                .child(date.to_string()),
                                        )
                                },
                            )),
                        ),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::{Pixels, TestAppContext, VisualTestContext, div};
    use std::{cell::RefCell, ops::Deref as _, rc::Rc};

    struct Panel {
        width: Pixels,
        story: Entity<TableStory>,
    }

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(self.width).h_full().child(self.story.clone())
        }
    }

    #[isonomic_ui::test]
    fn invoices_follow_panel_resizes_in_the_same_window(cx: &mut TestAppContext) {
        cx.update(isonomic_ui::init);
        let mounted = Rc::new(RefCell::new(None));
        let capture = mounted.clone();
        let window = cx.add_window(move |window, cx| {
            let story = TableStory::view(window, cx);
            let panel = cx.new(|_| Panel {
                width: px(360.),
                story,
            });
            capture.replace(Some(panel.clone()));
            isonomic_ui::component::Root::new(panel, window, cx)
        });
        let panel = mounted.take().unwrap();
        let mut visual = VisualTestContext::from_window(*window.deref(), cx);
        for (width, compact) in [(360., true), (800., false), (360., true)] {
            visual.update(|_, cx| {
                panel.update(cx, |panel, cx| {
                    panel.width = px(width);
                    cx.notify();
                });
            });
            visual.run_until_parked();
            visual.update(|window, cx| window.draw(cx).clear(cx));
            visual.run_until_parked();
            assert_eq!(
                panel.read_with(&visual, |panel, cx| panel.story.read(cx).compact),
                compact,
                "panel width {width}"
            );
        }
    }
}
