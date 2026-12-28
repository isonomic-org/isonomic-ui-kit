// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The single main call to action on a page: a large pill with a soft glow.

use gpui::{
    App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, ParentElement, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::ThemeStyled as _;
use crate::{
    Disableable, Icon, Sizable as _, Size, StyledExt as _,
    button::{Button, ButtonRounded},
    look::{self, TextRole as _},
};

/// The pill's height.
const HEIGHT: f32 = 44.;
/// The ring that holds the trailing icon.
const RING: f32 = 28.;
/// Room between the label and the pill's ends.
const PAD: f32 = 20.;
/// Room between the ring and the pill's end.
const RING_PAD: f32 = 8.;
/// Room between the label and the ring, or a spinner.
const GAP: f32 = 12.;
/// The width of the spinner a loading pill shows: the small size.
const SPINNER: f32 = 14.;

/// A page's single main call to action, such as "Start new account" on a
/// welcome screen: 44px high, fully rounded, its label at the title size,
/// with an optional icon in a ring at its end and a soft glow under it.
///
/// It is a [`Button`] underneath, so it has the button's cursor, hover,
/// pressed and focus states and is announced as a button. The width is the
/// caller's: set it with `w` or let the pill hug its label.
///
/// The ends are rounded for the 44px height; a caller who sets another
/// height sets the radius to half of it with `rounded`.
///
/// Use one to a page. Ordinary actions take a [`Button`].
#[derive(IntoElement)]
pub struct CallToAction {
    id: ElementId,
    label: SharedString,
    trailing_icon: Option<Icon>,
    button: Button,
    loading: bool,
}

impl CallToAction {
    /// A call to action reading `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            button: Button::new(id.clone()).with_size(Size::Large),
            id,
            label: label.into(),
            trailing_icon: None,
            loading: false,
        }
    }

    /// An icon at the pill's end, in a ring, such as an arrow.
    pub fn trailing_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.trailing_icon = Some(icon.into());
        self
    }

    /// Runs when the call to action is pressed.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.button = self.button.on_click(handler);
        self
    }

    /// Shows a spinner in place of the label's start and stops answering
    /// presses until the work is done.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self.button = self.button.loading(loading);
        self
    }
}

impl Disableable for CallToAction {
    fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }
}

impl Styled for CallToAction {
    fn style(&mut self) -> &mut StyleRefinement {
        self.button.style()
    }
}

impl RenderOnce for CallToAction {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let enabled = !self.button.is_disabled();
        // A loading button stops reporting the pointer, so the glow rests
        // rather than staying lifted from before.
        let (lift, on_hover) = look::tracked_hover(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "cta".into()),
            enabled && !self.loading,
            window,
            cx,
        );
        let glow = look::mix_shadows(
            &look::surface::call_to_action(cx),
            &look::surface::call_to_action_hover(cx),
            lift,
        );
        let has_ring = self.trailing_icon.is_some();
        // The row centres what it holds: the label alone, a spinner and the
        // label together, or the label between the ring and as much room at
        // the start (the spinner, while loading), so the label stays centred
        // on the pill.
        let content = {
            let mut row = div().text_title().justify_center().gap(px(GAP));
            row.style().clone()
        };
        let ring = self.trailing_icon.map(|icon| {
            div()
                .flex_none()
                .size(px(RING))
                .rounded_full_style(cx)
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(look::ink::hairline(cx))
                .child(icon.with_size(Size::Small))
        });

        let mut button = self
            .button
            .accessibility_label(self.label.clone())
            .rounded(ButtonRounded::Size(px(HEIGHT / 2.)))
            .content_style(content, Size::Small)
            .on_hover(on_hover)
            // While loading, the spinner stands where the spacer would.
            .when(has_ring && !self.loading, |this| {
                this.child(div().flex_none().w(px(RING)))
            })
            .child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .debug_selector(|| "call-to-action-label".into())
                    .child(self.label),
            )
            .children(ring);
        // The pill's own shape and glow, under anything the caller set.
        let caller = button.style().clone();
        button
            .h(px(HEIGHT))
            .pl(px(match (has_ring, self.loading) {
                // The spinner is narrower than the ring: the start makes up
                // the difference, so the label stays centred.
                (true, true) => RING_PAD + RING - SPINNER,
                (true, false) => RING_PAD,
                (false, _) => PAD,
            }))
            .pr(px(if has_ring { RING_PAD } else { PAD }))
            .when(enabled, |this| this.shadow(glow))
            .refine_style(&caller)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IconName;
    use gpui::{Context, Render, TestAppContext};

    /// A call to action filling a 320px host, so the host's box is the pill's.
    struct Host {
        ring: bool,
        loading: bool,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().flex_col().items_start().child(
                div().w(px(320.)).debug_selector(|| "pill".into()).child(
                    CallToAction::new("start", "Start")
                        .when(self.ring, |this| this.trailing_icon(IconName::ArrowRight))
                        .loading(self.loading)
                        .w_full(),
                ),
            )
        }
    }

    #[gpui::test]
    fn the_label_is_centred_on_the_pill(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for ring in [false, true] {
            let (_, cx) = cx.add_window_view(|_, _| Host {
                ring,
                loading: false,
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let pill = cx.debug_bounds("pill").expect("the pill is drawn");
            let label = cx
                .debug_bounds("call-to-action-label")
                .expect("the label is drawn");
            assert_eq!(pill.size.height, px(HEIGHT), "ring: {ring}");
            let off = (f32::from(label.center().x) - f32::from(pill.center().x)).abs();
            assert!(off <= 1., "ring: {ring}, the label is {off}px off centre");
        }
    }

    #[gpui::test]
    fn a_loading_pill_centres_its_spinner_and_label_together(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Host {
            ring: false,
            loading: true,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let pill = cx.debug_bounds("pill").expect("the pill is drawn");
        let label = cx
            .debug_bounds("call-to-action-label")
            .expect("the label is drawn");
        // Centred as a pair, the room after the label equals the room before
        // the spinner, which then measures as wide as a spinner is.
        let after = f32::from(pill.right() - label.right());
        let spinner = f32::from(label.left() - pill.left()) - GAP - after;
        assert!(
            (10.0..=20.0).contains(&spinner),
            "the spinner and label are not centred together: {spinner}px for the spinner"
        );
        assert!(after > PAD, "the label sits against the pill's end");
    }

    #[test]
    fn keeps_its_label_and_trailing_icon() {
        let cta =
            CallToAction::new("start", "Start new account").trailing_icon(IconName::ArrowRight);
        assert_eq!(cta.label.as_ref(), "Start new account");
        assert!(cta.trailing_icon.is_some());
        assert!(CallToAction::new("start", "Start").trailing_icon.is_none());
    }

    #[test]
    fn disabling_reaches_the_button_underneath() {
        let cta = CallToAction::new("start", "Start").disabled(true);
        assert!(cta.button.is_disabled());
    }

    #[gpui::test]
    fn a_loading_pill_with_a_ring_keeps_its_label_centred(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Host {
            ring: true,
            loading: true,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let pill = cx.debug_bounds("pill").expect("the pill is drawn");
        let label = cx
            .debug_bounds("call-to-action-label")
            .expect("the label is drawn");
        // A spacer left in before the spinner, or a start too narrow for the
        // ring's side, would both push the label off centre.
        let off = (f32::from(label.center().x) - f32::from(pill.center().x)).abs();
        assert!(off <= 1., "the label is {off}px off centre");
    }
}
