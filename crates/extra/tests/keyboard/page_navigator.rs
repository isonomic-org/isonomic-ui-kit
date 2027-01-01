// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, rc::Rc};

use super::open_view;
use isonomic_ui::{
    AppContext as _, Context, IntoElement, Render, TestAppContext, Window,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use isonomic_ui_extra::page_navigator::PageNavigator;

struct Pages {
    current: usize,
    picks: Rc<RefCell<Vec<usize>>>,
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity();
        PageNavigator::new("pages", self.current, 40)
            .per_page(20)
            .on_page(move |page, _, cx| {
                owner.update(cx, |this, cx| {
                    this.current = page;
                    this.picks.borrow_mut().push(page);
                    cx.notify();
                });
            })
    }
}

#[isonomic_ui::test]
fn page_navigator_keeps_both_boundary_arrows_reachable_and_inert(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let log = picks.clone();
    let window = open_view(cx, move |cx| {
        cx.new(|_| Pages {
            current: 2,
            picks: log,
        })
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    let press = |key: &str, label: &str, disabled: bool, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| window.press(key, cx))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let button = window.find_by_label(label);
            assert_eq!(button.focused(), Some(true), "{label} after {key}");
            assert_eq!(
                button.disabled(),
                disabled.then_some(true),
                "{label} after {key}"
            );
        })
        .unwrap();
    };

    // Select the first page, then return to its now-disabled arrow.
    press("tab", "Page 1", false, cx);
    press("enter", "Page 1, current", false, cx);
    press("shift-tab", "Previous page", true, cx);
    for key in ["enter", "space"] {
        press(key, "Previous page", true, cx);
    }
    assert_eq!(*picks.borrow(), [1]);

    // The last page has the same behavior in the other direction.
    press("tab", "Page 1, current", false, cx);
    press("tab", "Page 2", false, cx);
    press("space", "Page 2, current", false, cx);
    press("tab", "Next page", true, cx);
    for key in ["enter", "space"] {
        press(key, "Next page", true, cx);
    }
    press("shift-tab", "Page 2, current", false, cx);
    assert_eq!(*picks.borrow(), [1, 2]);
}
