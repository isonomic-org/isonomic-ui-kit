// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An in-process driver for the automation port, as a test runner drives it.

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use isonomic_ui::{AnyWindowHandle, TestAppContext, automation::Port};
use serde_json::{Value, json};

pub fn scratch(name: &str) -> PathBuf {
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

/// A port called in process, one call at a time, as a test driver would.
pub struct Driver {
    port: Rc<RefCell<Option<Port>>>,
}

impl Driver {
    pub fn new(window: AnyWindowHandle, log: &std::path::Path) -> Self {
        Self::with_port(Port::new(window, log).unwrap())
    }

    pub fn with_port(port: Port) -> Self {
        Self {
            port: Rc::new(RefCell::new(Some(port))),
        }
    }

    pub fn call(&self, cx: &mut TestAppContext, request: Value) -> Value {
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

    pub fn ok(&self, cx: &mut TestAppContext, request: Value) -> Value {
        let answer = self.call(cx, request.clone());
        assert_eq!(answer["ok"], json!(true), "{request} answered {answer}");
        answer["result"].clone()
    }

    pub fn error(&self, cx: &mut TestAppContext, request: Value) -> String {
        let answer = self.call(cx, request.clone());
        assert_eq!(answer["ok"], json!(false), "{request} answered {answer}");
        answer["error"].as_str().unwrap().to_string()
    }
}

pub fn find_node<'a>(nodes: &'a Value, id: &str) -> Option<&'a Value> {
    nodes.as_array()?.iter().find_map(|node| {
        if node["id"] == json!(id) {
            Some(node)
        } else {
            find_node(&node["children"], id)
        }
    })
}
