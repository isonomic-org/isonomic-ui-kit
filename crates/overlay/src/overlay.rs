// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The overlay's window: opening a new one for every show, and following the
//! pointer so that only the drawn surfaces take it.

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    time::Duration,
};

use anyhow::Context as _;
use isonomic_ui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, IntoElement, MouseMoveEvent,
    ParentElement as _, Pixels, PlatformInput, Point, Render, Size, Styled as _, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowKind, WindowOptions,
    base::Root, div, point, px, transparent_black,
};

use crate::{
    native,
    placement::{OverlayPosition, SHADOW_ROOM, place},
    surface::{Drawn, Hit, track, untrack},
};

/// The gap to the Dock or the screen's edge.
const MARGIN: Pixels = px(24.);
/// How close the pointer comes before it is followed at every frame.
const NEAR: Pixels = px(160.);
/// How often the pointer is read when it is near a surface.
const NEAR_INTERVAL: Duration = Duration::from_millis(16);
/// How often it is read otherwise. This is also how soon a change of Space
/// is noticed.
const FAR_INTERVAL: Duration = Duration::from_millis(60);
/// How many steps to wait before trying again to move to a new window.
const RETRY_STEPS: u32 = 16;
/// A place in the window that no element can cover.
const NOWHERE: Point<Pixels> = point(px(-100_000.), px(-100_000.));

type Content = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A panel that floats over other applications and never takes the keyboard.
///
/// The value is a handle: clones show and hide the same panel, and the panel
/// closes when the last one is dropped. `content` must not hold a clone, or
/// the last one is never dropped: a button that closes the panel calls
/// [`Window::remove_window`] instead. See the [crate documentation](crate).
#[derive(Clone)]
pub struct Overlay(Rc<RefCell<State>>);

struct State {
    content: Content,
    size: Size<Pixels>,
    position: OverlayPosition,
    margin: Pixels,
    in_screen_sharing: bool,
    shown: Option<Shown>,
}

/// The window an overlay is shown in.
struct Shown {
    window: AnyWindowHandle,
    panel: native::Panel,
    drawn: Rc<RefCell<Drawn>>,
    desktop_changes: u64,
    /// Steps left before the next try, after a move to a new window failed.
    retry_in: u32,
    taking: Taking,
    /// Where the pointer was at the last step.
    position: Option<Point<Pixels>>,
}

impl Drop for Shown {
    fn drop(&mut self) {
        // The panel goes away under the pointer.
        if self.taking.hit == Hit::Control {
            self.panel.set_hand_cursor(false);
        }
    }
}

/// Whether the panel takes the pointer now, and what the pointer is on.
#[derive(Debug, Default, PartialEq, Eq)]
struct Taking {
    hit: Hit,
}

/// What to change after the pointer moved.
#[derive(Debug, Default, PartialEq, Eq)]
struct Change {
    /// Start or stop taking the pointer.
    take: Option<bool>,
    /// Show the hand, or put the arrow back.
    hand: Option<bool>,
}

impl Taking {
    /// The pointer is on `hit`. While a button is held nothing changes hands:
    /// a drag that began in another application may cross the panel, and one
    /// that began on the panel may leave it.
    fn follow(&mut self, hit: Hit, pressed: bool) -> Change {
        if pressed {
            return Change::default();
        }
        let was = std::mem::replace(&mut self.hit, hit);
        Change {
            take: ((was == Hit::Outside) != (hit == Hit::Outside)).then_some(hit != Hit::Outside),
            // The cursor is asked for again on every step, because the active
            // application sets it too, such as to a text cursor.
            hand: match (was, hit) {
                (_, Hit::Control) => Some(true),
                (_, Hit::Surface) | (Hit::Control, _) => Some(false),
                (_, Hit::Outside) => None,
            },
        }
    }
}

impl Overlay {
    /// An overlay with room for content of up to `size`, hidden until
    /// [`show`](Self::show).
    ///
    /// `content` draws it, and is called again whenever an entity it read
    /// changes. Draw [`OverlaySurface`](crate::OverlaySurface)s of any size
    /// up to `size`: they sit against the edge the overlay is anchored to,
    /// and the rest of the room is invisible and lets clicks through. Keep
    /// anything that must outlive one show in an entity, because each show is
    /// a new window.
    pub fn new(
        size: Size<Pixels>,
        content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self(Rc::new(RefCell::new(State {
            content: Rc::new(content),
            size,
            position: OverlayPosition::default(),
            margin: MARGIN,
            in_screen_sharing: false,
            shown: None,
        })))
    }

