// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The onboarding frame is the design's 1280 by 800 window with a 400 wide
//! sidebar and a 784 wide page column, and it takes its colours from the
//! theme, so it changes with dark mode.

use isonomic_ui::component::stepper::spoken_step;
use isonomic_ui::component::{ActiveTheme as _, Theme, ThemeMode};
use isonomic_ui::{
    Background, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};
use isonomic_ui_extra::onboarding_frame::{
    OnboardingFrame, OnboardingPage, OnboardingSidebar, OnboardingSteps, back_button, next_button,
    size,
};

struct Frame;

impl Render for Frame {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        OnboardingFrame::new("frame")
            .child(
                OnboardingSidebar::new()
                    .child(div().size_full().debug_selector(|| "sidebar-inside".into()))
                    .steps(OnboardingSteps::new("steps", "Choose your AI models", 1, 5)),
            )
            .child(
                OnboardingPage::new("page", "Choose your AI models")
                    .lead("Pick the models to download now.")
                    .back(back_button("back", "Previous step"))
                    .next(next_button("next", "Continue"))
                    .child(
                        div()
                            .w_full()
                            .h(px(20.))
                            .debug_selector(|| "page-body".into()),
                    ),
            )
    }
}

fn draw(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let (_, cx) = cx.add_window_view(|_, _| Frame);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn painted(cx: &mut VisualTestContext, color: Hsla) -> bool {
    cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .any(|quad| quad.background == Background::from(color))
    })
}

#[isonomic_ui::test]
fn the_sidebar_and_the_page_column_have_the_designs_widths(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let cx = draw(cx);
    let sidebar = cx.debug_bounds("sidebar-inside").expect("the sidebar");
    // The hairline on its inner edge is inside its 400.
    assert_eq!(sidebar.size.width + px(1.), size::SIDEBAR_WIDTH);
    assert_eq!(sidebar.size.height, size::HEIGHT);
    let body = cx.debug_bounds("page-body").expect("the page's body");
    assert_eq!(body.origin.x, size::SIDEBAR_WIDTH + size::PAGE_PAD);
    assert_eq!(body.size.width, px(784.));
}

#[isonomic_ui::test]
fn the_frame_follows_the_theme_into_dark_mode(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    cx.update(|cx| Theme::change(ThemeMode::Light, None, cx));
    let light = cx.update(|cx| cx.theme().sidebar);
    let cx = draw(cx);
    assert!(painted(cx, light), "the sidebar is the light theme's");
    cx.update(|_, cx| Theme::change(ThemeMode::Dark, None, cx));
    let dark = cx.update(|_, cx| cx.theme().sidebar);
    assert_ne!(light, dark);
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    assert!(painted(cx, dark), "the sidebar is the dark theme's");
}

#[test]
fn the_step_bars_say_which_step_of_how_many() {
    assert_eq!(spoken_step(1, 5), "Step 2 of 5");
    assert_eq!(spoken_step(9, 5), "Step 5 of 5");
    assert_eq!(spoken_step(0, 0), "Step 1 of 1");
}
