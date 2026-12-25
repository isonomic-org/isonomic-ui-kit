// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every pressable and every field has an id, a role and a name, checked in
//! the sources.
//!
//! A UI test finds a control by its id, and a screen reader announces its
//! role and name, so a control missing any of the three is one a test
//! cannot reach or a person cannot hear. The check parses the library's
//! sources and reads each element's builder chain, the methods called on
//! one element from where it is made (`div()`, `Button::new(..)`) to the end
//! of the expression, including those called inside `.when(..)` closures on
//! the same element.
//!
//! - A chain is a **pressable** when it has a press handler (`on_click`) or
//!   sets a pressable role (button, link, check box, switch, radio, tab,
//!   menu item, option, tree item), or builds a library control that is one
//!   (`Button::new`, `Checkbox::new`, ...).
//! - A chain is a **field** when it sets a field role (text input, combo
//!   box, spin button, slider, date or time input) or builds a library field
//!   (`Input::new`, `NumberInput::new`, ...).
//! - Its **id** is an `.id(..)` call or the id a library constructor takes
//!   first. Its **role** is a `.role(..)` call or the one a library control
//!   sets itself. Its **name** is `.label(..)`, `.aria_label(..)`,
//!   `.accessibility_label(..)` or `.aria_labelled_by(..)`, or for a library
//!   button with nothing else, its `.tooltip(..)`.
//!
//! Chains that continue an element made elsewhere (`self.base.on_click(..)`
//! inside a control's own builder) belong to whoever made it and are not
//! read. The check reads syntax, not types: elements whose name arrives
//! through a variable, or controls named by visible text a screen reader
//! reads out, are listed with their count in `named_controls_baseline.txt`.
//! The count can only go down: a new unnamed control fails, and so does a
//! fixed one left in the list. `UPDATE_NAMED_BASELINE=1 cargo test -p
//! isonomic-ui --test named_controls` rewrites the list; review what it adds.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use syn::{Expr, visit::Visit};

const CRATES: &[&str] = &["base", "component", "extra", "overlay"];
const BASELINE: &str = "tests/named_controls_baseline.txt";

const PRESSABLE_ROLES: &[&str] = &[
    "Button",
    "DefaultButton",
    "Link",
    "CheckBox",
    "Switch",
    "RadioButton",
    "Tab",
    "MenuItem",
    "MenuItemCheckBox",
    "MenuItemRadio",
    "ListBoxOption",
    "TreeItem",
    "DisclosureTriangle",
];
const FIELD_ROLES: &[&str] = &[
    "TextInput",
    "MultilineTextInput",
    "SearchInput",
    "PasswordInput",
    "EmailInput",
    "NumberInput",
    "PhoneNumberInput",
    "UrlInput",
    "ComboBox",
    "EditableComboBox",
    "SpinButton",
    "Slider",
    "DateInput",
    "DateTimeInput",
    "TimeInput",
    "WeekInput",
    "MonthInput",
    "ColorWell",
];
/// Library controls that set their own pressable role and take their id first.
const PRESSABLE_TYPES: &[&str] = &[
    "Button",
    "Checkbox",
    "Switch",
    "Radio",
    "Toggle",
    "Link",
    "Tab",
    "MenuItem",
    "ColorSwatch",
];
/// Library fields that set their own role.
const FIELD_TYPES: &[&str] = &[
    "Input",
    "NumberInput",
    "OtpInput",
    "Slider",
    "Select",
    "Combobox",
    "DateField",
    "TimeField",
    "DatePicker",
    "ColorPicker",
];
/// Library fields that make their id from their state.
const ID_FROM_STATE_TYPES: &[&str] = &["Slider"];
const NAME_METHODS: &[&str] = &[
    "label",
    "aria_label",
    "accessibility_label",
    "a11y_label",
    "aria_labelled_by",
];

/// What a chain is missing.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Gap {
    Id,
    Role,
    Name,
}

impl Gap {
    fn name(self) -> &'static str {
        match self {
            Gap::Id => "id",
            Gap::Role => "role",
            Gap::Name => "name",
        }
    }
    fn parse(word: &str) -> Option<Self> {
        match word {
            "id" => Some(Gap::Id),
            "role" => Some(Gap::Role),
            "name" => Some(Gap::Name),
            _ => None,
        }
    }
}

type Found = BTreeMap<(Gap, String), usize>;

