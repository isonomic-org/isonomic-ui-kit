// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, rc::Rc};

use super::open_window_with;
use isonomic_ui::{
    AppContext as _, Context, IntoElement, Render, Role, TestAppContext, Window, WindowHandle,
    base::Root,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use isonomic_ui_extra::usage_meter::{
    UsageHistory, UsageMeter, UsageModel, UsagePart, UsageSummary,
};

struct Meter(Rc<RefCell<Vec<String>>>);

impl Render for Meter {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.0.clone();
        let mut meter = UsageMeter::new("meter", 100.)
            .on_period_change(move |id, _, _| picked.borrow_mut().push(id.to_string()));
        for label in ["A", "B", "C", "D", "E"] {
            meter = meter.period(label, label).part(UsagePart::new(label, 10.));
        }
        meter
    }
}

fn start(window: WindowHandle<Root>, cx: &mut TestAppContext) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn press(window: WindowHandle<Root>, key: &str, cx: &mut TestAppContext) {
    cx.update_window(window.into(), |_, window, cx| {
        window.press(key, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[isonomic_ui::test]
fn usage_meter_selects_periods_and_moves_between_rows(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let log = picked.clone();
    let window = open_window_with(cx, move |_, cx| cx.new(|_| Meter(log)));
    start(window, cx);
    for key in ["right", "right", "left", "home", "right", "end"] {
        press(window, key, cx);
    }
    assert_eq!(*picked.borrow(), ["B", "C", "B", "A", "B", "E"]);

    // Record each row's identity in Tab order before checking directional focus.
    let focused = |cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.focused(cx).expect("row focus")
        })
        .unwrap()
    };
    let mut rows = Vec::new();
    for _ in 0..5 {
        press(window, "tab", cx);
        let handle = focused(cx);
        assert!(!rows.contains(&handle));
        rows.push(handle);
    }
    for (key, index) in [
        ("up", 3),
        ("up", 2),
        ("home", 0),
        ("down", 1),
        ("down", 2),
        ("end", 4),
    ] {
        press(window, key, cx);
        assert_eq!(focused(cx), rows[index], "{key}");
    }
}

struct Summary(usize);

impl Render for Summary {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let days = 1..=self.0;
        let history = UsageHistory::new(days.clone().map(|day| format!("Day {day}")))
            .model(UsageModel::new("Base", days.map(|day| (100., day as f64))));
        UsageSummary::new("summary", history)
    }
}

#[isonomic_ui::test]
fn usage_meter_week_announces_the_picked_day(cx: &mut TestAppContext) {
    check_readout(7, cx);
}

#[isonomic_ui::test]
fn usage_meter_month_announces_the_picked_day(cx: &mut TestAppContext) {
    check_readout(30, cx);
}

fn check_readout(count: usize, cx: &mut TestAppContext) {
    let window = open_window_with(cx, move |_, cx| cx.new(|_| Summary(count)));
    start(window, cx);
    let assert_plot = |readout: &str, cx: &mut TestAppContext| {
        let label = format!("Daily cost by model, {count}-day period. {readout}");
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_by_label(&label).role(), Some(Role::Group));
        })
        .unwrap();
    };
    let hint = "Use arrow keys to move between days.";
    assert_plot(hint, cx);
    for (key, day) in [
        ("right", 1),
        ("right", 2),
        ("right", 3),
        ("left", 2),
        ("home", 1),
        ("right", 2),
        ("end", count),
    ] {
        press(window, key, cx);
        assert_plot(
            &format!("Day {day}: ${day}.00, 100 tokens. Base ${day}.00"),
            cx,
        );
    }
    press(window, "escape", cx);
    assert_plot(hint, cx);
}
