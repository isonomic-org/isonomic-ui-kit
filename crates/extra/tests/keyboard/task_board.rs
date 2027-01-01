// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{BoardHarness, open_window_with};
use isonomic_ui::{
    AppContext as _, Role, TestAppContext,
    assets::IconName as AssetIcon,
    base::active_focus_trap,
    hsla, px,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use isonomic_ui_extra::task_board::{BoardLabel, BoardStatus, BoardTask, TaskBoard};

#[isonomic_ui::test]
fn details_take_focus_and_wrap_tab_in_both_directions(cx: &mut TestAppContext) {
    let window = open_window_with(cx, |window, cx| {
        let board = cx.new(|cx| {
            TaskBoard::new("modal", window, cx)
                .statuses(vec![BoardStatus::new("todo", "Todo", AssetIcon::Checkbox)])
                .labels(
                    (0..24)
                        .map(|i| {
                            BoardLabel::new(
                                format!("label-{i}"),
                                format!("Product line {i}"),
                                hsla(0., 0., 0.5, 1.),
                            )
                        })
                        .collect(),
                )
                .tasks(vec![
                    BoardTask::new("a", "T-1", "Write", "todo"),
                    BoardTask::new("b", "T-2", "Review", "todo"),
                ])
        });
        cx.new(|_| BoardHarness { board })
    });
    let opener = "T-1 Write, Todo";
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
        for _ in 0..12 {
            if window.find_by_label(opener).focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find_by_label(opener).focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    // Presence uses the test clock. Let the 380 ms horizontal slide finish
    // before measuring vertical scrolling and the visible keyboard targets.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let dialog = window.find_by_label("T-1 details");
        assert_eq!(dialog.role(), Some(Role::Dialog));
        assert_eq!(dialog.focused(), Some(true));
        let scope = active_focus_trap(window, cx).expect("details must own a focus trap");
        assert!(scope.is_focused(window), "focus must start on the dialog");
        let view = dialog.bounds();
        assert!(window.find_by_label("Delete task").bounds().top() > view.bottom());
        for (key, label) in [
            ("tab", "Close details"),
            ("shift-tab", "Delete task"),
            ("shift-tab", "Product line 23"),
            ("tab", "Delete task"),
            ("tab", "Close details"),
        ] {
            window.press(key, cx);
            // Paint again at the offset computed while measuring the target.
            window.render_frame(cx);
            assert!(scope.contains_focused(window, cx));
            let target = window.find_by_label(label);
            assert_eq!(target.focused(), Some(true), "{label}");
            let ring = target.bounds().dilate(px(3.));
            assert!(
                target.visible(),
                "{label} ring {ring:?} is outside {view:?}"
            );
            assert!(
                ring.top() >= view.top() && ring.bottom() <= view.bottom(),
                "{label} ring {ring:?} clipped by {view:?}"
            );
        }
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(active_focus_trap(window, cx).is_none());
        assert_eq!(window.find_by_label(opener).focused(), Some(true));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn closing_or_replacing_the_open_task_releases_the_details_trap(cx: &mut TestAppContext) {
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let board = cx.new(|cx| {
            TaskBoard::new("host", window, cx)
                .statuses(vec![BoardStatus::new("todo", "Todo", AssetIcon::Checkbox)])
                .tasks(vec![BoardTask::new("a", "T-1", "Write", "todo")])
        });
        *keep.borrow_mut() = Some(board.clone());
        cx.new(|_| BoardHarness { board })
    });
    let board = slot.borrow().clone().expect("board built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        for remove in [false, true] {
            board.update(cx, |board, cx| {
                board.open_task(Some("a".into()), window, cx)
            });
            window.render_frame(cx);
            let scope = active_focus_trap(window, cx).expect("details trap");
            assert!(scope.is_focused(window));
            board.update(cx, |board, cx| {
                if remove {
                    board.set_tasks(Vec::new(), cx);
                } else {
                    board.open_task(None, window, cx);
                }
            });
            window.render_frame(cx);
            assert!(window.try_find_by_label("T-1 details").is_none());
            assert!(active_focus_trap(window, cx).is_none());
            window.press("tab", cx);
            assert!(window.focused(cx).is_some());
            assert!(!scope.contains_focused(window, cx));
        }
    })
    .unwrap();
}
