// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stories for the components of `isonomic-ui-extra`, one file per
//! component. `build.rs` finds the files here and registers each story with
//! the gallery, so a new story needs nothing beyond its own file.

include!(concat!(env!("OUT_DIR"), "/extra_stories.rs"));

/// Keep a sample card at its preferred width until the panel is narrower.
fn story_card(width: f32) -> isonomic_ui::Div {
    use isonomic_ui::{Styled as _, component::v_flex, px};

    v_flex().w(px(width)).max_w_full()
}

#[cfg(test)]
mod tests {
    use super::story_card;
    use isonomic_ui::{
        ParentElement as _, Styled as _, TestAppContext, component::v_flex, point, px, size,
    };
    use std::{cell::Cell, rc::Rc};

    #[isonomic_ui::test]
    fn cards_fit_the_padded_panel_and_keep_their_wide_sizes(cx: &mut TestAppContext) {
        cx.update(isonomic_ui::init);
        let cx = cx.add_empty_window();
        for viewport in [360., 960.] {
            let widths = Rc::new(Cell::new([px(0.); 2]));
            let measured = widths.clone();
            cx.draw(
                point(px(0.), px(0.)),
                size(px(viewport), px(200.)),
                |_, _| {
                    v_flex()
                        .w(px(viewport))
                        .px(px(16.))
                        .on_children_prepainted(move |bounds, _, _| {
                            measured.set([bounds[0].size.width, bounds[1].size.width]);
                        })
                        .child(story_card(400.).h(px(40.)))
                        .child(story_card(440.).h(px(40.)))
                },
            );
            let available = viewport - 32.;
            assert_eq!(
                widths.get(),
                [px(available.min(400.)), px(available.min(440.))]
            );
        }
    }
}
