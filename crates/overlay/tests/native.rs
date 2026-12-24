// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows an overlay 250 times on a real desktop: over a window of this
//! program, over the same window in full screen, and with another application
//! in front. Each time it asks the system whether the panel is on screen in
//! the active Space, at its level and place and left out of screen sharing,
//! whether whoever had the keyboard kept it, whether the panel accepts the
//! pointer over its surface and nowhere else, and whether the pointer is a
//! hand over a button. Where the session may post events, it also clicks the
//! button, at once or after a short wait: a click at once is only counted,
//! because the window server may not know yet that the panel takes it.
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
        cell::Cell,
        ffi::c_void,
        process::{Command, exit},
        rc::Rc,
        time::{Duration, Instant},
    };

    use isonomic_ui::component::button::Button;
    use isonomic_ui::{
        AnyWindowHandle, App, AppContext as _, AsyncApp, Context, IntoElement, ParentElement as _,
        QuitMode, Render, Styled as _, Window, WindowOptions, div, px, size,
    };
    use isonomic_ui_overlay::{Overlay, OverlayPosition, OverlaySurface, overlay_control};
    use objc2::{MainThreadMarker, msg_send, rc::Retained, runtime::AnyObject, sel};
    use objc2_app_kit::{
        NSCursor, NSStatusWindowLevel, NSView, NSWindow, NSWindowNumberListOptions,
        NSWindowSharingType,
    };
    use objc2_foundation::{NSPoint, NSSize};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// Shows over a window, in full screen, and over another application.
    const SHOWS: [usize; 3] = [80, 85, 85];
    /// How long the move to or from full screen may take.
    const ANIMATION: Duration = Duration::from_secs(8);
    /// How long a fact about the screen may take to become true.
    const PATIENCE: Duration = Duration::from_secs(2);
    /// Waits between the panel taking the pointer and a click, in turn.
    const WAITS: [Duration; 4] = [
        Duration::ZERO,
        Duration::from_millis(50),
        Duration::from_millis(100),
        Duration::from_millis(250),
    ];
    /// A click after this wait must reach the button.
    const MUST_CLICK: Duration = Duration::from_millis(100);

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGWarpMouseCursorPosition(position: NSPoint) -> i32;
        fn CGPreflightPostEventAccess() -> bool;
        fn CGEventCreateMouseEvent(
            source: *const c_void,
            kind: u32,
            position: NSPoint,
            button: u32,
        ) -> *mut c_void;
        fn CGEventPost(tap: u32, event: *mut c_void);
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: *const c_void);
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

    /// The pixels `window` draws and the pixels it covers on its screen.
    fn drawn_and_covered(window: &NSWindow) -> Option<(NSSize, NSSize)> {
        // The framework draws in a view inside the content view.
        window.contentView()?.subviews().iter().find_map(|view| {
            // SAFETY: a view has a layer or none, and the size is asked only
            // of a layer that has one, as a Metal layer does.
            let drawn = unsafe {
                let layer: Option<Retained<AnyObject>> = msg_send![&view, layer];
                let layer = layer?;
                let has_size: bool = msg_send![&layer, respondsToSelector: sel!(drawableSize)];
                if !has_size {
                    return None;
                }
                msg_send![&layer, drawableSize]
            };
            Some((drawn, view.convertRectToBacking(view.bounds()).size))
        })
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

    /// The place `up` points above the foot of `window`, in its middle, as
    /// the window server counts.
    fn place_in(window: &NSWindow, up: f64) -> NSPoint {
        let frame = window.frame();
        let marker = MainThreadMarker::new().unwrap();
        let primary = objc2_app_kit::NSScreen::screens(marker)
            .firstObject()
            .expect("a screen")
            .frame();
        // The window server counts from the top of the primary screen.
        NSPoint::new(
            frame.origin.x + frame.size.width / 2.,
            primary.size.height - (frame.origin.y + up),
        )
    }

    /// Puts the pointer there, as a hand would where the session may post
    /// events: the system drops clicks for a while after a jump.
    fn point_at(window: &NSWindow, up: f64) {
        const MOVED: u32 = 5;
        let place = place_in(window, up);
        // SAFETY: plain calls with a point.
        unsafe {
            if CGPreflightPostEventAccess() {
                post(MOVED, place);
            } else {
                CGWarpMouseCursorPosition(place);
            }
        }
    }

    fn post(kind: u32, place: NSPoint) {
        // SAFETY: no source is needed, and the event is released once.
        unsafe {
            let event = CGEventCreateMouseEvent(std::ptr::null(), kind, place, 0);
            CGEventPost(0, event);
            CFRelease(event);
        }
    }

    /// Presses and releases the left button there.
    fn click_at(window: &NSWindow, up: f64) {
        const LEFT_DOWN: u32 = 1;
        const LEFT_UP: u32 = 2;
        for kind in [LEFT_DOWN, LEFT_UP] {
            post(kind, place_in(window, up));
        }
    }

    /// Whether the cursor on screen, whoever set it, is the hand.
    #[allow(deprecated)]
    fn shows_hand() -> bool {
        let hand = NSCursor::pointingHandCursor();
        NSCursor::currentSystemCursor().is_some_and(|cursor| {
            cursor.hotSpot() == hand.hotSpot() && cursor.image().size() == hand.image().size()
        })
    }

    async fn round(
        name: &str,
        shows: usize,
        below: AnyWindowHandle,
        in_front: bool,
        cx: &mut AsyncApp,
    ) -> usize {
        let clicks = Rc::new(Cell::new(0));
        let overlay = Overlay::new(size(px(240.), px(120.)), {
            let clicks = clicks.clone();
            move |_, _| {
                let clicks = clicks.clone();
                OverlaySurface::new()
                    .child(overlay_control(
                        Button::new("stop")
                            .label("Stop")
                            .w(px(200.))
                            .h(px(36.))
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    ))
                    .into_any_element()
            }
        });
        // SAFETY: a plain call.
        let can_click = unsafe { CGPreflightPostEventAccess() };
        let below = cx.update(|cx| native(below, cx));
        let mut misses = 0;
        let mut slowest = Duration::ZERO;
        let mut clicked = [(0, 0); WAITS.len()];
        for show in 0..shows {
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

            cx.update(|cx| {
                let panel = current(cx);
                if panel.level() != NSStatusWindowLevel {
                    problems.push("it is at the wrong level");
                }
                if panel.sharingType() != NSWindowSharingType::None {
                    problems.push("screen sharing includes it");
                }
                let screen = panel.screen().expect("on a screen");
                let (all, usable) = (screen.frame(), screen.visibleFrame());
                let dock = usable.origin.y - all.origin.y;
                let edge = all.origin.y + if dock > 8. { dock } else { 0. };
                // The bar is 24 above the edge and the window 24 larger.
                if (panel.frame().origin.y - edge).abs() > 1. {
                    problems.push("it is at the wrong height");
                }
                let drawn = drawn_and_covered(&panel);
                if !drawn.is_some_and(|(drawn, covered)| {
                    (drawn.width - covered.width).abs() <= 1.
                        && (drawn.height - covered.height).abs() <= 1.
                }) {
                    problems.push("it is drawn at another size");
                }
                if show == 0 {
                    println!(
                        "{name}: {dock} points of Dock, panel at {:?}, {} pixels to a point, \
                         draws and covers {drawn:?}",
                        panel.frame(),
                        panel.backingScaleFactor()
                    );
                }
            });

            // Over the middle of the bar, then over the room above it.
            cx.update(|cx| point_at(&current(cx), 24. + 18.));
            if !becomes(cx, |cx| !current(cx).ignoresMouseEvents()).await {
                problems.push("the bar does not take the pointer");
            }
            if !becomes(cx, |_| shows_hand()).await {
                problems.push("the pointer is not a hand over the button");
            }
            if can_click {
                // A click at once may land on what is behind, which would
                // bring this program back to the front.
                let turn = if in_front {
                    show % WAITS.len()
                } else {
                    1 + show % (WAITS.len() - 1)
                };
                cx.background_executor().timer(WAITS[turn]).await;
                let before = clicks.get();
                cx.update(|cx| click_at(&current(cx), 24. + 18.));
                clicked[turn].1 += 1;
                if becomes(cx, |_| clicks.get() == before + 1).await {
                    clicked[turn].0 += 1;
                } else if WAITS[turn] >= MUST_CLICK {
                    problems.push("the button was not clicked");
                }
            }
            cx.update(|cx| point_at(&current(cx), 24. + 90.));
            if !becomes(cx, |cx| current(cx).ignoresMouseEvents()).await {
                problems.push("the room above the bar takes the pointer");
            }
            if !becomes(cx, |_| !shows_hand()).await {
                problems.push("the pointer stays a hand beside the button");
            }

            cx.update(|cx| {
                let panel = current(cx);
                panel.makeKeyAndOrderFront(None);
                if panel.isKeyWindow() || panel.isMainWindow() {
                    problems.push("it took the keyboard");
                }
            });
            if below.isKeyWindow() != in_front {
                problems.push("the keyboard moved");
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
        println!(
            "{name}: {shows} shows, {misses} misses, on screen within {slowest:?}, {}",
            if can_click {
                "clicked"
            } else {
                "clicks not allowed here"
            }
        );
        for (wait, (reached, sent)) in WAITS.iter().zip(clicked) {
            println!("{name}: {reached} of {sent} clicks reached the button after {wait:?}");
        }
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
                    let mut misses = round("over a window", SHOWS[0], below, true, cx).await;

                    let full_screen = |cx: &mut AsyncApp| {
                        cx.update(|cx| below.update(cx, |_, window, _| window.toggle_fullscreen()))
                            .expect("the window is open");
                    };
                    // Shown before the Space changes, it moves along.
                    let moves = Overlay::new(size(px(100.), px(40.)), |_, _| {
                        OverlaySurface::new().child("Stays").into_any_element()
                    })
                    .position(OverlayPosition::TopRight)
                    .margin(px(16.));
                    cx.update(|cx| moves.show(cx)).expect("shows");
                    let first = moves.window();
                    let panel = cx.update(|cx| native(first.expect("shown"), cx));
                    let usable = panel.screen().expect("on a screen").visibleFrame();
                    let top = usable.origin.y + usable.size.height;
                    let frame = panel.frame();
                    // 16 under the menu bar, and the window is 24 larger.
                    if (frame.origin.y + frame.size.height - (top + 8.)).abs() > 1. {
                        misses += 1;
                        println!("at the top right: {frame:?} in {usable:?}");
                    }
                    full_screen(cx);
                    // The move to its own Space is animated.
                    cx.background_executor().timer(ANIMATION).await;
                    let moved = cx.update(|cx| {
                        moves.window() != first
                            && on_screen(&native(moves.window().expect("shown"), cx))
                    });
                    if !moved {
                        misses += 1;
                        println!("a shown panel did not move to the new Space");
                    }
                    cx.update(|cx| moves.hide(cx));
                    let full = cx
                        .update(|cx| below.update(cx, |_, window, _| window.is_fullscreen()))
                        .expect("the window is open");
                    assert!(full, "the window below did not go full screen");
                    misses += round("in full screen", SHOWS[1], below, true, cx).await;
                    full_screen(cx);
                    cx.background_executor().timer(ANIMATION).await;

                    Command::new("open")
                        .args(["-a", "Finder"])
                        .status()
                        .expect("brings another application to the front");
                    let behind = becomes(cx, |cx| !native(below, cx).isKeyWindow()).await;
                    assert!(behind, "no other application came to the front");
                    misses += round("over another application", SHOWS[2], below, false, cx).await;
                    exit(if misses == 0 { 0 } else { 1 });
                })
                .detach();
            });
    }
}
