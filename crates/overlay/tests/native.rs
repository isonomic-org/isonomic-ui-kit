// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows an overlay 250 times on a real desktop, half of them over a
//! full-screen window, and asks the system about each one: is it on screen in
//! the active Space, did the window below keep the keyboard, and does the
//! panel take the pointer over its surface and nowhere else.
//!
//! Run with `cargo test -p isonomic-ui-overlay --test native`. A macOS
//! desktop session is required, and the pointer moves.

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("skipped: the native panel is macOS only");
}

#[cfg(target_os = "macos")]
fn main() {
    check::main();
}

#[cfg(target_os = "macos")]
mod check {
    use std::{
        process::exit,
        time::{Duration, Instant},
    };

    use isonomic_ui::{
        AnyWindowHandle, App, AppContext as _, AsyncApp, Context, IntoElement, ParentElement as _,
        QuitMode, Render, Styled as _, Window, WindowOptions, div, px, size,
    };
    use isonomic_ui_overlay::{Overlay, OverlaySurface};
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_app_kit::{NSView, NSWindow, NSWindowNumberListOptions};
    use objc2_foundation::NSPoint;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// Shows on the desktop, and again over a full-screen window.
    const SHOWS: usize = 125;
    /// How long a fact about the screen may take to become true.
    const PATIENCE: Duration = Duration::from_secs(2);

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGWarpMouseCursorPosition(position: NSPoint) -> i32;
    }

    /// The window below, which has the keyboard.
    struct Below;

    impl Render for Below {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child("The window below")
        }
    }

    fn native(window: AnyWindowHandle, cx: &mut App) -> Retained<NSWindow> {
        window
            .update(cx, |_, window, _| {
                let RawWindowHandle::AppKit(handle) =
                    HasWindowHandle::window_handle(window).unwrap().as_raw()
                else {
                    panic!("not a native window");
                };
                // SAFETY: the handle of an open window points at its view.
                let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
                view.window().expect("in a window")
            })
            .expect("the window is open")
    }

    /// Whether the window server lists `window` on the active Space.
    fn on_screen(window: &NSWindow) -> bool {
        let marker = MainThreadMarker::new().unwrap();
        NSWindow::windowNumbersWithOptions(NSWindowNumberListOptions::empty(), marker).is_some_and(
            |numbers| {
                numbers
                    .iter()
                    .any(|number| number.integerValue() == window.windowNumber())
            },
        )
    }

    /// Waits until `fact` holds. False when it never does.
    async fn becomes(cx: &mut AsyncApp, mut fact: impl FnMut(&mut App) -> bool) -> bool {
        let start = Instant::now();
        loop {
            if cx.update(&mut fact) {
                return true;
            }
            if start.elapsed() > PATIENCE {
                return false;
            }
            cx.background_executor()
                .timer(Duration::from_millis(5))
                .await;
        }
    }

    /// Puts the pointer `up` points above the foot of `window`, in its middle.
    fn point_at(window: &NSWindow, up: f64) {
        let frame = window.frame();
        let marker = MainThreadMarker::new().unwrap();
        let primary = objc2_app_kit::NSScreen::screens(marker)
            .firstObject()
            .expect("a screen")
            .frame();
        // The window server counts from the top of the primary screen.
        let target = NSPoint::new(
            frame.origin.x + frame.size.width / 2.,
            primary.size.height - (frame.origin.y + up),
        );
        // SAFETY: a plain call with a point.
        unsafe { CGWarpMouseCursorPosition(target) };
    }

    async fn round(name: &str, below: AnyWindowHandle, cx: &mut AsyncApp) -> usize {
        let overlay = Overlay::new(size(px(240.), px(120.)), |_, _| {
            OverlaySurface::new()
                .w(px(200.))
                .h(px(36.))
                .child("Listening")
                .into_any_element()
        });
        let below = cx.update(|cx| native(below, cx));
        let mut misses = 0;
        let mut slowest = Duration::ZERO;
        for show in 0..SHOWS {
            let start = Instant::now();
            cx.update(|cx| overlay.show(cx)).expect("shows");
            // A change of Space may replace the window, so look it up each time.
            let current = |cx: &mut App| native(overlay.window().expect("shown"), cx);
            let mut problems = Vec::new();
            if !becomes(cx, |cx| {
                let panel = current(cx);
                panel.isVisible() && panel.isOnActiveSpace() && on_screen(&panel)
            })
            .await
            {
                problems.push("it is not on screen");
            }
            slowest = slowest.max(start.elapsed());

            // Over the middle of the bar, then over the room above it.
            cx.update(|cx| point_at(&current(cx), 24. + 18.));
            if !becomes(cx, |cx| !current(cx).ignoresMouseEvents()).await {
                problems.push("the bar does not take the pointer");
            }
            cx.update(|cx| point_at(&current(cx), 24. + 90.));
            if !becomes(cx, |cx| current(cx).ignoresMouseEvents()).await {
                problems.push("the room above the bar takes the pointer");
            }

            cx.update(|cx| {
                let panel = current(cx);
                panel.makeKeyAndOrderFront(None);
                if panel.isKeyWindow() || panel.isMainWindow() {
                    problems.push("it took the keyboard");
                }
            });
            if !below.isKeyWindow() {
                problems.push("the window below lost the keyboard");
            }
            if !problems.is_empty() {
                misses += 1;
                println!("{name}, show {show}: {}", problems.join("; "));
            }
            // Half of the shows replace a shown panel, half follow a hidden one.
            if show % 2 == 0 {
                cx.update(|cx| overlay.hide(cx));
            }
        }
        cx.update(|cx| overlay.hide(cx));
        println!("{name}: {SHOWS} shows, {misses} misses, on screen within {slowest:?}");
        misses
    }

    pub(super) fn main() {
        isonomic_ui::application()
            .with_quit_mode(QuitMode::Explicit)
            .run(|cx| {
                isonomic_ui::init(cx);
                let (below, _) = isonomic_ui::open_window(WindowOptions::default(), cx, |_, cx| {
                    cx.new(|_| Below)
                })
                .expect("a window");
                cx.activate(true);
                cx.spawn(async move |cx| {
                    let has_keyboard = becomes(cx, |cx| native(below, cx).isKeyWindow()).await;
                    assert!(has_keyboard, "the window below never got the keyboard");
                    let mut misses = round("on the desktop", below, cx).await;

                    cx.update(|cx| below.update(cx, |_, window, _| window.toggle_fullscreen()))
                        .expect("goes full screen");
                    // The move to its own Space is animated.
                    cx.background_executor().timer(Duration::from_secs(3)).await;
                    let full = cx
                        .update(|cx| below.update(cx, |_, window, _| window.is_fullscreen()))
                        .expect("the window is open");
                    assert!(full, "the window below did not go full screen");
                    misses += round("over a full-screen window", below, cx).await;
                    exit(if misses == 0 { 0 } else { 1 });
                })
                .detach();
            });
    }
}
