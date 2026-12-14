// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The automation port, driven the way a test runner drives it: request
//! lines in, answer lines out, against a real kit window.

mod common;

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use isonomic_ui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Element, ElementId, Entity,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Render, SharedString,
    TestAppContext, Window,
    automation::{Automation, AutomationOptions, CALLS, Port},
    component::{
        button::Button,
        input::{Input, InputState},
        label::Label,
    },
    div,
    prelude::*,
    px, size,
    test::TestSupportExt as _,
};
use serde_json::{Value, json};

struct Profile {
    name: Entity<InputState>,
    saved: Option<SharedString>,
}

impl Render for Profile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.saved.as_ref().map_or_else(
            || SharedString::from("Not saved"),
            |name| SharedString::from(format!("Saved: {name}")),
        );
        div()
            .id("profile")
            .size_full()
            .flex()
            .flex_col()
            .p_4()
            .gap_4()
            .child(
                Input::new(&self.name)
                    .id("name")
                    .aria_label("Profile name")
                    .w(px(240.)),
            )
            .child(
                Button::new("save")
                    .label("Save")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.saved = Some(this.name.read(cx).value());
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("status")
                    .role(isonomic_ui::Role::Status)
                    .test_support()
                    .aria_label(status.clone())
                    .child(Label::new(status)),
            )
    }
}

/// The id paths of the button and the status line: the kit's window frame,
/// then the view's own ids.
const SAVE: &str = "window-backdrop/root/profile/save";
const STATUS: &str = "window-backdrop/root/profile/status";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("iu-auto-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    dir
}

fn open(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        cx.new(|cx| Profile {
            name: cx.new(|cx| InputState::new(window, cx)),
            saved: None,
        })
    });
    handle.into()
}

/// A port called in process, one call at a time, as a test driver would.
struct Driver {
    port: Rc<RefCell<Option<Port>>>,
}

impl Driver {
    fn new(window: AnyWindowHandle, log: &std::path::Path) -> Self {
        Self {
            port: Rc::new(RefCell::new(Some(Port::new(window, log).unwrap()))),
        }
    }

    fn call(&self, cx: &mut TestAppContext, request: Value) -> Value {
        let answer = Rc::new(RefCell::new(None));
        let (slot, out, line) = (self.port.clone(), answer.clone(), request.to_string());
        cx.spawn(async move |mut cx| {
            let mut port = slot.borrow_mut().take().expect("one call at a time");
            let text = port.call(&line, &mut cx).await;
            *slot.borrow_mut() = Some(port);
            *out.borrow_mut() = Some(text);
        })
        .detach();
        cx.run_until_parked();
        let text = answer.borrow_mut().take().expect("the call answered");
        serde_json::from_str(&text).expect("the answer is JSON")
    }

    fn ok(&self, cx: &mut TestAppContext, request: Value) -> Value {
        let answer = self.call(cx, request.clone());
        assert_eq!(answer["ok"], json!(true), "{request} answered {answer}");
        answer["result"].clone()
    }

    fn error(&self, cx: &mut TestAppContext, request: Value) -> String {
        let answer = self.call(cx, request.clone());
        assert_eq!(answer["ok"], json!(false), "{request} answered {answer}");
        answer["error"].as_str().unwrap().to_string()
    }
}

fn find_node<'a>(nodes: &'a Value, id: &str) -> Option<&'a Value> {
    nodes.as_array()?.iter().find_map(|node| {
        if node["id"] == json!(id) {
            Some(node)
        } else {
            find_node(&node["children"], id)
        }
    })
}

