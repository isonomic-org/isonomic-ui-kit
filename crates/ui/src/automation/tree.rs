// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The element tree and finding elements in it.
//!
//! The tree is the window's observed elements from its last completed frame,
//! nested by their GPUI paths: each element sits under the nearest observed
//! element above it. Every library control observes itself when
//! `test-support` is on, so the tree lists every control the window shows,
//! with the same role, name, value and state its accessibility node carries.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::request::Target;
use crate::{
    App, Bounds, ElementId, Pixels, Window,
    base::test_support::{self as observation, ElementSnapshot, id_path},
};

/// An element a target matched: an observed element, or drawn text.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub path: String,
    pub bounds: Bounds<Pixels>,
    pub visible: bool,
    pub element: Option<ElementSnapshot>,
    pub text: Option<String>,
}

impl Found {
    fn element(snapshot: ElementSnapshot) -> Self {
        Self {
            path: snapshot.id_path(),
            bounds: snapshot.bounds(),
            visible: snapshot.visible(),
            element: Some(snapshot),
            text: None,
        }
    }

    pub fn json(&self) -> Value {
        match &self.element {
            Some(element) => node(element),
            None => json!({
                "path": self.path,
                "text": self.text,
                "bounds": bounds(self.bounds),
                "visible": self.visible,
            }),
        }
    }
}

pub(crate) fn bounds(bounds: Bounds<Pixels>) -> Value {
    json!({
        "x": f32::from(bounds.origin.x),
        "y": f32::from(bounds.origin.y),
        "w": f32::from(bounds.size.width),
        "h": f32::from(bounds.size.height),
    })
}

fn insert<T: Into<Value>>(map: &mut Map<String, Value>, key: &str, value: Option<T>) {
    if let Some(value) = value {
        map.insert(key.into(), value.into());
    }
}

/// One element as JSON, without its children.
pub(crate) fn node(element: &ElementSnapshot) -> Value {
    let mut state = Map::new();
    state.insert("visible".into(), element.visible().into());
    insert(&mut state, "disabled", element.disabled());
    insert(&mut state, "checked", element.checked());
    insert(&mut state, "mixed", element.indeterminate());
    insert(&mut state, "selected", element.selected());
    insert(&mut state, "expanded", element.expanded());
    // A focus-capable element whose focus binding was not observed has no
    // answer here rather than a wrong one.
    insert(&mut state, "focused", element.focus_state());

    let mut map = Map::new();
    map.insert("path".into(), element.id_path().into());
    map.insert(
        "id".into(),
        element
            .path()
            .last()
            .map(ToString::to_string)
            .unwrap_or_default()
            .into(),
    );
    insert(
        &mut map,
        "role",
        element.role().map(|role| format!("{role:?}")),
    );
    insert(&mut map, "name", element.label());
    insert(&mut map, "value", element.value());
    insert(&mut map, "description", element.description());
    insert(&mut map, "placeholder", element.placeholder());
    map.insert("state".into(), Value::Object(state));
    map.insert("bounds".into(), bounds(element.bounds()));
    map.insert(
        "actions".into(),
        element
            .actions()
            .iter()
            .map(|action| format!("{action:?}"))
            .collect::<Vec<_>>()
            .into(),
    );
    Value::Object(map)
}

/// The window's observed elements, top to bottom, then left to right.
fn elements(window: &Window) -> Vec<ElementSnapshot> {
    let mut elements = observation::snapshots(window);
    elements.sort_by_cached_key(|element| {
        (
            element.bounds().origin.y,
            element.bounds().origin.x,
            element.id_path(),
        )
    });
    elements
}

