// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Requests and answers: one JSON object per line each way.
//!
//! A request names its call and carries its arguments beside it:
//! `{"id": 7, "call": "act", "target": {"id": "save"}, "action": "click"}`.
//! The answer repeats the request's `id`, which may be any JSON value, and
//! carries either `"ok": true` and a `result`, or `"ok": false` and an
//! `error` sentence: `{"id": 7, "ok": true, "result": {...}}`.

use serde_json::{Map, Value, json};

/// A parsed request.
pub(crate) struct Request {
    pub id: Value,
    pub call: String,
    pub args: Map<String, Value>,
}

impl Request {
    pub fn parse(line: &str) -> Result<Self, (Value, String)> {
        let value: Value = serde_json::from_str(line)
            .map_err(|error| (Value::Null, format!("the request is not JSON: {error}")))?;
        let Value::Object(mut args) = value else {
            return Err((Value::Null, "the request is not a JSON object".into()));
        };
        let id = args.remove("id").unwrap_or(Value::Null);
        match args.remove("call") {
            Some(Value::String(call)) => Ok(Self { id, call, args }),
            _ => Err((id, "the request has no \"call\" string".into())),
        }
    }

    pub fn str(&self, key: &str) -> Result<Option<&str>, String> {
        match self.args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(format!("\"{key}\" must be a string")),
        }
    }

    pub fn require_str(&self, key: &str) -> Result<&str, String> {
        self.str(key)?
            .ok_or_else(|| format!("{} needs \"{key}\"", self.call))
    }

    pub fn f32(&self, key: &str) -> Result<Option<f32>, String> {
        match self.args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => value
                .as_f64()
                .map(|value| Some(value as f32))
                .ok_or_else(|| format!("\"{key}\" must be a number")),
        }
    }

    pub fn bool(&self, key: &str) -> Result<Option<bool>, String> {
        match self.args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Bool(value)) => Ok(Some(*value)),
            Some(_) => Err(format!("\"{key}\" must be true or false")),
        }
    }

    /// A pair of numbers given as `[a, b]`.
    pub fn pair(&self, key: &str) -> Result<Option<(f32, f32)>, String> {
        match self.args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Array(items)) if items.len() == 2 => {
                match (items[0].as_f64(), items[1].as_f64()) {
                    (Some(a), Some(b)) => Ok(Some((a as f32, b as f32))),
                    _ => Err(format!("\"{key}\" must be two numbers")),
                }
            }
            Some(_) => Err(format!("\"{key}\" must be two numbers, as [a, b]")),
        }
    }

    pub fn target(&self, key: &str) -> Result<Option<Target>, String> {
        self.args.get(key).map(Target::parse).transpose()
    }

    pub fn require_target(&self, key: &str) -> Result<Target, String> {
        self.target(key)?
            .ok_or_else(|| format!("{} needs \"{key}\"", self.call))
    }
}

/// Which element a call means.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// The element whose own id is `id`, below elements with the ids in
    /// `within`, in that order. More than one match is an error.
    Id { id: String, within: Vec<String> },
    /// The element at exactly this id path, as `tree` writes it.
    Path(String),
    /// Elements with this role and accessible name; either may be left out.
    Role {
        role: Option<String>,
        name: Option<String>,
    },
    /// Text as it is drawn.
    Text(String),
}

impl Target {
    pub fn parse(value: &Value) -> Result<Self, String> {
        if let Value::String(id) = value {
            return Ok(Target::Id {
                id: id.clone(),
                within: Vec::new(),
            });
        }
        let Value::Object(fields) = value else {
            return Err("a target is an id string or an object".into());
        };
        let text = |key: &str| -> Result<Option<String>, String> {
            match fields.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(text)) => Ok(Some(text.clone())),
                Some(_) => Err(format!("target \"{key}\" must be a string")),
            }
        };
        if let Some(path) = text("path")? {
            return Ok(Target::Path(path));
        }
        if let Some(id) = text("id")? {
            let within = match fields.get("within") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::String(one)) => vec![one.clone()],
                Some(Value::Array(items)) => items
                    .iter()
                    .map(|item| {
                        item.as_str()
                            .map(str::to_string)
                            .ok_or_else(|| "target \"within\" holds ids as strings".to_string())
                    })
                    .collect::<Result<_, _>>()?,
                Some(_) => return Err("target \"within\" must be a string or a list".into()),
            };
            return Ok(Target::Id { id, within });
        }
        if let Some(found) = text("text")? {
            return Ok(Target::Text(found));
        }
        let role = text("role")?;
        let name = text("name")?;
        if role.is_none() && name.is_none() {
            return Err("a target names an id, a path, a role and name, or a text".into());
        }
        Ok(Target::Role { role, name })
    }
}

pub(crate) fn ok(id: Value, result: Value) -> Value {
    json!({ "id": id, "ok": true, "result": result })
}

pub(crate) fn error(id: Value, error: impl Into<String>) -> Value {
    json!({ "id": id, "ok": false, "error": error.into() })
}

/// The answer to a request line longer than the port reads.
#[cfg(unix)]
pub(crate) fn too_long() -> Value {
    error(
        Value::Null,
        format!(
            "the request is longer than {} bytes",
            super::server::MAX_LINE
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_requests_and_targets() {
        let request = Request::parse(r#"{"id":3,"call":"act","target":"save","n":2}"#).unwrap();
        assert_eq!(request.id, json!(3));
        assert_eq!(request.call, "act");
        assert_eq!(request.f32("n").unwrap(), Some(2.));
        assert_eq!(
            request.require_target("target").unwrap(),
            Target::Id {
                id: "save".into(),
                within: vec![]
            }
        );
        assert!(request.require_str("action").is_err());

        let target = Target::parse(&json!({"id": "ok", "within": ["dialog"]})).unwrap();
        assert_eq!(
            target,
            Target::Id {
                id: "ok".into(),
                within: vec!["dialog".into()]
            }
        );
        let target = Target::parse(&json!({"role": "Button", "name": "Save"})).unwrap();
        assert_eq!(
            target,
            Target::Role {
                role: Some("Button".into()),
                name: Some("Save".into())
            }
        );
        assert!(Target::parse(&json!({})).is_err());
        assert!(Target::parse(&json!(4)).is_err());
    }

    #[test]
    fn a_bad_request_still_gets_its_id_back() {
        let (id, message) = Request::parse(r#"{"id":"a"}"#).err().unwrap();
        assert_eq!(id, json!("a"));
        assert!(message.contains("call"));
        assert!(Request::parse("not json").is_err());
    }
}