/// One element's builder chain.
#[derive(Default)]
struct Chain {
    root_type: Option<String>,
    root_takes_id: bool,
    methods: Vec<String>,
    roles: Vec<String>,
}

fn last_ident(path: &syn::Path) -> Option<String> {
    path.segments
        .last()
        .map(|segment| segment.ident.to_string())
}

/// The role a `.role(..)` argument names, when it is written out.
fn role_name(arg: &Expr) -> Option<String> {
    match arg {
        Expr::Path(path) => last_ident(&path.path),
        Expr::Call(call) => call.args.first().and_then(role_name),
        _ => None,
    }
}

/// The body of a closure, when it continues the chain through its first
/// parameter: `|this| this.on_click(..)`.
fn continuation(arg: &Expr) -> Option<&syn::ExprMethodCall> {
    let Expr::Closure(closure) = arg else {
        return None;
    };
    let syn::Pat::Ident(param) = closure.inputs.first()? else {
        return None;
    };
    let mut body = &*closure.body;
    if let Expr::Block(block) = body {
        match block.block.stmts.last()? {
            syn::Stmt::Expr(tail, None) => body = tail,
            _ => return None,
        }
    }
    let Expr::MethodCall(call) = body else {
        return None;
    };
    let mut root = &*call.receiver;
    while let Expr::MethodCall(inner) = root {
        root = &inner.receiver;
    }
    match root {
        Expr::Path(path) if path.path.is_ident(&param.ident) => Some(call),
        _ => None,
    }
}

/// Collects the chain ending in `call` into `chain`, and every expression
/// that is not part of it into `rest`, to be read on its own.
fn flatten<'a>(
    call: &'a syn::ExprMethodCall,
    chain: &mut Chain,
    rest: &mut Vec<&'a Expr>,
) -> &'a Expr {
    let root = match &*call.receiver {
        Expr::MethodCall(inner) => flatten(inner, chain, rest),
        other => other,
    };
    let method = call.method.to_string();
    if method == "role" || method == "aria_role" {
        chain.roles.extend(call.args.first().and_then(role_name));
    }
    chain.methods.push(method);
    for arg in &call.args {
        match continuation(arg) {
            Some(inner) => {
                flatten(inner, chain, rest);
            }
            None => rest.push(arg),
        }
    }
    root
}

struct Scan<'a> {
    file: &'a str,
    function: String,
    found: &'a mut Found,
}

impl Scan<'_> {
    fn check(&mut self, chain: &Chain) {
        let has = |names: &[&str]| chain.methods.iter().any(|m| names.contains(&m.as_str()));
        let root_type = chain.root_type.as_deref().unwrap_or("");
        let pressable_type = PRESSABLE_TYPES.contains(&root_type);
        let field_type = FIELD_TYPES.contains(&root_type);
        let role_is = |roles: &[&str]| chain.roles.iter().any(|r| roles.contains(&r.as_str()));
        let pressable = has(&["on_click"]) || role_is(PRESSABLE_ROLES) || pressable_type;
        let field = role_is(FIELD_ROLES) || field_type;
        if !pressable && !field {
            return;
        }
        let mut gaps = Vec::new();
        let has_own_id =
            (pressable_type && chain.root_takes_id) || ID_FROM_STATE_TYPES.contains(&root_type);
        if !has(&["id"]) && !has_own_id {
            gaps.push(Gap::Id);
        }
        if !has(&["role", "aria_role"]) && !pressable_type && !field_type {
            gaps.push(Gap::Role);
        }
        // A library button with nothing else to go by takes its tooltip as
        // its name.
        let named_by_tooltip = pressable_type && has(&["tooltip", "tooltip_with_action"]);
        if !has(NAME_METHODS) && !named_by_tooltip {
            gaps.push(Gap::Name);
        }
        for gap in gaps {
            let key = format!("{}::{}", self.file, self.function);
            *self.found.entry((gap, key)).or_default() += 1;
        }
    }
}

fn is_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        let path = attr.path();
        path.is_ident("test")
            || path.segments.last().is_some_and(|s| s.ident == "test")
            || (path.is_ident("cfg")
                && attr
                    .meta
                    .require_list()
                    .is_ok_and(|list| list.tokens.to_string().trim() == "test"))
    })
}

