// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Model row: one model in a list of models, as Settings and a first run
//! show it.
//!
//! The row leads with the maker's [`MakerMark`], then the model's name over a
//! short line of details ("Chat · 4.9 GB"). At its end come, in order: the
//! fit pill (Recommended or Not recommended, with the reason on hover), the
//! state pill (Ready, Idle, Downloading...), and the row's actions (Download,
//! a switch, a "…" menu). While the model downloads, the actions give way to
//! the kit's progress bar, how much has come ("1.2 GB of 4.9 GB") and Cancel.
//!
//! A row that failed says why in place of its details, in the danger colour.
//! Every colour is the theme's and every text size a kit text role; the bar's
//! least width is the theme's [`LayoutTokens::progress_min_width`].
//!
//! [`LayoutTokens::progress_min_width`]: isonomic_ui::component::LayoutTokens

use std::rc::Rc;

use isonomic_ui::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::progress::Progress;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use isonomic_ui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

use crate::common::Tone;
use crate::explained_tooltip::ExplainedTooltip;
use crate::status_badge::StatusBadge;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A size in words: "4.2 GB" from a gigabyte up, "512 MB" under it.
pub fn size_words(bytes: u64) -> String {
    const GB: f64 = 1_000_000_000.0;
    const MB: f64 = 1_000_000.0;
    let bytes = bytes as f64;
    if bytes >= GB {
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

/// Whether a model suits this computer, as the fit pill says.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelFit {
    /// Whether it is recommended here.
    pub recommended: bool,
    /// Why, shown when the pill is pointed at.
    pub reason: Option<SharedString>,
}

/// A download under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModelDownload {
    /// Bytes that have come.
    pub received: u64,
    /// The whole, when known. Without it the bar runs as busy.
    pub total: Option<u64>,
}

/// One model in a list: mark, name, details, fit and state pills, and its
/// actions or its download.
#[derive(IntoElement)]
pub struct ModelRow {
    id: ElementId,
    style: StyleRefinement,
    name: SharedString,
    mark: Option<MakerMark>,
    details: Option<SharedString>,
    failure: Option<SharedString>,
    fit: Option<ModelFit>,
    state: Option<(SharedString, Tone)>,
    download: Option<ModelDownload>,
    cancelling: bool,
    on_cancel: Option<ClickHandler>,
    actions: Vec<AnyElement>,
    divided: bool,
}

impl ModelRow {
    /// A row for the model `name`. Tests find it by `id`, and its parts by
    /// `id` with `fit`, `state`, `progress` and `cancel`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            name: name.into(),
            mark: None,
            details: None,
            failure: None,
            fit: None,
            state: None,
            download: None,
            cancelling: false,
            on_cancel: None,
            actions: Vec::new(),
            divided: false,
        }
    }

    /// The maker's mark. Without one the row shows the name's monogram.
    pub fn mark(mut self, mark: MakerMark) -> Self {
        self.mark = Some(mark);
        self
    }

    /// The short line under the name: what it is for and its size.
    pub fn details(mut self, details: impl Into<SharedString>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// What went wrong, in place of the details.
    pub fn failure(mut self, failure: impl Into<SharedString>) -> Self {
        self.failure = Some(failure.into());
        self
    }

    /// The fit pill: Recommended or Not recommended, and why.
    pub fn fit(mut self, recommended: bool, reason: Option<SharedString>) -> Self {
        self.fit = Some(ModelFit {
            recommended,
            reason,
        });
        self
    }

    /// The state pill: a word and its tone, such as ("Ready", Success).
    pub fn state(mut self, word: impl Into<SharedString>, tone: Tone) -> Self {
        self.state = Some((word.into(), tone));
        self
    }

    /// A download under way: `received` of `total` bytes. It takes the
    /// actions' place with the bar, the words and Cancel.
    pub fn download(mut self, received: u64, total: Option<u64>) -> Self {
        self.download = Some(ModelDownload { received, total });
        self
    }

    /// Whether Cancel was pressed and the engine has not answered yet.
    pub fn cancelling(mut self, cancelling: bool) -> Self {
        self.cancelling = cancelling;
        self
    }

    /// What Cancel does.
    pub fn on_cancel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// An action at the row's end: Download, a switch, a "…" menu.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// A hairline under the row, for a list drawn on the page.
    pub fn divided(mut self, divided: bool) -> Self {
        self.divided = divided;
        self
    }

    fn part(&self, name: &str) -> ElementId {
        ElementId::NamedChild(self.id.clone().into(), name.to_string().into())
    }
}

