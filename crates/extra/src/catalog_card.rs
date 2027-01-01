// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Catalog card: one entry of a catalog of models or connectors.
//!
//! The model catalog and the connector catalog draw every entry with this
//! card. It is built on the kit's [`Card`] and the maker's [`MakerMark`]
//! (its logo, or its monogram when there is no logo file), so neither
//! catalog draws its own.
//!
//! A card shows the mark, the name, the maker and the kind; one line on what
//! it is for; a few quiet facts (size, languages, year); chips for how it
//! signs in and where it runs; the licence in one plain line; and icon
//! buttons for its links. A fact or link that is not given is left out and
//! its place closes up. [`CatalogLayout::Row`] is the same entry as one
//! compact row for lists.
//!
//! An entry can also carry its state: pills at its end ([`CatalogCard::status`],
//! such as "Ready" or "Recommended"), actions ([`CatalogCard::action`], such
//! as Download), a download under way ([`CatalogCard::download`]: the kit's
//! bar, how much has come and Cancel, in the actions' place) and what went
//! wrong ([`CatalogCard::failure`], in the danger colour in place of the line
//! about it). A list of installed or installable models uses
//! [`ModelRow`](crate::model_row::ModelRow), which is this entry's row with
//! the model's fit and state pills; there is one row look.

mod download;

pub use download::{CatalogDownload, download_percent, download_words, size_words};

use std::rc::Rc;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::tag::Tag;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Selectable as _, Sizable as _, Size, StyledExt as _, TextRole as _,
    h_flex, v_flex,
};
use isonomic_ui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::card::{Card, CardFooter, CardHeader};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type LinkHandler = Rc<dyn Fn(&CatalogLink, &mut Window, &mut App)>;

/// What a link on a catalog entry leads to. Each kind has its own icon and
/// name, and the buttons always come in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CatalogLinkKind {
    /// The entry's own web page, or its maker's.
    Website,
    /// The documentation.
    Docs,
    /// The source code.
    Code,
    /// The paper by its maker.
    Paper,
    /// The model's page on a model hub.
    ModelPage,
    /// The licence text.
    Licence,
    /// The privacy policy.
    Privacy,
}

impl CatalogLinkKind {
    /// The name a person sees in the tooltip and hears from a screen reader.
    pub fn label(self) -> &'static str {
        match self {
            Self::Website => "Website",
            Self::Docs => "Docs",
            Self::Code => "Source code",
            Self::Paper => "Paper",
            Self::ModelPage => "Model page",
            Self::Licence => "Licence",
            Self::Privacy => "Privacy",
        }
    }

    fn icon(self) -> Icon {
        Icon::new(match self {
            Self::Website => AssetIcon::Earth,
            Self::Docs => AssetIcon::Documentation,
            Self::Code => AssetIcon::Code,
            Self::Paper => AssetIcon::Document,
            Self::ModelPage => AssetIcon::MachineLearningModel,
            Self::Licence => AssetIcon::License,
            Self::Privacy => AssetIcon::Policy,
        })
    }

    fn slug(self) -> &'static str {
        match self {
            Self::Website => "website",
            Self::Docs => "docs",
            Self::Code => "code",
            Self::Paper => "paper",
            Self::ModelPage => "model-page",
            Self::Licence => "licence",
            Self::Privacy => "privacy",
        }
    }
}

/// One link of a catalog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogLink {
    /// What it leads to.
    pub kind: CatalogLinkKind,
    /// The address.
    pub url: SharedString,
}

impl CatalogLink {
    /// A link of this kind to this address.
    pub fn new(kind: CatalogLinkKind, url: impl Into<SharedString>) -> Self {
        Self {
            kind,
            url: url.into(),
        }
    }
}

/// A small chip on a catalog entry: how it signs in, where it runs, its
/// status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogChip {
    label: SharedString,
    icon: Option<AssetIcon>,
}

impl CatalogChip {
    /// A chip with this text.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
        }
    }

    /// An icon in front of the text.
    pub fn icon(mut self, icon: AssetIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Signs in through the browser.
    pub fn browser_sign_in() -> Self {
        Self::new("Browser sign-in").icon(AssetIcon::Login)
    }

    /// Signs in with a key or token.
    pub fn token_sign_in() -> Self {
        Self::new("Token").icon(AssetIcon::ApiKey)
    }

    /// Needs no sign-in.
    pub fn no_sign_in() -> Self {
        Self::new("No sign-in")
    }

    /// Runs on this computer.
    pub fn on_this_computer() -> Self {
        Self::new("This computer").icon(AssetIcon::Laptop)
    }

    /// Runs online, at the maker's.
    pub fn online() -> Self {
        Self::new("Online").icon(AssetIcon::Cloud)
    }
}