impl<'ast> Visit<'ast> for Scan<'_> {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !is_test(&item.attrs) && item.ident != "tests" {
            syn::visit::visit_item_mod(self, item);
        }
    }
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if !is_test(&item.attrs) {
            let outer = std::mem::replace(&mut self.function, item.sig.ident.to_string());
            syn::visit::visit_item_fn(self, item);
            self.function = outer;
        }
    }
    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if !is_test(&item.attrs) {
            let outer = std::mem::replace(&mut self.function, item.sig.ident.to_string());
            syn::visit::visit_impl_item_fn(self, item);
            self.function = outer;
        }
    }
    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let mut chain = Chain::default();
        let mut rest = Vec::new();
        let root = flatten(call, &mut chain, &mut rest);
        // Only chains on an element made right here are read.
        if let Expr::Call(made) = root
            && let Expr::Path(func) = &*made.func
        {
            let segments: Vec<_> = func
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            if segments.len() >= 2 && segments.last().is_some_and(|last| last == "new") {
                chain.root_type = Some(segments[segments.len() - 2].clone());
                chain.root_takes_id = !matches!(made.args.first(), None | Some(Expr::Reference(_)));
            }
            self.check(&chain);
        }
        self.visit_expr(root);
        for expr in rest {
            self.visit_expr(expr);
        }
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                collect(&path, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            out.push(path);
        }
    }
}

fn parse(text: &str) -> Found {
    text.lines()
        .filter_map(|line| {
            let line = line.split('#').next()?.trim();
            let mut words = line.split_whitespace();
            let gap = Gap::parse(words.next()?)?;
            let count = words.next()?.parse().ok()?;
            Some(((gap, words.next()?.to_string()), count))
        })
        .collect()
}

fn reasons(text: &str) -> BTreeMap<(Gap, String), String> {
    text.lines()
        .filter_map(|line| {
            let (entry, why) = line.split_once('#')?;
            let mut words = entry.split_whitespace();
            let gap = Gap::parse(words.next()?)?;
            words.next()?;
            Some(((gap, words.next()?.to_string()), why.trim().to_string()))
        })
        .collect()
}

fn render(found: &Found, why: &BTreeMap<(Gap, String), String>) -> String {
    let mut out = String::from(
        "# Pressables and fields whose id, role or name the source check cannot see.\n\
         # See tests/named_controls.rs. Counts only go down. A reason after `#` is kept\n\
         # by an update; entries without one are open gaps to fix.\n",
    );
    for ((gap, key), count) in found {
        out.push_str(&format!("{} {count} {key}", gap.name()));
        if let Some(why) = why.get(&(*gap, key.clone())).filter(|why| !why.is_empty()) {
            out.push_str(&format!("  # {why}"));
        }
        out.push('\n');
    }
    out
}

#[test]
fn every_pressable_and_field_has_an_id_a_role_and_a_name() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = manifest.join("..");
    let mut found = Found::new();
    for name in CRATES {
        let mut files = Vec::new();
        collect(&crates.join(name).join("src"), &mut files);
        files.sort();
        for file in files {
            let text = fs::read_to_string(&file).expect("read a source file");
            let rel = file
                .strip_prefix(&crates)
                .expect("under crates")
                .to_string_lossy()
                .replace('\\', "/");
            let syntax = syn::parse_file(&text)
                .unwrap_or_else(|error| panic!("{rel} does not parse: {error}"));
            let mut scan = Scan {
                file: &rel,
                function: String::new(),
                found: &mut found,
            };
            scan.visit_file(&syntax);
        }
    }

    let path = manifest.join(BASELINE);
    let text = fs::read_to_string(&path).unwrap_or_default();
    if std::env::var_os("UPDATE_NAMED_BASELINE").is_some() {
        fs::write(&path, render(&found, &reasons(&text))).expect("write the baseline");
        return;
    }
    let baseline = parse(&text);
    let mut problems = Vec::new();
    for (key, count) in &found {
        let allowed = baseline.get(key).copied().unwrap_or(0);
        if *count > allowed {
            problems.push(format!(
                "{} has {count} pressable(s) or field(s) with no {} (baseline {allowed}).",
                key.1,
                key.0.name()
            ));
        }
    }
    for (key, allowed) in &baseline {
        let count = found.get(key).copied().unwrap_or(0);
        if count < *allowed {
            problems.push(format!(
                "{} now has {count} with no {}, below its baseline of {allowed}: \
                 lower the count in {BASELINE}.",
                key.1,
                key.0.name()
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "every pressable and field needs an id, a role and a name:\n{}",
        problems.join("\n")
    );
}
