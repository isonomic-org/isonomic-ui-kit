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
/// An item without text is written alone, since the text is what ties the HTML
/// to it.
pub fn write_clipboard_html(item: ClipboardItem, html: impl Into<String>, cx: &mut App) {
    let html = html.into();
    cx.write_to_clipboard(item.clone());
    let kept = match item.text().filter(|text| !text.is_empty()) {
        Some(text) if !(uses_system(cx) && system::write(&text, &html)) => {
            Some(KeptHtml { item, html })
        }
        _ => None,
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
    (current.text().is_some()
        && current.text() == kept.item.text()
        && current.metadata() == kept.item.metadata())
    .then(|| kept.html.clone())
}

fn uses_system(cx: &App) -> bool {
    !crate::reduce_motion::is_test_scheduler(cx)
}

#[cfg(target_os = "macos")]
mod system {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeHTML, NSPasteboardTypeString};
    use objc2_foundation::{NSArray, NSString};

    /// Readers may take HTML that names no encoding for a legacy one.
    const CHARSET: &str = "<meta charset=\"utf-8\">";

    pub(super) fn write(text: &str, html: &str) -> bool {
        add(&NSPasteboard::generalPasteboard(), text, html)
    }

    pub(super) fn read() -> Option<String> {
        html(&NSPasteboard::generalPasteboard())
    }

    /// Adds the HTML to what was just written, without clearing it, unless the
    /// pasteboard holds something else than `text`.
    fn add(pasteboard: &NSPasteboard, text: &str, html: &str) -> bool {
        let html = format!("{CHARSET}{html}");
        // SAFETY: the types are constant strings of the framework, and the
        // pasteboard is given no owner to call back.
        unsafe {
            let held = pasteboard.stringForType(NSPasteboardTypeString);
            if held.is_none_or(|held| held.to_string() != text) {
                return false;
            }
            pasteboard.addTypes_owner(&NSArray::from_slice(&[NSPasteboardTypeHTML]), None);
            pasteboard.setString_forType(&NSString::from_str(&html), NSPasteboardTypeHTML)
        }
    }

    fn html(pasteboard: &NSPasteboard) -> Option<String> {
        // SAFETY: the type is a constant string of the framework.
        let html = unsafe { pasteboard.stringForType(NSPasteboardTypeHTML) }?.to_string();
        Some(match html.strip_prefix(CHARSET) {
            Some(html) => html.to_owned(),
            None => html,
        })
    }

    /// On a pasteboard of its own, so the user's clipboard is left alone.
    #[cfg(test)]
    #[test]
    fn html_joins_the_text_already_on_the_pasteboard() {
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        pasteboard.clearContents();
        // SAFETY: the type is a constant string of the framework.
        let text = unsafe { NSPasteboardTypeString };
        assert!(pasteboard.setString_forType(&NSString::from_str("one"), text));
        assert_eq!(html(&pasteboard), None);

        assert!(!add(&pasteboard, "another copy", "<b>another copy</b>"));
        assert_eq!(html(&pasteboard), None);

        assert!(add(&pasteboard, "one", "<b>one</b>"));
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

    const ATTEMPTS: u32 = 4;
    const PAUSE: std::time::Duration = std::time::Duration::from_millis(5);
    /// `CF_UNICODETEXT`.
    const UNICODE_TEXT: u32 = 13;

    /// The clipboard, open until dropped.
    struct Open;

    impl Open {
        fn new() -> Option<Self> {
            // A clipboard listener may hold it for a moment after a copy.
            for attempt in 0..ATTEMPTS {
                if attempt > 0 {
                    std::thread::sleep(PAUSE);
                }
                // SAFETY: paired with the close in `drop`.
                if unsafe { OpenClipboard(None) }.is_ok() {
                    return Some(Self);
                }
            }
            tracing::warn!("the clipboard is held by another application");
            None
        }

        /// A copy of what the clipboard holds in `format`.
        fn bytes(&self, format: u32) -> Option<Vec<u8>> {
            // SAFETY: the clipboard owns the block and stays open while it is
            // read, no further than its own size.
            unsafe {
                let block = HGLOBAL(GetClipboardData(format).ok()?.0);
                let source = GlobalLock(block);
                if source.is_null() {
                    return None;
                }
                let bytes =
                    std::slice::from_raw_parts(source.cast::<u8>(), GlobalSize(block)).to_vec();
                GlobalUnlock(block).ok();
                Some(bytes)
            }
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

    /// Adds the HTML to what was just written, without emptying it, unless the
    /// clipboard holds something else than `text`.
    pub(super) fn write(text: &str, html: &str) -> bool {
        let Some(format) = format() else {
            return false;
        };
        let mut bytes = html_format::encode(html).into_bytes();
        bytes.push(0);
        let Some(open) = Open::new() else {
            return false;
        };
        let held = open.bytes(UNICODE_TEXT).unwrap_or_default();
        let held = held
            .chunks_exact(2)
            .map(|unit| u16::from_ne_bytes([unit[0], unit[1]]))
            .take_while(|unit| *unit != 0);
        if !held.eq(text.encode_utf16().take_while(|unit| *unit != 0)) {
            return false;
        }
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
        let bytes = Open::new()?.bytes(format)?;
        html_format::decode(&bytes)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    pub(super) fn write(_text: &str, _html: &str) -> bool {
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

    #[gpui::test]
    fn an_item_without_text_takes_no_html(cx: &mut TestAppContext) {
        use gpui::{Image, ImageFormat};

        cx.update(|cx| {
            let image = |bytes| Image::from_bytes(ImageFormat::Png, bytes);
            write_clipboard_html(ClipboardItem::new_image(&image(vec![1])), "<img>", cx);
            assert_eq!(read_clipboard_html(cx), None);
            write_clipboard_html(ClipboardItem::new_string("one".into()), "<b>one</b>", cx);
            cx.write_to_clipboard(ClipboardItem::new_image(&image(vec![2])));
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