#[isonomic_ui::test]
fn lists_and_drives_a_window(cx: &mut TestAppContext) {
    let window = open(cx);
    let dir = scratch("drive");
    let driver = Driver::new(window, &dir.join("port.jsonl"));

    let hello = driver.ok(cx, json!({"id": 1, "call": "hello"}));
    assert_eq!(hello["calls"], json!(CALLS));
    let answer = driver.call(cx, json!({"id": "x", "call": "fly"}));
    assert_eq!(answer["id"], json!("x"));
    assert!(answer["error"].as_str().unwrap().contains("unknown call"));

    // The tree: role, name, state, bounds, actions and the id path, nested.
    let tree = driver.ok(cx, json!({"call": "tree"}));
    let save = find_node(&tree["nodes"], "save").expect("the button is listed");
    assert_eq!(save["role"], json!("Button"));
    assert_eq!(save["name"], json!("Save"));
    assert_eq!(save["path"], json!(SAVE));
    assert_eq!(save["state"]["visible"], json!(true));
    assert!(save["bounds"]["w"].as_f64().unwrap() > 0.);
    assert!(
        save["actions"]
            .as_array()
            .unwrap()
            .contains(&json!("Click"))
    );
    let status = find_node(&tree["nodes"], "status").unwrap();
    assert_eq!(status["name"], json!("Not saved"));

    // Finding by role and name, by path and by drawn text.
    let found = driver.ok(
        cx,
        json!({"call": "find", "target": {"role": "button", "name": "Save"}}),
    );
    assert_eq!(found["found"][0]["path"], json!(SAVE));
    let found = driver.ok(cx, json!({"call": "find", "target": {"path": STATUS}}));
    assert_eq!(found["found"].as_array().unwrap().len(), 1);
    let found = driver.ok(cx, json!({"call": "find", "target": {"text": "Not saved"}}));
    assert_eq!(found["found"][0]["text"], json!("Not saved"));

    // Pointer actions that change nothing here still answer with the target.
    for action in ["hover", "right", "double", "press", "release"] {
        let done = driver.ok(
            cx,
            json!({"call": "act", "target": "status", "action": action}),
        );
        assert_eq!(done["target"]["path"], json!(STATUS));
    }
    driver.ok(
        cx,
        json!({"call": "act", "target": "status", "action": "scroll", "delta": [0, -40]}),
    );
    driver.ok(
        cx,
        json!({"call": "act", "target": "status", "action": "drag_to", "to": "save"}),
    );

    // Focus moves along the tab order; typing goes to the focus.
    driver.ok(
        cx,
        json!({"call": "act", "target": "name", "action": "focus"}),
    );
    driver.ok(
        cx,
        json!({"call": "wait", "until": "focused", "target": "name", "limit": 0}),
    );
    driver.ok(
        cx,
        json!({"call": "act", "target": "name", "action": "click"}),
    );
    driver.ok(cx, json!({"call": "type", "text": "Ada"}));
    driver.ok(cx, json!({"call": "key", "keys": ["backspace"]}));
    driver.ok(cx, json!({"call": "type", "text": "a"}));
    driver.ok(
        cx,
        json!({"call": "act", "target": {"role": "Button", "name": "Save"}, "action": "click"}),
    );
    let waited = driver.ok(cx, json!({"call": "wait", "until": "present", "target": {"role": "Status", "name": "Saved: Ada"}, "limit": 0}));
    assert_eq!(waited["found"]["path"], json!(STATUS));
    driver.ok(
        cx,
        json!({"call": "wait", "until": "absent", "target": {"text": "Not saved"}, "limit": 0}),
    );

    // A condition that does not hold runs out and says what it saw.
    let error = driver.error(
        cx,
        json!({"call": "wait", "until": "present", "target": "missing", "limit": 0}),
    );
    assert!(error.starts_with("waited 0 ms"), "{error}");
    let error = driver.error(
        cx,
        json!({"call": "act", "target": "missing", "action": "click"}),
    );
    assert!(error.contains("no element matches"), "{error}");
    let error = driver.error(
        cx,
        json!({"call": "act", "target": "save", "action": "smash"}),
    );
    assert!(error.contains("unknown action"), "{error}");
    let error = driver.error(cx, json!({"call": "key", "keys": ""}));
    assert!(error.contains("bad keystroke"), "{error}");

    // Every call so far is in the log, one line each.
    let log = driver.ok(cx, json!({"call": "log", "note": "end of drive"}));
    let lines = std::fs::read_to_string(dir.join("port.jsonl")).unwrap();
    assert_eq!(
        lines.lines().count() as u64,
        log["entries"].as_u64().unwrap() + 1
    );
    let first: Value = serde_json::from_str(lines.lines().next().unwrap()).unwrap();
    assert_eq!(first["request"]["call"], json!("hello"));
    assert_eq!(first["answer"]["ok"], json!(true));
    std::fs::remove_dir_all(dir).unwrap();
}

