// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the artifact tile.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, card_grid::CardGrid, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div, px,
};
use isonomic_ui_extra::artifact_tile::{ARTIFACT_TILE_GAP, ArtifactTile};

/// A grid of a project's artifacts: each tile shows a small drawing of the
/// page, with its name and kind below. Click a tile to open it.
pub struct ArtifactTileStory {
    opened: Option<usize>,
}

impl ArtifactTileStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { opened: None })
    }
}

impl Story for ArtifactTileStory {
    fn title() -> &'static str {
        "Artifact tile"
    }

    fn description() -> &'static str {
        "A rendered preview of a document, table or picture, with its name and a quiet line under it."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ArtifactTileStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (ink, line) = (theme.foreground, theme.border);
        // A page drawn small: a title bar and a few lines of text.
        let page = move |rows: usize| {
            v_flex()
                .size_full()
                .p_3()
                .gap(px(6.))
                .child(
                    div()
                        .w(px(80.))
                        .h(px(8.))
                        .rounded(px(2.))
                        .bg(ink.opacity(0.5)),
                )
                .children((0..rows).map(move |ix| {
                    div()
                        .w(px(if ix % 3 == 2 { 120. } else { 190. }))
                        .h(px(5.))
                        .rounded(px(2.))
                        .bg(line)
                }))
        };
        let items = [
            ("Quarterly plan", "Document \u{b7} today", 8),
            ("Vendor costs", "Table \u{b7} yesterday", 10),
            ("Launch notes", "Document \u{b7} 3 days ago", 6),
            ("Hiring loop", "Diagram \u{b7} last week", 4),
        ];
        v_flex()
            .w_full()
            .min_w_0()
            .max_w(px(1120.))
            .gap_4()
            .child(
                CardGrid::new()
                    .max_columns(4)
                    .gap(ARTIFACT_TILE_GAP)
                    .children(
                        items
                            .into_iter()
                            .enumerate()
                            .map(|(ix, (name, kind, rows))| {
                                ArtifactTile::new(("artifact", ix), name)
                                    .w_full()
                                    .line(kind)
                                    .preview(page(rows))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.opened = Some(ix);
                                        cx.notify();
                                    }))
                            }),
                    ),
            )
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(match self.opened {
                        Some(ix) => format!("Opened {}", items[ix].0),
                        None => "Click a tile to open it.".into(),
                    }),
            )
    }
}

#[cfg(test)]
#[isonomic_ui::test]
fn all_four_artifacts_stay_in_the_panel(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::{component::Root, size, test::TestWindowExt as _};

    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let story = ArtifactTileStory::view(window, cx);
        Root::new(story, window, cx)
    });
    // Inner widths of the gallery after its two 16 px gutters.
    for (width, columns) in [(328., 1), (928., 3), (1120., 4)] {
        cx.simulate_resize(size(px(width), px(1300.)));
        cx.update(|window, cx| {
            window.render_frame(cx);
            let tiles = [0usize, 1, 2, 3].map(|i| window.find(("artifact", i)).bounds());
            assert_eq!(
                tiles
                    .iter()
                    .filter(|tile| tile.top() == tiles[0].top())
                    .count(),
                columns
            );
            for tile in tiles {
                assert!(tile.left() >= px(0.) && tile.right() <= px(width));
                assert!(tile.size.width >= px(240.) && tile.size.height > px(0.));
            }
        });
    }
}
