// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Completion workflows through the styled editor, its real popup, and native input.
//! Popup bounds verify caret anchoring; text, focus, and provider requests
//! verify the workflow, with acceptance proving that menu actions were routed.

use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    rc::Rc,
    task::{Poll, Waker},
};

use isonomic_ui::{
    App, AppContext, Bounds, Context, Entity, Keystroke, MouseButton, Pixels, Result, SharedString,
    Subscription, Task, TestAppContext, Window, WindowHandle,
    component::input::{
        CodeActionProvider, CompletionProvider, Editor, EditorState, Input, InputEvent, InputState,
        Rope, ShowCompletions,
    },
    div, point,
    prelude::*,
    px, size,
    test::{TestEventExt, TestWindowExt},
};
use lsp_types::{
    CodeAction, CompletionContext, CompletionItem, CompletionResponse, CompletionTextEdit,
    CompletionTriggerKind, Position, Range, TextEdit,
};

use crate::common;

#[derive(Debug, PartialEq)]
struct CompletionRequest {
    text: String,
    offset: usize,
    trigger: CompletionContext,
}

#[derive(Default)]
struct Suggestions {
    requests: RefCell<Vec<CompletionRequest>>,
    deferred: bool,
    pending: RefCell<Vec<Rc<RefCell<PendingResponse>>>>,
}

#[derive(Default)]
struct PendingResponse {
    response: Option<Result<CompletionResponse>>,
    waker: Option<Waker>,
}

struct CompletionEditor {
    state: Entity<EditorState>,
    other: Entity<InputState>,
    readonly: bool,
    disabled: bool,
    docked_to_bottom: bool,
}

struct Fixture {
    handle: WindowHandle<isonomic_ui::base::Root>,
    state: Entity<EditorState>,
    provider: Rc<Suggestions>,
    view: Entity<CompletionEditor>,
    blurs: Rc<Cell<usize>>,
    _subscription: Subscription,
}

struct CaretSuggestions;

fn protection_invalidates_completion(cx: &mut TestAppContext, disabled: bool) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.protect(!disabled, disabled, cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.input("ignored", cx);
    cx.update_window(fixture.handle.into(), |_, window, cx| {
        assert_eq!(
            window.find(("input", fixture.state.entity_id())).value(),
            Some("p")
        );
        assert_eq!(fixture.state.read(cx).value(), "p");
    })
    .unwrap();
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
    fixture.protect(false, false, cx);
    // No click: re-enabling cannot rely on pointer cancellation to clear stale work.
    fixture.press("enter", cx);
    fixture.assert_editor("p\n", cx);
}

#[cfg(target_os = "macos")]
const CODE_ACTIONS: &str = "cmd-.";
#[cfg(not(target_os = "macos"))]
const CODE_ACTIONS: &str = "ctrl-.";

struct Actions {
    id: &'static str,
    fail: bool,
    requests: RefCell<Vec<(String, std::ops::Range<usize>)>>,
    performed: RefCell<Vec<(String, bool)>>,
}

fn code_action_fixture(cx: &mut TestAppContext, providers: Vec<Rc<Actions>>) -> Fixture {
    let fixture = Fixture::new(cx);
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().completion_provider = None;
        state.lsp_mut().code_action_providers = providers
            .into_iter()
            .map(|provider| provider as Rc<dyn CodeActionProvider>)
            .collect();
    });
    fixture.input("value", cx);
    fixture.press("shift-left", cx);
    fixture.press("shift-left", cx);
    fixture
}

/// Offers one action named after the range it was asked about.
#[derive(Default)]
struct RangeActions {
    performed: RefCell<Vec<String>>,
}

fn protection_round_trip_invalidates_completion(cx: &mut TestAppContext, disabled: bool) {
    let fixture = Fixture::deferred(cx);
    fixture.start_completion(cx);
    fixture.protect(!disabled, disabled, cx);
    fixture.protect(false, false, cx);
    fixture.assert_editor("p", cx);
    fixture.provider.respond(0, Some("print"));
    fixture.settle(cx);
    fixture.press("enter", cx);
    fixture.assert_editor("p\n", cx);
    assert_eq!(fixture.provider.requests.borrow().len(), 1);
}

#[derive(Default)]
struct InlineSuggestions {
    requests: RefCell<Vec<(String, usize)>>,
    fail: bool,
}

fn inline_fixture(cx: &mut TestAppContext, fail: bool) -> (Fixture, Rc<InlineSuggestions>) {
    let fixture = Fixture::new(cx);
    let provider = Rc::new(InlineSuggestions {
        fail,
        ..Default::default()
    });
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().completion_provider = Some(provider.clone());
    });
    fixture.input("p", cx);
    // Advance the deterministic executor clock; never sleep or wait on wall time.
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(1));
    fixture.settle(cx);
    assert_eq!(*provider.requests.borrow(), vec![("p".into(), 1)]);
    fixture.assert_editor("p", cx);
    (fixture, provider)
}

#[derive(Clone, Copy)]
enum DefinitionResponse {
    Location,
    Empty,
    Error,
}

struct Definitions {
    response: Cell<DefinitionResponse>,
    requests: RefCell<Vec<(String, usize)>>,
    deferred: Cell<bool>,
    pending: RefCell<Vec<Rc<RefCell<DefinitionGate>>>>,
}

#[derive(Default)]
struct DefinitionGate {
    released: bool,
    waker: Option<Waker>,
}

fn definition_fixture(
    cx: &mut TestAppContext,
    response: DefinitionResponse,
) -> (Fixture, Rc<Definitions>) {
    let fixture = Fixture::new(cx);
    // GoToDefinition is public but has no default shortcut. Hosts can bind it;
    // exercise that supported action path through a real key event.
    cx.update(|cx| {
        cx.bind_keys([isonomic_ui::KeyBinding::new(
            "f12",
            isonomic_ui::component::input::GoToDefinition,
            Some("Input"),
        )])
    });
    let provider = Rc::new(Definitions {
        response: Cell::new(response),
        requests: RefCell::new(Vec::new()),
        deferred: Cell::new(false),
        pending: RefCell::new(Vec::new()),
    });
    fixture.state.update(cx, |state, _| {
        state.lsp_mut().completion_provider = None;
        state.lsp_mut().definition_provider = Some(provider.clone());
    });
    fixture.input("source target", cx);
    for _ in 0..7 {
        fixture.press("left", cx);
    }
    cx.update(|cx| assert_eq!(fixture.state.read(cx).cursor(), 6));
    (fixture, provider)
}

fn pending_definition_fixture(cx: &mut TestAppContext) -> (Fixture, Rc<Definitions>) {
    let (fixture, provider) = definition_fixture(cx, DefinitionResponse::Location);
    provider.deferred.set(true);
    fixture.press("f12", cx);
    assert_eq!(
        *provider.requests.borrow(),
        vec![("source target".into(), 6)]
    );
    (fixture, provider)
}

#[path = "completions/cases.rs"]
mod cases;
#[path = "completions/cursor.rs"]
mod cursor;
#[path = "completions/editing.rs"]
mod editing;
#[path = "completions/events.rs"]
mod events;
#[path = "completions/state.rs"]
mod state;
#[path = "completions/traits.rs"]
mod traits;
