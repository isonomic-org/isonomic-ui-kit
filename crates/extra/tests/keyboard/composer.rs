// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use isonomic_ui::{
    AppContext as _, ClipboardEntry, ClipboardItem, ExternalPaths, FileDropEvent, Image,
    PlatformInput, TestAppContext, test::TestWindowExt as _,
};
use isonomic_ui_extra::prompt_composer::{PromptComposer, PromptComposerEvent};

#[isonomic_ui::test]
fn paste_shortcut_routes_attachments_and_inserts_plain_text(cx: &mut TestAppContext) {
    let mounted = Rc::new(RefCell::new(None));
    let slot = mounted.clone();
    let window = super::open_window_with(cx, move |window, cx| {
        let composer = cx.new(|cx| PromptComposer::new("Ask", window, cx));
        slot.replace(Some(composer.clone()));
        composer
    });
    let composer = mounted.take().unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let received = events.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(
            &composer,
            move |_, event: &PromptComposerEvent, _| match event {
                PromptComposerEvent::PasteImages(images) => {
                    assert_eq!(images.len(), 1);
                    received.borrow_mut().push("image");
                }
                PromptComposerEvent::DropFiles(paths) => {
                    if paths == &[PathBuf::from("photo.PNG")] {
                        received.borrow_mut().push("picture");
                    } else {
                        assert_eq!(paths, &[PathBuf::from("report.pdf")]);
                        received.borrow_mut().push("file");
                    }
                }
                _ => {}
            },
        )
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.activate_window();
        window.render_frame(cx);
        composer.update(cx, |this, cx| this.focus(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    let key = if cfg!(target_os = "macos") {
        "cmd-v"
    } else {
        "ctrl-v"
    };
    for item in [
        ClipboardItem {
            entries: vec![
                ClipboardEntry::Image(Image::empty()),
                "caption".to_owned().into(),
            ],
        },
        ClipboardItem {
            entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(
                vec!["report.pdf".into()].into(),
            ))],
        },
        ClipboardItem::new_string("hello".into()),
    ] {
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            cx.write_to_clipboard(item);
            window.press(key, cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(&*events.borrow(), &["image", "file"]);
    cx.update(|cx| assert_eq!(composer.read(cx).text(cx).to_string(), "hello"));

    // The same mixed drag goes through the window's native drop dispatch.
    for (files, images, readonly, disabled, expected) in [
        (true, false, false, false, vec!["file"]),
        (false, true, false, false, vec!["picture"]),
        (false, false, false, false, vec![]),
        (true, true, true, false, vec![]),
        (true, true, false, true, vec![]),
    ] {
        events.borrow_mut().clear();
        cx.update_window(window.into(), |_, window, cx| {
            composer.update(cx, |this, cx| {
                this.clear(window, cx);
                this.set_attach_kinds(files, images, cx);
                this.set_readonly(readonly, cx);
                this.set_disabled(disabled, cx);
            });
            window.render_frame(cx);
            let position = window.find("input-state").bounds().center();
            let paths = ExternalPaths(vec!["photo.PNG".into(), "report.pdf".into()].into());
            for event in [
                FileDropEvent::Entered { position, paths },
                FileDropEvent::Pending { position },
                FileDropEvent::Submit { position },
                FileDropEvent::Ended,
            ] {
                window.dispatch_event(PlatformInput::FileDrop(event), cx);
                window.render_frame(cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(*events.borrow(), expected);
        events.borrow_mut().clear();
        // Rejected paths must never become literal input, even with both kinds off.
        cx.update_window(window.into(), |_, window, cx| {
            composer.update(cx, |this, cx| this.focus(window, cx));
            window.render_frame(cx);
            cx.write_to_clipboard(ClipboardItem {
                entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(
                    vec!["photo.PNG".into(), "report.pdf".into()].into(),
                ))],
            });
            window.press(key, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert!(composer.read(cx).text(cx).is_empty()));
        assert_eq!(*events.borrow(), expected);
        events.borrow_mut().clear();
        cx.update_window(window.into(), |_, window, cx| {
            composer.update(cx, |this, cx| this.focus(window, cx));
            window.render_frame(cx);
            cx.write_to_clipboard(ClipboardItem {
                entries: vec![
                    ClipboardEntry::Image(Image::empty()),
                    "fallback".to_owned().into(),
                ],
            });
            window.press(key, cx);
        })
        .unwrap();
        cx.run_until_parked();
        let editable = !readonly && !disabled;
        let text = if editable && !images { "fallback" } else { "" };
        cx.update(|cx| assert_eq!(composer.read(cx).text(cx).to_string(), text));
        assert_eq!(events.borrow().len(), usize::from(editable && images));
    }
}
