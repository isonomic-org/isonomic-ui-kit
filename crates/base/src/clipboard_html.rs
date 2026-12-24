// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An HTML flavor beside the text on the clipboard.
//!
//! GPUI's [`ClipboardItem`] carries text, images and file paths.
//! [`write_clipboard_html`] writes an item as GPUI does and adds the same
//! content as HTML, which spreadsheets, word processors and mail prefer over
//! the text. [`read_clipboard_html`] gives the HTML another application, or
//! this one, put there.
//!
//! - macOS: the `public.html` pasteboard type.
//! - Windows: the registered "HTML Format".
//! - Elsewhere the window system's clipboard belongs to GPUI, which offers no
//!   HTML. The HTML is kept in the application instead: it is read back as
//!   long as the clipboard still holds the text it was written with, and other
//!   applications get the text alone.
//!
//! Under GPUI's test scheduler the system clipboard is never touched: the
//! HTML is kept in the application there too, on every platform.
//!
//! HTML read here comes from outside the application. Parse it with an
//! allow-list and limits, as any untrusted input.

use gpui::{App, ClipboardItem, Global};

/// The HTML last written, and the item it was written with.
struct KeptHtml {
    item: ClipboardItem,
    html: String,
}

#[derive(Default)]
struct KeptClipboardHtml(Option<KeptHtml>);

impl Global for KeptClipboardHtml {}

/// Writes `item` to the clipboard, with `html` as another form of the same
/// content.
///
/// The item's text and metadata are written as [`App::write_to_clipboard`]
/// writes them, so a reader that does not take HTML loses nothing. `html` is a
/// fragment such as `<table>…</table>`; it needs no `<html>` or `<body>`.
pub fn write_clipboard_html(item: ClipboardItem, html: impl Into<String>, cx: &mut App) {
    let html = html.into();
    cx.write_to_clipboard(item.clone());
    let kept = if uses_system(cx) && system::write(&html) {
        None
    } else {
        Some(KeptHtml { item, html })
    };
    cx.set_global(KeptClipboardHtml(kept));
}

/// The HTML on the clipboard, or `None` when what was copied last has none.
pub fn read_clipboard_html(cx: &App) -> Option<String> {
    if uses_system(cx)
        && let Some(html) = system::read()
    {
        return Some(html);
    }
    let kept = cx.try_global::<KeptClipboardHtml>()?.0.as_ref()?;
    let current = cx.read_from_clipboard()?;
    (current.text() == kept.item.text() && current.metadata() == kept.item.metadata())
        .then(|| kept.html.clone())
}

fn uses_system(cx: &App) -> bool {
    !crate::reduce_motion::is_test_scheduler(cx)
}

#[cfg(target_os = "macos")]
mod system {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeHTML};
    use objc2_foundation::{NSArray, NSString};

    pub(super) fn write(html: &str) -> bool {
        add(&NSPasteboard::generalPasteboard(), html)
    }

    pub(super) fn read() -> Option<String> {
        html(&NSPasteboard::generalPasteboard())
    }

    /// Adds the HTML to what was just written, without clearing it.
    fn add(pasteboard: &NSPasteboard, html: &str) -> bool {
        // SAFETY: the type is a constant string of the framework, and the
        // pasteboard is given no owner to call back.
        unsafe {
            pasteboard.addTypes_owner(&NSArray::from_slice(&[NSPasteboardTypeHTML]), None);
            pasteboard.setString_forType(&NSString::from_str(html), NSPasteboardTypeHTML)
        }
    }

    fn html(pasteboard: &NSPasteboard) -> Option<String> {
        // SAFETY: the type is a constant string of the framework.
        unsafe { pasteboard.stringForType(NSPasteboardTypeHTML) }.map(|html| html.to_string())
    }

    /// On a pasteboard of its own, so the user's clipboard is left alone.
    #[cfg(test)]
    #[test]
    fn html_joins_the_text_already_on_the_pasteboard() {
        use objc2_app_kit::NSPasteboardTypeString;

        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        pasteboard.clearContents();
        // SAFETY: the type is a constant string of the framework.
        let text = unsafe { NSPasteboardTypeString };
        assert!(pasteboard.setString_forType(&NSString::from_str("one"), text));
        assert_eq!(html(&pasteboard), None);

        assert!(add(&pasteboard, "<b>one</b>"));
        assert_eq!(html(&pasteboard).as_deref(), Some("<b>one</b>"));
        let kept = pasteboard.stringForType(text).map(|text| text.to_string());
        assert_eq!(kept.as_deref(), Some("one"));
    }
}

#[cfg(target_os = "windows")]
mod system {
    use super::html_format;
    use windows::{
        Win32::{
            Foundation::{GlobalFree, HANDLE, HGLOBAL},
            System::{
                DataExchange::{
                    CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
                    SetClipboardData,
                },
                Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
            },
        },
        core::w,
    };

    /// The clipboard, open until dropped.
    struct Open;

    impl Open {
        fn new() -> Option<Self> {
            // SAFETY: paired with the close in `drop`.
            unsafe { OpenClipboard(None) }.ok().map(|()| Self)
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: this value exists only while the clipboard is open.
            unsafe { CloseClipboard() }.ok();
        }
    }

