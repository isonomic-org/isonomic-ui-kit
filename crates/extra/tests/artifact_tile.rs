// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An artifact tile keeps its preview in the design's proportions, with the
//! name below it.

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::artifact_tile::{ARTIFACT_TILE_ASPECT, ArtifactTile};

struct Grid;

impl Render for Grid {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(266.)).child(
            ArtifactTile::new("plan", "Quarterly plan")
                .line("Document \u{b7} today")
                .on_click(|_, _, _| {}),
        )
    }
}

#[isonomic_ui::test]
fn the_preview_keeps_its_proportions_with_the_name_below(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Grid);
    view.update(|window, cx| window.draw(cx).clear(cx));
    let preview = view
        .debug_bounds("artifact-tile-preview")
        .expect("the preview");
    assert_eq!(preview.size.width, px(266.));
    let height = f32::from(preview.size.height);
    assert!(
        (height - 266. / ARTIFACT_TILE_ASPECT).abs() <= 1.,
        "{height}"
    );
}

struct Reply;

impl Render for Reply {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(408.)).child(
            ArtifactTile::new("plan", "Quarterly plan")
                .line("Document")
                .compact(true)
                .on_click(|_, _, _| {}),
        )
    }
}

#[isonomic_ui::test]
fn a_compact_card_spans_the_reply_without_a_preview(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Reply);
    view.update(|window, cx| window.draw(cx).clear(cx));
    let card = view.debug_bounds("artifact-tile-card").expect("the card");
    assert_eq!(card.size.width, px(408.));
    assert!(view.debug_bounds("artifact-tile-preview").is_none());
}