    /// Where it sits. [`OverlayPosition::BottomCenter`] by default. Takes
    /// effect at the next [`show`](Self::show).
    pub fn position(self, position: OverlayPosition) -> Self {
        self.0.borrow_mut().position = position;
        self
    }

    /// The gap to the Dock or the screen's edge, 24 by default. Takes effect
    /// at the next [`show`](Self::show).
    pub fn margin(self, margin: impl Into<Pixels>) -> Self {
        self.0.borrow_mut().margin = margin.into();
        self
    }

    /// Whether screenshots, recordings and shared screens include it. They
    /// leave it out by default. Some capture tools include it regardless, so
    /// do not promise that it is hidden. Takes effect at the next
    /// [`show`](Self::show).
    pub fn in_screen_sharing(self, visible: bool) -> Self {
        self.0.borrow_mut().in_screen_sharing = visible;
        self
    }

    /// Whether it is shown.
    pub fn is_shown(&self) -> bool {
        self.0.borrow().shown.is_some()
    }

    /// The window it is shown in. Every show has another one.
    pub fn window(&self) -> Option<AnyWindowHandle> {
        self.0.borrow().shown.as_ref().map(|shown| shown.window)
    }

    /// Shows it in a new window, on the screen the pointer is on, without
    /// taking the keyboard or activating the application. When it is already
    /// shown, the new window replaces the old one.
    ///
    /// When this fails, whatever was shown before stays.
    pub fn show(&self, cx: &mut App) -> anyhow::Result<()> {
        // Read first, so a change while the window opens is not missed.
        let desktop_changes = native::desktop_changes();
        let (content, size, position, margin, in_screen_sharing) = {
            let state = self.0.borrow();
            (
                state.content.clone(),
                state.size,
                state.position,
                state.margin,
                state.in_screen_sharing,
            )
        };
        let display = native::pointer_display()
            .and_then(|id| cx.find_display(id))
            .or_else(|| cx.displays().into_iter().next())
            .context("there is no screen to show the overlay on")?;
        let bounds = place(
            position,
            size,
            margin,
            display.bounds(),
            display.visible_bounds(),
        );

        let mut prepared = None;
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: false,
                show: !native::SHOWS_LATER,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                display_id: Some(display.id()),
                window_background: WindowBackgroundAppearance::Transparent,
                window_decorations: Some(WindowDecorations::Server),
                // Another application is usually the active one.
                inactive_frame_interval: None,
                ..Default::default()
            },
            |window, cx| {
                let drawn = track(window.window_handle().window_id(), cx);
                prepared = Some((native::Panel::new(window, in_screen_sharing), drawn.clone()));
                let content = cx.new(|_| OverlayRoot {
                    content,
                    position,
                    drawn,
                });
                cx.new(|cx| Root::new(content, window, cx).bg(transparent_black()))
            },
        )?;
        let window = AnyWindowHandle::from(window);
        let (panel, drawn) = prepared.context("the window was not built")?;
        let panel = match panel {
            Ok(panel) => panel,
            Err(error) => {
                close(window, cx);
                return Err(error);
            }
        };
        panel.show();
        let follows_pointer = panel.pointer().is_some();

        let before = self.0.borrow_mut().shown.replace(Shown {
            window,
            panel,
            drawn,
            desktop_changes,
            retry_in: 0,
            taking: Taking::default(),
            position: None,
        });
        // The new window is up, so nothing flickers.
        if let Some(before) = before {
            close(before.window, cx);
        }
        if follows_pointer {
            // The window was put on screen while it could not be told of it,
            // and a screen of another density changes its scale.
            window
                .update(cx, |_, window, cx| window.bounds_changed(cx))
                .ok();
            // A new window takes the pointer to be over it wherever it is.
            tell(window, NOWHERE, cx);
        }
        follow(Rc::downgrade(&self.0), window, cx);
        Ok(())
    }

    /// Closes its window. Does nothing when it is hidden.
    pub fn hide(&self, cx: &mut App) {
        let shown = self.0.borrow_mut().shown.take();
        if let Some(shown) = shown {
            close(shown.window, cx);
        }
    }

    /// Opens a new window when the Space or the screens changed, then hands
    /// the pointer to the panel or to what is behind it. Returns how long to
    /// wait before the next call, or `None` once `window` is not shown.
    fn step(&self, window: AnyWindowHandle, cx: &mut App) -> Option<Duration> {
        let changes = native::desktop_changes();
        let open = window
            .downcast::<Root>()
            .is_some_and(|window| window.read(cx).is_ok());
        let (pointer, change, reopen, following) = {
            let mut state = self.0.borrow_mut();
            if state.shown.as_ref()?.window != window {
                return None;
            }
            if !open {
                // The content closed its own window.
                state.shown = None;
                drop(state);
                untrack(window.window_id(), cx);
                return None;
            }
            let shown = state.shown.as_mut()?;
            let pointer = shown.panel.pointer();
            let (hit, near, pressed) = pointer.map_or((Hit::Outside, false, false), |pointer| {
                let drawn = shown.drawn.borrow();
                (
                    drawn.hit(pointer.position),
                    drawn.is_near(pointer.position, NEAR),
                    pointer.pressed,
                )
            });
            let change = shown.taking.follow(hit, pressed);
            if let Some(take) = change.take {
                shown.panel.take_pointer(take);
            }
            if let Some(hand) = change.hand {
                shown.panel.set_hand_cursor(hand);
            }
            // Not in the middle of a click on the panel.
            let reopen = shown.desktop_changes != changes && !pressed && shown.retry_in == 0;
            shown.retry_in = if reopen {
                RETRY_STEPS
            } else {
                shown.retry_in.saturating_sub(1)
            };
            // A pointer at rest is read less often, however near it is.
            let position = pointer.map(|pointer| pointer.position);
            let moved = std::mem::replace(&mut shown.position, position) != position;
            (pointer, change, reopen, near && moved)
        };

        if reopen {
            match self.show(cx) {
                // The new window has a loop of its own.
                Ok(()) => return None,
                Err(error) => log::error!("could not move an overlay to a new window: {error:#}"),
            }
        }
        if let (Some(take), Some(pointer)) = (change.take, pointer) {
            tell(window, if take { pointer.position } else { NOWHERE }, cx);
        }
        Some(if following {
            NEAR_INTERVAL
        } else {
            FAR_INTERVAL
        })
    }
}

