// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Isonomic UI: one dependency for building desktop applications with GPUI.
//!
//! GPUI itself is published as a family of `gpui-pre-*` crates that move
//! together. This crate depends on the matching set for you, so an
//! application lists `isonomic-ui` alone. `use isonomic_ui::*;` is GPUI, and each
//! layer is reachable by name:
//!
//! | Path            | Crate             | Feature          |
//! | --------------- | ----------------- | ---------------- |
//! | `isonomic_ui::*`   | `gpui`            | always           |
//! | `platform`      | `gpui_platform`   | desktop / web    |
//! | [`base`]        | `isonomic-ui-base`       | always           |
//! | [`component`]   | `isonomic-ui-component`  | `component` (on) |
//! | [`assets`]      | `isonomic-ui-assets` | `assets` (on)    |
//!
//! On desktop and web, `application` opens the platform. Mobile applications
//! supply their backend to `Application::with_platform`. [`init`] initializes the enabled
//! layers:
//!
//! ```no_run
//! use isonomic_ui::*;
//!
//! actions!(hello, [Quit]);
//!
//! struct Hello;
//!
//! impl Render for Hello {
//!     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
//!         div().child("Hello, World!")
//!     }
//! }
//!
//! fn main() {
//!     isonomic_ui::application().run(|cx| {
//!         isonomic_ui::init(cx);
//!         isonomic_ui::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Hello))
//!             .expect("failed to open window");
//!     });
//! }
//! ```
//!
//! Enable `gpui-fast` to select GPUI Fast for the core, platform, and enabled
//! layers without changing imports. Upstream remains the default backend.
//!
//! See [`component`] for the same program with the styled component library.

/// Defines unit actions without requiring consumers to depend on GPUI under the
/// crate name `gpui`.
///
/// GPUI's original macro spells its derive as `gpui::Action`, which does not
/// resolve when GPUI is consumed solely through this facade.
#[macro_export]
macro_rules! actions {
    ($namespace:path, [ $( $(#[$attr:meta])* $name:ident),* $(,)? ]) => {
        $(
            #[derive(
                ::std::clone::Clone,
                ::std::cmp::PartialEq,
                ::std::default::Default,
                ::std::fmt::Debug,
                $crate::Action
            )]
            #[action(namespace = $namespace)]
            $(#[$attr])*
            pub struct $name;
        )*
    };
    ([ $( $(#[$attr:meta])* $name:ident),* $(,)? ]) => {
        $(
            #[derive(
                ::std::clone::Clone,
                ::std::cmp::PartialEq,
                ::std::default::Default,
                ::std::fmt::Debug,
                $crate::Action
            )]
            $(#[$attr])*
            pub struct $name;
        )*
    };
}

// Public facade decision — 2026-09-08:
// Isonomic UI is the application-facing entry point. Users should depend on and
// import isonomic-ui without needing to know which GPUI crates implement it.
// Keep GPUI APIs available through the Kit root and preserve the published
// #[isonomic_ui::test] macro. Do not replace it with Rust's built-in #[test].
// A future switch to official GPUI crates is an internal dependency migration,
// not a reason to steer Kit users toward gpui:: paths or require import changes.
// Keep the existing gpui namespace re-export hidden for source compatibility;
// it is not the recommended application API. It names this crate rather than
// the GPUI crate: `isonomic_ui::gpui::Window` is still GPUI's `Window` through the
// glob below, and applications can alias the Kit as `gpui`
// (`extern crate isonomic_ui as gpui;`) so GPUI macro output resolves through the
// Kit whichever GPUI it is built on. Pointing this at the GPUI crate would make
// that alias ambiguous (E0659) wherever `isonomic_ui::*` is glob-imported.
//
// With test-support, the glob below includes GPUI's test macro. Test modules
// should import their Kit types explicitly to avoid shadowing Rust's #[test].
#[cfg(not(feature = "gpui-fast"))]
pub use ::gpui::*;
#[cfg(feature = "gpui-fast")]
pub use ::gpui_fast::*;

// Preserve Kit-aware macro paths when the engine is Fast.
#[cfg(all(feature = "gpui-fast", any(feature = "inspector", debug_assertions)))]
pub use gpui_macros::derive_inspector_reflection;
#[cfg(feature = "gpui-fast")]
pub use gpui_macros::{
    Action, AppContext, IntoElement, Render, VisualContext, bench, border_style_methods,
    box_shadow_style_methods, cursor_style_methods, margin_style_methods, overflow_style_methods,
    padding_style_methods, position_style_methods, property_test, register_action, style_helpers,
    test, visibility_style_methods,
};

#[doc(hidden)]
pub use crate as gpui;

/// Whether this build selected GPUI Fast. Crates layered on the Kit that keep
/// a backend feature of their own check it at compile time to stay in step.
#[doc(hidden)]
pub const GPUI_FAST: bool = cfg!(feature = "gpui-fast");

#[cfg(feature = "automation")]
pub mod automation;
/// UI integration testing: render real components in headless windows, dispatch
/// pointer and keyboard events, and assert state, focus, layout and callbacks.
/// Run tests with `#[isonomic_ui::test]`; use this module to interact with their UI.
#[cfg(feature = "test-support")]
pub mod test;

// The guard crate stops such a build first; this names the rule where the
// feature lives.
#[cfg(all(feature = "automation", not(debug_assertions)))]
compile_error!("the automation port never compiles into a release build");

#[cfg(all(
    not(any(target_os = "ios", target_os = "android")),
    feature = "gpui-fast"
))]
pub use ::gpui_fast_platform as platform;
#[cfg(all(target_family = "wasm", feature = "gpui-fast"))]
pub use ::gpui_fast_web as web;
#[cfg(all(
    not(any(target_os = "ios", target_os = "android")),
    not(feature = "gpui-fast")
))]
pub use ::gpui_platform as platform;
#[cfg(all(target_family = "wasm", not(feature = "gpui-fast")))]
pub use ::gpui_web as web;
pub use ::isonomic_ui_base as base;
pub mod a11y;
pub use isonomic_ui_base::{clock, is_mobile, random};