/// The whole tree as JSON.
pub(crate) fn tree(window: &Window, with_texts: bool, cx: &App) -> Value {
    let elements = elements(window);
    let index: HashMap<&[ElementId], usize> = elements
        .iter()
        .enumerate()
        .map(|(ix, element)| (element.path(), ix))
        .collect();
    let parent: Vec<Option<usize>> = elements
        .iter()
        .map(|element| {
            let path = element.path();
            (1..path.len())
                .rev()
                .find_map(|len| index.get(&path[..len]).copied())
        })
        .collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); elements.len()];
    let mut roots = Vec::new();
    for (ix, parent) in parent.iter().enumerate() {
        match parent {
            Some(parent) => children[*parent].push(ix),
            None => roots.push(ix),
        }
    }
    fn build(ix: usize, elements: &[ElementSnapshot], children: &[Vec<usize>]) -> Value {
        let mut value = node(&elements[ix]);
        if !children[ix].is_empty()
            && let Value::Object(map) = &mut value
        {
            map.insert(
                "children".into(),
                children[ix]
                    .iter()
                    .map(|child| build(*child, elements, children))
                    .collect::<Vec<_>>()
                    .into(),
            );
        }
        value
    }
    let nodes: Vec<Value> = roots
        .iter()
        .map(|ix| build(*ix, &elements, &children))
        .collect();
    let mut result = json!({
        "count": elements.len(),
        "focus": window.focused(cx).map(|focus| format!("{focus:?}")),
        "nodes": nodes,
    });
    if with_texts && let Value::Object(map) = &mut result {
        map.insert(
            "texts".into(),
            observation::texts(window)
                .iter()
                .map(|text| {
                    json!({
                        "path": id_path(text.path()),
                        "text": text.text(),
                        "bounds": bounds(text.bounds()),
                        "visible": text.visible(),
                    })
                })
                .collect::<Vec<_>>()
                .into(),
        );
    }
    result
}

/// Whether `path` holds the ids of `within` in order, and ends with `id`.
fn under(path: &[ElementId], within: &[String], id: &str) -> bool {
    let Some((last, above)) = path.split_last() else {
        return false;
    };
    if last.to_string() != id {
        return false;
    }
    let mut segments = above.iter();
    within
        .iter()
        .all(|scope| segments.any(|segment| segment.to_string() == *scope))
}

/// Every element `target` matches, in tree order. An id that matches more
/// than one element is an error, as it is for the kit's test queries.
pub(crate) fn find(window: &Window, target: &Target) -> Result<Vec<Found>, String> {
    let found: Vec<Found> = match target {
        Target::Id { id, within } => {
            let found: Vec<Found> = elements(window)
                .into_iter()
                .filter(|element| under(element.path(), within, id))
                .map(Found::element)
                .collect();
            if found.len() > 1 {
                return Err(format!(
                    "the id {id:?} is ambiguous: {}; add \"within\" or use \"path\"",
                    paths(&found)
                ));
            }
            found
        }
        Target::Path(path) => elements(window)
            .into_iter()
            .filter(|element| element.id_path() == *path)
            .map(Found::element)
            .collect(),
        Target::Role { role, name } => elements(window)
            .into_iter()
            .filter(|element| {
                role.as_ref().is_none_or(|role| {
                    element
                        .role()
                        .is_some_and(|own| format!("{own:?}").eq_ignore_ascii_case(role))
                }) && name
                    .as_ref()
                    .is_none_or(|name| element.label() == Some(name.as_str()))
            })
            .map(Found::element)
            .collect(),
        Target::Text(text) => observation::texts(window)
            .into_iter()
            .filter(|drawn| drawn.text() == text)
            .map(|drawn| Found {
                path: id_path(drawn.path()),
                bounds: drawn.bounds(),
                visible: drawn.visible(),
                element: None,
                text: Some(drawn.text().to_string()),
            })
            .collect(),
    };
    Ok(found)
}

/// The one element `target` matches.
pub(crate) fn find_one(window: &Window, target: &Target) -> Result<Found, String> {
    let mut found = find(window, target)?;
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!(
            "no element matches {target:?} in the last frame ({} elements observed)",
            observation::snapshots(window).len()
        )),
        _ => Err(format!(
            "{target:?} matches {} elements: {}",
            found.len(),
            paths(&found)
        )),
    }
}

fn paths(found: &[Found]) -> String {
    found
        .iter()
        .map(|found| found.path.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
