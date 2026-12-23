// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The automation port: drive a real application window from a UI test.
//!
//! A check build of an application turns on the `automation` feature and
//! starts the port on its main window. The port listens on a Unix socket
//! that only its owner can reach, lists the window's elements and drives
//! them through the window's own event dispatch, the same way the kit's
//! headless tests do ([`crate::test::TestWindowExt`]). It needs no system
//! accessibility or input permission and never waits on a timer: every
//! answer reads a completed frame.
//!
//! The feature never compiles into a release build: it requires debug
//! assertions (see the `isonomic-ui-automation-guard` crate).
//!
//! ```no_run
//! # use isonomic_ui::{App, AnyWindowHandle};
//! # fn open(window: AnyWindowHandle, cx: &mut App) {
//! use isonomic_ui::automation::{Automation, AutomationOptions};
//!
//! // ISONOMIC_UI_AUTOMATION_SOCKET names the socket; nothing starts without it.
//! if let Some(options) = AutomationOptions::from_env() {
//!     let port = Automation::start(window, options, cx).expect("the port starts");
//!     // Keep `port` for as long as the window should answer.
//!     # drop(port);
//! }
//! # }
//! ```
//!
//! # Protocol
//!
//! One JSON object per line each way. A request names its `call`, may carry
//! an `id` that the answer repeats, and carries its arguments beside them.
//! An answer is `{"id", "ok": true, "result"}` or `{"id", "ok": false,
//! "error"}`.
//!
//! A target names one element: `"save"` or `{"id": "save", "within":
//! ["dialog"]}` by its own element id (more than one match is an error),
//! `{"path": "root/dialog/save"}` by its id path as `tree` writes it,
//! `{"role": "Button", "name": "Save"}` by role and accessible name, or
//! `{"text": "Save"}` by drawn text.
//!
//! | Call | Arguments | Does |
//! | --- | --- | --- |
//! | `hello` | | The port's version and calls |
//! | `tree` | `texts` | Every observed element, nested, with role, name, value, state, bounds, actions and id path; `texts: true` adds drawn text |
//! | `find` | `target` | Every element the target matches |
//! | `act` | `target`, `action`, `button`, `offset`, `to`, `delta` | `click`, `double`, `right`, `hover`, `press`, `release`, `drag_to` (to `to`), `scroll` (by `delta`) or `focus` |
//! | `key` | `keys` | Presses keystrokes such as `"cmd-a"` at the focus, each once what the last one changed has reached every view |
//! | `type` | `text` | Types text at the focus, a character at a time, the same way |
//! | `wait` | `until`, `target`, `value`, `frames`, `limit` | Returns once `present`, `absent`, `focused`, `value` or `idle` holds |
//! | `shot` | `path`, `target` | Writes the last frame as a PNG |
//! | `window` | `size`, `theme`, `scale`, `text_size`, `reduce_motion` | Sets the window's presentation and answers it |
//! | `state` | `key` | The facts the application declares through [`AppState`], or the one at `key` (dots step into objects) |
//! | `clock` | `set`, `advance`, `release` | Pins the application's clock ([`crate::clock`]) at a UTC time or milliseconds since 1970, moves it by `advance` milliseconds, or lets it follow the system; answers the time it shows |
//! | `seed` | `value`, `release` | Fixes the application's random choices ([`crate::random`]) or lets them differ again; answers the seed |
//! | `log` | `path`, `note` | Answers where the call log is; `path` moves it, `note` adds a line |
//!
//! Every call and its answer are appended to the call log, `port.jsonl` next
//! to the socket unless the options name another file.

mod act;
mod app;
mod log;
mod request;
mod server;
mod settings;
mod tree;
mod wait;

use std::{
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{AnyWindowHandle, App, AppContext as _, AsyncApp, Keystroke, Task};
use request::Request;
use wait::{Condition, Look, Watch};

pub use app::AppState;
pub use server::MAX_SOCKET_PATH;

/// The environment variable that names the socket for [`AutomationOptions::from_env`].
pub const SOCKET_VARIABLE: &str = "ISONOMIC_UI_AUTOMATION_SOCKET";
/// The environment variable that names the call log for [`AutomationOptions::from_env`].
pub const LOG_VARIABLE: &str = "ISONOMIC_UI_AUTOMATION_LOG";

fn gone(error: impl std::fmt::Display) -> String {
    format!("the window is gone: {error}")
}

/// The calls the port answers.
pub const CALLS: &[&str] = &[
    "hello", "tree", "find", "act", "key", "type", "wait", "shot", "window", "state", "clock",
    "seed", "log",
];

/// Where the port listens and logs, and what the application declares.
#[derive(Clone)]
pub struct AutomationOptions {
    socket: PathBuf,
    log: Option<PathBuf>,
    state: Option<Rc<dyn AppState>>,
}

impl std::fmt::Debug for AutomationOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutomationOptions")
            .field("socket", &self.socket)
            .field("log", &self.log)
            .field("state", &self.state.is_some())
            .finish()
    }
}