    fn format() -> Option<u32> {
        // SAFETY: the name is a constant, terminated string.
        match unsafe { RegisterClipboardFormatW(w!("HTML Format")) } {
            0 => None,
            format => Some(format),
        }
    }

    /// Adds the HTML to what was just written, without emptying it.
    pub(super) fn write(html: &str) -> bool {
        let Some(format) = format() else {
            return false;
        };
        let mut bytes = html_format::encode(html).into_bytes();
        bytes.push(0);
        let Some(_open) = Open::new() else {
            return false;
        };
        // SAFETY: the block is as long as what is copied into it, and is freed
        // here unless the clipboard took it.
        unsafe {
            let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else {
                return false;
            };
            let target = GlobalLock(block);
            if target.is_null() {
                GlobalFree(block).ok();
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
            GlobalUnlock(block).ok();
            if SetClipboardData(format, HANDLE(block.0)).is_err() {
                GlobalFree(block).ok();
                return false;
            }
        }
        true
    }

    pub(super) fn read() -> Option<String> {
        let format = format()?;
        let _open = Open::new()?;
        // SAFETY: the clipboard owns the block and stays open while it is
        // read, no further than its own size.
        let bytes = unsafe {
            let block = HGLOBAL(GetClipboardData(format).ok()?.0);
            let source = GlobalLock(block);
            if source.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(source.cast::<u8>(), GlobalSize(block)).to_vec();
            GlobalUnlock(block).ok();
            bytes
        };
        html_format::decode(&bytes)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    pub(super) fn write(_html: &str) -> bool {
        false
    }

    pub(super) fn read() -> Option<String> {
        None
    }
}

/// The "HTML Format" of the Windows clipboard: a header of byte offsets, then
/// a document with the copied fragment marked in it.
#[cfg(any(target_os = "windows", test))]
mod html_format {
    const BEFORE: &str = "<html><body>\r\n<!--StartFragment-->";
    const AFTER: &str = "<!--EndFragment-->\r\n</body></html>";

    fn header(start_html: usize, end_html: usize, start: usize, end: usize) -> String {
        format!(
            "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\n\
             StartFragment:{start:010}\r\nEndFragment:{end:010}\r\n"
        )
    }

    pub(super) fn encode(html: &str) -> String {
        // The offsets have a fixed width, so the header's length does not
        // depend on them.
        let start_html = header(0, 0, 0, 0).len();
        let start = start_html + BEFORE.len();
        let end = start + html.len();
        let header = header(start_html, end + AFTER.len(), start, end);
        format!("{header}{BEFORE}{html}{AFTER}")
    }

    /// The fragment, or `None` when the offsets do not hold one. The offsets
    /// come from another application and are checked, not trusted.
    pub(super) fn decode(bytes: &[u8]) -> Option<String> {
        let offset = |name: &str| {
            bytes
                .split(|byte| *byte == b'\n')
                .take_while(|line| !line.starts_with(b"<"))
                .find_map(|line| line.strip_prefix(name.as_bytes()))
                .and_then(|value| {
                    std::str::from_utf8(value)
                        .ok()?
                        .trim()
                        .parse::<usize>()
                        .ok()
                })
        };
        let fragment = bytes.get(offset("StartFragment:")?..offset("EndFragment:")?)?;
        Some(String::from_utf8_lossy(fragment).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn html_is_read_back_beside_the_text_and_its_metadata(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let item = ClipboardItem::new_string_with_metadata("a\tb".into(), "typed".into());
            write_clipboard_html(item.clone(), "<table></table>", cx);
            assert_eq!(read_clipboard_html(cx).as_deref(), Some("<table></table>"));
            assert_eq!(cx.read_from_clipboard(), Some(item));
        });
    }

    #[gpui::test]
    fn a_later_copy_without_html_has_none(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert_eq!(read_clipboard_html(cx), None);
            write_clipboard_html(ClipboardItem::new_string("one".into()), "<b>one</b>", cx);
            cx.write_to_clipboard(ClipboardItem::new_string("two".into()));
            assert_eq!(read_clipboard_html(cx), None);
        });
    }

    #[test]
    fn the_windows_format_marks_the_fragment_by_bytes() {
        for html in [
            "",
            "<b>one</b>",
            "<td>é 日本 🙂</td>\r\n<td>StartFragment:3</td>",
        ] {
            let encoded = html_format::encode(html);
            assert_eq!(
                html_format::decode(encoded.as_bytes()).as_deref(),
                Some(html)
            );
            let end: usize = encoded
                .lines()
                .find_map(|line| line.strip_prefix("EndHTML:"))
                .and_then(|value| value.parse().ok())
                .expect("the header gives the end of the document");
            assert_eq!(end, encoded.len());
        }
    }

    #[test]
    fn a_malformed_windows_format_is_no_html() {
        for text in [
            "",
            "<b>no header</b>",
            "StartFragment:5\r\n",
            "StartFragment:-1\r\nEndFragment:4\r\n",
            "StartFragment:9\r\nEndFragment:2\r\n",
            "StartFragment:0\r\nEndFragment:99999\r\n",
            "StartFragment:99999999999999999999999\r\nEndFragment:4\r\n",
        ] {
            assert_eq!(html_format::decode(text.as_bytes()), None, "{text:?}");
        }
    }
}
