// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Model row: one model in a list of models, as Settings and a first run
//! show it.
//!
//! It is the [`CatalogCard`] row ([`CatalogLayout::Row`]) with a model's
//! state on it, so a model list and a catalog share one row look. The row
//! leads with the maker's [`MakerMark`], then the model's name over a short
//! line of details ("Chat · 4.9 GB"). At its end come, in order: the fit pill
//! (Recommended or Not recommended, with the reason on hover), the state
//! pill (Ready, Idle, Downloading...), and the row's actions (Download, a
//! switch, a "…" menu). While the model downloads, the actions give way to
//! the catalog card's download: the kit's progress bar, how much has come
//! ("1.2 GB of 4.9 GB") and, when there is an [`ModelRow::on_cancel`]
//! handler, Cancel.
//!
//! A row that failed says why in place of its details, in the danger colour.
//! Every colour is the theme's and every text size a kit text role; the bar's
//! least width is the theme's [`LayoutTokens::progress_min_width`].
//!
//! Use `ModelRow` for a model a person installs, runs or removes; use
//! [`CatalogCard`] itself for a catalog entry that opens a page.
//!
//! [`LayoutTokens::progress_min_width`]: isonomic_ui::component::LayoutTokens

use std::rc::Rc;

use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::{
    App, ClickEvent, ElementId, IntoElement, Refineable as _, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Window,
};

use crate::catalog_card::{CatalogCard, CatalogDownload, CatalogLayout};
use crate::common::Tone;
use crate::explained_tooltip::ExplainedTooltip;
use crate::status_badge::StatusBadge;

pub use crate::catalog_card::{download_percent, download_words, size_words};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Whether a model suits this computer, as the fit pill says.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelFit {
    /// Whether it is recommended here.
    pub recommended: bool,
    /// Why, shown when the pill is pointed at.
    pub reason: Option<SharedString>,
}

/// A download under way: the catalog card's.
pub type ModelDownload = CatalogDownload;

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
    actions: Vec<isonomic_ui::AnyElement>,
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

    /// What Cancel does. Without it a download shows no Cancel.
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

    /// Kept for older callers. A row is now a catalog card row with its own
    /// edge, so there is no hairline to add; this does nothing.
    #[deprecated(note = "a model row is a catalog card row with its own edge")]
    pub fn divided(self, _divided: bool) -> Self {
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
    fn render(mut self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mark = self
            .mark
            .take()
            .unwrap_or_else(|| MakerMark::new(self.name.clone()).name(self.name.clone()));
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

        let mut row = CatalogCard::new(self.id, self.name)
            .layout(CatalogLayout::Row)
            .role(Role::ListItem)
            .mark(mark)
            .cancelling(self.cancelling);
        if let Some(details) = self.details {
            row = row.about(details);
        }
        if let Some(failure) = self.failure {
            row = row.failure(failure);
        }
        if let Some(fit) = fit {
            row = row.status(fit);
        }
        if let Some(state) = state {
            row = row.status(state);
        }
        if let Some(download) = self.download {
            row = row.download(download.received, download.total);
        }
        if let Some(cancel) = self.on_cancel {
            row = row.on_cancel(move |event, window, cx| cancel(event, window, cx));
        }
        for action in self.actions {
            row = row.action(action);
        }
        row.style().refine(&self.style);
        row
    }
}
