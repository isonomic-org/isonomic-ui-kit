// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the tips grid.

use crate::Story;
use isonomic_ui::component::{h_flex, key_hint::KeyHint};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, Keystroke, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use isonomic_ui_extra::tips_grid::{Tip, TipsGrid};

/// Shows nine tips in one to three columns, with a key cap in the first tip.
pub struct TipsGridStory {
    heading: SharedString,
    columns: u16,
}

// Use the panel width, so this also works in a narrow gallery sidebar.
fn columns_for_width(width: f32) -> u16 {
    if width <= 394. {
        1
    } else if width <= 574. {
        2
    } else {
        3
    }
}

impl TipsGridStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            heading: "Tips".into(),
            columns: 3,
        })
    }
}

impl Story for TipsGridStory {
    fn title() -> &'static str {
        "Tips grid"
    }

    fn description() -> &'static str {
        "A panel of short tips, each with one action."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for TipsGridStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let report = |heading: SharedString| {
            let story = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                story.update(cx, |this, cx| {
                    this.heading = heading.clone();
                    cx.notify();
                });
            }
        };
        let tip = |id: &'static str, title: &'static str| {
            Tip::new(id, title).on_action(report(format!("Last action: {title}").into()))
        };
        let find = Keystroke::parse("cmd-f").ok().map(KeyHint::new);
        // Words wrap one by one around the key cap, as in a sentence.
        let sentence = h_flex()
            .flex_wrap()
            .gap_x_1()
            .child("Press")
            .children(find)
            .children(
                "to search every entry in the ledger."
                    .split(' ')
                    .map(|word| div().child(word)),
            );

        let story = cx.entity();
        let panel = div()
            .w_full()
            .max_w(px(720.))
            .on_children_prepainted(move |bounds, _, cx| {
                let Some(panel) = bounds.first() else { return };
                let columns = columns_for_width(f32::from(panel.size.width));
                if story.read(cx).columns != columns {
                    story.update(cx, |this, cx| {
                        this.columns = columns;
                        cx.notify();
                    });
                }
            });
        panel.child(
            TipsGrid::new("tips")
                .title(self.heading.clone())
                .columns(self.columns)
                .max_height(px(338.))
                .tip(tip("find", "Find in ledger").description(sentence))
                .tip(
                    tip("rules", "Matching rules")
                        .description("Let recurring payments match their invoices by themselves.")
                        .action("Set up")
                        .done_label("Set up"),
                )
                .tip(
                    tip("digest", "Friday digest")
                        .description("A short mail every Friday morning with what is still unmatched and what changed.")
                        .action("Turn on")
                        .done_label("Turned on"),
                )
                .tip(
                    tip("team", "Invite your accountant")
                        .description("Share the books and keep their questions in one place.")
                        .action("Invite")
                        .done_label("Invited"),
                )
                .tip(
                    tip("phone", "Receipts from your phone")
                        .description("Photograph a receipt and it lands on the right entry, matched and filed for you.")
                        .action("Get the app"),
                )
                .tip(
                    tip("plan", "More than one company?")
                        .description("Keep separate ledgers under one sign-in.")
                        .action("See plans")
                        .primary(true),
                )
                .tip(
                    tip("export", "Export for tax time")
                        .description("One file with the year's entries and receipts.")
                        .action("Export"),
                )
                .tip(
                    tip("bank", "Connect a bank")
                        .description("New payments arrive every morning, ready to match.")
                        .action("Connect"),
                )
                .tip(
                    tip("rules-import", "Bring your categories")
                        .description("Import the categories you already use from a sheet.")
                        .action("Import"),
                )
                .on_close(report("Close requested".into())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::columns_for_width;

    #[test]
    fn tip_columns_follow_the_panel_width() {
        for (width, columns) in [
            (328., 1),
            (394., 1),
            (395., 2),
            (574., 2),
            (575., 3),
            (720., 3),
        ] {
            assert_eq!(columns_for_width(width), columns);
        }
    }
}
