// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the filter menu.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, SpacingTokens, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};
use isonomic_ui_extra::filter_menu::{FilterGroup, FilterMenu, FilterSelection};

/// Shows a menu that starts with three filters and reports every change.
pub struct FilterMenuStory {
    last: SharedString,
}

impl FilterMenuStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            last: "3 filters at the start".into(),
        })
    }
}

impl Story for FilterMenuStory {
    fn title() -> &'static str {
        "Filter menu"
    }

    fn description() -> &'static str {
        "A few groups of options to filter a list, table or board by."
    }

    fn standalone_end_padding() -> Option<isonomic_ui::Pixels> {
        // The tray surrounds the panel with 6px on each side. Give it that
        // room from the end gutter and keep the leading edge aligned.
        Some(SpacingTokens::default().xs)
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for FilterMenuStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let story = cx.entity();

        v_flex()
            .gap_3()
            .child(
                FilterMenu::new("invoices")
                    .group(
                        FilterGroup::new("status", "Status")
                            .option("draft", "Draft")
                            .option("sent", "Sent")
                            .option("overdue", "Overdue")
                            .option("paid", "Paid"),
                    )
                    .group(
                        FilterGroup::new("amount", "Amount")
                            .chip_prefix("Amount: ")
                            .option("small", "Under 500")
                            .option("medium", "500 to 5,000")
                            .option("large", "Over 5,000"),
                    )
                    .group(
                        FilterGroup::new("customer", "Customer type")
                            .option("retail", "Retail")
                            .option("wholesale", "Wholesale")
                            .option("public", "Public sector"),
                    )
                    .default_value(
                        FilterSelection::new()
                            .with("status", "overdue")
                            .with("amount", "medium")
                            .with("customer", "wholesale"),
                    )
                    .on_change(move |picked, _, cx| {
                        let line = match picked.len() {
                            0 => "No filters".to_string(),
                            1 => "1 filter".to_string(),
                            n => format!("{n} filters"),
                        };
                        story.update(cx, |this, cx| {
                            this.last = line.into();
                            cx.notify();
                        })
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{FilterMenuStory, Story};
    use isonomic_ui::{
        Bounds, VisualTestContext, WindowBounds, WindowOptions,
        base::LayoutDirection,
        px, size,
        test::{TestQueryExt as _, TestWindowExt as _},
    };

    #[test]
    fn standalone_filter_tray_keeps_room_for_its_panel() {
        crate::stories::in_app(|cx| {
            cx.update(|cx| cx.set_reduce_motion(true));
            for (width, expected) in [(360., 340.), (320., 300.), (960., 432.)] {
                let (handle, _) = cx
                    .update(|cx| {
                        isonomic_ui::open_window(
                            WindowOptions {
                                window_bounds: Some(WindowBounds::Windowed(Bounds {
                                    origin: Default::default(),
                                    size: size(px(width), px(900.)),
                                })),
                                ..Default::default()
                            },
                            cx,
                            |window, cx| {
                                crate::Gallery::embedded_view(FilterMenuStory::title(), window, cx)
                            },
                        )
                    })
                    .expect("the filter panel opens");
                let mut visual = VisualTestContext::from_window(handle, cx);
                visual.run_until_parked();
                for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                    visual.update(|window, cx| {
                        direction.set_global(cx);
                        window.render_frame(cx);
                        let scale = window.scale_factor();
                        let (left, right) = if direction.is_rtl() {
                            (4., 16.)
                        } else {
                            (16., 4.)
                        };
                        assert!(
                            window.painted_quads().iter().any(|quad| {
                                let b = quad.bounds;
                                let x = b.origin.x.as_f32() / scale;
                                let w = b.size.width.as_f32() / scale;
                                (b.origin.y.as_f32() / scale - 16.).abs() < 0.5
                                    && (w - expected).abs() < 0.5
                                    && x >= left - 0.5
                                    && x + w <= width - right + 0.5
                            }),
                            "tray at {width} in {direction:?}"
                        );
                        let row = window.find_by_label("Status: Draft").bounds();
                        assert_eq!(row.size.height, px(34.));
                        assert!(row.left() >= px(left) && row.right() <= px(width - right));
                    });
                }
                visual.update(|window, _| window.remove_window());
            }
        });
    }

    #[test]
    fn regular_and_documented_stories_keep_symmetric_insets() {
        use crate::StoryContainer;
        use isonomic_ui::Styled as _;

        crate::stories::in_app(|cx| {
            let cx = cx.add_empty_window();
            cx.update(|window, cx| {
                let regular =
                    StoryContainer::panel::<crate::stories::extra::StatusBadgeStory>(window, cx);
                regular.update(cx, |panel, _| panel.docs = None);
                let documented = StoryContainer::panel::<FilterMenuStory>(window, cx);
                assert!(documented.read(cx).docs.is_some());
                let edge = StoryContainer::panel::<crate::WelcomeStory>(window, cx);
                edge.update(cx, |panel, _| panel.docs = None);
                for (panel, inset) in [(regular, 16.), (documented, 16.), (edge, 0.)] {
                    let mut frame = panel.read(cx).demo_frame(cx);
                    let padding = &frame.style().padding;
                    assert_eq!(padding.left, Some(px(inset).into()));
                    assert_eq!(padding.right, padding.left);
                    assert_eq!(padding.top, padding.left);
                    assert_eq!(padding.bottom, padding.left);
                }
            });
        });
    }
}