impl AutomationOptions {
    /// Listens at `socket`. Its folder must exist and must not be writable
    /// by anyone but its owner; the path must be at most
    /// [`MAX_SOCKET_PATH`] bytes.
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
            log: None,
            state: None,
        }
    }

    /// Answers the `state` call with `state`'s facts.
    pub fn state(mut self, state: impl AppState) -> Self {
        self.state = Some(Rc::new(state));
        self
    }

    /// Writes the call log to `path` instead of `port.jsonl` beside the socket.
    pub fn log(mut self, path: impl Into<PathBuf>) -> Self {
        self.log = Some(path.into());
        self
    }

    /// Options from [`SOCKET_VARIABLE`] and [`LOG_VARIABLE`], or `None` when
    /// no socket is named, so an application starts the port only when a
    /// test runner asks for it.
    pub fn from_env() -> Option<Self> {
        let socket = std::env::var_os(SOCKET_VARIABLE).filter(|value| !value.is_empty())?;
        let mut options = Self::new(socket);
        if let Some(log) = std::env::var_os(LOG_VARIABLE).filter(|value| !value.is_empty()) {
            options = options.log(log);
        }
        Some(options)
    }

    fn log_path(&self) -> PathBuf {
        self.log.clone().unwrap_or_else(|| {
            self.socket
                .parent()
                .unwrap_or(Path::new("."))
                .join("port.jsonl")
        })
    }
}

/// A running port. Dropping it closes the socket and stops answering.
pub struct Automation {
    server: server::Server,
    log: PathBuf,
    _task: Task<()>,
}

impl Automation {
    /// Starts answering calls about `window` on the options' socket.
    pub fn start(
        window: AnyWindowHandle,
        options: AutomationOptions,
        cx: &mut App,
    ) -> Result<Self, String> {
        let (server, requests) = server::bind(&options.socket)
            .map_err(|error| format!("{}: {error}", options.socket.display()))?;
        // Opened once the socket is bound, so a port that does not start
        // leaves no log behind.
        let log = options.log_path();
        let mut port = Port::new(window, &log)?;
        port.state = options.state;
        let task = cx.spawn(async move |cx| {
            while let Ok(incoming) = requests.recv().await {
                let answer = port.call(&incoming.request, cx).await;
                let _ = incoming.reply.send(answer);
            }
        });
        Ok(Self {
            server,
            log,
            _task: task,
        })
    }

    /// The socket the port listens on.
    pub fn socket(&self) -> &Path {
        self.server.path()
    }

    /// The call log the port started with.
    pub fn log(&self) -> &Path {
        &self.log
    }
}

/// The port's calls without the socket: answers one request line about one
/// window, and logs it. [`Automation`] runs one of these behind its socket;
/// an in-process test driver can call one directly.
pub struct Port {
    window: AnyWindowHandle,
    log: log::Log,
    state: Option<Rc<dyn AppState>>,
}

impl Port {
    /// Answers calls about `window`, logging them to `log`.
    pub fn new(window: AnyWindowHandle, log: &Path) -> Result<Self, String> {
        let log = log::Log::open(log)
            .map_err(|error| format!("could not open the call log {}: {error}", log.display()))?;
        Ok(Self {
            window,
            log,
            state: None,
        })
    }

    /// Answers the `state` call with `state`'s facts.
    pub fn with_state(mut self, state: impl AppState) -> Self {
        self.state = Some(Rc::new(state));
        self
    }

    /// Answers one request line with one answer line, and logs both.
    pub async fn call(&mut self, line: &str, cx: &mut AsyncApp) -> String {
        let started = Instant::now();
        let (logged, answer) = match Request::parse(line) {
            Err((id, error)) => (
                serde_json::from_str(line).unwrap_or_else(|_| Value::String(line.into())),
                request::error(id, error),
            ),
            Ok(request) => {
                let mut logged = Value::Object(request.args.clone());
                logged["call"] = request.call.clone().into();
                logged["id"] = request.id.clone();
                let answer = match self.answer(&request, cx).await {
                    Ok(result) => request::ok(request.id.clone(), result),
                    Err(error) => request::error(request.id.clone(), error),
                };
                (logged, answer)
            }
        };
        self.log.record(&logged, &answer, started.elapsed());
        answer.to_string()
    }

    fn read_keys(
        &self,
        request: &Request,
        read: fn(&Request, &mut crate::Window, &mut App) -> Result<Vec<Keystroke>, String>,
        cx: &mut AsyncApp,
    ) -> Result<Vec<Keystroke>, String> {
        cx.update_window(self.window, |_, window, cx| read(request, window, cx))
            .map_err(gone)?
    }

