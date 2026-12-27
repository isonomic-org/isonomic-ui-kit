// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How tall the compact composer stands and where it puts its text,
//! measured in a headless window.

use isonomic_ui::{
    AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Point, Render, Styled as _, TestAppContext, TestSupportExt as _,
    Window, WindowBounds, WindowOptions, base::Root, div, px, size, test::TestWindowExt as _,
};
use isonomic_ui_extra::prompt_composer::PromptComposer;

struct Harness {
    composer: Entity<PromptComposer>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(720.))
            .p_4()
            .child(div().id("wrap").test_support().child(self.composer.clone()))
    }
}

struct Measured {
    composer: Bounds<Pixels>,
    field: Bounds<Pixels>,
    send: Bounds<Pixels>,
    attach: Bounds<Pixels>,
}

fn measure(cx: &mut TestAppContext, min_height: Option<Pixels>) -> Measured {
    measure_busy(cx, min_height, false)
}

fn measure_busy(cx: &mut TestAppContext, min_height: Option<Pixels>, busy: bool) -> Measured {
    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(800.), px(600.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let composer = cx.new(|cx| {
                    let mut composer = PromptComposer::new("Ask anything", window, cx);
                    composer.set_min_height(min_height, cx);
                    composer.set_busy(busy, cx);
                    composer
                });
                cx.new(|_| Harness { composer })
            },
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        Measured {
            composer: window.find("wrap").bounds(),
            field: window.find("input-state").bounds(),
            send: window
                .try_find(isonomic_ui::ElementId::from("send"))
                .unwrap_or_else(|| window.find("stop"))
                .bounds(),
            attach: window.find("attach").bounds(),
        }
    })
    .unwrap()
}

#[isonomic_ui::test]
fn the_compact_composer_is_92_tall_with_its_text_in_line_with_the_tools(cx: &mut TestAppContext) {
    let m = measure(cx, None);
    assert_eq!(m.composer.size.height, px(92.));
    // The small field pads its text 8 px at the start and 2 px above, so
    // the text starts 14 px in and its first line 10 px down.
    assert_eq!(m.field.left() - m.composer.left(), px(6.));
    assert_eq!(m.field.top() - m.composer.top(), px(8.));
    // The tools sit 10 px from the edges.
    assert_eq!(m.attach.left() - m.composer.left(), px(10.));
    assert_eq!(m.composer.bottom() - m.send.bottom(), px(10.));
}

#[isonomic_ui::test]
fn a_taller_composer_keeps_its_tools_at_the_bottom(cx: &mut TestAppContext) {
    let m = measure(cx, Some(px(118.)));
    assert_eq!(m.composer.size.height, px(118.));
    assert_eq!(m.field.top() - m.composer.top(), px(8.));
    assert_eq!(m.composer.bottom() - m.send.bottom(), px(10.));
}

#[isonomic_ui::test]
fn stop_is_a_round_28_px_button_in_the_send_place(cx: &mut TestAppContext) {
    let m = measure_busy(cx, None, true);
    assert_eq!(m.send.size, size(px(28.), px(28.)));
    assert_eq!(m.composer.size.height, px(92.));
}
