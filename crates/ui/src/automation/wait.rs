// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `wait`: returns once a condition holds in a completed frame.
//!
//! Every check reads the last completed frame, never a timer: the port asks
//! the window for a frame, waits until that frame is drawn, then looks. When
//! no frame comes (a hidden window draws nothing), it draws one itself.
//!
//! Conditions:
//!
//! - `present` and `absent`: whether `target` matches an element.
//! - `focused`: whether `target` holds the keyboard focus.
//! - `value`: whether `target`'s accessible value equals `value`.
//! - `idle`: whether the element tree stayed the same for `frames` completed
//!   frames in a row (3 unless given): nothing redrew differently, so no
//!   animation, load or reply is still changing what the window shows.
//!
//! `limit` is in milliseconds, 5000 unless given. Running out answers an
//! error that says what the last frame showed.

use std::time::Duration;

use serde_json::{Value, json};

use super::{
    request::{Request, Target},
    tree,
};
use crate::{App, Window, test::TestWindowExt as _};

pub(crate) const CONDITIONS: &[&str] = &["present", "absent", "focused", "value", "idle"];

pub(crate) const DEFAULT_LIMIT: Duration = Duration::from_millis(5000);

/// A parsed wait.
pub(crate) enum Condition {
    Present(Target),
    Absent(Target),
    Focused(Target),
    Value(Target, String),
    Idle(usize),
}

impl Condition {
    pub fn parse(request: &Request) -> Result<(Self, Duration), String> {
        let limit = match request.f32("limit")? {
            Some(ms) if ms >= 0. => Duration::from_millis(ms as u64),
            Some(_) => return Err("\"limit\" is a number of milliseconds".into()),
            None => DEFAULT_LIMIT,
        };
        let until = request.require_str("until")?;
        let condition = match until {
            "present" => Condition::Present(request.require_target("target")?),
            "absent" => Condition::Absent(request.require_target("target")?),
            "focused" => Condition::Focused(request.require_target("target")?),
            "value" => Condition::Value(
                request.require_target("target")?,
                request.require_str("value")?.to_string(),
            ),
            "idle" => Condition::Idle(request.f32("frames")?.map_or(3, |n| n.max(1.) as usize)),
            other => {
                return Err(format!(
                    "unknown condition {other:?}; use one of {}",
                    CONDITIONS.join(", ")
                ));
            }
        };
        Ok((condition, limit))
    }
}

/// What one look at a frame found.
pub(crate) enum Look {
    Met(Value),
    NotYet(String),
}

/// Tracks the frames a wait has looked at.
#[derive(Default)]
pub(crate) struct Watch {
    last_tree: Option<Value>,
    same: usize,
}

impl Watch {
    /// Looks at the window's last completed frame.
    pub fn look(&mut self, condition: &Condition, window: &mut Window, cx: &mut App) -> Look {
        match condition {
            Condition::Present(target) => match tree::find(window, target) {
                Ok(found) if !found.is_empty() => Look::Met(found[0].json()),
                Ok(_) => Look::NotYet(format!("nothing matches {target:?}")),
                Err(error) => Look::NotYet(error),
            },
            Condition::Absent(target) => match tree::find(window, target) {
                Ok(found) if found.is_empty() => Look::Met(json!({ "absent": true })),
                Ok(found) => Look::NotYet(format!("{} still shows", found[0].path)),
                Err(error) => Look::NotYet(error),
            },
            Condition::Focused(target) => match tree::find_one(window, target) {
                Ok(found)
                    if found
                        .element
                        .as_ref()
                        .and_then(|element| element.focus_state())
                        == Some(true) =>
                {
                    Look::Met(found.json())
                }
                Ok(found) => Look::NotYet(format!("{} does not hold the focus", found.path)),
                Err(error) => Look::NotYet(error),
            },
            Condition::Value(target, value) => match tree::find_one(window, target) {
                Ok(found) => {
                    let own = found.element.as_ref().and_then(|element| element.value());
                    if own == Some(value.as_str()) {
                        Look::Met(found.json())
                    } else {
                        Look::NotYet(format!("{} has the value {own:?}", found.path))
                    }
                }
                Err(error) => Look::NotYet(error),
            },
            Condition::Idle(frames) => {
                let now = tree::tree(window, true, cx);
                if self.last_tree.as_ref() == Some(&now) {
                    self.same += 1;
                } else {
                    self.same = 1;
                    self.last_tree = Some(now);
                }
                if self.same >= *frames {
                    Look::Met(json!({ "frames": self.same }))
                } else {
                    Look::NotYet(format!(
                        "the tree changed {} frame(s) ago",
                        self.same.saturating_sub(1)
                    ))
                }
            }
        }
    }

    /// Draws a frame when the platform did not, then looks.
    pub fn look_after(
        &mut self,
        drawn: bool,
        condition: &Condition,
        window: &mut Window,
        cx: &mut App,
    ) -> Look {
        if !drawn {
            window.render_frame(cx);
        }
        self.look(condition, window, cx)
    }
}
