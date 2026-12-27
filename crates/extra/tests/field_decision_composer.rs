// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A long hint wraps, each decision's buttons say which decision they answer,
//! and Enter ends a composition without sending, in a headless window.

use std::{cell::RefCell, rc::Rc};

use isonomic_ui::{
    AnyView, AppContext as _, Bounds, Context, ElementId, Entity, IntoElement, ParentElement as _,
    Point, Render, SharedString, Styled as _, Subscription, TestAppContext, VisualTestContext,
    Window, WindowBounds, WindowHandle, WindowOptions, base::Root, div, px, size,
    test::TestWindowExt as _,
};
use isonomic_ui_extra::{
    labelled_field::LabelledField,
    prompt_composer::{PromptComposer, PromptComposerEvent},
    quick_decision_list::{QuickDecision, QuickDecisionList},
};

struct Holder(AnyView);

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.0.clone())
    }
}

fn open<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) -> (WindowHandle<Root>, Entity<V>) {
    cx.update(isonomic_ui::init);
    let slot: Rc<RefCell<Option<Entity<V>>>> = Default::default();
    let kept = slot.clone();
    let window = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(900.), px(700.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let view = cx.new(|cx| build(window, cx));
                *kept.borrow_mut() = Some(view.clone());
                cx.new(|_| Holder(view.into()))
            },
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    });
    cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    let view = slot.borrow().clone().expect("the view");
    (window, view)
}

struct Fields {
    error: bool,
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let words: SharedString =
            "Separated by commas. Leave empty to use the list the endpoint gives.".into();
        let field = LabelledField::new("models", "Models").count(3, 40);
        div().w(px(200.)).child(if self.error {
            field.error(Some(words))
        } else {
            field.hint(words)
        })
    }
}

#[isonomic_ui::test]
fn a_long_hint_or_error_wraps_inside_the_field(cx: &mut TestAppContext) {
    let (window, view) = open(cx, |_, _| Fields { error: false });
    for error in [false, true] {
        view.update(cx, |view, cx| {
            view.error = error;
            cx.notify();
        });
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let note = visual
            .debug_bounds("labelled-field-note")
            .expect("the hint or error");
        assert!(note.size.width <= px(200.), "{error}: {note:?}");
        assert!(note.size.height > px(30.), "{error}: {note:?}");
    }
}

/// The id of a button of decision `decision` in the list "decisions".
fn decision_button(decision: &'static str, button: &'static str) -> ElementId {
    let row = ElementId::NamedChild(
        std::sync::Arc::new(ElementId::from("decisions")),
        decision.into(),
    );
    ElementId::NamedChild(std::sync::Arc::new(row), button.into())
}

struct Decisions;

impl Render for Decisions {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        QuickDecisionList::new("decisions")
            .decision(QuickDecision::new("a", "Send it?"))
            .decision(QuickDecision::new("b", "Archive it?"))
            .on_skip(|_, _, _| {})
    }
}

#[isonomic_ui::test]
fn each_decision_button_is_named_with_its_decision(cx: &mut TestAppContext) {
    let (window, _) = open(cx, |_, _| Decisions);
    cx.update_window(window.into(), |_, window, _| {
        for (decision, title) in [("a", "Send it?"), ("b", "Archive it?")] {
            for (button, answer) in [("primary", "Yes"), ("secondary", "No"), ("skip", "Skip")] {
                let name = format!("{answer}: {title}");
                let found = window.find(decision_button(decision, button));
                assert_eq!(found.label(), Some(name.as_str()));
            }
        }
    })
    .unwrap();
}

struct Composing {
    composer: Entity<PromptComposer>,
    sent: Vec<SharedString>,
    _events: Subscription,
}

impl Render for Composing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(600.)).child(self.composer.clone())
    }
}

#[isonomic_ui::test]
fn enter_during_a_composition_does_not_send(cx: &mut TestAppContext) {
    let (window, view) = open(cx, |window, cx: &mut Context<Composing>| {
        let composer = cx.new(|cx| PromptComposer::new("Ask", window, cx));
        let events = cx.subscribe(&composer, |this: &mut Composing, _, event, _| {
            if let PromptComposerEvent::Submit { text, .. } = event {
                this.sent.push(text.clone());
            }
        });
        Composing {
            composer,
            sent: Vec::new(),
            _events: events,
        }
    });
    let composer = view.read_with(cx, |view, _| view.composer.clone());
    cx.update_window(window.into(), |_, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.focus(window, cx);
            composer.compose("ni", window, cx);
            assert!(composer.is_composing(window, cx));
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        composer.update(cx, |composer, cx| {
            assert!(!composer.is_composing(window, cx));
            assert_eq!(composer.text(cx).as_ref(), "ni");
            composer.set_text("", window, cx);
            composer.compose("ni", window, cx);
            composer.commit_composition("你", window, cx);
            assert!(!composer.is_composing(window, cx));
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert_eq!(view.sent, ["你"]));
}
