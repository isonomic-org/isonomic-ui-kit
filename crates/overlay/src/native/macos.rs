// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turns a pop-up window into a panel that is never the key window, sits on
//! every Space and over full-screen windows, and lets clicks through.

use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::{
        Once, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

use anyhow::{Context as _, anyhow};
use block2::RcBlock;
use isonomic_ui::{DisplayId, Window, point, px};
use objc2::{
    ffi::{
        OBJC_ASSOCIATION_RETAIN_NONATOMIC, class_replaceMethod, method_getTypeEncoding,
        objc_getAssociatedObject, objc_setAssociatedObject,
    },
    msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, Imp, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplicationDidChangeScreenParametersNotification, NSCursor, NSEvent, NSPanel, NSScreen,
    NSStatusWindowLevel, NSView, NSWindowAnimationBehavior, NSWindowCollectionBehavior,
    NSWindowSharingType, NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification,
};
use objc2_foundation::{
    MainThreadMarker, NSMouseInRect, NSNotification, NSNotificationCenter, NSNumber, NSRect,
    ns_string,
};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle};

use super::Pointer;

/// Whether the window stays hidden until [`Panel::show`].
pub(crate) const SHOWS_LATER: bool = true;

static DESKTOP_CHANGES: AtomicU64 = AtomicU64::new(0);

/// Counts the changes of the active Space and of the screens, from the first
/// call on.
pub(crate) fn desktop_changes() -> u64 {
    static OBSERVE: Once = Once::new();
    OBSERVE.call_once(|| {
        let count = RcBlock::new(|_: NonNull<NSNotification>| {
            DESKTOP_CHANGES.fetch_add(1, Ordering::Relaxed);
        });
        // SAFETY: the names are the system's own constants, no object or
        // queue is passed, and the block only touches an atomic. The center
        // keeps the observers for as long as the process runs.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceActiveSpaceDidChangeNotification),
                    None,
                    None,
                    &count,
                );
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSApplicationDidChangeScreenParametersNotification),
                None,
                None,
                &count,
            );
        }
    });
    DESKTOP_CHANGES.load(Ordering::Relaxed)
}

/// The screen the pointer is on.
pub(crate) fn pointer_display() -> Option<DisplayId> {
    let marker = MainThreadMarker::new()?;
    let pointer = NSEvent::mouseLocation();
    let screen = NSScreen::screens(marker)
        .into_iter()
        .find(|screen| NSMouseInRect(pointer, screen.frame(), false))?;
    let number = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))?
        .downcast::<NSNumber>()
        .ok()?;
    Some(DisplayId::new(u64::from(number.unsignedIntValue())))
}

/// The address that marks a window as an overlay.
static OVERLAY_KEY: u8 = 0;

fn overlay_key() -> *const c_void {
    (&raw const OVERLAY_KEY).cast()
}

type CanBecome = unsafe extern "C-unwind" fn(NonNull<AnyObject>, Sel) -> Bool;

static CAN_BECOME_KEY: OnceLock<CanBecome> = OnceLock::new();
static CAN_BECOME_MAIN: OnceLock<CanBecome> = OnceLock::new();

fn is_overlay(window: NonNull<AnyObject>) -> bool {
    // SAFETY: AppKit passes a live window.
    !unsafe { objc_getAssociatedObject(window.as_ptr(), overlay_key()) }.is_null()
}

unsafe extern "C-unwind" fn can_become_key(window: NonNull<AnyObject>, selector: Sel) -> Bool {
    match CAN_BECOME_KEY.get() {
        // SAFETY: the implementation this one stands in for, with its arguments.
        Some(original) if !is_overlay(window) => unsafe { original(window, selector) },
        _ => Bool::NO,
    }
}

unsafe extern "C-unwind" fn can_become_main(window: NonNull<AnyObject>, selector: Sel) -> Bool {
    match CAN_BECOME_MAIN.get() {
        // SAFETY: the implementation this one stands in for, with its arguments.
        Some(original) if !is_overlay(window) => unsafe { original(window, selector) },
        _ => Bool::NO,
    }
}