/// Follows the pointer for as long as `window` is the one shown, and closes
/// it when the overlay is dropped.
fn follow(state: Weak<RefCell<State>>, window: AnyWindowHandle, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            let wait = cx.update(|cx| match state.upgrade() {
                Some(state) => Overlay(state).step(window, cx),
                None => {
                    close(window, cx);
                    None
                }
            });
            let Some(wait) = wait else { break };
            cx.background_executor().timer(wait).await;
        }
    })
    .detach();
}

/// Moves the pointer to `position` in the window's own eyes. The system tells
/// it of no movement while clicks pass through, so without this a hover would
/// start late and never end. A pointer that left is [`NOWHERE`], because the
/// content may grow over the place where it left.
fn tell(window: AnyWindowHandle, position: Point<Pixels>, cx: &mut App) {
    window
        .update(cx, |_, window, cx| {
            let event = MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers: window.modifiers(),
            };
            window.dispatch_event(PlatformInput::MouseMove(event), cx);
        })
        .ok();
}

/// Closes `window` once whatever it is handling has finished, so a button on
/// the overlay can hide it.
fn close(window: AnyWindowHandle, cx: &mut App) {
    untrack(window.window_id(), cx);
    cx.defer(move |cx| {
        window
            .update(cx, |_, window, _| window.remove_window())
            .ok();
    });
}

/// The root of an overlay's window: the content against its edge, with room
/// for shadows around it.
struct OverlayRoot {
    content: Content,
    position: OverlayPosition,
    drawn: Rc<RefCell<Drawn>>,
}

impl Render for OverlayRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drawn = self.drawn.clone();
        let room = div().size_full().flex().flex_col().p(SHADOW_ROOM);
        match self.position {
            OverlayPosition::BottomCenter => room.justify_end().items_center(),
            OverlayPosition::TopRight => room.justify_start().items_end(),
            OverlayPosition::RightCenter => room.justify_center().items_end(),
        }
        // Laid out before the content, so it clears the last frame's areas
        // before this frame records its own.
        .child(
            isonomic_ui::canvas(move |_, _, _| drawn.borrow_mut().clear(), |_, _, _, _| {})
                .absolute()
                .size_0(),
        )
        .child((self.content)(window, cx))
    }
}

#[cfg(test)]
mod tests;
