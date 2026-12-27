// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the catalog card and the maker mark.

use crate::Story;
use isonomic_ui::component::avatar::{LogoBackdrop, MakerMark};
use isonomic_ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};
use isonomic_ui_extra::catalog_card::{
    CatalogCard, CatalogChip, CatalogLayout, CatalogLink, CatalogLinkKind,
};

/// Maker marks at every size, then a model and a connector as cards and as
/// rows, and the last link pressed.
pub struct CatalogCardStory {
    last: SharedString,
    picked: Option<&'static str>,
}

impl CatalogCardStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            last: "No link pressed yet".into(),
            picked: None,
        })
    }
}

impl Story for CatalogCardStory {
    fn title() -> &'static str {
        "Catalog card"
    }

    fn description() -> &'static str {
        "One entry of the model or connector catalog, with the maker's logo or its monogram."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

/// The makers the story shows: a logo in colour, a one-colour logo, a
/// file that fails to load, and two without a logo.
fn marks() -> Vec<MakerMark> {
    vec![
        MakerMark::new("isonomic")
            .name("Isonomic")
            .logo("icons/isonomic.svg")
            .backdrop(LogoBackdrop::Light),
        MakerMark::new("github")
            .name("GitHub")
            .mono_logo("icons/logo-github.svg"),
        MakerMark::new("northwind")
            .name("Northwind Labs")
            .logo("logos/not-there-yet.svg"),
        MakerMark::new("harbor").name("Harbor Audio"),
        MakerMark::new("mosaic")
            .name("Mosaic Research")
            .letters("Mo"),
    ]
}

impl Render for CatalogCardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quiet = cx.theme().muted_foreground;
        let view = cx.entity();
        let on_link = {
            let view = view.clone();
            move |link: &CatalogLink, _: &mut Window, cx: &mut App| {
                let line: SharedString = format!("{}: {}", link.kind.label(), link.url).into();
                view.update(cx, |story, cx| {
                    story.last = line;
                    cx.notify();
                });
            }
        };
        let pick = |key: &'static str| {
            let view = view.clone();
            move |_: &isonomic_ui::ClickEvent, _: &mut Window, cx: &mut App| {
                view.update(cx, |story, cx| {
                    story.picked = Some(key);
                    cx.notify();
                });
            }
        };

        let model = |layout: CatalogLayout| {
            CatalogCard::new(("model", layout as usize), "Tidewater 8B")
                .layout(layout)
                .mark(MakerMark::new("harbor").name("Harbor Audio"))
                .maker("Harbor Audio")
                .kind("Speech to text")
                .about("Turns long recordings into text with speakers marked.")
                .facts(["8B parameters", "41 languages", "2026"])
                .chip(CatalogChip::on_this_computer())
                .licence("Free to use, business included")
                .link(CatalogLink::new(
                    CatalogLinkKind::Website,
                    "https://example.com/tidewater",
                ))
                .link(CatalogLink::new(
                    CatalogLinkKind::ModelPage,
                    "https://example.com/tidewater/model",
                ))
                .link(CatalogLink::new(
                    CatalogLinkKind::Code,
                    "https://example.com/tidewater/code",
                ))
                .link(CatalogLink::new(
                    CatalogLinkKind::Paper,
                    "https://example.com/tidewater/paper",
                ))
                .selected(self.picked == Some("model"))
                .on_click(pick("model"))
                .on_link(on_link.clone())
        };
        let connector = |layout: CatalogLayout| {
            CatalogCard::new(("connector", layout as usize), "GitHub")
                .layout(layout)
                .mark(
                    MakerMark::new("github")
                        .name("GitHub")
                        .mono_logo("icons/logo-github.svg"),
                )
                .maker("GitHub")
                .kind("Developer tools")
                .about("Read issues and pull requests, and open new ones.")
                .badge("Made by the company")
                .chip(CatalogChip::browser_sign_in())
                .chip(CatalogChip::online())
                .licence("MIT")
                .link(CatalogLink::new(
                    CatalogLinkKind::Website,
                    "https://example.com/github",
                ))
                .link(CatalogLink::new(
                    CatalogLinkKind::Docs,
                    "https://example.com/github/docs",
                ))
                .link(CatalogLink::new(
                    CatalogLinkKind::Privacy,
                    "https://example.com/github/privacy",
                ))
                .selected(self.picked == Some("connector"))
                .on_click(pick("connector"))
                .on_link(on_link.clone())
        };

        v_flex()
            .gap_6()
            .child(
                v_flex()
                    .gap_3()
                    .child(div().text_color(quiet).child("Maker marks"))
                    .child(
                        v_flex().gap_3().children(
                            [
                                isonomic_ui::component::Size::XSmall,
                                isonomic_ui::component::Size::Small,
                                isonomic_ui::component::Size::Medium,
                                isonomic_ui::component::Size::Large,
                            ]
                            .into_iter()
                            .map(|size| {
                                h_flex()
                                    .gap_3()
                                    .items_center()
                                    .children(marks().into_iter().map(|mark| mark.with_size(size)))
                            }),
                        ),
                    ),
            )
            .child(
                h_flex()
                    .gap_4()
                    .items_start()
                    .flex_wrap()
                    .child(div().w(px(340.)).child(model(CatalogLayout::Card)))
                    .child(div().w(px(340.)).child(connector(CatalogLayout::Card))),
            )
            .child(
                v_flex()
                    .gap_2()
                    .w_full()
                    .max_w(px(520.))
                    .child(model(CatalogLayout::Row))
                    .child(connector(CatalogLayout::Row)),
            )
            .child(div().text_color(quiet).child(self.last.clone()))
    }
}
