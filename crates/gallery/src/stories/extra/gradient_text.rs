// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for gradient text.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, button::Button, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, ElementId, Entity, FocusHandle, FontWeight, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, hsla, px,
};
use isonomic_ui_extra::gradient_text::GradientText;

/// A centred hero line with one highlighted word and a button that plays
/// its sweep again, then a still copy without the sweep and custom colours.
pub struct GradientTextStory {
    /// Bumped by Replay: a new id starts the sweep over.
    plays: usize,
    replay_focus: FocusHandle,
}

impl GradientTextStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            plays: 0,
            replay_focus: cx.focus_handle(),
        })
    }
}

impl Story for GradientTextStory {
    fn title() -> &'static str {
        "Gradient text"
    }

    fn description() -> &'static str {
        "A word filled with a slow, flowing gradient that sweeps in from the left the first time it is shown."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for GradientTextStory {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ink = cx.theme().foreground;
        let size = (window.viewport_size().width * 0.06).clamp(px(34.), px(56.));
        let page = cx.theme().background;
        let tint = |color: isonomic_ui::Hsla| {
            let contrast = isonomic_ui_extra::contrast_color_picker::contrast_ratio;
            if contrast(color, page) >= 4.5 {
                color
            } else {
                color.blend(ink.opacity(0.5))
            }
        };
        // Deep magenta through pink to violet, read left to right.
        let magenta = hsla(0.905, 0.93, 0.44, 1.);
        let pink = hsla(0.88, 0.72, 0.62, 1.);
        let violet = hsla(0.74, 0.66, 0.52, 1.);
        let lead = v_flex()
            .items_center()
            .gap_6()
            .py_16()
            .child(
                v_flex()
                    .items_center()
                    .text_size(size)
                    .line_height(size * 1.08)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child("Interfaces people")
                    .child(
                        h_flex().gap_x(size * 0.25).child("actually").child(
                            GradientText::new(
                                ElementId::NamedInteger("gradient-lead".into(), self.plays as u64),
                                "feel.",
                            )
                            .colors([magenta, violet, pink].map(tint)),
                        ),
                    ),
            )
            .child(
                Button::new("gradient-replay")
                    .track_focus(&self.replay_focus)
                    .outline()
                    .label("Replay")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.replay_focus.focus(window, cx);
                        this.plays += 1;
                        cx.notify();
                    })),
            );
        let hero = |id: &'static str, word: &'static str, sweep: bool| {
            h_flex()
                .flex_wrap()
                .gap_x(px(12.))
                .text_size(px(40.))
                .line_height(px(48.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink)
                .child("Tools that feel")
                .child(GradientText::new(id, word).sweep(sweep))
        };
        v_flex()
            .gap_8()
            .child(lead)
            .child(hero("gradient-sweep", "alive.", true))
            .child(hero("gradient-still", "effortless.", false))
            .child(
                div()
                    .text_size(px(24.))
                    .line_height(px(32.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(
                        GradientText::new("gradient-custom", "Ship on Friday")
                            .colors(
                                [
                                    hsla(0.08, 0.9, 0.55, 1.),
                                    hsla(0.95, 0.75, 0.55, 1.),
                                    hsla(0.13, 0.95, 0.6, 1.),
                                ]
                                .map(tint),
                            )
                            .speed(5.)
                            .sweep(false),
                    ),
            )
    }
}

#[cfg(test)]
#[isonomic_ui::test]
fn replay_keeps_focus_for_keyboard_activation_after_a_click(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::{component::Root, test::TestWindowExt as _};

    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let mut story = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = GradientTextStory::view(window, cx);
        story = Some(view.clone());
        Root::new(view, window, cx)
    });
    let story = story.unwrap();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.click("gradient-replay", cx);
        assert_eq!(story.read(cx).plays, 1);
        assert!(story.read(cx).replay_focus.is_focused(window));
        window.press("enter", cx);
        assert_eq!(story.read(cx).plays, 2);
    });
}