impl Styled for ModelRow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ModelRow {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (strong, quiet, danger, border) = (
            theme.foreground,
            theme.muted_foreground,
            theme.danger,
            theme.border,
        );
        let bar_width = theme.layout.progress_min_width;
        let mark = self
            .mark
            .take()
            .unwrap_or_else(|| MakerMark::new(self.name.clone()).name(self.name.clone()));
        let line = match (&self.failure, &self.details) {
            (Some(failure), _) => Some((failure.clone(), danger)),
            (None, Some(details)) => Some((details.clone(), quiet)),
            (None, None) => None,
        };
        let words = v_flex()
            .flex_1()
            .min_w_0()
            .gap_0p5()
            .child(
                div()
                    .truncate()
                    .text_label()
                    .text_color(strong)
                    .child(self.name.clone()),
            )
            .when_some(line, |this, (line, color)| {
                this.child(
                    div()
                        .truncate()
                        .text_caption()
                        .text_color(color)
                        .child(line),
                )
            });
        let fit = self.fit.clone().map(|fit| {
            let (word, tone) = if fit.recommended {
                ("Recommended", Tone::Success)
            } else {
                ("Not recommended", Tone::Warning)
            };
            let badge = StatusBadge::new(self.part("fit-badge"), word)
                .tone(tone)
                .dot();
            let note = ExplainedTooltip::new(self.part("fit"), badge, word);
            match fit.reason {
                Some(reason) => note.body(reason),
                None => note,
            }
        });
        let state = self.state.clone().map(|(word, tone)| {
            let badge = StatusBadge::new(self.part("state"), word).tone(tone);
            match tone {
                Tone::Neutral => badge,
                _ => badge.dot(),
            }
        });
        let end: Vec<AnyElement> = match self.download {
            Some(download) => {
                let progress = Progress::new(self.part("progress"))
                    .accessibility_label(format!("Downloading {}", self.name));
                let progress = match download_percent(download.received, download.total) {
                    Some(percent) => progress.value(percent),
                    None => progress.loading(true),
                };
                let cancel = self.on_cancel.clone();
                vec![
                    div()
                        .flex_1()
                        .min_w(bar_width)
                        .child(progress)
                        .into_any_element(),
                    div()
                        .flex_none()
                        .text_caption()
                        .text_color(quiet)
                        .child(download_words(download.received, download.total))
                        .into_any_element(),
                    Button::new(self.part("cancel"))
                        .label("Cancel")
                        .small()
                        .loading(self.cancelling)
                        .disabled(self.cancelling)
                        .on_click(move |event, window, cx| {
                            // Cancel takes Download's place, so the second press
                            // of a double click on Download lands here.
                            if event.click_count() > 1 {
                                return;
                            }
                            if let Some(cancel) = &cancel {
                                cancel(event, window, cx);
                            }
                        })
                        .into_any_element(),
                ]
            }
            None => self.actions,
        };
        let downloading = self.download.is_some();
        h_flex()
            .id(self.id.clone())
            .test_support()
            .role(Role::ListItem)
            .aria_label(self.name.clone())
            .w_full()
            .min_w_0()
            .gap_3()
            .py_3()
            .items_center()
            .when(self.divided, |this| this.border_b_1().border_color(border))
            .refine_style(&self.style)
            .child(mark.flex_none())
            .child(words)
            .child(
                h_flex()
                    .flex_none()
                    .when(downloading, |this| this.flex_1().flex_wrap())
                    .justify_end()
                    .gap_2()
                    .items_center()
                    .children(fit)
                    .children(state)
                    .children(end),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_gigabytes_or_megabytes() {
        assert_eq!(size_words(4_200_000_000), "4.2 GB");
        assert_eq!(size_words(512_000_000), "512 MB");
        assert_eq!(size_words(10), "1 MB");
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
