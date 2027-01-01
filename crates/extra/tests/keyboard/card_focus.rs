// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::open_window_with;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, WindowHandle,
    base::{Button, Root},
    component::{ActiveTheme as _, Theme, ThemeMode, look, v_flex},
    point, px,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use isonomic_ui_extra::{
    contrast_color_picker::contrast_ratio,
    draft_review_card::{DraftContact, DraftReviewCard, DraftTone},
    empty_state_panel::{EmptyReason, EmptyStatePanel},
    recommendation_card::{RecommendationCard, RecommendationOption},
};

enum Card {
    Draft(Entity<DraftReviewCard>),
    Recommendation,
    Empty,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let card = match self {
            Self::Draft(draft) => draft.clone().into_any_element(),
            Self::Empty => EmptyStatePanel::of("empty", EmptyReason::Fresh)
                .filled(true)
                .primary("Create", |_, _| {})
                .into_any_element(),
            Self::Recommendation => RecommendationCard::new("pick")
                .title("Pick a format")
                .option(RecommendationOption::new("csv", "CSV").reason("Works offline"))
                .into_any_element(),
        };
        // A clipping host with enough space for an ordinary focus ring.
        v_flex()
            .w(px(360.))
            .p_4()
            .gap_2()
            .overflow_hidden()
            .child(
                Button::new("start")
                    .w_full()
                    .accessibility_label("Before")
                    .child("Before"),
            )
            .child(card)
    }
}

fn check_ring(handle: WindowHandle<Root>, label: &str, cx: &mut TestAppContext) {
    check_ring_color(handle, label, cx, |color, cx| color == cx.theme().ring);
}

fn check_ring_color(
    handle: WindowHandle<Root>,
    label: &str,
    cx: &mut TestAppContext,
    accepts: impl Fn(Hsla, &App) -> bool,
) {
    let resting = cx
        .update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.focus_next(cx);
            window.render_frame(cx);
            let before = window.find_by_label("Before");
            assert_eq!(before.focused(), Some(true));
            let bounds = window.find_by_label(label).bounds();
            assert!(
                bounds.left() >= before.bounds().left()
                    && bounds.right() <= before.bounds().right()
            );
            window.press("tab", cx);
            bounds
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let button = window.find_by_label(label);
        assert_eq!(button.focused(), Some(true));
        let bounds = button.bounds();
        assert_eq!(bounds, resting);
        let center = bounds.center();
        let scale = window.scale_factor();
        // A single border may be emitted in strips, each with its own mask.
        // Check all three pixels at the midpoint of each straight edge.
        let quads = window.painted_quads();
        for d in [px(0.5), px(1.5), px(2.5)] {
            for point in [
                point(center.x, bounds.top() - d),
                point(center.x, bounds.bottom() + d),
                point(bounds.left() - d, center.y),
                point(bounds.right() + d, center.y),
            ] {
                let sample = point.scale(scale);
                assert!(
                    quads.iter().any(|quad| {
                        (quad.border_widths.top.0 - 3. * scale).abs() < 0.01
                            && quad.bounds.contains(&sample)
                            && quad.content_mask.bounds.contains(&sample)
                            && accepts(quad.border_color, cx)
                    }),
                    "{label} focus ring is missing or has the wrong color at {point:?}",
                );
            }
        }
    })
    .unwrap();
}

#[isonomic_ui::test]
fn recipient_trigger_fits_and_keeps_its_keyboard_ring(cx: &mut TestAppContext) {
    let address = "invoices-and-purchase-orders-for-review@accounts.example.com";
    let handle = open_window_with(cx, move |window, cx| {
        let draft = cx.new(|cx| {
            DraftReviewCard::new(window, cx)
                .contact(DraftContact::new("Ava", address))
                .attachment("Receipt.pdf")
                .tone(DraftTone::new("Plain", |_| "Hello".into()))
        });
        cx.new(|_| Card::Draft(draft))
    });
    check_ring(handle, &format!("To Ava, {address}"), cx);
}

#[isonomic_ui::test]
fn recommendation_heading_keeps_its_keyboard_ring(cx: &mut TestAppContext) {
    let handle = open_window_with(cx, |_, cx| cx.new(|_| Card::Recommendation));
    check_ring(handle, "Pick a format", cx);
}

fn check_filled_panel(cx: &mut TestAppContext, mode: ThemeMode) {
    let handle = open_window_with(cx, move |_, cx| {
        Theme::change(mode, None, cx);
        cx.new(|_| Card::Empty)
    });
    check_ring_color(handle, "Create", cx, |ring, cx| {
        // The button's resting edge occupies the inner part of the band.
        let panel = cx.theme().background.blend(look::ink::wash_strong(cx));
        let edge = panel.blend(look::surface::resting(cx)[0].color);
        [panel, edge]
            .into_iter()
            .all(|before| contrast_ratio(before, before.blend(ring)) >= 3.)
    });
}

#[isonomic_ui::test]
fn filled_panel_action_ring_in_light_mode(cx: &mut TestAppContext) {
    check_filled_panel(cx, ThemeMode::Light);
}

#[isonomic_ui::test]
fn filled_panel_action_ring_in_dark_mode(cx: &mut TestAppContext) {
    check_filled_panel(cx, ThemeMode::Dark);
}
