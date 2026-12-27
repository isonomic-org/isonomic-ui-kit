// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The approval card in a headless window: its note on an action that
//! cannot be taken back is readable text, and the split Approve button
//! allows once.

use std::{cell::RefCell, rc::Rc};

use isonomic_ui::{
    AppContext as _, Bounds, Context, ElementId, IntoElement, ParentElement as _, Point, Render,
    Role, Styled as _, TestAppContext, Window, WindowBounds, WindowHandle, WindowOptions,
    base::Root,
    div, px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use isonomic_ui_extra::approval_card::{ApprovalCard, IRREVERSIBLE_NOTE};
use isonomic_ui_extra::permission_prompt::{PermissionPrompt, PermissionRisk};

type Answers = Rc<RefCell<Vec<bool>>>;

struct Harness {
    answers: Answers,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let answers = self.answers.clone();
        div()
            .size_full()
            .p_4()
            .child(
                ApprovalCard::new("card", "Move 11 files?")
                    .detail("From", "Downloads")
                    .detail("To", "Archive")
                    .split_approve(true)
                    .approve_label("Allow once")
                    .always_label("Allow for this chat")
                    .irreversible(true)
                    .on_approve(move |always, _, _| answers.borrow_mut().push(always)),
            )
            .child(
                PermissionPrompt::new("prompt", "Build assistant", "delete a branch")
                    .risk(PermissionRisk::Destructive),
            )
    }
}

fn open(cx: &mut TestAppContext) -> (WindowHandle<Root>, Answers) {
    let answers: Answers = Rc::default();
    let shared = answers.clone();
    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(800.), px(900.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |_, cx| cx.new(|_| Harness { answers: shared }),
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    });
    (window, answers)
}

#[isonomic_ui::test]
fn the_irreversible_note_is_readable_text_on_both(cx: &mut TestAppContext) {
    let (window, _) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let notes = window.find_all_by_label(IRREVERSIBLE_NOTE);
        assert_eq!(notes.len(), 2, "one on the card, one on the prompt");
        assert!(notes.iter().all(|note| note.role() == Some(Role::Label)));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn the_split_approve_allows_once(cx: &mut TestAppContext) {
    let (window, answers) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("Allow for this chat").is_none());
        window.click(
            ElementId::NamedChild(ElementId::from("card").into(), "approve".into()),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*answers.borrow(), [false]);
}