#[isonomic_ui::test]
fn sets_the_window_presentation(cx: &mut TestAppContext) {
    let window = open(cx);
    let dir = scratch("window");
    let driver = Driver::new(window, &dir.join("port.jsonl"));

    let info = driver.ok(
        cx,
        json!({"call": "window", "theme": "dark", "text_size": 18, "reduce_motion": true, "size": [500, 400]}),
    );
    assert_eq!(info["theme"], json!("dark"));
    assert_eq!(info["text_size"], json!(18.0));
    assert_eq!(info["reduce_motion"], json!(true));
    assert_eq!(info["bounds"]["w"], json!(500.0));
    let scale = info["scale"].clone();
    driver.ok(cx, json!({"call": "window", "scale": scale}));
    let error = driver.error(cx, json!({"call": "window", "scale": 7.5}));
    assert!(
        error.contains("the display sets the scale factor"),
        "{error}"
    );
    let error = driver.error(cx, json!({"call": "window", "theme": "sepia"}));
    assert!(error.contains("unknown theme"), "{error}");
    let error = driver.error(cx, json!({"call": "shot", "path": "frame.jpg"}));
    assert!(error.contains(".png"), "{error}");
    let path = dir.join("save.png");
    let shot = driver.call(cx, json!({"call": "shot", "path": path, "target": "save"}));
    // Test windows draw no pixels unless a renderer is configured; a real
    // window writes the crop.
    if shot["ok"] == json!(true) {
        assert!(path.exists());
        assert_eq!(shot["result"]["target"], json!(SAVE));
    } else {
        let error = shot["error"].as_str().unwrap();
        assert!(error.contains("could not be drawn"), "{error}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// The socket itself is tested with the transport; a request arriving from
/// another thread is how a real event loop runs, which the deterministic
/// test scheduler refuses, so this checks the start and the stop.
#[cfg(unix)]
#[isonomic_ui::test]
fn starts_and_stops_its_socket(cx: &mut TestAppContext) {
    use std::os::unix::fs::{FileTypeExt as _, PermissionsExt as _};

    let window = open(cx);
    let dir = scratch("socket");
    let socket = dir.join("port.sock");
    let port = cx
        .update(|cx| Automation::start(window, AutomationOptions::new(&socket), cx))
        .unwrap();
    assert_eq!(port.socket(), std::fs::canonicalize(&socket).unwrap());
    assert_eq!(port.log(), dir.join("port.jsonl"));
    let meta = std::fs::metadata(&socket).unwrap();
    assert!(meta.file_type().is_socket());
    assert_eq!(meta.permissions().mode() & 0o777, 0o600, "owner-only");
    let log = std::fs::metadata(dir.join("port.jsonl")).unwrap();
    assert_eq!(log.permissions().mode() & 0o777, 0o600, "owner-only");

    // A second port on the same socket is refused while the first listens.
    let error = cx
        .update(|cx| Automation::start(window, AutomationOptions::new(&socket), cx))
        .err()
        .unwrap();
    assert!(error.contains("another port is listening"), "{error}");

    drop(port);
    assert!(!socket.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Forwards to the element it wraps and reads the accessibility node that
/// element writes, the way GPUI reads it when a screen reader is connected.
struct Probe<E> {
    inner: E,
    author_id: Rc<RefCell<Option<String>>>,
}

impl<E: Element> IntoElement for Probe<E> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl<E: Element> Element for Probe<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;
    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let mut node = isonomic_ui::a11y::Node::new(isonomic_ui::a11y::Role::Unknown);
        self.inner.write_a11y_info(&mut node);
        *self.author_id.borrow_mut() = node.author_id().map(str::to_string);
        self.inner
            .prepaint(id, inspector, bounds, layout, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector, bounds, layout, prepaint, window, cx)
    }
}

struct Labelled {
    author_id: Rc<RefCell<Option<String>>>,
}

impl Render for Labelled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("form").child(
            div().id("row").child(Probe {
                inner: div()
                    .id("accept")
                    .role(isonomic_ui::Role::CheckBox)
                    .test_support()
                    .aria_label("Accept"),
                author_id: self.author_id.clone(),
            }),
        )
    }
}

#[isonomic_ui::test]
fn accessibility_nodes_carry_their_id_path(cx: &mut TestAppContext) {
    use isonomic_ui::test::TestWindowExt as _;

    cx.update(isonomic_ui::init);
    let author_id = Rc::new(RefCell::new(None));
    let seen = author_id.clone();
    let (handle, _) = common::open_window(cx, Some(size(px(320.), px(200.))), |_, cx| {
        cx.new(|_| Labelled { author_id: seen })
    });
    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    let path = author_id.borrow().clone();
    assert_eq!(
        path.as_deref(),
        Some("window-backdrop/root/form/row/accept")
    );
    cx.update_window(handle.into(), |_, window, _| {
        assert_eq!(window.find("accept").id_path(), path.unwrap());
    })
    .unwrap();
}

#[test]
fn id_paths_name_elements_not_code() {
    use isonomic_ui::base::test_support::id_path;
    use std::sync::Arc;

    let here = ElementId::CodeLocation(*std::panic::Location::caller());
    let path = [
        ElementId::Name("window-backdrop".into()),
        here.clone(),
        ElementId::NamedChild(Arc::new(here), "bounce".into()),
        ElementId::Name("isonomic_ui_base::button::Button".into()),
        ElementId::Name("settings".into()),
        ElementId::NamedInteger("row".into(), 3),
        ElementId::Integer(7),
    ];
    assert_eq!(id_path(&path), "window-backdrop/settings/row-3/7");

    // An element without an id of its own keeps a short mark, so it never
    // shares its parent's path.
    let line = std::panic::Location::caller();
    let anonymous = [
        ElementId::Name("settings".into()),
        ElementId::NamedChild(Arc::new(ElementId::CodeLocation(*line)), "bounce".into()),
    ];
    assert_eq!(
        id_path(&anonymous),
        format!(
            "settings/@automation.rs:{}:{}-bounce",
            line.line(),
            line.column()
        )
    );
}