/// The styled component library.
///
/// ```no_run
/// use isonomic_ui::component::button::*;
/// use isonomic_ui::*;
///
/// struct Hello;
///
/// impl Render for Hello {
///     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
///         div().child(Button::new("ok").primary().label("Let's Go!"))
///     }
/// }
///
/// fn main() {
///     isonomic_ui::application().run(|cx| {
///         isonomic_ui::init(cx);
///         isonomic_ui::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Hello))
///             .expect("failed to open window");
///     });
/// }
/// ```
#[cfg(feature = "component")]
pub use ::isonomic_ui_component as component;

#[cfg(feature = "assets")]
pub use ::isonomic_ui_assets as assets;

/// Open a window with a Base Root and return the window and application content.
/// Applications own quit/close actions and confirmation flows.
/// Call [`init`] before opening application windows.
/// The builder returns application content, not another Root.
///
/// In an async context, call this inside `cx.update`.
pub fn open_window<V: Render>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)> {
    let mut built = None;
    let window = cx.open_window(options, |window, cx| {
        let view = build(window, cx);
        built = Some(view.clone());
        cx.new(|cx| base::Root::new(view, window, cx))
    })?;
    // Safe to `expect`: GPUI runs the build closure before `open_window`
    // returns `Ok`, and an error has already returned above.
    Ok((
        window.into(),
        built.expect("open_window ran its build closure"),
    ))
}

// Mobile applications provide their platform with `Application::with_platform`.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub use platform::application;

/// Initializes every enabled layer. Call it once, before using anything else.
///
/// With the `component` feature (on by default) this is
/// `isonomic_ui_component::init`, which also initializes `isonomic-ui-base`; otherwise it
/// is `isonomic_ui_base::init`.
pub fn init(cx: &mut App) {
    #[cfg(feature = "component")]
    isonomic_ui_component::init(cx);
    #[cfg(not(feature = "component"))]
    isonomic_ui_base::init(cx);
}

/// Fluent UI test observation, inert unless `test-support` is enabled.
pub use isonomic_ui_base::TestSupportExt;