/// Makes `panel` refuse to be the key or the main window.
///
/// The window's class answers yes for every panel, and the answer cannot be
/// set on one window. So the class's two methods are replaced, once, with
/// ones that answer no for a marked window and ask the original otherwise.
fn refuse_keyboard(panel: &NSPanel) -> anyhow::Result<()> {
    let object: &AnyObject = panel;
    // SAFETY: a live object, a key that is never freed, and a value the
    // object retains. The mark goes away with the window.
    unsafe {
        let mark: Retained<NSNumber> = NSNumber::new_bool(true);
        objc_setAssociatedObject(
            (&raw const *object).cast_mut(),
            overlay_key(),
            Retained::as_ptr(&mark).cast_mut().cast(),
            OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
    }
    for (selector, replacement, original) in [
        (
            sel!(canBecomeKeyWindow),
            can_become_key as CanBecome,
            &CAN_BECOME_KEY,
        ),
        (
            sel!(canBecomeMainWindow),
            can_become_main as CanBecome,
            &CAN_BECOME_MAIN,
        ),
    ] {
        if original.get().is_some() {
            continue;
        }
        let method = object
            .class()
            .instance_method(selector)
            .with_context(|| format!("the window has no {selector}"))?;
        // SAFETY: the method takes no arguments and returns a BOOL, as both
        // the original and the replacement do, and only the main thread asks
        // windows this. The original is stored before it is replaced.
        unsafe {
            let implementation: CanBecome = std::mem::transmute::<Imp, _>(method.implementation());
            original.get_or_init(|| implementation);
            method.set_implementation(std::mem::transmute::<CanBecome, Imp>(replacement));
        }
    }
    // Ask the way AppKit does, so a window that would take the keyboard is
    // never shown.
    // SAFETY: both methods take no arguments and return a BOOL.
    let (key, main): (bool, bool) = unsafe {
        (
            msg_send![panel, canBecomeKeyWindow],
            msg_send![panel, canBecomeMainWindow],
        )
    };
    anyhow::ensure!(!key && !main, "the window could still take the keyboard");
    Ok(())
}

type Constrain = unsafe extern "C-unwind" fn(
    NonNull<AnyObject>,
    Sel,
    NSRect,
    Option<NonNull<AnyObject>>,
) -> NSRect;

static CONSTRAIN: OnceLock<Constrain> = OnceLock::new();

unsafe extern "C-unwind" fn constrain(
    window: NonNull<AnyObject>,
    selector: Sel,
    frame: NSRect,
    screen: Option<NonNull<AnyObject>>,
) -> NSRect {
    match CONSTRAIN.get() {
        // SAFETY: the implementation this one stands in for, with its arguments.
        Some(original) if !is_overlay(window) => unsafe {
            original(window, selector, frame, screen)
        },
        _ => frame,
    }
}

/// Keeps `panel`, which is marked as an overlay, where it is put.
///
/// The system moves a window down when its top edge is behind the menu bar.
/// The invisible room around a surface may be there, and moving it would widen
/// the margin. Only the class of the framework's panels gets the new method.
fn stay_in_place(panel: &NSPanel) -> anyhow::Result<()> {
    if CONSTRAIN.get().is_some() {
        return Ok(());
    }
    let object: &AnyObject = panel;
    let selector = sel!(constrainFrameRect:toScreen:);
    let method = object
        .class()
        .instance_method(selector)
        .context("the window has no constrainFrameRect:toScreen:")?;
    // SAFETY: the method takes a rectangle and a screen or nil and returns a
    // rectangle, as both the original and the replacement do, and only the
    // main thread asks windows this. The original is stored before the new one
    // is added, with the original's own type encoding.
    unsafe {
        let original: Constrain = std::mem::transmute::<Imp, _>(method.implementation());
        CONSTRAIN.get_or_init(|| original);
        class_replaceMethod(
            (&raw const *object.class()).cast_mut(),
            selector,
            std::mem::transmute::<Constrain, Imp>(constrain),
            method_getTypeEncoding(method),
        );
    }
    Ok(())
}

/// Lets this application set the cursor while another one is active, which
/// the system otherwise ignores. False where the system does not offer it.
///
/// There is no documented way to ask for this, so the functions are looked up
/// by name: a system without them only loses the hand over a button.
#[cfg(feature = "background-cursor")]
fn allow_cursor_in_background() -> bool {
    use std::ffi::{c_char, c_int};

    use objc2_foundation::NSString;

    type Connection = unsafe extern "C" fn() -> c_int;
    type SetProperty =
        unsafe extern "C" fn(c_int, c_int, *const NSString, *const NSNumber) -> c_int;
    unsafe extern "C" {
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    /// Look in every library that is loaded.
    const EVERYWHERE: *mut c_void = -2_isize as *mut c_void;

    // SAFETY: the names end in a nul and the types are those of the functions
    // found. Strings and numbers of the two frameworks are interchangeable,
    // and both objects outlive the call.
    unsafe {
        let connection = dlsym(EVERYWHERE, c"_CGSDefaultConnection".as_ptr());
        let set_property = dlsym(EVERYWHERE, c"CGSSetConnectionProperty".as_ptr());
        if connection.is_null() || set_property.is_null() {
            return false;
        }
        let connection = std::mem::transmute::<*mut c_void, Connection>(connection)();
        let set_property = std::mem::transmute::<*mut c_void, SetProperty>(set_property);
        let yes = NSNumber::new_bool(true);
        set_property(
            connection,
            connection,
            ns_string!("SetsCursorInBackground"),
            &*yes,
        ) == 0
    }
}

#[cfg(not(feature = "background-cursor"))]
fn allow_cursor_in_background() -> bool {
    false
}

/// The native panel of one overlay window.
pub(crate) struct Panel {
    /// `None` for the windows of a test, which have no native side.
    panel: Option<Retained<NSPanel>>,
}

impl Panel {
    /// Prepares `window`, which is not on screen yet.
    pub(crate) fn new(window: &Window, in_screen_sharing: bool) -> anyhow::Result<Self> {
        let handle = match HasWindowHandle::window_handle(window) {
            Ok(handle) => handle.as_raw(),
            Err(HandleError::NotSupported) => return Ok(Self { panel: None }),
            Err(error) => return Err(anyhow!("the window has no native handle: {error}")),
        };
        let RawWindowHandle::AppKit(handle) = handle else {
            anyhow::bail!("the window is not a native one");
        };
        // SAFETY: the handle of an open window points at its live view.
        let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        let panel = view
            .window()
            .context("the view is in no window")?
            .downcast::<NSPanel>()
            .map_err(|_| anyhow!("the window is not a panel"))?;

        refuse_keyboard(&panel)?;
        stay_in_place(&panel)?;
        panel.setBecomesKeyOnlyIfNeeded(true);
        // Making it a floating panel sets the level, so the level comes after.
        panel.setFloatingPanel(true);
        panel.setLevel(NSStatusWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        // Stay when another application is active and when this one is hidden.
        panel.setHidesOnDeactivate(false);
        panel.setCanHide(false);
        panel.setExcludedFromWindowsMenu(true);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        // The surfaces draw their own shadows.
        panel.setHasShadow(false);
        panel.setIgnoresMouseEvents(true);
        panel.setSharingType(if in_screen_sharing {
            NSWindowSharingType::ReadOnly
        } else {
            NSWindowSharingType::None
        });
        Ok(Self { panel: Some(panel) })
    }

    /// Puts the panel on screen, without activating the application.
    pub(crate) fn show(&self) {
        if let Some(panel) = &self.panel {
            panel.orderFrontRegardless();
        }
    }

    /// Where the pointer is. It is read from the system because a window that
    /// lets clicks through is told of no movement.
    pub(crate) fn pointer(&self) -> Option<Pointer> {
        let panel = self.panel.as_ref()?;
        let position = panel.convertPointFromScreen(NSEvent::mouseLocation());
        Some(Pointer {
            position: point(
                px(position.x as f32),
                px((panel.frame().size.height - position.y) as f32),
            ),
            pressed: NSEvent::pressedMouseButtons() != 0,
        })
    }

    /// Whether the panel takes the pointer or lets it through.
    pub(crate) fn take_pointer(&self, take: bool) {
        if let Some(panel) = &self.panel {
            panel.setIgnoresMouseEvents(!take);
        }
    }

    /// Shows a hand, or puts the arrow back.
    pub(crate) fn set_hand_cursor(&self, hand: bool) {
        if self.panel.is_some() {
            static ALLOW: Once = Once::new();
            ALLOW.call_once(|| {
                if !allow_cursor_in_background() {
                    log::warn!("the pointer stays an arrow while another application is active");
                }
            });
            if hand {
                NSCursor::pointingHandCursor().set();
            } else {
                NSCursor::arrowCursor().set();
            }
        }
    }
}
