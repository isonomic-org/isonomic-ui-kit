// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A catalog entry's download: the kit's progress bar, how much has come and
//! Cancel, and the words for sizes.

use std::rc::Rc;

use isonomic_ui::component::button::Button;
use isonomic_ui::component::progress::Progress;
use isonomic_ui::component::{ActiveTheme as _, Disableable as _, Sizable as _, TextRole as _};
use isonomic_ui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div,
};

/// What Cancel does.
pub(super) type CancelHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A size in words, in decimal units (1 GB is 1,000,000,000 bytes, as disks
/// and downloads count): "4.2 GB" from 999.5 MB up, so a size never reads
/// "1000 MB"; "512 MB" under it; "0 MB" for nothing, and "1 MB" for a little.
///
/// The kit's `formatted_value::format_bytes` counts in binary units (1 KB is
/// 1,024 bytes), so it is not used here.
pub fn size_words(bytes: u64) -> String {
    const GB: f64 = 1_000_000_000.0;
    const MB: f64 = 1_000_000.0;
    if bytes == 0 {
        return "0 MB".into();
    }
    let bytes = bytes as f64;
    if bytes >= 999.5 * MB {
        format!("{:.1} GB", bytes / GB)
    } else {
        format!("{:.0} MB", (bytes / MB).max(1.0))
    }
}

/// How far a download is, in words: "1.2 GB of 4.9 GB", or what has come
/// when the whole is not known.
pub fn download_words(received: u64, total: Option<u64>) -> String {
    match total {
        Some(total) => format!("{} of {}", size_words(received), size_words(total)),
        None => size_words(received),
    }
}

/// How far a download is, from 0 to 100, when its size is known.
pub fn download_percent(received: u64, total: Option<u64>) -> Option<f32> {
    let total = total.filter(|total| *total > 0)?;
    Some(((received as f64 / total as f64) * 100.).clamp(0., 100.) as f32)
}

/// A download under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CatalogDownload {
    /// Bytes that have come.
    pub received: u64,
    /// The whole, when known. Without it the bar runs as busy.
    pub total: Option<u64>,
}

/// The bar (at least the theme's `progress_min_width` wide), the words and,
/// when there is a handler, Cancel. Parts are named off `id`: `progress` and
/// `cancel`.
pub(super) fn download_parts(
    id: &ElementId,
    name: &SharedString,
    download: CatalogDownload,
    cancelling: bool,
    on_cancel: Option<CancelHandler>,
    cx: &App,
) -> Vec<AnyElement> {
    let part = |part: &str| ElementId::NamedChild(id.clone().into(), part.to_string().into());
    let progress =
        Progress::new(part("progress")).accessibility_label(format!("Downloading {name}"));
    let progress = match download_percent(download.received, download.total) {
        Some(percent) => progress.value(percent),
        None => progress.loading(true),
    };
    let mut parts = vec![
        div()
            .flex_1()
            .min_w(cx.theme().layout.progress_min_width)
            .child(progress)
            .into_any_element(),
        div()
            .flex_none()
            .text_caption()
            .text_color(cx.theme().muted_foreground)
            .child(download_words(download.received, download.total))
            .into_any_element(),
    ];
    // Without a handler Cancel would do nothing, so it is not drawn.
    if let Some(cancel) = on_cancel {
        parts.push(
            Button::new(part("cancel"))
                .label("Cancel")
                .small()
                .loading(cancelling)
                .disabled(cancelling)
                .on_click(move |event, window, cx| {
                    // Cancel takes Download's place, so the second press of a
                    // double click on Download lands here.
                    if event.click_count() > 1 {
                        return;
                    }
                    cancel(event, window, cx);
                })
                .into_any_element(),
        );
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_gigabytes_or_megabytes() {
        assert_eq!(size_words(4_200_000_000), "4.2 GB");
        assert_eq!(size_words(512_000_000), "512 MB");
        assert_eq!(size_words(10), "1 MB");
        assert_eq!(size_words(0), "0 MB");
        assert_eq!(size_words(999_400_000), "999 MB");
        assert_eq!(size_words(999_500_000), "1.0 GB");
        assert_eq!(size_words(999_950_000), "1.0 GB");
    }

    #[test]
    fn a_download_says_how_far_it_is() {
        assert_eq!(
            download_words(1_200_000_000, Some(4_900_000_000)),
            "1.2 GB of 4.9 GB"
        );
        assert_eq!(download_words(300_000_000, None), "300 MB");
        assert_eq!(download_percent(1, Some(4)), Some(25.));
        assert_eq!(download_percent(9, Some(4)), Some(100.));
        assert_eq!(download_percent(1, None), None);
        assert_eq!(download_percent(1, Some(0)), None);
    }
}
