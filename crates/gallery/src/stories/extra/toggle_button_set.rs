// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the toggle button set.

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{ActiveTheme as _, TextRole as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div, px,
};
use isonomic_ui_extra::toggle_button_set::{PressMode, ToggleButtonSet, ToggleItem};

/// A card of three sets: ledger columns to show (any number), text
/// formatting for a memo (any number, as a segmented strip of icons) and a
/// grouping that a second press clears (at most one).
pub struct ToggleButtonSetStory {
    columns: Vec<bool>,
    format: Vec<bool>,
    group: Vec<bool>,
}

impl ToggleButtonSetStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            columns: vec![true, true, false, true],
            format: vec![true, false, false, false],
            group: vec![true, false, false],
        })
    }
}

impl Story for ToggleButtonSetStory {
    fn title() -> &'static str {
        "Toggle button set"
    }

    fn description() -> &'static str {
        "A row of buttons that each stay pressed or not, where any number, at most one or exactly one can be pressed."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

fn panel() -> isonomic_ui::Div {
    v_flex().w_full().max_w(px(440.))
}

impl Render for ToggleButtonSetStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let line = theme.border;
        let caption = |text: &'static str| div().text_body().text_color(quiet).child(text);
        let rule = || div().h_px().bg(line);
        let columns = cx.entity();
        let format = cx.entity();
        let group = cx.entity();
        panel()
            .p_5()
            .gap_4()
            .rounded(px(12.))
            .border_1()
            .border_color(line)
            .bg(theme.background)
            .child(
                v_flex().gap_2().child(caption("Show columns")).child(
                    ToggleButtonSet::new(
                        "columns",
                        vec![
                            ToggleItem::text("Date"),
                            ToggleItem::text("Payee"),
                            ToggleItem::text("Memo"),
                            ToggleItem::text("Amount"),
                        ],
                        self.columns.clone(),
                    )
                    .label("Ledger columns")
                    .on_change(move |next, _, cx| {
                        columns.update(cx, |this, cx| {
                            this.columns = next;
                            cx.notify();
                        })
                    }),
                ),
            )
            .child(rule())
            .child(
                v_flex().gap_2().child(caption("Memo formatting")).child(
                    ToggleButtonSet::new(
                        "format",
                        vec![
                            ToggleItem::icon(AssetIcon::TextBold, "Bold"),
                            ToggleItem::icon(AssetIcon::TextItalic, "Italic"),
                            ToggleItem::icon(AssetIcon::Code, "Code"),
                            ToggleItem::icon(AssetIcon::ListBulleted, "List"),
                        ],
                        self.format.clone(),
                    )
                    .label("Memo formatting")
                    .on_change(move |next, _, cx| {
                        format.update(cx, |this, cx| {
                            this.format = next;
                            cx.notify();
                        })
                    }),
                ),
            )
            .child(rule())
            .child(
                v_flex()
                    .gap_2()
                    .child(caption("Group by · press again for none"))
                    .child(
                        ToggleButtonSet::new(
                            "group",
                            vec![
                                ToggleItem::text("Payee"),
                                ToggleItem::text("Category"),
                                ToggleItem::text("Month"),
                            ],
                            self.group.clone(),
                        )
                        .mode(PressMode::One)
                        .label("Group by")
                        .on_change(move |next, _, cx| {
                            group.update(cx, |this, cx| {
                                this.group = next;
                                cx.notify();
                            })
                        }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_fills_narrow_hosts_and_stops_at_440_pixels() {
        let mut panel = panel();
        assert_eq!(
            panel.style().size.width,
            Some(isonomic_ui::relative(1.).into())
        );
        assert_eq!(panel.style().max_size.width, Some(px(440.).into()));
    }
}