/// How a catalog entry is laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CatalogLayout {
    /// The full card: everything the entry has.
    #[default]
    Card,
    /// One compact row for lists: mark, name, maker, the line about it and
    /// its chips. Facts, licence and links are left to the entry's page.
    Row,
}

/// One entry of a model or connector catalog.
#[derive(IntoElement)]
pub struct CatalogCard {
    id: ElementId,
    name: SharedString,
    mark: Option<MakerMark>,
    maker: Option<SharedString>,
    kind: Option<SharedString>,
    about: Option<SharedString>,
    facts: Vec<SharedString>,
    chips: Vec<CatalogChip>,
    licence: Option<SharedString>,
    badge: Option<SharedString>,
    links: Vec<CatalogLink>,
    layout: CatalogLayout,
    selected: Option<bool>,
    on_click: Option<ClickHandler>,
    on_link: Option<LinkHandler>,
    statuses: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    download: Option<CatalogDownload>,
    cancelling: bool,
    on_cancel: Option<download::CancelHandler>,
    failure: Option<SharedString>,
    role: Option<Role>,
    style: StyleRefinement,
}

impl CatalogCard {
    /// An entry with this name.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            mark: None,
            maker: None,
            kind: None,
            about: None,
            facts: Vec::new(),
            chips: Vec::new(),
            licence: None,
            badge: None,
            links: Vec::new(),
            layout: CatalogLayout::Card,
            selected: None,
            on_click: None,
            on_link: None,
            statuses: Vec::new(),
            actions: Vec::new(),
            download: None,
            cancelling: false,
            on_cancel: None,
            failure: None,
            role: None,
            style: StyleRefinement::default(),
        }
    }

    /// The maker's mark. The card sets its size to fit the layout.
    pub fn mark(mut self, mark: MakerMark) -> Self {
        self.mark = Some(mark);
        self
    }

    /// Who makes it.
    pub fn maker(mut self, maker: impl Into<SharedString>) -> Self {
        self.maker = Some(maker.into());
        self
    }

    /// What kind it is: "Speech to text", "Developer tools".
    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// One line on what it is for.
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }

    /// A short fact, such as "8B parameters", "29 languages" or "2025".
    /// Facts are shown in the order given.
    pub fn fact(mut self, fact: impl Into<SharedString>) -> Self {
        self.facts.push(fact.into());
        self
    }

    /// Several facts at once.
    pub fn facts(mut self, facts: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.facts.extend(facts.into_iter().map(Into::into));
        self
    }

    /// A chip: how it signs in, where it runs, a status.
    pub fn chip(mut self, chip: CatalogChip) -> Self {
        self.chips.push(chip);
        self
    }

    /// The licence in one plain line: "Free to use, business included".
    pub fn licence(mut self, licence: impl Into<SharedString>) -> Self {
        self.licence = Some(licence.into());
        self
    }

    /// A badge at the end of the title line: "Made by the company",
    /// "Community", "Archived".
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// A link, shown as an icon button. Buttons are sorted by kind, and a
    /// second link of the same kind replaces the first.
    pub fn link(mut self, link: CatalogLink) -> Self {
        self.links.retain(|known| known.kind != link.kind);
        self.links.push(link);
        self.links.sort_by_key(|link| link.kind);
        self
    }

    /// The layout. [`CatalogLayout::Card`] by default.
    pub fn layout(mut self, layout: CatalogLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Show the entry as picked.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Make the whole entry one click target, usually to open its page.
    /// The link buttons keep their own clicks.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Called when a link button is pressed. Without it the link opens in
    /// the browser.
    pub fn on_link(
        mut self,
        handler: impl Fn(&CatalogLink, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_link = Some(Rc::new(handler));
        self
    }

    /// A pill at the entry's end, such as a `StatusBadge` saying "Ready" or
    /// "Recommended". Pills stay while the entry downloads.
    pub fn status(mut self, status: impl IntoElement) -> Self {
        self.statuses.push(status.into_any_element());
        self
    }

    /// An action at the entry's end: Download, a switch, a "…" menu. While
    /// the entry downloads, its download takes the actions' place.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// A download under way: `received` of `total` bytes. The kit's bar (at
    /// least the theme's `progress_min_width` wide), how much has come and,
    /// with [`on_cancel`](Self::on_cancel), Cancel take the actions' place.
    /// Tests find the bar and Cancel by the entry's id with `progress` and
    /// `cancel`.
    pub fn download(mut self, received: u64, total: Option<u64>) -> Self {
        self.download = Some(CatalogDownload { received, total });
        self
    }

    /// Whether Cancel was pressed and the download has not stopped yet.
    pub fn cancelling(mut self, cancelling: bool) -> Self {
        self.cancelling = cancelling;
        self
    }

    /// What Cancel does. Without it no Cancel is drawn.
    pub fn on_cancel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// What went wrong, in the danger colour in place of the line about it.
    pub fn failure(mut self, failure: impl Into<SharedString>) -> Self {
        self.failure = Some(failure.into());
        self
    }

    /// What a screen reader calls an entry that is not clickable, such as
    /// [`Role::ListItem`] in a list; it is announced by its name and maker.
    /// A clickable entry is a button.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// The quiet line under the name: the maker, and the kind on a card.
    fn byline(&self) -> Option<SharedString> {
        let kind = match self.layout {
            CatalogLayout::Card => self.kind.as_ref(),
            CatalogLayout::Row => None,
        };
        let parts: Vec<&str> = self
            .maker
            .iter()
            .chain(kind)
            .map(|part| part.as_ref())
            .filter(|part| !part.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · ").into())
    }

    /// The facts as one line.
    fn fact_line(&self) -> Option<SharedString> {
        let facts: Vec<&str> = self
            .facts
            .iter()
            .map(|fact| fact.as_ref())
            .filter(|fact| !fact.is_empty())
            .collect();
        (!facts.is_empty()).then(|| facts.join(" · ").into())
    }

    /// The name a screen reader announces for the entry.
    fn spoken_name(&self) -> SharedString {
        match &self.maker {
            Some(maker) if !maker.is_empty() => format!("{}, by {maker}", self.name).into(),
            _ => self.name.clone(),
        }
    }
}

impl Styled for CatalogCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn chip(chip: CatalogChip) -> Tag {
    Tag::secondary().outline().small().child(
        h_flex()
            .gap_1()
            .items_center()
            .when_some(chip.icon, |this, icon| {
                this.child(Icon::new(icon).with_size(Size::Size(px(12.))))
            })
            .child(chip.label),
    )
}

impl RenderOnce for CatalogCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let is_row = self.layout == CatalogLayout::Row;
        let byline = self.byline();
        let facts = (!is_row).then(|| self.fact_line()).flatten();
        let spoken = self.spoken_name();

        let mark = self
            .mark
            .map(|mark| mark.with_size(if is_row { Size::Small } else { Size::Medium }));
        let mut header = CardHeader::new().title(self.name.clone());
        if let Some(mark) = mark {
            header = header.icon(mark);
        }
        if let Some(byline) = byline {
            header = header.description(byline);
        }
        if let Some(badge) = self.badge.clone() {
            header = header.action(Tag::secondary().small().child(badge));
        }
        let chips = (!self.chips.is_empty()).then(|| {
            h_flex()
                .flex_wrap()
                .gap_1()
                .children(self.chips.into_iter().map(chip))
        });
        let about = match self.failure {
            Some(failure) => Some(
                div()
                    .text_body()
                    .text_color(theme.danger)
                    .when(is_row, |this| this.truncate())
                    .child(failure),
            ),
            None => self.about.map(|about| {
                div()
                    .text_body()
                    .text_color(theme.foreground)
                    .when(is_row, |this| this.text_color(quiet).truncate())
                    .child(about)
            }),
        };
        let downloading = self.download.is_some();
        let end_items = match self.download {
            Some(download) => download::download_parts(
                &self.id,
                &self.name,
                download,
                self.cancelling,
                self.on_cancel,
                cx,
            ),
            None => self.actions,
        };
        let end = (!self.statuses.is_empty() || !end_items.is_empty()).then(|| {
            h_flex()
                .flex_none()
                .when(downloading, |this| this.flex_1().flex_wrap())
                .justify_end()
                .gap_2()
                .items_center()
                .children(self.statuses)
                .children(end_items)
        });

        let mut card = Card::new(self.id.clone())
            .when_some(self.selected, |card, selected| card.selected(selected))
            .accessibility_label(spoken);
        if let Some(role) = self.role {
            card = card.role(role);
        }

        if is_row {
            // A row keeps everything in the header, beside its mark, and its
            // state and actions at its end.
            header = header.children(about).children(chips);
            card = match end {
                Some(end) => card.child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap_3()
                        .items_center()
                        .child(div().flex_1().min_w_0().child(header))
                        .child(end),
                ),
                None => card.header(header),
            }
            .p_3()
            .gap_2();
        } else {
            let body = v_flex()
                .gap_2()
                .children(about)
                .when_some(facts, |this, facts| {
                    this.child(div().text_caption().text_color(quiet).child(facts))
                })
                .children(chips)
                .when_some(self.licence, |this, licence| {
                    this.child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .text_caption()
                            .text_color(quiet)
                            .child(Icon::new(AssetIcon::License).with_size(Size::Size(px(14.))))
                            .child(licence),
                    )
                })
                .children(end.map(|end| end.justify_start()));
            card = card.header(header).child(body);
            if !self.links.is_empty() {
                let on_link = self.on_link.clone();
                let mut footer = CardFooter::new();
                for link in self.links {
                    let on_link = on_link.clone();
                    let label = link.kind.label();
                    footer = footer.end(
                        Button::new((self.id.clone(), link.kind.slug()))
                            .ghost()
                            .small()
                            .icon(link.kind.icon())
                            .tooltip(label)
                            .accessibility_label(format!("{label}, {}", self.name))
                            .on_click(move |_, window, cx| match &on_link {
                                Some(on_link) => on_link(&link, window, cx),
                                None => cx.open_url(&link.url),
                            }),
                    );
                }
                card = card.footer(footer);
            }
        }

        if let Some(on_click) = self.on_click {
            card = card.on_click(move |event, window, cx| on_click(event, window, cx));
        }
        card.refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn opening_a_catalog_entry_does_not_imply_a_press_state(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{
            Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct Entries;
        impl Render for Entries {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let entry = |id: &'static str| CatalogCard::new(id, id).on_click(|_, _, _| {});
                v_flex()
                    .w(px(360.))
                    .child(entry("Open details"))
                    .child(entry("Alternate").selected(false))
                    .child(entry("Primary").selected(true))
            }
        }

        cx.update(isonomic_ui::init);
        let (_, cx) = cx.add_window_view(|_, _| Entries);
        cx.update(|window, cx| {
            window.render_frame(cx);
            let action = window.find_by_label("Open details");
            assert_eq!(action.role(), Some(Role::Button));
            assert_eq!(action.checked(), None);
            assert_eq!(window.find_by_label("Alternate").checked(), Some(false));
            assert_eq!(window.find_by_label("Primary").checked(), Some(true));
        });
    }

    #[test]
    fn the_byline_names_the_maker_and_on_a_card_the_kind() {
        let card = CatalogCard::new("m", "Tidewater")
            .maker("Harbor Audio")
            .kind("Speech to text");
        assert_eq!(
            card.byline().as_deref(),
            Some("Harbor Audio · Speech to text")
        );
        let row = card.layout(CatalogLayout::Row);
        assert_eq!(row.byline().as_deref(), Some("Harbor Audio"));
        assert_eq!(CatalogCard::new("m", "Tidewater").byline(), None);
    }

    #[test]
    fn missing_facts_close_up() {
        let card = CatalogCard::new("m", "Tidewater 8B")
            .fact("8B parameters")
            .fact("")
            .fact("2025");
        assert_eq!(card.fact_line().as_deref(), Some("8B parameters · 2025"));
        assert_eq!(CatalogCard::new("m", "Tidewater 8B").fact_line(), None);
    }

    #[test]
    fn links_keep_one_per_kind_in_a_fixed_order() {
        let card = CatalogCard::new("c", "GitHub")
            .link(CatalogLink::new(
                CatalogLinkKind::Code,
                "https://a.example/code",
            ))
            .link(CatalogLink::new(
                CatalogLinkKind::Website,
                "https://a.example",
            ))
            .link(CatalogLink::new(
                CatalogLinkKind::Code,
                "https://b.example/code",
            ));
        let kinds: Vec<_> = card.links.iter().map(|link| link.kind).collect();
        assert_eq!(kinds, [CatalogLinkKind::Website, CatalogLinkKind::Code]);
        assert_eq!(card.links[1].url, "https://b.example/code");
    }

    #[test]
    fn a_screen_reader_hears_the_name_and_the_maker() {
        assert_eq!(
            CatalogCard::new("c", "Ledger")
                .maker("Ledger")
                .spoken_name(),
            "Ledger, by Ledger"
        );
        assert_eq!(
            CatalogCard::new("c", "Custom server").spoken_name(),
            "Custom server"
        );
    }
}