    /// Presses each key, or types it when it is only a character. What a key
    /// changes reaches the views when an update of the window ends, and an
    /// event can draw a frame before it is handled: a field its owner keeps
    /// would be drawn back to the value it had. So each event has an update
    /// of its own, as it has when a person types. A key may close the
    /// window: that fails only a key that comes after it.
    fn strike(&self, keys: &[Keystroke], typed: bool, cx: &mut AsyncApp) -> Result<(), String> {
        use crate::test::{TestWindowExt as _, key_down, key_up};
        for key in keys {
            let key = key.clone();
            let down = cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                if typed {
                    window.dispatch_keystroke(key.clone(), cx);
                    key
                } else {
                    key_down(window, key, cx)
                }
            });
            let key = down.map_err(gone)?;
            if !typed {
                let _ = cx.update_window(self.window, |_, window, cx| key_up(window, key, cx));
            }
        }
        let _ = cx.update_window(self.window, |_, window, cx| window.render_frame(cx));
        Ok(())
    }

    async fn answer(&mut self, request: &Request, cx: &mut AsyncApp) -> Result<Value, String> {
        let window = self.window;
        let on_window =
            |cx: &mut AsyncApp,
             f: fn(&Request, &mut crate::Window, &mut App) -> Result<Value, String>| {
                cx.update_window(window, |_, window, cx| f(request, window, cx))
                    .map_err(gone)?
            };
        match request.call.as_str() {
            "hello" => Ok(json!({
                "port": "isonomic-ui automation",
                "version": env!("CARGO_PKG_VERSION"),
                "calls": CALLS,
                "actions": act::ACTIONS,
                "conditions": wait::CONDITIONS,
            })),
            "tree" => on_window(cx, |request, window, cx| {
                use crate::test::TestWindowExt as _;
                let texts = request.bool("texts")?.unwrap_or(false);
                window.render_frame(cx);
                Ok(tree::tree(window, texts, cx))
            }),
            "find" => on_window(cx, |request, window, cx| {
                use crate::test::TestWindowExt as _;
                let target = request.require_target("target")?;
                window.render_frame(cx);
                let found = tree::find(window, &target)?;
                Ok(json!({ "found": found.iter().map(tree::Found::json).collect::<Vec<_>>() }))
            }),
            "act" => on_window(cx, act::act),
            "key" => {
                let keys = self.read_keys(request, act::keys, cx)?;
                self.strike(&keys, false, cx)?;
                let named = match &request.args["keys"] {
                    Value::String(one) => json!([one]),
                    list => list.clone(),
                };
                Ok(json!({ "keys": named }))
            }
            "type" => {
                let keys = self.read_keys(request, act::characters, cx)?;
                self.strike(&keys, true, cx)?;
                Ok(json!({ "typed": keys.len() }))
            }
            "shot" => on_window(cx, settings::shot),
            "window" => on_window(cx, settings::window),
            "clock" => on_window(cx, app::clock),
            "seed" => on_window(cx, app::seed),
            "state" => {
                let facts = self.state.clone();
                cx.update_window(window, |_, window, cx| {
                    app::state(request, facts.as_ref(), window, cx)
                })
                .map_err(gone)?
            }
            "wait" => self.wait(request, cx).await,
            "log" => {
                if let Some(path) = request.str("path")? {
                    self.log
                        .switch(Path::new(path))
                        .map_err(|error| format!("could not open {path}: {error}"))?;
                }
                Ok(json!({
                    "path": self.log.path().display().to_string(),
                    "entries": self.log.entries(),
                    "note": request.str("note")?,
                }))
            }
            other => Err(format!(
                "unknown call {other:?}; the port answers {}",
                CALLS.join(", ")
            )),
        }
    }

    async fn wait(&mut self, request: &Request, cx: &mut AsyncApp) -> Result<Value, String> {
        let (condition, limit) = Condition::parse(request)?;
        let window = self.window;
        let started = Instant::now();
        let mut watch = Watch::default();
        let mut drawn = false;
        let mut frames = 0u64;
        loop {
            let look = cx
                .update_window(window, |_, window, cx| {
                    watch.look_after(drawn, &condition, window, cx)
                })
                .map_err(gone)?;
            frames += 1;
            let why = match look {
                Look::Met(found) => {
                    return Ok(json!({
                        "until": request.str("until")?,
                        "frames": frames,
                        "ms": started.elapsed().as_millis() as u64,
                        "found": found,
                    }));
                }
                Look::NotYet(why) => why,
            };
            if started.elapsed() >= limit {
                return Err(format!(
                    "waited {} ms over {frames} frame(s): {why}",
                    limit.as_millis()
                ));
            }
            // Ask for a frame and look once it is drawn. A window the
            // platform does not draw is drawn by the next look instead.
            let (done, finished) = smol::channel::bounded::<()>(1);
            cx.update_window(window, |_, window, _| {
                window.on_next_frame(move |_, _| {
                    let _ = done.try_send(());
                });
                window.refresh();
            })
            .map_err(gone)?;
            let timer = cx.background_executor().timer(Duration::from_millis(100));
            drawn = smol::future::or(async { finished.recv().await.is_ok() }, async {
                timer.await;
                false
            })
            .await;
        }
    }
}
